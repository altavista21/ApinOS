use gtk::prelude::*;
use gtk::{
    Box as GtkBox, Button, Label, ListBox, Orientation, ScrolledWindow, SearchEntry, TextView,
    Window,
};
use gtk4 as gtk;
use std::cell::RefCell;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ServiceUnit {
    name: String,
    load: String,
    active: String,
    sub: String,
    description: String,
}

struct ServiceActionContext {
    summary: Label,
    list: ListBox,
    units: Rc<RefCell<Vec<ServiceUnit>>>,
    query: String,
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
        "Daftar layanan systemd. Anda dapat memulai, menghentikan, atau memulai ulang layanan dengan autentikasi administrator.",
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
        move |_| render_services(&list, &summary, &units, search.text().as_str())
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
            render_services(list, summary, units, query);
        }
        Err(error) => {
            units.borrow_mut().clear();
            clear_list(list);
            summary.set_text(&error);
            summary.add_css_class("status-pending");
        }
    }
}

fn render_services(
    list: &ListBox,
    summary: &Label,
    units: &Rc<RefCell<Vec<ServiceUnit>>>,
    query: &str,
) {
    clear_list(list);
    let units_ref = units.clone();
    let units_snapshot = units.borrow().clone();
    let units = units_snapshot.as_slice();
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

        let logs_button = Button::with_label("Lihat 100 baris log");
        logs_button.set_halign(gtk::Align::Start);
        let service_name = unit.name.clone();
        logs_button.connect_clicked(move |_| show_service_logs(&service_name));
        row.append(&logs_button);

        let actions = GtkBox::new(Orientation::Horizontal, 6);
        let start = Button::with_label("Mulai");
        let stop = Button::with_label("Hentikan");
        let restart = Button::with_label("Mulai ulang");
        start.set_sensitive(unit.active != "active");
        stop.set_sensitive(unit.active == "active");
        let service_name = unit.name.clone();
        start.connect_clicked({
            let summary = summary.clone();
            let list = list.clone();
            let units = units_ref.clone();
            let query = query.to_owned();
            move |button| {
                run_service_action(
                    "start",
                    &service_name,
                    button,
                    &summary,
                    &list,
                    &units,
                    &query,
                );
            }
        });
        let service_name = unit.name.clone();
        stop.connect_clicked({
            let summary = summary.clone();
            let list = list.clone();
            let units = units_ref.clone();
            let query = query.to_owned();
            move |button| {
                run_service_action(
                    "stop",
                    &service_name,
                    button,
                    &summary,
                    &list,
                    &units,
                    &query,
                );
            }
        });
        let service_name = unit.name.clone();
        restart.connect_clicked({
            let summary = summary.clone();
            let list = list.clone();
            let units = units_ref.clone();
            let query = query.to_owned();
            move |button| {
                run_service_action(
                    "restart",
                    &service_name,
                    button,
                    &summary,
                    &list,
                    &units,
                    &query,
                );
            }
        });
        actions.append(&start);
        actions.append(&stop);
        actions.append(&restart);
        row.append(&actions);

        list.append(&row);
    }
}

fn run_service_action(
    action: &str,
    name: &str,
    button: &Button,
    summary: &Label,
    list: &ListBox,
    units: &Rc<RefCell<Vec<ServiceUnit>>>,
    query: &str,
) {
    if !matches!(action, "start" | "stop" | "restart") || !is_valid_service_name(name) {
        summary.set_text("Aksi atau nama layanan tidak valid.");
        return;
    }

    button.set_sensitive(false);
    summary.set_text(&format!("Meminta autentikasi untuk {action} {name}..."));
    match Command::new("/usr/bin/pkexec")
        .args(["/usr/bin/systemctl", action, "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => monitor_service_action(
            child,
            action.to_owned(),
            name.to_owned(),
            button.clone(),
            ServiceActionContext {
                summary: summary.clone(),
                list: list.clone(),
                units: units.clone(),
                query: query.to_owned(),
            },
        ),
        Err(error) => {
            summary.set_text(&format!("Tidak dapat memulai PolicyKit: {error}"));
            button.set_sensitive(true);
        }
    }
}

fn monitor_service_action(
    child: Child,
    action: String,
    name: String,
    button: Button,
    context: ServiceActionContext,
) {
    let ServiceActionContext {
        summary,
        list,
        units,
        query,
    } = context;
    let child = Rc::new(RefCell::new(Some(child)));
    gtk::glib::timeout_add_seconds_local(1, move || {
        let mut child_ref = child.borrow_mut();
        let Some(process) = child_ref.as_mut() else {
            return gtk::glib::ControlFlow::Break;
        };
        match process.try_wait() {
            Ok(Some(exit_status)) => {
                child_ref.take();
                button.set_sensitive(true);
                if exit_status.success() {
                    summary.set_text(&format!("Perintah {action} untuk {name} berhasil."));
                    refresh_services(&list, &summary, &units, &query);
                } else {
                    summary.set_text(&format!(
                        "Perintah {action} untuk {name} gagal atau autentikasi dibatalkan."
                    ));
                }
                gtk::glib::ControlFlow::Break
            }
            Ok(None) => gtk::glib::ControlFlow::Continue,
            Err(error) => {
                summary.set_text(&format!("Tidak dapat memeriksa proses systemd: {error}"));
                button.set_sensitive(true);
                child_ref.take();
                gtk::glib::ControlFlow::Break
            }
        }
    });
}

fn is_valid_service_name(name: &str) -> bool {
    name.ends_with(".service")
        && name.len() <= 255
        && name.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'@' | b':')
        })
}

fn read_service_logs(name: &str) -> Result<String, String> {
    if !is_valid_service_name(name) {
        return Err("Nama layanan tidak valid.".into());
    }

    let output = Command::new("/usr/bin/journalctl")
        .args([
            "--unit",
            name,
            "--no-pager",
            "--lines=100",
            "--output=short-iso",
        ])
        .output()
        .map_err(|error| format!("Tidak dapat menjalankan journalctl: {error}"))?;

    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "Gagal membaca log layanan.".into()
        } else {
            format!("Gagal membaca log: {detail}")
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn show_service_logs(name: &str) {
    let content = match read_service_logs(name) {
        Ok(logs) if logs.trim().is_empty() => "Belum ada entri log untuk layanan ini.".to_owned(),
        Ok(logs) => logs,
        Err(error) => error,
    };

    let text = TextView::new();
    text.set_editable(false);
    text.set_cursor_visible(false);
    text.set_monospace(true);
    text.set_wrap_mode(gtk::WrapMode::WordChar);
    text.buffer().set_text(&content);

    let scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .min_content_width(640)
        .min_content_height(420)
        .child(&text)
        .build();
    let window = Window::builder()
        .title(format!("Log layanan: {name}"))
        .default_width(820)
        .default_height(560)
        .child(&scroll)
        .build();
    window.present();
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
    fn accepts_only_simple_service_unit_names() {
        assert!(super::is_valid_service_name("NetworkManager.service"));
        assert!(super::is_valid_service_name("dbus-broker.service"));
        assert!(!super::is_valid_service_name("NetworkManager.service;id"));
        assert!(!super::is_valid_service_name("../other.service"));
        assert!(!super::is_valid_service_name("not-a-service"));
    }

    #[test]
    fn parses_service_state_and_description() {
        let unit = parse_line("NetworkManager.service loaded active running Network Manager")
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
