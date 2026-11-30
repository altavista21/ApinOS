use std::fs;
use std::process::Command;

pub struct Snapshot {
    pub os_name: String,
    pub kernel: String,
    pub uptime: String,
    pub cpu_model: String,
    pub cpu_cores: String,
    pub memory: String,
    pub disk: String,
}

pub fn snapshot() -> Snapshot {
    Snapshot {
        os_name: read_os_name(),
        kernel: command_text("/usr/bin/uname", &["-r"]).unwrap_or_else(|| "Tidak tersedia".into()),
        uptime: read_uptime(),
        cpu_model: read_cpu_model(),
        cpu_cores: read_cpu_cores(),
        memory: read_memory(),
        disk: read_disk(),
    }
}

pub fn cpu_usage(previous: &mut Option<(u64, u64)>) -> Option<u8> {
    let line = fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .next()?
        .to_owned();
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    if values.len() < 5 {
        return None;
    }
    let idle = values[3].saturating_add(values[4]);
    let total: u64 = values.iter().take(8).sum();
    let current = (total, idle);
    let result = (*previous).and_then(|(old_total, old_idle)| {
        let total_delta = total.saturating_sub(old_total);
        let idle_delta = idle.saturating_sub(old_idle);
        (total_delta > 0).then(|| {
            (100_u64.saturating_mul(total_delta.saturating_sub(idle_delta)) / total_delta).min(100)
                as u8
        })
    });
    *previous = Some(current);
    result
}

pub fn memory_usage() -> Option<(u64, u64)> {
    let content = fs::read_to_string("/proc/meminfo").ok()?;
    let total = content
        .lines()
        .find(|line| line.starts_with("MemTotal:"))?
        .split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()?
        .saturating_mul(1024);
    let available = content
        .lines()
        .find(|line| line.starts_with("MemAvailable:"))?
        .split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()?
        .saturating_mul(1024);
    Some((total.saturating_sub(available), total))
}

fn read_os_name() -> String {
    fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|content| {
            content
                .lines()
                .find(|line| line.starts_with("PRETTY_NAME="))
                .map(|line| {
                    line.trim_start_matches("PRETTY_NAME=")
                        .trim_matches('"')
                        .to_owned()
                })
        })
        .unwrap_or_else(|| "Linux".into())
}

fn read_cpu_model() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|content| {
            content
                .lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| {
                    line.split_once(':')
                        .map(|(_, value)| value.trim().to_owned())
                })
        })
        .unwrap_or_else(|| "Tidak terdeteksi".into())
}

fn read_cpu_cores() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .map(|content| {
            content
                .lines()
                .filter(|line| line.starts_with("processor"))
                .count()
                .to_string()
        })
        .filter(|value| value != "0")
        .unwrap_or_else(|| "Tidak diketahui".into())
}

fn read_memory() -> String {
    memory_usage()
        .map(|(used, total)| format!("{} / {}", human_size(used), human_size(total)))
        .unwrap_or_else(|| "Tidak tersedia".into())
}

fn read_disk() -> String {
    let output = Command::new("/usr/bin/df")
        .args(["-B1", "--output=used,size", "/"])
        .output()
        .ok();
    output
        .and_then(|output| {
            if !output.status.success() {
                return None;
            }
            let text = String::from_utf8_lossy(&output.stdout);
            let values: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
            if values.len() != 2 {
                return None;
            }
            let used = values[0].parse::<u64>().ok()?;
            let total = values[1].parse::<u64>().ok()?;
            Some(format!("{} / {}", human_size(used), human_size(total)))
        })
        .unwrap_or_else(|| "Tidak tersedia".into())
}

fn read_uptime() -> String {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|content| content.split_whitespace().next()?.parse::<f64>().ok())
        .map(|seconds| {
            let total = seconds as u64;
            let days = total / 86_400;
            let hours = (total % 86_400) / 3_600;
            let minutes = (total % 3_600) / 60;
            if days > 0 {
                format!("{days} hari {hours} jam")
            } else if hours > 0 {
                format!("{hours} jam {minutes} menit")
            } else {
                format!("{minutes} menit")
            }
        })
        .unwrap_or_else(|| "Tidak tersedia".into())
}

fn command_text(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!value.is_empty()).then_some(value)
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_with_expected_units() {
        assert_eq!(human_size(0), "0.0 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1024 * 1024), "1.0 MB");
    }

    #[test]
    fn reads_basic_system_snapshot() {
        let data = snapshot();
        assert!(!data.os_name.trim().is_empty());
        assert!(!data.kernel.trim().is_empty());
        assert!(!data.uptime.trim().is_empty());
    }
}
