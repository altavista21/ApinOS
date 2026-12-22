use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Orientation};
use std::process::Command;

use gtk4 as gtk;

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("PENGELOLAAN PAKET"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);

    let heading = Label::new(Some("Aplikasi & Pembaruan"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);

    let description = Label::new(Some(
        "Periksa paket yang memiliki versi lebih baru berdasarkan indeks APT yang tersimpan di komputer.",
    ));
    description.add_css_class("page-subtitle");
    description.set_xalign(0.0);
    description.set_wrap(true);

    let card = GtkBox::new(Orientation::Vertical, 12);
    card.add_css_class("panel-card");

    let status = Label::new(Some("Belum ada pemeriksaan pada sesi ini."));
    status.add_css_class("status-pending");
    status.set_xalign(0.0);
    status.set_wrap(true);

    let notice = Label::new(Some(
        "Pemeriksaan ini hanya simulasi dan tidak memasang, menghapus, atau mengubah paket. Hasil mengikuti indeks APT terakhir yang sudah tersedia; segarkan indeks melalui Pembaruan Perangkat Lunak Debian untuk memperoleh data terbaru.",
    ));
    notice.add_css_class("muted-copy");
    notice.set_xalign(0.0);
    notice.set_wrap(true);

    let results = Label::new(Some("Daftar pembaruan akan tampil di sini."));
    results.add_css_class("detail-value");
    results.set_xalign(0.0);
    results.set_yalign(0.0);
    results.set_selectable(true);
    results.set_wrap(true);

    let check_button = Button::with_label("Periksa pembaruan");
    check_button.set_halign(gtk::Align::Start);
    check_button.connect_clicked({
        let status = status.clone();
        let results = results.clone();
        move |_| {
            status.set_text("Sedang memeriksa paket...");
            results.set_text("");
            match simulate_upgrades() {
                Ok(packages) if packages.is_empty() => {
                    status.set_text("Pemeriksaan selesai. Tidak ada pembaruan yang terdeteksi.");
                    results.set_text(
                        "Semua paket yang tercatat pada indeks APT saat ini sudah mutakhir.",
                    );
                }
                Ok(packages) => {
                    status.set_text(&format!(
                        "Pemeriksaan selesai. Ditemukan {} paket yang dapat diperbarui.",
                        packages.len()
                    ));
                    results.set_text(&packages.join("\n"));
                }
                Err(error) => {
                    status.set_text("Pemeriksaan gagal.");
                    results.set_text(&error);
                }
            }
        }
    });

    card.append(&status);
    card.append(&notice);
    card.append(&check_button);
    card.append(&results);

    page.append(&eyebrow);
    page.append(&heading);
    page.append(&description);
    page.append(&card);
    page
}

fn simulate_upgrades() -> Result<Vec<String>, String> {
    let output = Command::new("/usr/bin/apt-get")
        .args(["--simulate", "upgrade"])
        .output()
        .map_err(|error| format!("Tidak dapat menjalankan apt-get: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            format!("apt-get keluar dengan status {}.", output.status)
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_upgrade_lines(&stdout))
}

fn parse_upgrade_lines(output: &str) -> Vec<String> {
    output
        .lines()
        .filter(|line| line.starts_with("Inst "))
        .map(|line| line.trim().to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_upgrade_lines;

    #[test]
    fn extracts_only_simulated_install_actions() {
        let output = "Reading package lists... Done\nInst bash [5.2] (5.2.15 Debian)\nConf bash (5.2.15 Debian)\nInst curl [7.88] (7.88.1 Debian)\n";
        assert_eq!(
            parse_upgrade_lines(output),
            vec![
                "Inst bash [5.2] (5.2.15 Debian)",
                "Inst curl [7.88] (7.88.1 Debian)"
            ]
        );
    }

    #[test]
    fn returns_empty_list_when_no_packages_are_upgradable() {
        assert!(parse_upgrade_lines("Reading package lists... Done\n").is_empty());
    }
}
