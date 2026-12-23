use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::collections::HashMap;
use std::process::Command;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct BlockDevice {
    name: String,
    path: String,
    kind: String,
    size_bytes: u64,
    model: String,
    transport: String,
    rotational: String,
    filesystem: String,
    uuid: String,
    mountpoints: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MountedFilesystem {
    source: String,
    size_bytes: u64,
    used_bytes: u64,
    available_bytes: u64,
    usage: String,
    target: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StorageSnapshot {
    devices: Vec<BlockDevice>,
    filesystems: Vec<MountedFilesystem>,
    filesystem_error: Option<String>,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("INFORMASI PENYIMPANAN"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Penyimpanan"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Informasi HDD, SSD, partisi, filesystem, dan ruang pada filesystem yang terpasang. Modul ini hanya membaca data dan tidak mengubah disk.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);

    let toolbar = GtkBox::new(Orientation::Horizontal, 8);
    let refresh = Button::with_label("Segarkan");
    refresh.set_halign(gtk::Align::Start);
    toolbar.append(&refresh);
    page.append(&toolbar);

    let summary = Label::new(Some("Membaca perangkat penyimpanan..."));
    summary.add_css_class("muted-copy");
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    page.append(&summary);

    let list = ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .min_content_height(360)
        .child(&list)
        .build();
    page.append(&scroll);

    refresh_storage(&list, &summary);
    refresh.connect_clicked({
        let list = list.clone();
        let summary = summary.clone();
        move |_| refresh_storage(&list, &summary)
    });

    page
}

fn refresh_storage(list: &ListBox, summary: &Label) {
    clear_list(list);
    match read_storage_snapshot() {
        Ok(snapshot) => render_storage(list, summary, &snapshot),
        Err(error) => {
            summary.set_text(&error);
            summary.add_css_class("status-pending");
            append_message(list, "Informasi perangkat penyimpanan tidak dapat dibaca.");
        }
    }
}

fn render_storage(list: &ListBox, summary: &Label, snapshot: &StorageSnapshot) {
    let disks = snapshot
        .devices
        .iter()
        .filter(|device| device.kind == "disk")
        .count();
    let partitions = snapshot
        .devices
        .iter()
        .filter(|device| device.kind == "part")
        .count();
    let total_bytes = snapshot
        .devices
        .iter()
        .filter(|device| device.kind == "disk")
        .fold(0_u64, |total, device| {
            total.saturating_add(device.size_bytes)
        });

    summary.set_text(&format!(
        "{disks} disk · {partitions} partisi · Kapasitas disk total {}",
        format_size(total_bytes)
    ));
    summary.remove_css_class("status-pending");

    if snapshot.devices.is_empty() {
        append_message(list, "Tidak ada perangkat penyimpanan yang terdeteksi.");
    } else {
        let section = section_heading("Perangkat dan partisi");
        list.append(&section);
        for device in &snapshot.devices {
            append_device(list, device);
        }
    }

    let section = section_heading("Filesystem terpasang");
    list.append(&section);
    if let Some(error) = &snapshot.filesystem_error {
        append_message(list, error);
    } else if snapshot.filesystems.is_empty() {
        append_message(
            list,
            "Tidak ada filesystem terpasang yang dapat ditampilkan.",
        );
    } else {
        for filesystem in &snapshot.filesystems {
            append_filesystem(list, filesystem);
        }
    }
}

fn read_storage_snapshot() -> Result<StorageSnapshot, String> {
    let output = Command::new("/usr/bin/lsblk")
        .args([
            "--list",
            "--pairs",
            "--bytes",
            "--output",
            "NAME,PATH,TYPE,SIZE,MODEL,TRAN,ROTA,FSTYPE,UUID,MOUNTPOINTS",
        ])
        .output()
        .map_err(|error| format!("Tidak dapat menjalankan lsblk: {error}"))?;

    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "Gagal membaca daftar perangkat penyimpanan.".to_owned()
        } else {
            format!("Gagal membaca perangkat penyimpanan: {detail}")
        });
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut devices = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        if let Some(device) = parse_block_device(line) {
            devices.push(device);
        }
    }

    let (filesystems, filesystem_error) = match read_mounted_filesystems() {
        Ok(found) => (found, None),
        Err(error) => (Vec::new(), Some(error)),
    };

    Ok(StorageSnapshot {
        devices,
        filesystems,
        filesystem_error,
    })
}

fn parse_block_device(line: &str) -> Option<BlockDevice> {
    let fields = parse_lsblk_pairs(line)?;
    let kind = fields.get("TYPE")?.clone();
    if !matches!(kind.as_str(), "disk" | "part" | "lvm" | "crypt") {
        return None;
    }

    let size_bytes = fields
        .get("SIZE")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mountpoints = fields
        .get("MOUNTPOINTS")
        .map(|value| {
            value
                .lines()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    Some(BlockDevice {
        name: fields.get("NAME").cloned().unwrap_or_default(),
        path: fields.get("PATH").cloned().unwrap_or_default(),
        kind,
        size_bytes,
        model: fields.get("MODEL").cloned().unwrap_or_default(),
        transport: fields.get("TRAN").cloned().unwrap_or_default(),
        rotational: fields.get("ROTA").cloned().unwrap_or_default(),
        filesystem: fields.get("FSTYPE").cloned().unwrap_or_default(),
        uuid: fields.get("UUID").cloned().unwrap_or_default(),
        mountpoints,
    })
}

fn parse_lsblk_pairs(line: &str) -> Option<HashMap<String, String>> {
    let bytes = line.as_bytes();
    let mut index = 0;
    let mut fields = HashMap::new();

    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index == bytes.len() {
            break;
        }

        let key_start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
        {
            index += 1;
        }
        if key_start == index || bytes.get(index) != Some(&b'=') {
            return None;
        }
        let key = std::str::from_utf8(&bytes[key_start..index])
            .ok()?
            .to_owned();
        index += 1;
        if bytes.get(index) != Some(&b'"') {
            return None;
        }
        index += 1;

        let mut value = Vec::new();
        let mut closed = false;
        while index < bytes.len() {
            match bytes[index] {
                b'"' => {
                    index += 1;
                    closed = true;
                    break;
                }
                b'\\' => {
                    index += 1;
                    let escaped = *bytes.get(index)?;
                    match escaped {
                        b'x' => {
                            let high = hex_value(*bytes.get(index + 1)?)?;
                            let low = hex_value(*bytes.get(index + 2)?)?;
                            value.push((high << 4) | low);
                            index += 3;
                        }
                        b'n' => {
                            value.push(b'\n');
                            index += 1;
                        }
                        b't' => {
                            value.push(b'\t');
                            index += 1;
                        }
                        b'r' => {
                            value.push(b'\r');
                            index += 1;
                        }
                        other => {
                            value.push(other);
                            index += 1;
                        }
                    }
                }
                byte => {
                    value.push(byte);
                    index += 1;
                }
            }
        }
        if !closed {
            return None;
        }
        fields.insert(key, String::from_utf8_lossy(&value).into_owned());
    }

    Some(fields)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn read_mounted_filesystems() -> Result<Vec<MountedFilesystem>, String> {
    let output = Command::new("/usr/bin/df")
        .args(["-P", "-B1", "--output=source,size,used,avail,pcent,target"])
        .output()
        .map_err(|error| format!("Tidak dapat menjalankan df: {error}"))?;

    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "Gagal membaca ruang filesystem.".to_owned()
        } else {
            format!("Gagal membaca ruang filesystem: {detail}")
        });
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut filesystems = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 6 {
            continue;
        }
        let (Ok(size_bytes), Ok(used_bytes), Ok(available_bytes)) = (
            fields[1].parse::<u64>(),
            fields[2].parse::<u64>(),
            fields[3].parse::<u64>(),
        ) else {
            continue;
        };
        filesystems.push(MountedFilesystem {
            source: fields[0].to_owned(),
            size_bytes,
            used_bytes,
            available_bytes,
            usage: fields[4].to_owned(),
            target: fields[5].to_owned(),
        });
    }
    Ok(filesystems)
}

fn append_device(list: &ListBox, device: &BlockDevice) {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("panel-card");
    card.set_margin_bottom(6);

    let heading = Label::new(Some(&format!(
        "{} · {}",
        if device.name.is_empty() {
            "Perangkat"
        } else {
            &device.name
        },
        device.kind.to_uppercase()
    )));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    card.append(&heading);

    append_detail(&card, "Perangkat", &device.path);
    append_detail(&card, "Kapasitas", &format_size(device.size_bytes));
    if !device.model.is_empty() {
        append_detail(&card, "Model", &device.model);
    }
    if !device.transport.is_empty() {
        append_detail(&card, "Antarmuka", &device.transport.to_uppercase());
    }
    if device.kind == "disk" && !device.rotational.is_empty() {
        let media = match device.rotational.as_str() {
            "0" => "SSD / non-rotational",
            "1" => "HDD / rotational",
            _ => "Tidak diketahui",
        };
        append_detail(&card, "Jenis media", media);
    }
    if !device.filesystem.is_empty() {
        append_detail(&card, "Filesystem", &device.filesystem);
    }
    if !device.uuid.is_empty() {
        append_detail(&card, "UUID", &device.uuid);
    }
    if !device.mountpoints.is_empty() {
        append_detail(&card, "Lokasi mount", &device.mountpoints.join(", "));
    }
    list.append(&card);
}

fn append_filesystem(list: &ListBox, filesystem: &MountedFilesystem) {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("panel-card");
    card.set_margin_bottom(6);

    let heading = Label::new(Some(&filesystem.target));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    card.append(&heading);
    append_detail(&card, "Sumber", &filesystem.source);
    append_detail(
        &card,
        "Total kapasitas",
        &format_size(filesystem.size_bytes),
    );
    append_detail(&card, "Terpakai", &format_size(filesystem.used_bytes));
    append_detail(&card, "Tersedia", &format_size(filesystem.available_bytes));
    append_detail(&card, "Penggunaan", &filesystem.usage);
    list.append(&card);
}

fn section_heading(title: &str) -> Label {
    let heading = Label::new(Some(title));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    heading.set_margin_top(12);
    heading.set_margin_bottom(4);
    heading
}

fn append_detail(parent: &GtkBox, title: &str, value: &str) {
    let row = GtkBox::new(Orientation::Vertical, 3);
    let key = Label::new(Some(title));
    key.add_css_class("detail-key");
    key.set_xalign(0.0);
    let value_label = Label::new(Some(value));
    value_label.add_css_class("detail-value");
    value_label.set_xalign(0.0);
    value_label.set_selectable(true);
    value_label.set_wrap(true);
    row.append(&key);
    row.append(&value_label);
    parent.append(&row);
}

fn append_message(list: &ListBox, message: &str) {
    let label = Label::new(Some(message));
    label.add_css_class("muted-copy");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_margin_top(12);
    label.set_margin_bottom(12);
    list.append(&label);
}

fn clear_list(list: &ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lsblk_pairs_with_escaped_values() {
        let device = parse_block_device(
            r#"NAME="sda1" PATH="/dev/sda1" TYPE="part" SIZE="512000000" MODEL="" TRAN="" ROTA="0" FSTYPE="ext4" UUID="abc-123" MOUNTPOINTS="/media/My\x20Disk""#,
        )
        .expect("partition row should parse");
        assert_eq!(device.name, "sda1");
        assert_eq!(device.kind, "part");
        assert_eq!(device.size_bytes, 512_000_000);
        assert_eq!(device.filesystem, "ext4");
        assert_eq!(device.mountpoints, vec!["/media/My Disk"]);
    }

    #[test]
    fn ignores_unneeded_block_device_types() {
        assert!(
            parse_block_device(r#"NAME="loop0" PATH="/dev/loop0" TYPE="loop" SIZE="1024""#)
                .is_none()
        );
    }

    #[test]
    fn parses_mounted_filesystem_rows() {
        let output =
            "Filesystem 1B-blocks Used Available Use% Mounted on\n/dev/sda1 1000 400 600 40% /\n";
        let fields: Vec<&str> = output.lines().nth(1).unwrap().split_whitespace().collect();
        assert_eq!(fields.len(), 6);
        assert_eq!(fields[0], "/dev/sda1");
        assert_eq!(fields[3].parse::<u64>().unwrap(), 600);
    }

    #[test]
    fn formats_storage_sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1_073_741_824), "1.0 GB");
    }
}
