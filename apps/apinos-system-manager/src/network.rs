use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};
use gtk4 as gtk;
use std::ffi::CString;
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::raw::{c_char, c_int, c_uint};
use std::process::Command;

extern "C" {
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NetworkDevice {
    name: String,
    kind: String,
    state: String,
    connection: String,
    mac: String,
    ipv4: String,
    gateway: String,
    dns: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WifiNetwork {
    in_use: bool,
    ssid: String,
    bssid: String,
    channel: String,
    rate: String,
    signal: String,
    security: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NetworkSnapshot {
    state: String,
    connectivity: String,
    devices: Vec<NetworkDevice>,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(8);
    page.set_margin_bottom(32);

    let heading = GtkBox::new(Orientation::Vertical, 5);
    let eyebrow = Label::new(Some("STATUS DAN KONFIGURASI JARINGAN"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let title = Label::new(Some("Jaringan"));
    title.add_css_class("page-title");
    title.set_xalign(0.0);
    let subtitle = Label::new(Some(
        "Pantau koneksi, perangkat jaringan, alamat IP, gateway, DNS, dan alamat MAC.",
    ));
    subtitle.add_css_class("page-subtitle");
    subtitle.set_xalign(0.0);
    subtitle.set_wrap(true);
    heading.append(&eyebrow);
    heading.append(&title);
    heading.append(&subtitle);
    page.append(&heading);

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let refresh = Button::with_label("Perbarui informasi");
    refresh.set_halign(gtk::Align::Start);
    actions.append(&refresh);
    let scan = Button::with_label("Pindai jaringan Wi-Fi");
    scan.set_halign(gtk::Align::Start);
    actions.append(&scan);
    page.append(&actions);

    let summary = GtkBox::new(Orientation::Vertical, 7);
    summary.add_css_class("panel-card");
    page.append(&summary);

    let devices = GtkBox::new(Orientation::Vertical, 12);
    page.append(&devices);

    let wifi_results = GtkBox::new(Orientation::Vertical, 10);
    page.append(&wifi_results);
    append_message(&wifi_results, "Pemindaian Wi-Fi belum dijalankan.");

    refresh_network_view(&summary, &devices);
    refresh.connect_clicked({
        let summary = summary.clone();
        let devices = devices.clone();
        move |_| refresh_network_view(&summary, &devices)
    });
    scan.connect_clicked({
        let wifi_results = wifi_results.clone();
        move |button| {
            button.set_sensitive(false);
            clear_box(&wifi_results);
            append_message(&wifi_results, "Sedang memindai jaringan Wi-Fi...");
            match scan_wifi() {
                Ok(networks) => {
                    clear_box(&wifi_results);
                    let count = networks.len();
                    append_message(&wifi_results, &format!("Ditemukan {count} jaringan Wi-Fi."));
                    if networks.is_empty() {
                        append_message(&wifi_results, "Tidak ada jaringan Wi-Fi yang terdeteksi.");
                    } else {
                        for network in networks {
                            append_wifi_network(&wifi_results, &network);
                        }
                    }
                }
                Err(error) => {
                    clear_box(&wifi_results);
                    append_message(&wifi_results, &error);
                }
            }
            button.set_sensitive(true);
        }
    });

    page
}

fn refresh_network_view(summary: &GtkBox, devices: &GtkBox) {
    clear_box(summary);
    clear_box(devices);

    match snapshot() {
        Ok(data) => {
            append_detail(summary, "Status NetworkManager", &data.state);
            append_detail(summary, "Konektivitas internet", &data.connectivity);
            let count = data.devices.len();
            append_detail(summary, "Perangkat jaringan", &count.to_string());

            if data.devices.is_empty() {
                append_message(devices, "Belum ada perangkat jaringan yang terdeteksi.");
            } else {
                for device in data.devices {
                    append_device(devices, &device);
                }
            }
        }
        Err(error) => append_message(devices, &error),
    }
}

fn snapshot() -> Result<NetworkSnapshot, String> {
    let state = run_nmcli(&["--terse", "--fields", "STATE", "general"])
        .map(|value| first_line(&value).unwrap_or("Tidak diketahui").to_owned())
        .unwrap_or_else(|_| "Tidak tersedia".to_owned());
    let connectivity = run_nmcli(&["--terse", "--fields", "CONNECTIVITY", "general"])
        .map(|value| first_line(&value).unwrap_or("Tidak diketahui").to_owned())
        .unwrap_or_else(|_| "Tidak diketahui".to_owned());

    let output = run_nmcli(&[
        "--terse",
        "--fields",
        "DEVICE,TYPE,STATE,CONNECTION",
        "device",
        "status",
    ])?;
    let mut devices = Vec::new();
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        let fields = split_nmcli_fields(line);
        if fields.len() != 4 || fields[0].is_empty() || !valid_interface_name(&fields[0]) {
            continue;
        }
        let name = fields[0].clone();
        devices.push(NetworkDevice {
            mac: device_value(&name, "GENERAL.HWADDR"),
            ipv4: device_value(&name, "IP4.ADDRESS"),
            gateway: device_value(&name, "IP4.GATEWAY"),
            dns: device_value(&name, "IP4.DNS"),
            name,
            kind: fields[1].clone(),
            state: fields[2].clone(),
            connection: if fields[3].is_empty() {
                "Tidak ada".to_owned()
            } else {
                fields[3].clone()
            },
        });
    }

    Ok(NetworkSnapshot {
        state,
        connectivity,
        devices,
    })
}

fn run_nmcli(args: &[&str]) -> Result<String, String> {
    let output = Command::new("/usr/bin/nmcli")
        .args(args)
        .output()
        .map_err(|_| "NetworkManager CLI (nmcli) tidak ditemukan.".to_owned())?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "NetworkManager gagal membaca informasi jaringan.".to_owned()
        } else {
            detail
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn device_value(name: &str, field: &str) -> String {
    if !valid_interface_name(name) {
        return "Tidak tersedia".to_owned();
    }
    run_nmcli(&["--get-values", field, "device", "show", name])
        .map(|value| {
            let values: Vec<&str> = value
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect();
            if values.is_empty() {
                "Tidak tersedia".to_owned()
            } else {
                values.join(", ")
            }
        })
        .unwrap_or_else(|_| "Tidak tersedia".to_owned())
}

fn scan_wifi() -> Result<Vec<WifiNetwork>, String> {
    let output = run_nmcli(&[
        "--terse",
        "--escape",
        "yes",
        "--fields",
        "IN-USE,SSID,BSSID,CHAN,RATE,SIGNAL,SECURITY",
        "device",
        "wifi",
        "list",
        "--rescan",
        "yes",
    ])?;
    Ok(parse_wifi_networks(&output))
}

fn parse_wifi_networks(output: &str) -> Vec<WifiNetwork> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let fields = split_nmcli_fields(line);
            if fields.len() != 7 {
                return None;
            }
            Some(WifiNetwork {
                in_use: fields[0] == "*",
                ssid: if fields[1].is_empty() {
                    "(SSID tersembunyi)".to_owned()
                } else {
                    fields[1].clone()
                },
                bssid: fields[2].clone(),
                channel: fields[3].clone(),
                rate: fields[4].clone(),
                signal: fields[5].clone(),
                security: if fields[6].is_empty() {
                    "Terbuka".to_owned()
                } else {
                    fields[6].clone()
                },
            })
        })
        .collect()
}

fn append_wifi_network(parent: &GtkBox, network: &WifiNetwork) {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("panel-card");
    let title = if network.in_use {
        format!("{} · Terhubung", network.ssid)
    } else {
        network.ssid.clone()
    };
    let heading = Label::new(Some(&title));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    card.append(&heading);
    append_detail(&card, "BSSID", &network.bssid);
    append_detail(&card, "Kanal", &network.channel);
    append_detail(&card, "Kecepatan", &network.rate);
    append_detail(&card, "Sinyal", &format!("{}%", network.signal));
    append_detail(&card, "Keamanan", &network.security);
    let connect = Button::with_label("Sambungkan");
    connect.set_halign(gtk::Align::Start);
    connect.set_sensitive(!network.in_use && network.ssid != "(SSID tersembunyi)");
    let ssid = network.ssid.clone();
    let security = network.security.clone();
    let result = Label::new(None);
    result.set_xalign(0.0);
    result.set_wrap(true);
    let result_label = result.clone();
    let parent_window = parent
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok());
    connect.connect_clicked(move |button| {
        button.set_sensitive(false);
        if security == "Terbuka" {
            result_label.set_text("Sedang menyambungkan...");
            match connect_wifi(&ssid, &security, None) {
                Ok(message) => result_label.set_text(&message),
                Err(error) => result_label.set_text(&error),
            }
            button.set_sensitive(true);
        } else if let Some(window) = parent_window.as_ref() {
            prompt_wifi_password(
                window,
                ssid.clone(),
                security.clone(),
                button.clone(),
                result_label.clone(),
            );
        } else {
            result_label.set_text("Jendela utama tidak tersedia untuk meminta kata sandi.");
            button.set_sensitive(true);
        }
    });
    card.append(&connect);
    card.append(&result);
    parent.append(&card);
}

fn prompt_wifi_password(
    parent: &gtk::Window,
    ssid: String,
    security: String,
    button: Button,
    result: Label,
) {
    let dialog = gtk::Dialog::with_buttons(
        Some(&format!("Sambungkan ke {ssid}")),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("Batal", gtk::ResponseType::Cancel),
            ("Sambungkan", gtk::ResponseType::Accept),
        ],
    );
    let entry = gtk::Entry::new();
    entry.set_visibility(false);
    entry.set_input_purpose(gtk::InputPurpose::Password);
    entry.set_placeholder_text(Some("Kata sandi Wi-Fi"));
    entry.set_activates_default(true);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.content_area().append(&entry);

    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept {
            let mut password = entry.text().to_string();
            entry.set_text("");
            result.set_text("Sedang menyambungkan...");
            match connect_wifi(&ssid, &security, Some(&password)) {
                Ok(message) => result.set_text(&message),
                Err(error) => result.set_text(&error),
            }
            // Clear the temporary Rust copy of the password before it is dropped.
            // SAFETY: Replacing UTF-8 bytes with zero bytes preserves valid UTF-8.
            unsafe {
                password.as_mut_vec().fill(0);
            }
            password.clear();
        } else {
            result.set_text("Penyambungan dibatalkan.");
        }
        button.set_sensitive(true);
        dialog.close();
    });
    dialog.present();
}

fn connect_wifi(ssid: &str, security: &str, password: Option<&str>) -> Result<String, String> {
    if !connectable_ssid(ssid) {
        return Err("Nama jaringan Wi-Fi tidak valid.".to_owned());
    }

    if security == "Terbuka" {
        let output = Command::new("/usr/bin/nmcli")
            .args(["--wait", "30", "device", "wifi", "connect", ssid])
            .output()
            .map_err(|_| "NetworkManager CLI (nmcli) tidak ditemukan.".to_owned())?;
        if output.status.success() {
            return Ok(format!("Berhasil tersambung ke {ssid}."));
        }
        return Err(nmcli_error(
            &output.stderr,
            "Gagal menyambungkan ke jaringan Wi-Fi terbuka.",
        ));
    }

    let password = password.ok_or_else(|| "Kata sandi Wi-Fi wajib diisi.".to_owned())?;
    if !valid_wifi_password(password) {
        return Err(
            "Kata sandi WPA/WPA2 harus 8–63 karakter atau 64 digit heksadesimal.".to_owned(),
        );
    }
    if security.contains("802.1X") || security.contains("WEP") {
        return Err("Jaringan enterprise atau WEP belum didukung. ApinOS mendukung Wi-Fi pribadi WPA/WPA2/WPA3.".to_owned());
    }

    let profile = Command::new("/usr/bin/nmcli")
        .args([
            "--get-values",
            "connection.type",
            "connection",
            "show",
            "id",
            ssid,
        ])
        .output()
        .map_err(|_| "NetworkManager CLI (nmcli) tidak ditemukan.".to_owned())?;
    let profile_exists = profile.status.success();
    if profile_exists && String::from_utf8_lossy(&profile.stdout).trim() != "802-11-wireless" {
        return Err(
            "Nama profil koneksi yang sama sudah digunakan oleh koneksi non-Wi-Fi.".to_owned(),
        );
    }

    let key_management = if security.contains("WPA3") && !security.contains("WPA2") {
        "sae"
    } else {
        "wpa-psk"
    };
    if !profile_exists {
        let created = Command::new("/usr/bin/nmcli")
            .args([
                "connection",
                "add",
                "type",
                "wifi",
                "con-name",
                ssid,
                "ifname",
                "*",
                "ssid",
                ssid,
                "wifi-sec.key-mgmt",
                key_management,
                "wifi-sec.psk-flags",
                "0",
            ])
            .output()
            .map_err(|_| "NetworkManager CLI (nmcli) tidak ditemukan.".to_owned())?;
        if !created.status.success() {
            return Err(nmcli_error(&created.stderr, "Gagal membuat profil Wi-Fi."));
        }
    }

    let credentials = create_password_memfd(password)?;
    let password_file = format!("/proc/self/fd/{}", credentials.as_raw_fd());
    let output = Command::new("/usr/bin/nmcli")
        .args([
            "--wait",
            "30",
            "connection",
            "up",
            "id",
            ssid,
            "passwd-file",
            password_file.as_str(),
        ])
        .output()
        .map_err(|_| "NetworkManager CLI (nmcli) tidak ditemukan.".to_owned())?;

    if output.status.success() {
        Ok(format!("Berhasil tersambung ke jaringan Wi-Fi {ssid}."))
    } else {
        let error = nmcli_error(
            &output.stderr,
            "Gagal menyambungkan ke jaringan Wi-Fi. Periksa kata sandi dan sinyal.",
        );
        if !profile_exists {
            let _ = Command::new("/usr/bin/nmcli")
                .args(["connection", "delete", "id", ssid])
                .output();
        }
        Err(error)
    }
}

fn create_password_memfd(password: &str) -> Result<File, String> {
    if password.contains('\n') || password.contains('\r') {
        return Err("Kata sandi mengandung karakter baris yang tidak didukung.".to_owned());
    }
    let name = CString::new("apinos-wifi-credentials")
        .map_err(|_| "Tidak dapat menyiapkan kredensial Wi-Fi.".to_owned())?;
    // SAFETY: name is a valid NUL-terminated string and flags=0 keeps the fd
    // available to the nmcli child process through /proc/self/fd.
    let fd = unsafe { memfd_create(name.as_ptr(), 0) };
    if fd < 0 {
        return Err("Tidak dapat membuat penyimpanan kredensial sementara di memori.".to_owned());
    }
    // SAFETY: memfd_create returned a new, owned file descriptor.
    let mut file = unsafe { File::from_raw_fd(fd) };
    write!(file, "802-11-wireless-security.psk:{password}\n")
        .map_err(|_| "Gagal menyiapkan kredensial Wi-Fi sementara.".to_owned())?;
    file.seek(SeekFrom::Start(0))
        .map_err(|_| "Gagal membaca kredensial Wi-Fi sementara.".to_owned())?;
    Ok(file)
}

fn valid_wifi_password(password: &str) -> bool {
    if password.contains('\n') || password.contains('\r') {
        return false;
    }
    (8..=63).contains(&password.len())
        || (password.len() == 64 && password.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn nmcli_error(stderr: &[u8], fallback: &str) -> String {
    let detail = String::from_utf8_lossy(stderr).trim().to_owned();
    if detail.is_empty() {
        fallback.to_owned()
    } else {
        detail
    }
}

fn connectable_ssid(ssid: &str) -> bool {
    !ssid.is_empty() && ssid != "(SSID tersembunyi)" && ssid.len() <= 32
}

fn valid_interface_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 15
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn split_nmcli_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for character in line.chars() {
        if escaped {
            current.push(character);
            escaped = false;
        } else {
            match character {
                '\\' => escaped = true,
                ':' => {
                    fields.push(std::mem::take(&mut current));
                }
                _ => current.push(character),
            }
        }
    }
    if escaped {
        current.push('\\');
    }
    fields.push(current);
    fields
}

fn first_line(value: &str) -> Option<&str> {
    value.lines().map(str::trim).find(|line| !line.is_empty())
}

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn append_device(parent: &GtkBox, device: &NetworkDevice) {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("panel-card");

    let title = Label::new(Some(&format!("{} · {}", device.name, device.kind)));
    title.add_css_class("card-heading");
    title.set_xalign(0.0);
    card.append(&title);

    append_detail(&card, "Status perangkat", &device.state);
    append_detail(&card, "Koneksi", &device.connection);
    append_detail(&card, "Alamat MAC", &device.mac);
    append_detail(&card, "Alamat IPv4", &device.ipv4);
    append_detail(&card, "Gateway", &device.gateway);
    append_detail(&card, "DNS", &device.dns);
    parent.append(&card);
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

fn append_message(parent: &GtkBox, message: &str) {
    let label = Label::new(Some(message));
    label.add_css_class("muted-copy");
    label.set_xalign(0.0);
    label.set_wrap(true);
    parent.append(&label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nmcli_escaped_fields() {
        assert_eq!(
            split_nmcli_fields(r"wlan0:wifi:connected:Office\: Guest"),
            vec![
                "wlan0".to_owned(),
                "wifi".to_owned(),
                "connected".to_owned(),
                "Office: Guest".to_owned()
            ]
        );
    }

    #[test]
    fn rejects_invalid_interface_names() {
        assert!(valid_interface_name("wlan0"));
        assert!(valid_interface_name("enp2s0"));
        assert!(!valid_interface_name(""));
        assert!(!valid_interface_name("../wlan0"));
        assert!(!valid_interface_name("interface-name-too-long"));
        assert!(!valid_interface_name("wlan0;reboot"));
    }

    #[test]
    fn parses_wifi_scan_rows_with_escaped_ssid() {
        let networks =
            parse_wifi_networks(r"*:Office\: Guest:AA\:BB\:CC\:DD\:EE\:FF:6:300 Mbit/s:82:WPA2");
        assert_eq!(networks.len(), 1);
        assert!(networks[0].in_use);
        assert_eq!(networks[0].ssid, "Office: Guest");
        assert_eq!(networks[0].bssid, "AA:BB:CC:DD:EE:FF");
        assert_eq!(networks[0].signal, "82");
        assert_eq!(networks[0].security, "WPA2");
    }

    #[test]
    fn rejects_invalid_wifi_ssids() {
        assert!(connectable_ssid("Home WiFi"));
        assert!(!connectable_ssid(""));
        assert!(!connectable_ssid("(SSID tersembunyi)"));
        assert!(!connectable_ssid(&"x".repeat(33)));
    }

    #[test]
    fn validates_wifi_passwords_without_accepting_line_breaks() {
        assert!(valid_wifi_password("password123"));
        assert!(valid_wifi_password(&"a".repeat(64)));
        assert!(!valid_wifi_password("short"));
        assert!(!valid_wifi_password(&"g".repeat(64)));
        assert!(!valid_wifi_password("password123\\n"));
    }

    #[test]
    fn reads_first_nonempty_line() {
        assert_eq!(first_line("\nconnected\n"), Some("connected"));
        assert_eq!(first_line("\n"), None);
    }
}
