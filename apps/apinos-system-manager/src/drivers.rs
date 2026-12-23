use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PciDevice {
    address: String,
    vendor: String,
    device: String,
    category: String,
    driver: Option<String>,
    module: Option<String>,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("INFORMASI DRIVER PERANGKAT"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Driver"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Daftar perangkat PCI dan driver kernel Linux yang sedang terhubung. Halaman ini hanya membaca informasi sistem.",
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

    let summary = Label::new(Some("Mendeteksi perangkat..."));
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

    refresh_devices(&list, &summary);
    refresh.connect_clicked({
        let list = list.clone();
        let summary = summary.clone();
        move |_| refresh_devices(&list, &summary)
    });

    page
}

fn refresh_devices(list: &ListBox, summary: &Label) {
    clear_list(list);
    match read_pci_devices() {
        Ok(devices) => render_devices(list, summary, &devices),
        Err(error) => {
            summary.set_text(&error);
            summary.add_css_class("status-pending");
            append_message(list, "Informasi driver tidak dapat dibaca dari sysfs.");
        }
    }
}

fn read_pci_devices() -> Result<Vec<PciDevice>, String> {
    let entries = fs::read_dir("/sys/bus/pci/devices")
        .map_err(|error| format!("Tidak dapat membaca daftar perangkat PCI: {error}"))?;
    let mut devices = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let address = entry.file_name().to_string_lossy().into_owned();
        let vendor = read_trimmed(&path.join("vendor")).unwrap_or_default();
        let device = read_trimmed(&path.join("device")).unwrap_or_default();
        let class = read_trimmed(&path.join("class")).unwrap_or_default();
        let driver = read_link_name(&path.join("driver"));
        let module = read_link_name(&path.join("driver/module"));

        devices.push(PciDevice {
            address,
            vendor,
            device,
            category: class_category(&class).to_owned(),
            driver,
            module,
        });
    }

    devices.sort_by(|left, right| left.address.cmp(&right.address));
    Ok(devices)
}

fn read_trimmed(path: &Path) -> Option<String> {
    let value = fs::read_to_string(path).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn read_link_name(path: &Path) -> Option<String> {
    let target = fs::read_link(path).ok()?;
    target.file_name()?.to_str().map(str::to_owned)
}

fn class_category(value: &str) -> &'static str {
    let Some(class) = value
        .trim()
        .strip_prefix("0x")
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .map(|raw| (raw >> 16) as u8)
    else {
        return "Kategori tidak diketahui";
    };

    match class {
        0x01 => "Penyimpanan",
        0x02 => "Jaringan",
        0x03 => "Grafis",
        0x04 => "Multimedia / audio",
        0x06 => "Bridge",
        0x0c => "Pengendali bus",
        _ => "Perangkat lain",
    }
}

fn render_devices(list: &ListBox, summary: &Label, devices: &[PciDevice]) {
    let bound = devices
        .iter()
        .filter(|device| device.driver.is_some())
        .count();
    let unbound = devices.len().saturating_sub(bound);
    summary.set_text(&format!(
        "{} perangkat PCI · {} terhubung ke driver · {} belum terikat",
        devices.len(),
        bound,
        unbound
    ));
    summary.remove_css_class("status-pending");

    if devices.is_empty() {
        append_message(list, "Tidak ada perangkat PCI yang terdeteksi.");
        return;
    }

    for device in devices {
        append_device(list, device);
    }

    let note = Label::new(Some(
        "Catatan: perangkat yang belum terikat ke driver belum tentu membutuhkan driver tambahan. Status ini hanya menunjukkan hubungan driver kernel saat ini.",
    ));
    note.add_css_class("muted-copy");
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_margin_top(12);
    list.append(&note);
}

fn append_device(list: &ListBox, device: &PciDevice) {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("panel-card");
    card.set_margin_bottom(6);

    let heading = Label::new(Some(&format!("{} · {}", device.category, device.address)));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    card.append(&heading);

    append_detail(
        &card,
        "ID vendor : perangkat",
        &format!(
            "{} : {}",
            display_value(&device.vendor),
            display_value(&device.device)
        ),
    );
    append_detail(
        &card,
        "Status driver",
        if device.driver.is_some() {
            "Terhubung ke driver kernel"
        } else {
            "Belum terikat ke driver"
        },
    );
    if let Some(driver) = &device.driver {
        append_detail(&card, "Driver", driver);
    }
    if let Some(module) = &device.module {
        append_detail(&card, "Modul kernel", module);
    }

    list.append(&card);
}

fn display_value(value: &str) -> &str {
    if value.is_empty() {
        "Tidak tersedia"
    } else {
        value
    }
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

#[cfg(test)]
mod tests {
    use super::class_category;

    #[test]
    fn identifies_common_pci_device_categories() {
        assert_eq!(class_category("0x020000"), "Jaringan");
        assert_eq!(class_category("0x030000"), "Grafis");
        assert_eq!(class_category("0x040300"), "Multimedia / audio");
        assert_eq!(class_category("0x010802"), "Penyimpanan");
    }

    #[test]
    fn handles_unknown_or_invalid_pci_classes() {
        assert_eq!(class_category("0x120000"), "Perangkat lain");
        assert_eq!(class_category("not-hex"), "Kategori tidak diketahui");
        assert_eq!(class_category(""), "Kategori tidak diketahui");
    }
}
