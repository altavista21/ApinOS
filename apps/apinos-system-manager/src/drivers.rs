use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PciDevice {
    address: String,
    vendor: String,
    device: String,
    category: String,
    class_code: String,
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
        "Deteksi perangkat PCI dan pasang paket firmware atau driver umum dari repositori Debian. Pemasangan meminta autentikasi administrator.",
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

    let install_heading = Label::new(Some("Paket driver dan firmware"));
    install_heading.add_css_class("card-heading");
    install_heading.set_xalign(0.0);
    page.append(&install_heading);

    let install_note = Label::new(Some(
        "Pilih paket sesuai perangkat. Paket diambil dari repositori Debian ApinOS.",
    ));
    install_note.add_css_class("muted-copy");
    install_note.set_xalign(0.0);
    install_note.set_wrap(true);
    page.append(&install_note);

    let install_status = Label::new(Some("Belum ada proses pemasangan."));
    install_status.add_css_class("muted-copy");
    install_status.set_xalign(0.0);
    install_status.set_wrap(true);
    page.append(&install_status);

    let packages = [
        ("Wi-Fi Intel", "firmware-iwlwifi"),
        ("Wi-Fi Realtek", "firmware-realtek"),
        ("Wi-Fi Broadcom", "firmware-brcm80211"),
        ("Wi-Fi Qualcomm/Atheros", "firmware-atheros"),
        ("Firmware perangkat lain", "firmware-misc-nonfree"),
        ("Driver grafis NVIDIA", "nvidia-driver"),
    ];
    let install_buttons = GtkBox::new(Orientation::Vertical, 6);
    let install_busy = std::rc::Rc::new(std::cell::Cell::new(false));
    for (label, package) in packages {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        let description = Label::new(Some(&format!("{label} · {package}")));
        description.set_xalign(0.0);
        description.set_hexpand(true);
        description.set_wrap(true);
        let install = Button::with_label("Instal");
        let package_name = package.to_owned();
        install.connect_clicked({
            let status = install_status.clone();
            let button = install.clone();
            let devices = list.clone();
            let summary = summary.clone();
            let busy = install_busy.clone();
            move |_| {
                start_package_install(
                    &package_name,
                    &button,
                    &status,
                    &devices,
                    &summary,
                    busy.clone(),
                )
            }
        });
        row.append(&description);
        row.append(&install);
        install_buttons.append(&row);
    }
    page.append(&install_buttons);

    refresh_devices(&list, &summary, &install_busy);
    refresh.connect_clicked({
        let list = list.clone();
        let summary = summary.clone();
        move |_| refresh_devices(&list, &summary, &install_busy)
    });

    page
}

fn refresh_devices(
    list: &ListBox,
    summary: &Label,
    install_busy: &std::rc::Rc<std::cell::Cell<bool>>,
) {
    clear_list(list);
    match read_pci_devices() {
        Ok(devices) => render_devices(list, summary, &devices, install_busy),
        Err(error) => {
            summary.set_text(&error);
            summary.add_css_class("status-pending");
            append_message(list, "Informasi driver tidak dapat dibaca dari sysfs.");
        }
    }
}

fn start_package_install(
    package: &str,
    button: &Button,
    status: &Label,
    devices: &ListBox,
    summary: &Label,
    busy: std::rc::Rc<std::cell::Cell<bool>>,
) {
    if !is_allowed_driver_package(package) {
        status.set_text("Paket tidak termasuk daftar driver yang diizinkan.");
        return;
    }

    if busy.replace(true) {
        status.set_text("Pemasangan paket lain sedang berjalan. Tunggu hingga selesai.");
        return;
    }

    button.set_sensitive(false);
    status.set_text(&format!("Meminta autentikasi untuk memasang {package}..."));
    match Command::new("/usr/bin/pkexec")
        .args(["/usr/bin/apt-get", "install", "-y", "--", package])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => monitor_install(
            child,
            package.to_owned(),
            button.clone(),
            status.clone(),
            devices.clone(),
            summary.clone(),
            busy,
        ),
        Err(error) => {
            busy.set(false);
            status.set_text(&format!("Gagal memulai pemasangan: {error}"));
            button.set_sensitive(true);
        }
    }
}

fn is_allowed_driver_package(package: &str) -> bool {
    matches!(
        package,
        "firmware-iwlwifi"
            | "firmware-realtek"
            | "firmware-brcm80211"
            | "firmware-atheros"
            | "firmware-misc-nonfree"
            | "nvidia-driver"
    )
}

fn monitor_install(
    child: Child,
    package: String,
    button: Button,
    status: Label,
    devices: ListBox,
    summary: Label,
    busy: std::rc::Rc<std::cell::Cell<bool>>,
) {
    let child = std::rc::Rc::new(std::cell::RefCell::new(Some(child)));
    gtk::glib::timeout_add_seconds_local(1, move || {
        let mut child_ref = child.borrow_mut();
        let Some(process) = child_ref.as_mut() else {
            return gtk::glib::ControlFlow::Break;
        };
        match process.try_wait() {
            Ok(Some(exit_status)) => {
                child_ref.take();
                busy.set(false);
                button.set_sensitive(true);
                if exit_status.success() {
                    status.set_text(&format!(
                        "Paket {package} berhasil dipasang. Segarkan daftar perangkat untuk memeriksa hasilnya."
                    ));
                    refresh_devices(&devices, &summary, &busy);
                } else {
                    status.set_text(&format!(
                        "Pemasangan {package} gagal atau dibatalkan. Periksa autentikasi dan koneksi repositori."
                    ));
                }
                gtk::glib::ControlFlow::Break
            }
            Ok(None) => gtk::glib::ControlFlow::Continue,
            Err(error) => {
                status.set_text(&format!("Tidak dapat memeriksa proses pemasangan: {error}"));
                button.set_sensitive(true);
                busy.set(false);
                child_ref.take();
                gtk::glib::ControlFlow::Break
            }
        }
    });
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
            class_code: class.clone(),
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

fn render_devices(
    list: &ListBox,
    summary: &Label,
    devices: &[PciDevice],
    install_busy: &std::rc::Rc<std::cell::Cell<bool>>,
) {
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
        append_device(list, device, summary, install_busy);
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

fn append_device(
    list: &ListBox,
    device: &PciDevice,
    summary: &Label,
    install_busy: &std::rc::Rc<std::cell::Cell<bool>>,
) {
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

    if let Some((package, reason)) = recommended_package(device) {
        append_detail(&card, "Paket yang disarankan", reason);
        let install_row = GtkBox::new(Orientation::Horizontal, 8);
        let install_status = Label::new(Some(""));
        install_status.add_css_class("muted-copy");
        install_status.set_xalign(0.0);
        install_status.set_hexpand(true);
        install_status.set_wrap(true);
        let install = Button::with_label("Instal paket");
        let package_name = package.to_owned();
        install.connect_clicked({
            let status = install_status.clone();
            let button = install.clone();
            let devices = list.clone();
            let summary = summary.clone();
            let busy = install_busy.clone();
            move |_| {
                start_package_install(
                    &package_name,
                    &button,
                    &status,
                    &devices,
                    &summary,
                    busy.clone(),
                )
            }
        });
        install_row.append(&install_status);
        install_row.append(&install);
        card.append(&install_row);
    }

    list.append(&card);
}

fn recommended_package(device: &PciDevice) -> Option<(&'static str, &'static str)> {
    let vendor = device.vendor.to_ascii_lowercase();
    let is_wireless_controller = device.class_code.starts_with("0x0280");
    if device.category == "Jaringan" && !is_wireless_controller {
        return None;
    }
    match (device.category.as_str(), vendor.as_str()) {
        ("Jaringan", "0x8086") => Some(("firmware-iwlwifi", "Intel Wi-Fi: firmware-iwlwifi")),
        ("Jaringan", "0x10ec") => Some(("firmware-realtek", "Realtek Wi-Fi: firmware-realtek")),
        ("Jaringan", "0x14e4") => {
            Some(("firmware-brcm80211", "Broadcom Wi-Fi: firmware-brcm80211"))
        }
        ("Jaringan", "0x168c") | ("Jaringan", "0x17cb") => Some((
            "firmware-atheros",
            "Qualcomm/Atheros Wi-Fi: firmware-atheros",
        )),
        ("Grafis", "0x10de") => Some(("nvidia-driver", "NVIDIA Graphics: nvidia-driver")),
        _ => None,
    }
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
    use super::{class_category, is_allowed_driver_package, recommended_package, PciDevice};

    #[test]
    fn identifies_common_pci_device_categories() {
        assert_eq!(class_category("0x020000"), "Jaringan");
        assert_eq!(class_category("0x030000"), "Grafis");
        assert_eq!(class_category("0x040300"), "Multimedia / audio");
        assert_eq!(class_category("0x010802"), "Penyimpanan");
    }

    #[test]
    fn only_allows_known_driver_and_firmware_packages() {
        assert!(is_allowed_driver_package("firmware-iwlwifi"));
        assert!(is_allowed_driver_package("nvidia-driver"));
        assert!(!is_allowed_driver_package("bash"));
        assert!(!is_allowed_driver_package("--help"));
    }

    #[test]
    fn recommends_packages_for_common_wifi_and_nvidia_devices() {
        let intel_wifi = PciDevice {
            category: "Jaringan".to_owned(),
            class_code: "0x028000".to_owned(),
            vendor: "0x8086".to_owned(),
            ..PciDevice::default()
        };
        assert_eq!(
            recommended_package(&intel_wifi),
            Some(("firmware-iwlwifi", "Intel Wi-Fi: firmware-iwlwifi"))
        );

        let intel_ethernet = PciDevice {
            category: "Jaringan".to_owned(),
            class_code: "0x020000".to_owned(),
            vendor: "0x8086".to_owned(),
            ..PciDevice::default()
        };
        assert_eq!(recommended_package(&intel_ethernet), None);

        let nvidia_gpu = PciDevice {
            category: "Grafis".to_owned(),
            vendor: "0x10de".to_owned(),
            ..PciDevice::default()
        };
        assert_eq!(
            recommended_package(&nvidia_gpu),
            Some(("nvidia-driver", "NVIDIA Graphics: nvidia-driver"))
        );
    }

    #[test]
    fn handles_unknown_or_invalid_pci_classes() {
        assert_eq!(class_category("0x120000"), "Perangkat lain");
        assert_eq!(class_category("not-hex"), "Kategori tidak diketahui");
        assert_eq!(class_category(""), "Kategori tidak diketahui");
    }
}
