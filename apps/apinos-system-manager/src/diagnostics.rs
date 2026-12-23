use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};
use gtk4 as gtk;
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

    let eyebrow = Label::new(Some("DIAGNOSTIK SISTEM"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);

    let heading = Label::new(Some("Pusat Diagnostik"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);

    let intro = Label::new(Some(
        "Jalankan pemeriksaan dasar pada layanan, jaringan, penyimpanan, kernel, dan log boot. Semua pemeriksaan bersifat baca-saja.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);

    let refresh = Button::with_label("Jalankan diagnostik");
    refresh.set_halign(gtk::Align::Start);

    let summary = Label::new(Some("Menyiapkan pemeriksaan..."));
    summary.add_css_class("muted-copy");
    summary.set_xalign(0.0);
    summary.set_wrap(true);

    let results = GtkBox::new(Orientation::Vertical, 10);
    render_findings(&results, &summary);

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
        "{} pemeriksaan selesai · {} perlu perhatian · {} tidak tersedia.",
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
        detail.set_selectable(true);

        card.append(&title);
        card.append(&status);
        card.append(&detail);
        results.append(&card);
    }
}

fn collect_findings() -> Vec<Finding> {
    vec![
        check_failed_services(),
        check_network_interfaces(),
        check_root_filesystem(),
        check_kernel_version(),
        check_boot_errors(),
    ]
}

fn check_failed_services() -> Finding {
    match run_command(
        "/usr/bin/systemctl",
        &["list-units", "--failed", "--no-legend", "--no-pager"],
    ) {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if detail.is_empty() {
                Finding {
                    title: "Layanan systemd gagal",
                    state: FindingState::Good,
                    status: "Tidak ada layanan gagal".to_owned(),
                    detail: "systemctl tidak melaporkan layanan dalam kondisi failed.".to_owned(),
                }
            } else {
                let count = detail.lines().count();
                Finding {
                    title: "Layanan systemd gagal",
                    state: FindingState::Attention,
                    status: format!("{count} entri perlu diperiksa"),
                    detail,
                }
            }
        }
        Ok(output) => command_failure(
            "Layanan systemd gagal",
            &output.stderr,
            "systemctl gagal memeriksa layanan.",
        ),
        Err(error) => unavailable(
            "Layanan systemd gagal",
            format!("Tidak dapat menjalankan systemctl: {error}"),
        ),
    }
}

fn check_network_interfaces() -> Finding {
    match run_command("/usr/sbin/ip", &["-brief", "address"]) {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            Finding {
                title: "Antarmuka jaringan",
                state: if detail.is_empty() {
                    FindingState::Attention
                } else {
                    FindingState::Good
                },
                status: if detail.is_empty() {
                    "Tidak ada antarmuka terdeteksi".to_owned()
                } else {
                    "Informasi antarmuka tersedia".to_owned()
                },
                detail: if detail.is_empty() {
                    "Perintah ip tidak mengembalikan antarmuka jaringan.".to_owned()
                } else {
                    detail
                },
            }
        }
        Ok(output) => command_failure(
            "Antarmuka jaringan",
            &output.stderr,
            "ip gagal membaca antarmuka jaringan.",
        ),
        Err(error) => unavailable(
            "Antarmuka jaringan",
            format!("Tidak dapat menjalankan ip: {error}"),
        ),
    }
}

fn check_root_filesystem() -> Finding {
    match run_command("/usr/bin/df", &["-P", "-h", "/"]) {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            Finding {
                title: "Filesystem root",
                state: FindingState::Good,
                status: "Informasi kapasitas tersedia".to_owned(),
                detail,
            }
        }
        Ok(output) => command_failure(
            "Filesystem root",
            &output.stderr,
            "df gagal membaca filesystem root.",
        ),
        Err(error) => unavailable(
            "Filesystem root",
            format!("Tidak dapat menjalankan df: {error}"),
        ),
    }
}

fn check_kernel_version() -> Finding {
    match run_command("/usr/bin/uname", &["-r"]) {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            Finding {
                title: "Versi kernel",
                state: if detail.is_empty() {
                    FindingState::Unavailable
                } else {
                    FindingState::Good
                },
                status: if detail.is_empty() {
                    "Versi kernel tidak terbaca".to_owned()
                } else {
                    "Kernel aktif terdeteksi".to_owned()
                },
                detail,
            }
        }
        Ok(output) => command_failure(
            "Versi kernel",
            &output.stderr,
            "uname gagal membaca versi kernel.",
        ),
        Err(error) => unavailable(
            "Versi kernel",
            format!("Tidak dapat menjalankan uname: {error}"),
        ),
    }
}

fn check_boot_errors() -> Finding {
    match run_command(
        "/usr/bin/journalctl",
        &["-b", "-p", "err", "-n", "20", "--no-pager"],
    ) {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if detail.is_empty() || detail.lines().count() <= 1 {
                Finding {
                    title: "Log error boot saat ini",
                    state: FindingState::Good,
                    status: "Tidak ada error yang ditampilkan".to_owned(),
                    detail: "Journal tidak melaporkan entri error untuk boot saat ini.".to_owned(),
                }
            } else {
                Finding {
                    title: "Log error boot saat ini",
                    state: FindingState::Attention,
                    status: "Entri error ditemukan".to_owned(),
                    detail,
                }
            }
        }
        Ok(output) => command_failure(
            "Log error boot saat ini",
            &output.stderr,
            "journalctl gagal membaca log boot.",
        ),
        Err(error) => unavailable(
            "Log error boot saat ini",
            format!("Tidak dapat menjalankan journalctl: {error}"),
        ),
    }
}

fn run_command(program: &str, arguments: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new(program).args(arguments).output()
}

fn command_failure(title: &'static str, stderr: &[u8], fallback: &str) -> Finding {
    unavailable(title, command_error(stderr, fallback))
}

fn unavailable(title: &'static str, detail: String) -> Finding {
    Finding {
        title,
        state: FindingState::Unavailable,
        status: "Pemeriksaan tidak tersedia".to_owned(),
        detail,
    }
}

fn command_error(stderr: &[u8], fallback: &str) -> String {
    let detail = String::from_utf8_lossy(stderr).trim().to_owned();
    if detail.is_empty() {
        fallback.to_owned()
    } else {
        detail
    }
}

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{command_error, unavailable, FindingState};

    #[test]
    fn uses_fallback_when_command_has_no_error_output() {
        assert_eq!(
            command_error(b"", "diagnostic unavailable"),
            "diagnostic unavailable"
        );
    }

    #[test]
    fn preserves_command_error_output() {
        assert_eq!(
            command_error(b"permission denied\n", "fallback"),
            "permission denied"
        );
    }

    #[test]
    fn unavailable_finding_has_expected_state() {
        let finding = unavailable("Test", "not installed".to_owned());
        assert_eq!(finding.title, "Test");
        assert_eq!(finding.state, FindingState::Unavailable);
        assert_eq!(finding.detail, "not installed");
    }
}
