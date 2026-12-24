use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};
use gtk4 as gtk;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FindingState {
    Good,
    Attention,
    Unavailable,
}

struct Finding {
    title: &'static str,
    state: FindingState,
    status: String,
    detail: String,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("PEMERIKSAAN PERLINDUNGAN SISTEM"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);

    let heading = Label::new(Some("Pusat Keamanan"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);

    let intro = Label::new(Some(
        "Periksa firewall, pembaruan keamanan otomatis, dan layanan sistem yang gagal. Hasil pemeriksaan bersifat informatif dan tidak menjamin sistem bebas malware.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);

    let summary = Label::new(Some("Menyiapkan pemeriksaan..."));
    summary.add_css_class("muted-copy");
    summary.set_xalign(0.0);
    summary.set_wrap(true);

    let refresh = Button::with_label("Periksa ulang");
    refresh.set_halign(gtk::Align::Start);

    let results = GtkBox::new(Orientation::Vertical, 10);
    append_message(&results, "Tekan Periksa ulang untuk membaca status firewall dan memeriksa konfigurasi keamanan. Pemeriksaan firewall meminta autentikasi administrator.");

    refresh.connect_clicked({
        let results = results.clone();
        let summary = summary.clone();
        move |button| {
            button.set_sensitive(false);
            render_findings(&results, &summary);
            button.set_sensitive(true);
        }
    });

    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);
    page.append(&refresh);
    page.append(&summary);
    page.append(&results);
    page
}

fn render_findings(results: &GtkBox, summary: &Label) {
    clear_box(results);
    let findings = collect_findings();
    let attention = findings
        .iter()
        .filter(|finding| finding.state == FindingState::Attention)
        .count();
    let unavailable = findings
        .iter()
        .filter(|finding| finding.state == FindingState::Unavailable)
        .count();

    summary.set_text(&format!(
        "{} pemeriksaan selesai · {} perlu perhatian · {} tidak dapat diperiksa.",
        findings.len(),
        attention,
        unavailable
    ));

    for finding in findings {
        let card = GtkBox::new(Orientation::Vertical, 6);
        card.add_css_class("panel-card");

        let title = Label::new(Some(finding.title));
        title.add_css_class("card-heading");
        title.set_xalign(0.0);

        let status = Label::new(Some(&finding.status));
        status.add_css_class(match finding.state {
            FindingState::Good => "status-ok",
            FindingState::Attention | FindingState::Unavailable => "status-pending",
        });
        status.set_xalign(0.0);

        let detail = Label::new(Some(&finding.detail));
        detail.add_css_class("muted-copy");
        detail.set_xalign(0.0);
        detail.set_wrap(true);

        card.append(&title);
        card.append(&status);
        card.append(&detail);
        results.append(&card);
    }
}

fn collect_findings() -> Vec<Finding> {
    vec![
        check_firewall(),
        check_automatic_updates(),
        check_failed_services(),
    ]
}

fn check_firewall() -> Finding {
    match Command::new("/usr/bin/pkexec")
        .args(["/usr/sbin/ufw", "status"])
        .output()
    {
        Ok(output) if output.status.success() => {
            match parse_firewall_status(&String::from_utf8_lossy(&output.stdout)) {
                Some(true) => Finding {
                    title: "Firewall UFW",
                    state: FindingState::Good,
                    status: "Aktif".to_owned(),
                    detail: "UFW melaporkan firewall sedang aktif.".to_owned(),
                },
                Some(false) => Finding {
                    title: "Firewall UFW",
                    state: FindingState::Attention,
                    status: "Tidak aktif".to_owned(),
                    detail: "Firewall tidak sedang aktif. Periksa aturan sebelum mengaktifkannya agar layanan jaringan yang diperlukan tetap dapat diakses.".to_owned(),
                },
                None => Finding {
                    title: "Firewall UFW",
                    state: FindingState::Unavailable,
                    status: "Status tidak dikenali".to_owned(),
                    detail: "Keluaran UFW tidak memuat status aktif atau nonaktif yang dikenali.".to_owned(),
                },
            }
        }
        Ok(output) => Finding {
            title: "Firewall UFW",
            state: FindingState::Unavailable,
            status: "Pemeriksaan gagal".to_owned(),
            detail: command_error(
                &output.stderr,
                "Autentikasi dibatalkan atau UFW tidak dapat membaca status firewall.",
            ),
        },
        Err(error) => Finding {
            title: "Firewall UFW",
            state: FindingState::Unavailable,
            status: "Tidak tersedia".to_owned(),
            detail: format!("Tidak dapat menjalankan UFW: {error}"),
        },
    }
}

fn check_automatic_updates() -> Finding {
    let config = match fs::read_to_string("/etc/apt/apt.conf.d/20auto-upgrades") {
        Ok(content) => content,
        Err(error) => {
            return Finding {
                title: "Pembaruan keamanan otomatis",
                state: FindingState::Attention,
                status: "Konfigurasi tidak ditemukan".to_owned(),
                detail: format!("Tidak dapat membaca konfigurasi pembaruan otomatis: {error}"),
            };
        }
    };

    let enabled = automatic_updates_enabled(&config);
    let helper_available = Path::new("/usr/bin/unattended-upgrade").is_file();
    match (enabled, helper_available) {
        (true, true) => Finding {
            title: "Pembaruan keamanan otomatis",
            state: FindingState::Good,
            status: "Konfigurasi aktif".to_owned(),
            detail: "APT dikonfigurasi menjalankan unattended-upgrades. Pemeriksaan ini tidak memastikan pembaruan terakhir berhasil dipasang.".to_owned(),
        },
        (false, _) => Finding {
            title: "Pembaruan keamanan otomatis",
            state: FindingState::Attention,
            status: "Belum aktif".to_owned(),
            detail: "Konfigurasi APT tidak mengaktifkan unattended-upgrades. Periksa konfigurasi pembaruan keamanan.".to_owned(),
        },
        (true, false) => Finding {
            title: "Pembaruan keamanan otomatis",
            state: FindingState::Attention,
            status: "Program tidak ditemukan".to_owned(),
            detail: "Konfigurasi mengaktifkan unattended-upgrades, tetapi program unattended-upgrade tidak ditemukan.".to_owned(),
        },
    }
}

fn check_failed_services() -> Finding {
    match Command::new("/usr/bin/systemctl")
        .args([
            "list-units",
            "--type=service",
            "--state=failed",
            "--no-legend",
            "--no-pager",
        ])
        .output()
    {
        Ok(output) if output.status.success() => {
            let failed = parse_failed_services(&String::from_utf8_lossy(&output.stdout));
            if failed.is_empty() {
                Finding {
                    title: "Layanan sistem gagal",
                    state: FindingState::Good,
                    status: "Tidak ada layanan gagal terdeteksi".to_owned(),
                    detail: "Systemd tidak melaporkan layanan berstatus failed.".to_owned(),
                }
            } else {
                Finding {
                    title: "Layanan sistem gagal",
                    state: FindingState::Attention,
                    status: format!("{} layanan gagal", failed.len()),
                    detail: failed.join(", "),
                }
            }
        }
        Ok(output) => Finding {
            title: "Layanan sistem gagal",
            state: FindingState::Unavailable,
            status: "Pemeriksaan gagal".to_owned(),
            detail: command_error(
                &output.stderr,
                "Systemd tidak dapat menampilkan layanan gagal.",
            ),
        },
        Err(error) => Finding {
            title: "Layanan sistem gagal",
            state: FindingState::Unavailable,
            status: "Tidak tersedia".to_owned(),
            detail: format!("Tidak dapat menjalankan systemctl: {error}"),
        },
    }
}

fn parse_firewall_status(output: &str) -> Option<bool> {
    output.lines().find_map(|line| {
        let value = line.trim().strip_prefix("Status:")?.trim();
        if value.eq_ignore_ascii_case("active") {
            Some(true)
        } else if value.eq_ignore_ascii_case("inactive") {
            Some(false)
        } else {
            None
        }
    })
}

fn automatic_updates_enabled(config: &str) -> bool {
    let mut package_lists = false;
    let mut unattended = false;
    for line in config.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        if line == "APT::Periodic::Update-Package-Lists \"1\";" {
            package_lists = true;
        }
        if line == "APT::Periodic::Unattended-Upgrade \"1\";" {
            unattended = true;
        }
    }
    package_lists && unattended
}

fn parse_failed_services(output: &str) -> Vec<String> {
    let mut services = Vec::new();
    for line in output.lines() {
        let Some(name) = line.split_whitespace().next() else {
            continue;
        };
        if name.ends_with(".service") && !services.iter().any(|item| item == name) {
            services.push(name.to_owned());
        }
    }
    services
}

fn command_error(stderr: &[u8], fallback: &str) -> String {
    let detail = String::from_utf8_lossy(stderr).trim().to_owned();
    if detail.is_empty() {
        fallback.to_owned()
    } else {
        detail
    }
}

fn append_message(container: &GtkBox, message: &str) {
    let label = Label::new(Some(message));
    label.add_css_class("muted-copy");
    label.set_xalign(0.0);
    label.set_wrap(true);
    container.append(&label);
}

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{automatic_updates_enabled, parse_failed_services, parse_firewall_status};

    #[test]
    fn parses_active_and_inactive_firewall_status() {
        assert_eq!(parse_firewall_status("Status: active\n"), Some(true));
        assert_eq!(parse_firewall_status("Status: inactive\n"), Some(false));
        assert_eq!(parse_firewall_status("Status: unknown\n"), None);
        assert_eq!(parse_firewall_status(""), None);
    }

    #[test]
    fn requires_both_apt_periodic_settings_for_automatic_updates() {
        let enabled = "APT::Periodic::Update-Package-Lists \"1\";\nAPT::Periodic::Unattended-Upgrade \"1\";\n";
        assert!(automatic_updates_enabled(enabled));
        assert!(!automatic_updates_enabled(
            "APT::Periodic::Unattended-Upgrade \"1\";\n"
        ));
        assert!(!automatic_updates_enabled(
            "APT::Periodic::Update-Package-Lists \"1\";\n"
        ));
        assert!(!automatic_updates_enabled(""));
    }

    #[test]
    fn lists_only_failed_service_units_without_duplicates() {
        let output = "NetworkManager.service loaded failed failed Network Manager\nssh.service loaded failed failed OpenBSD Secure Shell server\nNetworkManager.service loaded failed failed Network Manager\n";
        assert_eq!(
            parse_failed_services(output),
            vec!["NetworkManager.service", "ssh.service"]
        );
        assert!(parse_failed_services("").is_empty());
    }
}
