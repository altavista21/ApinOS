use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, ListBox, Orientation, ScrolledWindow, SearchEntry};
use gtk4 as gtk;
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ServiceUnit {
    name: String,
    load: String,
    active: String,
    sub: String,
    description: String,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("ADMINISTRASI SYSTEMD"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Layanan Sistem"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Daftar layanan systemd pada komputer ini. Tahap ini hanya membaca status layanan, tanpa mengubah layanan yang sedang berjalan.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);

    let toolbar = GtkBox::new(Orientation::Horizontal, 8);
    let search = SearchEntry::new();
    search.set_hexpand(true);
    search.set_placeholder_text(Some("Cari nama atau deskripsi layanan"));
    let refresh = Button::with_label("Perbarui");
    toolbar.append(&search);
    toolbar.append(&refresh);
    page.append(&toolbar);

    let summary = Label::new(Some("Membaca layanan systemd..."));
    summary.add_css_class("muted-copy");
    summary.set_xalign(0.0);
    page.append(&summary);

    let list = ListBox::new();
    list.add_css_class("service-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .min_content_height(360)
        .child(&list)
        .build();
    page.append(&scroll);

    let units = Rc::new(RefCell::new(Vec::<ServiceUnit>::new()));
    refresh_services(&list, &summary, &units, "");
    refresh.connect_clicked({
        let list = list.clone();
        let summary = summary.clone();
        let units = units.clone();
        let search = search.clone();
        move |_| refresh_services(&list, &summary, &units, search.text().as_str())
    });
    search.connect_search_changed({
        let list = list.clone();
        let summary = summary.clone();
        let units = units.clone();
        let search = search.clone();
        move |_| render_services(&list, &summary, &units.borrow(), search.text().as_str())
    });

    page
}

fn refresh_services(
    list: &ListBox,
    summary: &Label,
    units: &Rc<RefCell<Vec<ServiceUnit>>>,
    query: &str,
) {
    match read_services() {
        Ok(found) => {
            *units.borrow_mut() = found;
            render_services(list, summary, &units.borrow(), query);
        }
        Err(error) => {
            units.borrow_mut().clear();
            clear_list(list);
            summary.set_text(&error);
            summary.add_css_class("status-pending");
        }
    }
}

fn render_services(list: &ListBox, summary: &Label, units: &[ServiceUnit], query: &str) {
    clear_list(list);
    let query = query.trim().to_lowercase();
    let filtered: Vec<&ServiceUnit> = units
        .iter()
        .filter(|unit| {
            query.is_empty()
                || unit.name.to_lowercase().contains(&query)
                || unit.description.to_lowercase().contains(&query)
        })
        .collect();

    let active = units.iter().filter(|unit| unit.active == "active").count();
    let failed = units.iter().filter(|unit| unit.active == "failed").count();
    summary.set_text(&format!(
        "{} layanan ditemukan · {} aktif · {} gagal · {} ditampilkan",
        units.len(),
        active,
        failed,
        filtered.len()
    ));
    summary.remove_css_class("status-pending");

    if filtered.is_empty() {
        let empty = Label::new(Some(if units.is_empty() {
            "Tidak ada layanan systemd yang dapat ditampilkan."
        } else {
            "Tidak ada layanan yang cocok dengan pencarian."
        }));
        empty.add_css_class("muted-copy");
        empty.set_margin_top(18);
        empty.set_margin_bottom(18);
        list.append(&empty);
        return;
    }

    for unit in filtered {
        let row = GtkBox::new(Orientation::Vertical, 5);
        row.add_css_class("panel-card");
        row.set_margin_bottom(6);
        let top = GtkBox::new(Orientation::Horizontal, 10);
        let name = Label::new(Some(&unit.name));
        name.add_css_class("card-heading");
        name.set_xalign(0.0);
        name.set_hexpand(true);
        let state = Label::new(Some(&format!("{} / {}", unit.active, unit.sub)));
        state.add_css_class(if unit.active == "failed" {
            "status-pending"
        } else {
            "muted-copy"
        });
        state.set_xalign(1.0);
        top.append(&name);
        top.append(&state);
        let description = Label::new(Some(&unit.description));
        description.add_css_class("detail-value");
        description.set_xalign(0.0);
        description.set_wrap(true);
        let metadata = Label::new(Some(&format!("Muat: {}", unit.load)));
        metadata.add_css_class("muted-copy");
        metadata.set_xalign(0.0);
        row.append(&top);
        row.append(&description);
        row.append(&metadata);
        list.append(&row);
    }
}

fn clear_list(list: &ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn read_services() -> Result<Vec<ServiceUnit>, String> {
    let output = Command::new("/usr/bin/systemctl")
        .args([
            "list-units",
            "--type=service",
            "--all",
            "--no-legend",
            "--no-pager",
        ])
        .output()
        .map_err(|error| format!("Tidak dapat menjalankan systemctl: {error}"))?;

    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "Gagal membaca daftar layanan systemd.".into()
        } else {
            format!("Gagal membaca layanan: {detail}")
        });
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut services = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 || !fields[0].ends_with(".service") {
            continue;
        }
        services.push(ServiceUnit {
            name: fields[0].to_owned(),
            load: fields[1].to_owned(),
            active: fields[2].to_owned(),
            sub: fields[3].to_owned(),
            description: fields[4..].join(" "),
        });
    }
    services.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(services)
}

#[cfg(test)]
mod tests {
    use super::ServiceUnit;

    fn parse_line(line: &str) -> Option<ServiceUnit> {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 || !fields[0].ends_with(".service") {
            return None;
        }
        Some(ServiceUnit {
            name: fields[0].to_owned(),
            load: fields[1].to_owned(),
            active: fields[2].to_owned(),
            sub: fields[3].to_owned(),
            description: fields[4..].join(" "),
        })
    }

    #[test]
    fn parses_service_state_and_description() {
        let unit = parse_line(
            "NetworkManager.service loaded active running Network Manager",
        )
        .expect("service line should parse");
        assert_eq!(unit.name, "NetworkManager.service");
        assert_eq!(unit.active, "active");
        assert_eq!(unit.sub, "running");
        assert_eq!(unit.description, "Network Manager");
    }

    #[test]
    fn ignores_non_service_and_incomplete_lines() {
        assert!(parse_line("multi-user.target loaded active").is_none());
        assert!(parse_line("not enough fields").is_none());
    }
}
