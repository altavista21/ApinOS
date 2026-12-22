use gtk::prelude::*;
use gtk::{Box as GtkBox, Label, Orientation};
use gtk4 as gtk;
use std::fs;
use std::path::Path;

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("MODUL APINOS SYSTEM MANAGER"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Perangkat Keras"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Inventaris perangkat dibaca langsung dari antarmuka Linux. Modul ini hanya membaca informasi dan tidak mengubah konfigurasi perangkat.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);

    let cpu = read_cpu();
    let memory = read_memory();
    let board = read_dmi("board_name").unwrap_or_else(|| "Tidak tersedia".into());
    let vendor = read_dmi("board_vendor").unwrap_or_else(|| "Tidak tersedia".into());
    let bios = read_dmi("bios_version").unwrap_or_else(|| "Tidak tersedia".into());
    let bios_date = read_dmi("bios_date").unwrap_or_else(|| "Tidak tersedia".into());
    let gpu = read_gpus();
    let disks = read_disks();
    let sensors = count_entries("/sys/class/hwmon");

    let processor = section("Prosesor");
    append_detail(&processor, "Model", &cpu.0);
    append_detail(&processor, "Prosesor logis", &cpu.1);
    page.append(&processor);

    let memory_card = section("Memori");
    append_detail(&memory_card, "RAM terpasang", &memory);
    page.append(&memory_card);

    let graphics = section("Grafis");
    append_detail(&graphics, "Perangkat", &gpu);
    page.append(&graphics);

    let motherboard = section("Papan induk dan firmware");
    append_detail(&motherboard, "Vendor papan induk", &vendor);
    append_detail(&motherboard, "Model papan induk", &board);
    append_detail(&motherboard, "Versi BIOS/UEFI", &bios);
    append_detail(&motherboard, "Tanggal firmware", &bios_date);
    page.append(&motherboard);

    let storage = section("Penyimpanan");
    append_detail(&storage, "Perangkat blok", &disks);
    page.append(&storage);

    let sensor_card = section("Sensor");
    append_detail(
        &sensor_card,
        "Antarmuka sensor",
        &if sensors == 0 {
            "Tidak terdeteksi atau tidak didukung".into()
        } else {
            format!("{sensors} perangkat sensor terdeteksi")
        },
    );
    page.append(&sensor_card);

    page
}

fn section(title: &str) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("panel-card");
    card.set_hexpand(true);
    let heading = Label::new(Some(title));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    card.append(&heading);
    card
}

fn append_detail(parent: &GtkBox, title: &str, value: &str) {
    let row = GtkBox::new(Orientation::Vertical, 3);
    let key = Label::new(Some(title));
    key.add_css_class("detail-key");
    key.set_xalign(0.0);
    let val = Label::new(Some(value));
    val.add_css_class("detail-value");
    val.set_xalign(0.0);
    val.set_wrap(true);
    row.append(&key);
    row.append(&val);
    parent.append(&row);
}

fn read_cpu() -> (String, String) {
    let content = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = content
        .lines()
        .find(|line| line.starts_with("model name") || line.starts_with("Hardware"))
        .and_then(|line| {
            line.split_once(':')
                .map(|(_, value)| value.trim().to_owned())
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Tidak terdeteksi".into());
    let cores = content
        .lines()
        .filter(|line| line.starts_with("processor"))
        .count();
    let core_text = if cores == 0 {
        "Tidak diketahui".into()
    } else {
        cores.to_string()
    };
    (model, core_text)
}

fn read_memory() -> String {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    content
        .lines()
        .find(|line| line.starts_with("MemTotal:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u64>().ok())
        .map(|kb| format_size(kb.saturating_mul(1024)))
        .unwrap_or_else(|| "Tidak tersedia".into())
}

fn read_dmi(name: &str) -> Option<String> {
    let allowed = ["board_name", "board_vendor", "bios_version", "bios_date"];
    if !allowed.contains(&name) {
        return None;
    }
    let value = fs::read_to_string(format!("/sys/class/dmi/id/{name}")).ok()?;
    let value = value.trim();
    (!value.is_empty() && value != "Not Specified").then(|| value.to_owned())
}

fn is_drm_card(name: &str) -> bool {
    name.strip_prefix("card")
        .is_some_and(|suffix| !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()))
}

fn read_gpus() -> String {
    let root = Path::new("/sys/class/drm");
    let Ok(entries) = fs::read_dir(root) else {
        return "Informasi tidak tersedia".into();
    };
    let mut devices = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !is_drm_card(&name) {
            continue;
        }
        let device = entry.path().join("device");
        let vendor = read_trimmed(&device.join("vendor"));
        let model = read_trimmed(&device.join("device"));
        if let (Some(vendor), Some(model)) = (vendor, model) {
            devices.push(format!("Vendor {vendor}, perangkat {model}"));
        }
    }
    if devices.is_empty() {
        "Tidak terdeteksi".into()
    } else {
        devices.sort();
        devices.dedup();
        devices.join("\n")
    }
}

fn read_disks() -> String {
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return "Informasi tidak tersedia".into();
    };
    let mut devices = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") {
            continue;
        }
        let size = fs::read_to_string(entry.path().join("size"))
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(|sectors| format_size(sectors.saturating_mul(512)))
            .unwrap_or_else(|| "kapasitas tidak diketahui".into());
        let model = read_trimmed(&entry.path().join("device/model"))
            .or_else(|| read_trimmed(&entry.path().join("device/name")));
        let description = model
            .map(|model| format!("{name}: {model} ({size})"))
            .unwrap_or_else(|| format!("{name}: {size}"));
        devices.push(description);
    }
    if devices.is_empty() {
        "Tidak terdeteksi".into()
    } else {
        devices.sort();
        devices.join("\n")
    }
}

fn read_trimmed(path: &Path) -> Option<String> {
    let value = fs::read_to_string(path).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn count_entries(path: &str) -> usize {
    fs::read_dir(path)
        .map(|entries| entries.flatten().count())
        .unwrap_or(0)
}

fn format_size(bytes: u64) -> String {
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
    use super::format_size;

    #[test]
    fn accepts_only_numbered_drm_card_entries() {
        assert!(super::is_drm_card("card0"));
        assert!(super::is_drm_card("card12"));
        assert!(!super::is_drm_card("card"));
        assert!(!super::is_drm_card("card0-DP-1"));
        assert!(!super::is_drm_card("renderD128"));
        assert!(!super::is_drm_card("cardx"));
    }

    #[test]
    fn formats_memory_and_disk_sizes() {
        assert_eq!(format_size(0), "0.0 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GB");
    }
}
