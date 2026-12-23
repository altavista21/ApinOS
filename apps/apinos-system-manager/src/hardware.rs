use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};
use gtk4 as gtk;
use std::fs;
use std::path::Path;

#[derive(Clone)]
struct InventoryLabels {
    cpu: Label,
    memory: Label,
    graphics: Label,
    board_vendor: Label,
    board_model: Label,
    firmware: Label,
    disks: Label,
    sensors: Label,
    status: Label,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("INVENTARIS PERANGKAT"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Perangkat Keras"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Informasi perangkat dibaca dari antarmuka kernel Linux. Halaman ini hanya membaca data dan tidak mengubah konfigurasi perangkat.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);

    let toolbar = GtkBox::new(Orientation::Horizontal, 10);
    let refresh = Button::with_label("Perbarui informasi");
    refresh.set_halign(gtk::Align::Start);
    let status = Label::new(Some("Informasi diperbarui saat halaman dibuka."));
    status.add_css_class("muted-copy");
    status.set_xalign(0.0);
    toolbar.append(&refresh);
    toolbar.append(&status);
    page.append(&toolbar);

    let cpu = section("Prosesor");
    let cpu_value = append_detail(&cpu, "Model dan jumlah prosesor logis", "Membaca...");
    page.append(&cpu);

    let memory_card = section("Memori");
    let memory_value = append_detail(&memory_card, "RAM terpasang", "Membaca...");
    page.append(&memory_card);

    let graphics_card = section("Grafis");
    let graphics_value = append_detail(&graphics_card, "Perangkat grafis", "Membaca...");
    page.append(&graphics_card);

    let firmware_card = section("Papan induk dan firmware");
    let vendor_value = append_detail(&firmware_card, "Vendor papan induk", "Membaca...");
    let board_value = append_detail(&firmware_card, "Model papan induk", "Membaca...");
    let firmware_value = append_detail(&firmware_card, "BIOS/UEFI", "Membaca...");
    page.append(&firmware_card);

    let storage_card = section("Penyimpanan");
    let disks_value = append_detail(&storage_card, "Perangkat blok dan kapasitas", "Membaca...");
    page.append(&storage_card);

    let sensors_card = section("Sensor perangkat");
    let sensors_value = append_detail(&sensors_card, "Antarmuka hwmon", "Membaca...");
    page.append(&sensors_card);

    let labels = InventoryLabels {
        cpu: cpu_value,
        memory: memory_value,
        graphics: graphics_value,
        board_vendor: vendor_value,
        board_model: board_value,
        firmware: firmware_value,
        disks: disks_value,
        sensors: sensors_value,
        status: status.clone(),
    };
    refresh_inventory(&labels);
    refresh.connect_clicked(move |_| refresh_inventory(&labels));

    page
}

fn refresh_inventory(labels: &InventoryLabels) {
    let (model, cores) = read_cpu();
    labels
        .cpu
        .set_text(&format!("{model}\nProsesor logis: {cores}"));
    labels.memory.set_text(&read_memory());
    labels.graphics.set_text(&read_gpus());
    labels
        .board_vendor
        .set_text(&read_dmi("board_vendor").unwrap_or_else(|| "Tidak tersedia".into()));
    labels
        .board_model
        .set_text(&read_dmi("board_name").unwrap_or_else(|| "Tidak tersedia".into()));
    let bios = read_dmi("bios_version").unwrap_or_else(|| "Tidak tersedia".into());
    let date = read_dmi("bios_date").unwrap_or_else(|| "Tanggal tidak tersedia".into());
    labels.firmware.set_text(&format!("{bios}\n{date}"));
    labels.disks.set_text(&read_disks());
    let sensors = count_entries("/sys/class/hwmon");
    labels.sensors.set_text(&if sensors == 0 {
        "Tidak terdeteksi atau tidak didukung".into()
    } else {
        format!("{sensors} antarmuka sensor terdeteksi")
    });
    labels.status.set_text("Inventaris berhasil diperbarui.");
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

fn append_detail(parent: &GtkBox, title: &str, value: &str) -> Label {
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
    val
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
    const ALLOWED: [&str; 4] = ["board_name", "board_vendor", "bios_version", "bios_date"];
    if !ALLOWED.contains(&name) {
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
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return "Informasi tidak tersedia".into();
    };
    let mut devices = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !is_drm_card(&name.to_string_lossy()) {
            continue;
        }
        let device = entry.path().join("device");
        if let (Some(vendor), Some(model)) = (
            read_trimmed(&device.join("vendor")),
            read_trimmed(&device.join("device")),
        ) {
            devices.push(format!("Vendor {vendor}, perangkat {model}"));
        }
    }
    devices.sort();
    devices.dedup();
    if devices.is_empty() {
        "Tidak terdeteksi".into()
    } else {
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
        devices.push(
            model
                .map(|model| format!("{name}: {model} ({size})"))
                .unwrap_or_else(|| format!("{name}: {size}")),
        );
    }
    devices.sort();
    if devices.is_empty() {
        "Tidak terdeteksi".into()
    } else {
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
    use super::{format_size, is_drm_card};

    #[test]
    fn accepts_only_numbered_drm_card_entries() {
        assert!(is_drm_card("card0"));
        assert!(is_drm_card("card12"));
        assert!(!is_drm_card("card"));
        assert!(!is_drm_card("card0-DP-1"));
        assert!(!is_drm_card("renderD128"));
        assert!(!is_drm_card("cardx"));
    }

    #[test]
    fn formats_memory_and_disk_sizes() {
        assert_eq!(format_size(0), "0.0 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GB");
    }
}
