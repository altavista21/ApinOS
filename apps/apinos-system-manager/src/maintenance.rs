use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};
use gtk4 as gtk;
use std::fs;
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

    let eyebrow = Label::new(Some("PEMELIHARAAN SISTEM"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);

    let heading = Label::new(Some("Pusat Pemeliharaan"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);

    let intro = Label::new(Some(
        "Periksa ruang sistem, konsistensi paket, cache APT, journal, dan kebutuhan restart. Pemeriksaan ini hanya membaca informasi dan tidak menghapus atau mengubah data.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);

    let refresh = Button::with_label("Periksa ulang");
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

        card.append(&title);
        card.append(&status);
        card.append(&detail);
        results.append(&card);
    }
}

fn collect_findings() -> Vec<Finding> {
    vec![
        check_root_filesystem(),
        check_package_consistency(),
        check_apt_cache(),
        check_journal_size(),
        check_reboot_requirement(),
    ]
}

fn check_root_filesystem() -> Finding {
    match Command::new("/usr/bin/df")
        .args(["-P", "-B1", "--output=used,avail,pcent", "/"])
        .output()
    {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            match parse_root_disk_usage(&text) {
                Some((used, available, percent)) => {
                    let state = if percent >= 95 {
                        FindingState::Attention
                    } else {
                        FindingState::Good
                    };
                    let status = if percent >= 95 {
                        "Ruang hampir penuh"
                    } else {
                        "Ruang tersedia"
                    };
                    Finding {
                        title: "Ruang filesystem root",
                        state,
                        status: status.to_owned(),
                        detail: format!(
                            "{} terpakai · {} tersedia · penggunaan {}%. Periksa ruang disk jika penggunaan mencapai 95% atau lebih.",
                            format_size(used),
                            format_size(available),
                            percent
                        ),
                    }
                }
                None => Finding {
                    title: "Ruang filesystem root",
                    state: FindingState::Unavailable,
                    status: "Format keluaran tidak dikenali".to_owned(),
                    detail: "df tidak menghasilkan data penggunaan filesystem yang dapat dibaca."
                        .to_owned(),
                },
            }
        }
        Ok(output) => Finding {
            title: "Ruang filesystem root",
            state: FindingState::Unavailable,
            status: "Pemeriksaan gagal".to_owned(),
            detail: command_error(&output.stderr, "df gagal membaca ruang filesystem root."),
        },
        Err(error) => Finding {
            title: "Ruang filesystem root",
            state: FindingState::Unavailable,
            status: "Tidak tersedia".to_owned(),
            detail: format!("Tidak dapat menjalankan df: {error}"),
        },
    }
}

fn check_package_consistency() -> Finding {
    match Command::new("/usr/bin/dpkg").arg("--audit").output() {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if detail.is_empty() {
                Finding {
                    title: "Konsistensi paket",
                    state: FindingState::Good,
                    status: "Tidak ada masalah terdeteksi".to_owned(),
                    detail: "dpkg --audit tidak melaporkan paket yang belum selesai dikonfigurasi atau bermasalah.".to_owned(),
                }
            } else {
                Finding {
                    title: "Konsistensi paket",
                    state: FindingState::Attention,
                    status: "Perlu pemeriksaan".to_owned(),
                    detail,
                }
            }
        }
        Ok(output) => Finding {
            title: "Konsistensi paket",
            state: FindingState::Unavailable,
            status: "Pemeriksaan gagal".to_owned(),
            detail: command_error(&output.stderr, "dpkg tidak dapat memeriksa status paket."),
        },
        Err(error) => Finding {
            title: "Konsistensi paket",
            state: FindingState::Unavailable,
            status: "Tidak tersedia".to_owned(),
            detail: format!("Tidak dapat menjalankan dpkg: {error}"),
        },
    }
}

fn check_apt_cache() -> Finding {
    match Command::new("/usr/bin/du")
        .args(["-sb", "/var/cache/apt/archives"])
        .output()
    {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            match text
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<u64>().ok())
            {
                Some(bytes) => Finding {
                    title: "Cache unduhan APT",
                    state: FindingState::Good,
                    status: format!("{} digunakan", format_size(bytes)),
                    detail:
                        "Ukuran cache ditampilkan sebagai informasi. Tidak ada berkas yang dihapus."
                            .to_owned(),
                },
                None => Finding {
                    title: "Cache unduhan APT",
                    state: FindingState::Unavailable,
                    status: "Ukuran tidak terbaca".to_owned(),
                    detail: "du tidak menghasilkan ukuran cache yang dapat dibaca.".to_owned(),
                },
            }
        }
        Ok(output) => Finding {
            title: "Cache unduhan APT",
            state: FindingState::Unavailable,
            status: "Pemeriksaan gagal".to_owned(),
            detail: command_error(&output.stderr, "Tidak dapat membaca ukuran cache APT."),
        },
        Err(error) => Finding {
            title: "Cache unduhan APT",
            state: FindingState::Unavailable,
            status: "Tidak tersedia".to_owned(),
            detail: format!("Tidak dapat menjalankan du: {error}"),
        },
    }
}

fn check_journal_size() -> Finding {
    match Command::new("/usr/bin/journalctl")
        .arg("--disk-usage")
        .output()
    {
        Ok(output) if output.status.success() => {
            let detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            Finding {
                title: "Penggunaan system journal",
                state: FindingState::Good,
                status: "Informasi tersedia".to_owned(),
                detail: if detail.is_empty() {
                    "Journal tidak melaporkan ukuran penggunaan.".to_owned()
                } else {
                    format!("{detail}. Pemeriksaan ini tidak menghapus log.")
                },
            }
        }
        Ok(output) => Finding {
            title: "Penggunaan system journal",
            state: FindingState::Unavailable,
            status: "Pemeriksaan gagal".to_owned(),
            detail: command_error(
                &output.stderr,
                "journalctl tidak dapat membaca penggunaan journal.",
            ),
        },
        Err(error) => Finding {
            title: "Penggunaan system journal",
            state: FindingState::Unavailable,
            status: "Tidak tersedia".to_owned(),
            detail: format!("Tidak dapat menjalankan journalctl: {error}"),
        },
    }
}

fn check_reboot_requirement() -> Finding {
    if PathExists::check("/run/reboot-required") {
        let detail = fs::read_to_string("/run/reboot-required.pkgs")
            .map(|content| {
                content
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        Finding {
            title: "Kebutuhan restart",
            state: FindingState::Attention,
            status: "Restart sistem diperlukan".to_owned(),
            detail: if detail.is_empty() {
                "Sistem menandai bahwa restart diperlukan setelah pembaruan.".to_owned()
            } else {
                format!("Paket terkait: {detail}")
            },
        }
    } else {
        Finding {
            title: "Kebutuhan restart",
            state: FindingState::Good,
            status: "Tidak ada penanda restart".to_owned(),
            detail: "Tidak ditemukan penanda /run/reboot-required.".to_owned(),
        }
    }
}

struct PathExists;

impl PathExists {
    fn check(path: &str) -> bool {
        std::path::Path::new(path).is_file()
    }
}

fn parse_root_disk_usage(output: &str) -> Option<(u64, u64, u8)> {
    let line = output
        .lines()
        .skip(1)
        .find(|line| !line.trim().is_empty())?;
    let fields: Vec<&str> = line.split_whitespace().collect();
    if fields.len() != 3 {
        return None;
    }
    let used = fields[0].parse::<u64>().ok()?;
    let available = fields[1].parse::<u64>().ok()?;
    let percent = fields[2].strip_suffix('%')?.parse::<u8>().ok()?;
    (percent <= 100).then_some((used, available, percent))
}

fn command_error(stderr: &[u8], fallback: &str) -> String {
    let detail = String::from_utf8_lossy(stderr).trim().to_owned();
    if detail.is_empty() {
        fallback.to_owned()
    } else {
        detail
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

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{format_size, parse_root_disk_usage};

    #[test]
    fn parses_root_filesystem_usage() {
        assert_eq!(
            parse_root_disk_usage("Used Available Use%\n1073741824 3221225472 25%\n"),
            Some((1_073_741_824, 3_221_225_472, 25))
        );
    }

    #[test]
    fn rejects_invalid_root_filesystem_usage() {
        assert_eq!(
            parse_root_disk_usage("Used Available Use%\nunknown 10 20%\n"),
            None
        );
        assert_eq!(parse_root_disk_usage(""), None);
        assert_eq!(
            parse_root_disk_usage("Used Available Use%\n10 20 101%\n"),
            None
        );
    }

    #[test]
    fn formats_cache_sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1_073_741_824), "1.0 GB");
    }
}
