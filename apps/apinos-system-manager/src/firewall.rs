use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Entry, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::fs;
use std::process::{Command, Stdio};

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
            run_ufw_action(&["enable"], &result);
            refresh_view(&status, &rules_list);
        }
    });

    disable.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            run_ufw_action(&["disable"], &result);
            refresh_view(&status, &rules_list);
        }
    });

    allow.connect_clicked({
        let port_entry = port_entry.clone();
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            apply_port_rule(&port_entry, "allow", &result);
            refresh_view(&status, &rules_list);
        }
    });

    deny.connect_clicked({
        let port_entry = port_entry.clone();
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        move |_| {
            apply_port_rule(&port_entry, "deny", &result);
            refresh_view(&status, &rules_list);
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
    let config = fs::read_to_string("/etc/ufw/ufw.conf")
        .map_err(|error| format!("Tidak dapat membaca konfigurasi UFW: {error}"))?;
    for line in config.lines() {
        if let Some(value) = line.trim().strip_prefix("ENABLED=") {
            return Ok(value.trim().eq_ignore_ascii_case("yes"));
        }
    }
    Ok(false)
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

fn apply_port_rule(entry: &Entry, action: &str, result: &Label) {
    let port = entry.text().trim().to_owned();
    if !valid_port_spec(&port) {
        result
            .set_text("Format port tidak valid. Gunakan 1-65535, opsional dengan /tcp atau /udp.");
        return;
    }
    run_ufw_action(&[action, &port], result);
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

fn run_ufw_action(arguments: &[&str], result: &Label) {
    let mut command = Command::new("/usr/bin/pkexec");
    command.arg("/usr/sbin/ufw");
    if arguments.first() == Some(&"enable") {
        command.arg("--force");
    }
    let output = command.args(arguments).stdin(Stdio::null()).output();

    match output {
        Ok(output) if output.status.success() => {
            let message = String::from_utf8_lossy(&output.stdout);
            let message = message.trim();
            if message.is_empty() {
                result.set_text("Perintah firewall berhasil dijalankan.");
            } else {
                result.set_text(message);
            }
        }
        Ok(output) => {
            let message = String::from_utf8_lossy(&output.stderr);
            let message = message.trim();
            if message.is_empty() {
                result.set_text("Perintah gagal atau autentikasi dibatalkan.");
            } else {
                result.set_text(message);
            }
        }
        Err(error) => result.set_text(&format!("Tidak dapat menjalankan PolicyKit: {error}")),
    }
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
    use super::valid_port_spec;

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
