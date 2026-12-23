use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Entry, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::fs;
use std::process::{Child, Command, Stdio};

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("KEAMANAN JARINGAN"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Firewall"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Kelola status firewall UFW dan aturan port masuk. Mengaktifkan firewall dapat memengaruhi koneksi yang sedang berjalan. Perubahan meminta autentikasi administrator.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);

    let status_card = GtkBox::new(Orientation::Vertical, 8);
    status_card.add_css_class("panel-card");
    let status_heading = Label::new(Some("Status firewall"));
    status_heading.add_css_class("card-heading");
    status_heading.set_xalign(0.0);
    let status = Label::new(Some("Memeriksa konfigurasi..."));
    status.add_css_class("detail-value");
    status.set_xalign(0.0);
    status.set_wrap(true);
    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let refresh = Button::with_label("Segarkan");
    let enable = Button::with_label("Aktifkan");
    let disable = Button::with_label("Nonaktifkan");
    actions.append(&refresh);
    actions.append(&enable);
    actions.append(&disable);
    status_card.append(&status_heading);
    status_card.append(&status);
    status_card.append(&actions);
    page.append(&status_card);

    let rules_card = GtkBox::new(Orientation::Vertical, 8);
    rules_card.add_css_class("panel-card");
    let rules_heading = Label::new(Some("Aturan port masuk"));
    rules_heading.add_css_class("card-heading");
    rules_heading.set_xalign(0.0);
    let rules_note = Label::new(Some(
        "Masukkan port seperti 443, 8080/tcp, atau 53/udp. Aturan berlaku untuk koneksi masuk.",
    ));
    rules_note.add_css_class("muted-copy");
    rules_note.set_xalign(0.0);
    rules_note.set_wrap(true);
    let port_entry = Entry::new();
    port_entry.set_placeholder_text(Some("Contoh: 443/tcp"));
    let rule_actions = GtkBox::new(Orientation::Horizontal, 8);
    let allow = Button::with_label("Izinkan port");
    let deny = Button::with_label("Blokir port");
    rule_actions.append(&allow);
    rule_actions.append(&deny);
    let result = Label::new(Some("Belum ada perubahan aturan."));
    result.add_css_class("muted-copy");
    result.set_xalign(0.0);
    result.set_wrap(true);
    rules_card.append(&rules_heading);
    rules_card.append(&rules_note);
    rules_card.append(&port_entry);
    rules_card.append(&rule_actions);
    rules_card.append(&result);
    page.append(&rules_card);

    let list_heading = Label::new(Some("Aturan yang tersimpan"));
    list_heading.add_css_class("card-heading");
    list_heading.set_xalign(0.0);
    page.append(&list_heading);
    let rules_list = ListBox::new();
    rules_list.set_selection_mode(gtk::SelectionMode::None);
    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .min_content_height(150)
        .child(&rules_list)
        .build();
    page.append(&scroll);

    refresh_view(&status, &rules_list);

    refresh.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        move |_| refresh_view(&status, &rules_list)
    });

    enable.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            run_ufw_action(&["enable"], &result, &status, &rules_list);
        }
    });

    disable.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            run_ufw_action(&["disable"], &result, &status, &rules_list);
        }
    });

    allow.connect_clicked({
        let port_entry = port_entry.clone();
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            apply_port_rule(&port_entry, "allow", &result, &status, &rules_list);
        }
    });

    deny.connect_clicked({
        let port_entry = port_entry.clone();
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            apply_port_rule(&port_entry, "deny", &result, &status, &rules_list);
        }
    });

    page
}

fn refresh_view(status: &Label, rules_list: &ListBox) {
    let status_text = match firewall_enabled() {
        Ok(true) => "Aktif · UFW dikonfigurasi untuk berjalan saat boot.",
        Ok(false) => "Nonaktif · firewall belum diaktifkan.",
        Err(error) => {
            status.set_text(&error);
            clear_list(rules_list);
            append_message(rules_list, "Aturan tidak dapat dibaca.");
            return;
        }
    };
    status.set_text(status_text);

    clear_list(rules_list);
    match read_rules() {
        Ok(rules) if rules.is_empty() => {
            append_message(rules_list, "Belum ditemukan aturan UFW tersimpan.");
        }
        Ok(rules) => {
            for rule in rules {
                append_message(rules_list, &rule);
            }
        }
        Err(error) => append_message(rules_list, &error),
    }
}

fn firewall_enabled() -> Result<bool, String> {
    let output = Command::new("/usr/sbin/ufw")
        .arg("status")
        .output()
        .map_err(|error| format!("Tidak dapat menjalankan UFW: {error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "UFW gagal membaca status firewall.".to_owned()
        } else {
            format!("Gagal membaca status UFW: {detail}")
        });
    }
    parse_firewall_status(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| "Keluaran UFW tidak memuat status aktif atau nonaktif yang dikenali.".to_owned())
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

fn read_rules() -> Result<Vec<String>, String> {
    let path = "/etc/ufw/user.rules";
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Tidak dapat membaca aturan UFW: {error}")),
    };

    let mut rules = Vec::new();
    for line in content.lines() {
        let Some(tuple) = line.trim().strip_prefix("### tuple ### ") else {
            continue;
        };
        let fields: Vec<&str> = tuple.split_whitespace().collect();
        if fields.len() >= 4 {
            rules.push(format!(
                "{} · {} · port {}",
                fields[0].to_uppercase(),
                fields[1].to_uppercase(),
                fields[2]
            ));
        }
    }
    Ok(rules)
}

fn apply_port_rule(
    entry: &Entry,
    action: &str,
    result: &Label,
    status: &Label,
    rules_list: &ListBox,
) {
    let port = entry.text().trim().to_owned();
    if !valid_port_spec(&port) {
        result
            .set_text("Format port tidak valid. Gunakan 1-65535, opsional dengan /tcp atau /udp.");
        return;
    }
    run_ufw_action(&[action, &port], result, status, rules_list);
}

fn valid_port_spec(value: &str) -> bool {
    let mut parts = value.split('/');
    let Some(port) = parts.next() else {
        return false;
    };
    if port.is_empty()
        || !port.bytes().all(|byte| byte.is_ascii_digit())
        || port.parse::<u16>().map_or(true, |number| number == 0)
    {
        return false;
    }
    match parts.next() {
        None => true,
        Some(protocol)
            if protocol.eq_ignore_ascii_case("tcp") || protocol.eq_ignore_ascii_case("udp") =>
        {
            parts.next().is_none()
        }
        _ => false,
    }
}

fn run_ufw_action(
    arguments: &[&str],
    result: &Label,
    status: &Label,
    rules_list: &ListBox,
) {
    let mut command = Command::new("/usr/bin/pkexec");
    command.arg("/usr/sbin/ufw");
    if arguments.first() == Some(&"enable") {
        command.arg("--force");
    }

    match command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => {
            result.set_text("Perintah firewall berjalan. Menunggu autentikasi atau hasil operasi...");
            monitor_ufw_action(child, result.clone(), status.clone(), rules_list.clone());
        }
        Err(error) => result.set_text(&format!("Tidak dapat memulai PolicyKit: {error}")),
    }
}

fn monitor_ufw_action(
    child: Child,
    result: Label,
    status: Label,
    rules_list: ListBox,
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
                if exit_status.success() {
                    result.set_text("Perintah firewall berhasil dijalankan.");
                } else {
                    result.set_text("Perintah firewall gagal atau autentikasi dibatalkan.");
                }
                refresh_view(&status, &rules_list);
                gtk::glib::ControlFlow::Break
            }
            Ok(None) => gtk::glib::ControlFlow::Continue,
            Err(error) => {
                result.set_text(&format!("Tidak dapat memeriksa proses firewall: {error}"));
                child_ref.take();
                refresh_view(&status, &rules_list);
                gtk::glib::ControlFlow::Break
            }
        }
    });
}

fn clear_list(list: &ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn append_message(list: &ListBox, message: &str) {
    let label = Label::new(Some(message));
    label.add_css_class("muted-copy");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_margin_top(6);
    label.set_margin_bottom(6);
    list.append(&label);
}

#[cfg(test)]
mod tests {
    use super::{parse_firewall_status, valid_port_spec};

    #[test]
    fn parses_live_firewall_status_only_from_ufw_output() {
        assert_eq!(parse_firewall_status("Status: active\\n"), Some(true));
        assert_eq!(parse_firewall_status("Status: inactive\\n"), Some(false));
        assert_eq!(parse_firewall_status("Status: unknown\\n"), None);
        assert_eq!(parse_firewall_status(""), None);
    }

    #[test]
    fn accepts_valid_port_and_protocol_values() {
        assert!(valid_port_spec("80"));
        assert!(valid_port_spec("443/tcp"));
        assert!(valid_port_spec("53/udp"));
    }

    #[test]
    fn rejects_invalid_port_values() {
        assert!(!valid_port_spec(""));
        assert!(!valid_port_spec("0"));
        assert!(!valid_port_spec("65536"));
        assert!(!valid_port_spec("ssh"));
        assert!(!valid_port_spec("80/icmp"));
        assert!(!valid_port_spec("80/tcp/udp"));
        assert!(!valid_port_spec(" 80"));
    }
}
