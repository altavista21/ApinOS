use std::fs;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub state: String,
    pub memory_kb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub cpu_usage: Option<u8>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub load_average: String,
    pub disk_read_bytes: u64,
    pub disk_written_bytes: u64,
    pub processes: Vec<ProcessInfo>,
}

pub fn snapshot(previous_cpu: &mut Option<(u64, u64)>) -> Snapshot {
    let (memory_total, memory_available) = read_memory_values();
    let (swap_total, swap_free) = read_swap_values();
    let (disk_read_bytes, disk_written_bytes) = read_disk_io();
    Snapshot {
        cpu_usage: read_cpu_usage(previous_cpu),
        memory_used: memory_total.saturating_sub(memory_available),
        memory_total,
        swap_used: swap_total.saturating_sub(swap_free),
        swap_total,
        load_average: read_load_average(),
        disk_read_bytes,
        disk_written_bytes,
        processes: read_processes(),
    }
}

fn read_cpu_usage(previous: &mut Option<(u64, u64)>) -> Option<u8> {
    let content = fs::read_to_string("/proc/stat").ok()?;
    let current = parse_cpu_counters(content.lines().next()?)?;
    let usage = previous.and_then(|old| {
        let total_delta = current.0.saturating_sub(old.0);
        let idle_delta = current.1.saturating_sub(old.1);
        (total_delta > 0).then(|| {
            (100_u64.saturating_mul(total_delta.saturating_sub(idle_delta)) / total_delta).min(100)
                as u8
        })
    });
    *previous = Some(current);
    usage
}

fn parse_cpu_counters(line: &str) -> Option<(u64, u64)> {
    let mut values = line.split_whitespace();
    if values.next()? != "cpu" {
        return None;
    }
    let counters: Vec<u64> = values.map(str::parse).collect::<Result<_, _>>().ok()?;
    if counters.len() < 5 {
        return None;
    }
    let total = counters.iter().copied().sum();
    let idle = counters[3].saturating_add(counters.get(4).copied().unwrap_or(0));
    Some((total, idle))
}

fn read_memory_values() -> (u64, u64) {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let total = memory_value_kb(&content, "MemTotal").unwrap_or(0);
    let available = memory_value_kb(&content, "MemAvailable").unwrap_or(0);
    (total.saturating_mul(1024), available.saturating_mul(1024))
}

fn read_swap_values() -> (u64, u64) {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let total = memory_value_kb(&content, "SwapTotal").unwrap_or(0);
    let free = memory_value_kb(&content, "SwapFree").unwrap_or(0);
    (total.saturating_mul(1024), free.saturating_mul(1024))
}

fn memory_value_kb(content: &str, key: &str) -> Option<u64> {
    content
        .lines()
        .find(|line| line.starts_with(&format!("{key}:")))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn read_load_average() -> String {
    fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|content| parse_load_average(&content))
        .unwrap_or_else(|| "Tidak tersedia".into())
}

fn parse_load_average(content: &str) -> Option<String> {
    let values: Vec<&str> = content.split_whitespace().take(3).collect();
    (values.len() == 3).then(|| values.join(" · "))
}

fn read_disk_io() -> (u64, u64) {
    let content = fs::read_to_string("/proc/diskstats").unwrap_or_default();
    content.lines().fold((0_u64, 0_u64), |totals, line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 || is_virtual_block_device(fields[2]) {
            return totals;
        }
        let sectors_read = fields[5].parse::<u64>().unwrap_or(0);
        let sectors_written = fields[9].parse::<u64>().unwrap_or(0);
        (
            totals.0.saturating_add(sectors_read.saturating_mul(512)),
            totals.1.saturating_add(sectors_written.saturating_mul(512)),
        )
    })
}

fn is_virtual_block_device(name: &str) -> bool {
    name.starts_with("loop")
        || name.starts_with("ram")
        || name.starts_with("zram")
        || name.starts_with("dm-")
}

fn read_processes() -> Vec<ProcessInfo> {
    let mut processes = fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<u32>().ok()?;
            let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
            let (name, state) = parse_process_stat(&stat)?;
            let status = fs::read_to_string(entry.path().join("status")).ok()?;
            let memory_kb = status
                .lines()
                .find(|line| line.starts_with("VmRSS:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
            Some(ProcessInfo {
                pid,
                name,
                state,
                memory_kb,
            })
        })
        .collect::<Vec<_>>();
    processes.sort_by_key(|process| std::cmp::Reverse(process.memory_kb));
    processes.truncate(10);
    processes
}

fn parse_process_stat(content: &str) -> Option<(String, String)> {
    let open = content.find('(')?;
    let close = content.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = content.get(open + 1..close)?.to_owned();
    let state = content
        .get(close + 1..)?
        .split_whitespace()
        .next()?
        .to_owned();
    Some((name, state))
}

pub fn format_io(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

pub fn format_memory(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

pub fn format_processes(processes: &[ProcessInfo]) -> String {
    if processes.is_empty() {
        return "Belum ada data proses yang dapat dibaca.".into();
    }
    let mut output = String::from("PID       STATUS   RAM         PROSES\n");
    for process in processes {
        output.push_str(&format!(
            "{:<9} {:<8} {:<11} {}\n",
            process.pid,
            process.state,
            format!("{} KB", process.memory_kb),
            process.name
        ));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cpu_counters_and_idle_time() {
        assert_eq!(
            parse_cpu_counters("cpu  100 20 30 400 50 6 7 8"),
            Some((621, 450))
        );
        assert_eq!(parse_cpu_counters("cpu 1 2"), None);
        assert_eq!(parse_cpu_counters("cpu0 1 2 3 4 5"), None);
    }

    #[test]
    fn parses_three_load_average_values() {
        assert_eq!(
            parse_load_average("0.10 0.20 0.30 1/200 1234"),
            Some("0.10 · 0.20 · 0.30".into())
        );
        assert_eq!(parse_load_average("0.10 0.20"), None);
    }

    #[test]
    fn parses_process_names_containing_parentheses() {
        assert_eq!(
            parse_process_stat("42 (worker (pool)) S 1 2 3"),
            Some(("worker (pool)".into(), "S".into()))
        );
        assert_eq!(parse_process_stat("invalid"), None);
    }

    #[test]
    fn formats_memory_without_overflow() {
        assert_eq!(format_memory(0), "0.0 B");
        assert_eq!(format_memory(1024), "1.0 KB");
        assert_eq!(format_memory(1024 * 1024), "1.0 MB");
    }
}
