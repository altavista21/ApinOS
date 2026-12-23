use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Entry, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::cell::Cell;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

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

    let busy = Rc::new(Cell::new(false));
    let controls = vec![
        refresh.downgrade(),
        enable.downgrade(),
        disable.downgrade(),
        allow.downgrade(),
        deny.downgrade(),
    ];
    status.set_text("Tekan Segarkan untuk memeriksa status dan aturan UFW. Autentikasi administrator diperlukan.");
    append_message(&rules_list, "Status belum diperiksa.");

    refresh.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        let busy = busy.clone();
        let controls = controls.clone();
        move |_| refresh_view(&status, &rules_list, &busy, &controls)
    });

    enable.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        let busy = busy.clone();
        let controls = controls.clone();
        move |_| {
            run_ufw_action(&["enable"], &result, &status, &rules_list, &busy, &controls);
        }
    });

    disable.connect_clicked({
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        let busy = busy.clone();
        let controls = controls.clone();
        move |_| {
            run_ufw_action(
                &["disable"],
                &result,
                &status,
                &rules_list,
                &busy,
                &controls,
            );
        }
    });

    allow.connect_clicked({
        let port_entry = port_entry.clone();
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        let busy = busy.clone();
        let controls = controls.clone();
        move |_| {
            apply_port_rule(
                &port_entry,
                "allow",
                &result,
                &status,
                &rules_list,
                &busy,
                &controls,
            );
        }
    });

    deny.connect_clicked({
        let port_entry = port_entry.clone();
        let status = status.clone();
        let rules_list = rules_list.clone();
        let result = result.clone();
        let busy = busy.clone();
        let controls = controls.clone();
        move |_| {
            apply_port_rule(
                &port_entry,
                "deny",
                &result,
                &status,
                &rules_list,
                &busy,
                &controls,
            );
        }
    });

    page
}

fn refresh_view(
    status: &Label,
    rules_list: &ListBox,
    busy: &Rc<Cell<bool>>,
    controls: &[gtk::glib::WeakRef<Button>],
) {
    if busy.replace(true) {
        status.set_text("Operasi firewall lain masih berjalan. Tunggu hingga selesai.");
        return;
    }
    set_controls_sensitive(controls, false);
    status.set_text("Meminta autentikasi untuk membaca status dan aturan firewall...");

    let mut command = Command::new("/usr/bin/pkexec");
    command
        .args(["/usr/sbin/ufw", "status", "numbered"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    match command.spawn() {
        Ok(mut child) => {
            let Some(stdout) = child.stdout.take() else {
                busy.set(false);
                set_controls_sensitive(controls, true);
                status.set_text("Tidak dapat membuka keluaran perintah UFW.");
                return;
            };
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let mut stdout = stdout;
                let mut output = String::new();
                let result = stdout.read_to_string(&mut output).map(|_| output);
                let _ = sender.send(result);
            });
            monitor_ufw_status(
                child,
                receiver,
                status.clone(),
                rules_list.clone(),
                busy.clone(),
                controls.to_vec(),
            );
        }
        Err(error) => {
            busy.set(false);
            set_controls_sensitive(controls, true);
            status.set_text(&format!("Tidak dapat memulai pemeriksaan UFW: {error}"));
        }
    }
}

fn monitor_ufw_status(
    child: Child,
    receiver: Receiver<Result<String, std::io::Error>>,
    status: Label,
    rules_list: ListBox,
    busy: Rc<Cell<bool>>,
    controls: Vec<gtk::glib::WeakRef<Button>>,
) {
    let child = Rc::new(std::cell::RefCell::new(Some(child)));
    let mut exit_status = None;
    gtk::glib::timeout_add_seconds_local(1, move || {
        if exit_status.is_none() {
            let wait_result = {
                let mut child_ref = child.borrow_mut();
                let Some(process) = child_ref.as_mut() else {
                    busy.set(false);
                    set_controls_sensitive(&controls, true);
                    status.set_text("Proses pemeriksaan UFW tidak tersedia.");
                    return gtk::glib::ControlFlow::Break;
                };
                process.try_wait()
            };
            match wait_result {
                Ok(Some(result)) => {
                    exit_status = Some(result);
                    child.borrow_mut().take();
                }
                Ok(None) => return gtk::glib::ControlFlow::Continue,
                Err(error) => {
                    child.borrow_mut().take();
                    busy.set(false);
                    set_controls_sensitive(&controls, true);
                    status.set_text(&format!("Tidak dapat memeriksa proses UFW: {error}"));
                    return gtk::glib::ControlFlow::Break;
                }
            }
        }

        match receiver.try_recv() {
            Ok(Ok(output)) => {
                busy.set(false);
                set_controls_sensitive(&controls, true);
                if exit_status.is_some_and(|result| result.success()) {
                    match parse_firewall_status(&output) {
                        Some(true) => {
                            status.set_text("Aktif · status firewall UFW terdeteksi aktif.")
                        },
                        Some(false) => status.set_text("Nonaktif · firewall UFW tidak aktif."),
                        None => status.set_text(
                            "Keluaran UFW tidak memuat status aktif atau nonaktif yang dikenali.",
                        ),
                    }
                    clear_list(&rules_list);
                    let rules = parse_ufw_rules(&output);
                    if rules.is_empty() {
                        append_message(&rules_list, "Tidak ada aturan UFW yang ditampilkan.");
                    } else {
                        for rule in rules {
                            append_message(&rules_list, &rule);
                        }
                    }
                } else {
                    status.set_text("Pemeriksaan UFW gagal atau autentikasi dibatalkan.");
                    clear_list(&rules_list);
                    append_message(&rules_list, "Aturan firewall tidak dapat dibaca.");
                }
                gtk::glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                busy.set(false);
                set_controls_sensitive(&controls, true);
                status.set_text(&format!("Gagal membaca keluaran UFW: {error}"));
                gtk::glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                busy.set(false);
                set_controls_sensitive(&controls, true);
                status.set_text("Kanal keluaran pemeriksaan UFW terputus.");
                gtk::glib::ControlFlow::Break
            }
        }
    });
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

fn parse_ufw_rules(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let (number, rule) = line.trim().strip_prefix('[')?.split_once(']')?;
            let number = number.trim();
            let rule = rule.trim();
            if number.is_empty()
                || !number.bytes().all(|byte| byte.is_ascii_digit())
                || rule.is_empty()
            {
                return None;
            }
            Some(format!("[{number}] {rule}"))
        })
        .collect()
}

fn set_controls_sensitive(controls: &[gtk::glib::WeakRef<Button>], sensitive: bool) {
    for control in controls {
        if let Some(control) = control.upgrade() {
            control.set_sensitive(sensitive);
        }
    }
}

fn apply_port_rule(
    entry: &Entry,
    action: &str,
    result: &Label,
    status: &Label,
    rules_list: &ListBox,
    busy: &Rc<Cell<bool>>,
    controls: &[gtk::glib::WeakRef<Button>],
) {
    let port = entry.text().trim().to_owned();
    if !valid_port_spec(&port) {
        result
            .set_text("Format port tidak valid. Gunakan 1-65535, opsional dengan /tcp atau /udp.");
        return;
    }
    run_ufw_action(&[action, &port], result, status, rules_list, busy, controls);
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
    busy: &Rc<Cell<bool>>,
    controls: &[gtk::glib::WeakRef<Button>],
) {
    if busy.replace(true) {
        result.set_text("Operasi firewall lain masih berjalan. Tunggu hingga selesai.");
        return;
    }
    set_controls_sensitive(controls, false);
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
            result
                .set_text("Perintah firewall berjalan. Menunggu autentikasi atau hasil operasi...");
            monitor_ufw_action(
                child,
                result.clone(),
                status.clone(),
                rules_list.clone(),
                busy.clone(),
                controls.to_vec(),
            );
        }
        Err(error) => {
            busy.set(false);
            set_controls_sensitive(controls, true);
            result.set_text(&format!("Tidak dapat memulai PolicyKit: {error}"));
        }
    }
}

fn monitor_ufw_action(
    child: Child,
    result: Label,
    status: Label,
    rules_list: ListBox,
    busy: Rc<Cell<bool>>,
    controls: Vec<gtk::glib::WeakRef<Button>>,
) {
    let child = Rc::new(std::cell::RefCell::new(Some(child)));
    gtk::glib::timeout_add_seconds_local(1, move || {
        let wait_result = {
            let mut child_ref = child.borrow_mut();
            let Some(process) = child_ref.as_mut() else {
                busy.set(false);
                set_controls_sensitive(&controls, true);
                result.set_text("Proses firewall tidak tersedia.");
                return gtk::glib::ControlFlow::Break;
            };
            process.try_wait()
        };
        match wait_result {
            Ok(Some(exit_status)) => {
                child.borrow_mut().take();
                busy.set(false);
                set_controls_sensitive(&controls, true);
                if exit_status.success() {
                    result.set_text("Perintah firewall berhasil dijalankan.");
                    refresh_view(&status, &rules_list, &busy, &controls);
                } else {
                    result.set_text("Perintah firewall gagal atau autentikasi dibatalkan.");
                }
                gtk::glib::ControlFlow::Break
            }
            Ok(None) => gtk::glib::ControlFlow::Continue,
            Err(error) => {
                child.borrow_mut().take();
                busy.set(false);
                set_controls_sensitive(&controls, true);
                result.set_text(&format!("Tidak dapat memeriksa proses firewall: {error}"));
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
    use super::{parse_firewall_status, parse_ufw_rules, valid_port_spec};

    #[test]
    fn parses_live_firewall_status_only_from_ufw_output() {
        assert_eq!(parse_firewall_status("Status: active\n"), Some(true));
        assert_eq!(parse_firewall_status("Status: inactive\n"), Some(false));
        assert_eq!(parse_firewall_status("Status: unknown\n"), None);
        assert_eq!(parse_firewall_status(""), None);
    }

    #[test]
    fn parses_numbered_ipv4_and_ipv6_rules_without_losing_details() {
        let output = "Status: active\n\nTo Action From\n-- ------ ----\n[ 1] 22/tcp ALLOW IN Anywhere\n[ 2] 22/tcp (v6) ALLOW IN Anywhere (v6)\n";
        assert_eq!(
            parse_ufw_rules(output),
            vec![
                "[1] 22/tcp ALLOW IN Anywhere",
                "[2] 22/tcp (v6) ALLOW IN Anywhere (v6)"
            ]
        );
    }

    #[test]
    fn ignores_rule_headers_and_malformed_numbered_lines() {
        let output = "Status: inactive\nTo Action From\n-- ------ ----\n[ x] malformed\n[ 3] 443/tcp DENY IN Anywhere\n";
        assert_eq!(
            parse_ufw_rules(output),
            vec!["[3] 443/tcp DENY IN Anywhere"]
        );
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
