use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, CheckButton, Entry, Label, ListBox, Orientation, ScrolledWindow};
use gtk4 as gtk;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone)]
struct StartupEntry {
    filename: String,
    path: PathBuf,
    name: String,
    exec: String,
    enabled: bool,
    user_managed: bool,
}

pub fn page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);

    let eyebrow = Label::new(Some("PENGELOLAAN SESI"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some("Aplikasi Startup"));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let intro = Label::new(Some(
        "Atur aplikasi yang berjalan otomatis saat login. Entri sistem hanya dapat dilihat, sedangkan entri milik pengguna dapat diubah atau dihapus.",
    ));
    intro.add_css_class("page-subtitle");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&intro);

    let add_card = GtkBox::new(Orientation::Vertical, 8);
    add_card.add_css_class("panel-card");
    let add_heading = Label::new(Some("Tambahkan aplikasi startup"));
    add_heading.add_css_class("card-heading");
    add_heading.set_xalign(0.0);
    let name_entry = Entry::new();
    name_entry.set_placeholder_text(Some("Nama aplikasi"));
    name_entry.set_activates_default(false);
    let exec_entry = Entry::new();
    exec_entry.set_placeholder_text(Some("Perintah, contoh: firefox"));
    let add_button = Button::with_label("Tambahkan");
    let add_result = Label::new(Some(
        "Entri baru hanya berlaku untuk akun pengguna yang sedang login.",
    ));
    add_result.add_css_class("muted-copy");
    add_result.set_xalign(0.0);
    add_result.set_wrap(true);
    add_card.append(&add_heading);
    add_card.append(&name_entry);
    add_card.append(&exec_entry);
    add_card.append(&add_button);
    add_card.append(&add_result);
    page.append(&add_card);

    let list_card = GtkBox::new(Orientation::Vertical, 8);
    list_card.add_css_class("panel-card");
    let list_header = GtkBox::new(Orientation::Horizontal, 8);
    let list_heading = Label::new(Some("Daftar aplikasi startup"));
    list_heading.add_css_class("card-heading");
    list_heading.set_xalign(0.0);
    list_heading.set_hexpand(true);
    let refresh = Button::with_label("Segarkan");
    list_header.append(&list_heading);
    list_header.append(&refresh);
    let status = Label::new(Some("Memuat daftar startup..."));
    status.add_css_class("muted-copy");
    status.set_xalign(0.0);
    status.set_wrap(true);
    let entries = ListBox::new();
    entries.set_selection_mode(gtk::SelectionMode::None);
    entries.add_css_class("startup-list");
    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .min_content_height(220)
        .child(&entries)
        .build();
    list_card.append(&list_header);
    list_card.append(&status);
    list_card.append(&scroll);
    page.append(&list_card);

    let (user_dir, system_dir) = match startup_directories() {
        Ok(paths) => paths,
        Err(error) => {
            status.set_text(&error);
            return page;
        }
    };

    refresh_entries(&entries, &status, &user_dir, &system_dir);

    refresh.connect_clicked({
        let entries = entries.clone();
        let status = status.clone();
        let user_dir = user_dir.clone();
        let system_dir = system_dir.clone();
        move |_| refresh_entries(&entries, &status, &user_dir, &system_dir)
    });

    add_button.connect_clicked({
        let name_entry = name_entry.clone();
        let exec_entry = exec_entry.clone();
        let add_result = add_result.clone();
        let entries = entries.clone();
        let status = status.clone();
        let user_dir = user_dir.clone();
        let system_dir = system_dir.clone();
        move |_| match add_user_entry(&user_dir, &name_entry.text(), &exec_entry.text()) {
            Ok(()) => {
                name_entry.set_text("");
                exec_entry.set_text("");
                add_result.set_text("Aplikasi berhasil ditambahkan ke startup pengguna.");
                refresh_entries(&entries, &status, &user_dir, &system_dir);
            }
            Err(error) => add_result.set_text(&error),
        }
    });

    page
}

fn startup_directories() -> Result<(PathBuf, PathBuf), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Direktori HOME pengguna tidak ditemukan.".to_owned())?;
    Ok((
        home.join(".config").join("autostart"),
        PathBuf::from("/etc/xdg/autostart"),
    ))
}

fn refresh_entries(list: &ListBox, status: &Label, user_dir: &Path, system_dir: &Path) {
    clear_list(list);
    let mut entries = BTreeMap::new();

    if let Err(error) = collect_entries(system_dir, false, &mut entries) {
        status.set_text(&format!(
            "Tidak dapat membaca entri startup sistem: {error}"
        ));
        return;
    }
    if let Err(error) = collect_entries(user_dir, true, &mut entries) {
        status.set_text(&format!(
            "Tidak dapat membaca entri startup pengguna: {error}"
        ));
        return;
    }

    if entries.is_empty() {
        status.set_text("Belum ada entri aplikasi startup yang ditemukan.");
        return;
    }

    let total = entries.len();
    let editable = entries.values().filter(|entry| entry.user_managed).count();
    status.set_text(&format!(
        "{total} aplikasi ditemukan · {editable} entri dapat dikelola pengguna."
    ));

    for entry in entries.into_values() {
        append_entry(list, entry, user_dir, status, system_dir);
    }
}

fn collect_entries(
    directory: &Path,
    user_managed: bool,
    entries: &mut BTreeMap<String, StartupEntry>,
) -> Result<(), String> {
    let directory_entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };

    for directory_entry in directory_entries {
        let directory_entry = directory_entry.map_err(|error| error.to_string())?;
        let path = directory_entry.path();
        let file_type = directory_entry
            .file_type()
            .map_err(|error| error.to_string())?;
        if !file_type.is_file()
            || path.extension().and_then(|value| value.to_str()) != Some("desktop")
        {
            continue;
        }

        let filename = directory_entry.file_name().to_string_lossy().into_owned();
        let content = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let Some((name, exec, enabled)) = parse_desktop_entry(&content) else {
            continue;
        };

        entries.insert(
            filename.clone(),
            StartupEntry {
                filename,
                path,
                name,
                exec,
                enabled,
                user_managed,
            },
        );
    }
    Ok(())
}

fn parse_desktop_entry(content: &str) -> Option<(String, String, bool)> {
    let mut in_desktop_entry = false;
    let mut is_application = false;
    let mut name = None;
    let mut exec = None;
    let mut hidden = false;
    let mut no_display = false;

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "Type" => is_application = value.trim() == "Application",
                "Name" if name.is_none() => name = Some(value.trim().to_owned()),
                "Exec" if exec.is_none() => exec = Some(value.trim().to_owned()),
                "Hidden" => hidden = value.trim().eq_ignore_ascii_case("true"),
                "NoDisplay" => no_display = value.trim().eq_ignore_ascii_case("true"),
                _ => {}
            }
        }
    }

    if !is_application || no_display {
        return None;
    }
    let name = name.filter(|value| !value.is_empty())?;
    let exec = exec.filter(|value| !value.is_empty())?;
    Some((name, exec, !hidden))
}

fn append_entry(
    list: &ListBox,
    entry: StartupEntry,
    user_dir: &Path,
    status: &Label,
    system_dir: &Path,
) {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    row.set_margin_top(7);
    row.set_margin_bottom(7);
    row.set_margin_start(4);
    row.set_margin_end(4);

    let details = GtkBox::new(Orientation::Vertical, 3);
    details.set_hexpand(true);
    let name = Label::new(Some(&entry.name));
    name.add_css_class("detail-value");
    name.set_xalign(0.0);
    name.set_wrap(true);
    let command = Label::new(Some(&entry.exec));
    command.add_css_class("muted-copy");
    command.set_xalign(0.0);
    command.set_wrap(true);
    command.set_selectable(true);
    let source = if entry.user_managed {
        "Pengguna"
    } else {
        "Sistem · hanya baca"
    };
    let source_label = Label::new(Some(source));
    source_label.add_css_class("detail-key");
    source_label.set_xalign(0.0);
    details.append(&name);
    details.append(&command);
    details.append(&source_label);

    let enabled = CheckButton::with_label("Aktif");
    enabled.set_active(entry.enabled);
    enabled.set_sensitive(entry.user_managed);
    if entry.user_managed {
        let reverting = Rc::new(Cell::new(false));
        enabled.connect_toggled({
            let path = entry.path.clone();
            let status = status.clone();
            let reverting = reverting.clone();
            move |button| {
                if reverting.get() {
                    return;
                }
                match set_entry_enabled(&path, button.is_active()) {
                    Ok(()) => status.set_text("Status aplikasi startup berhasil diperbarui."),
                    Err(error) => {
                        reverting.set(true);
                        button.set_active(!button.is_active());
                        reverting.set(false);
                        status.set_text(&error);
                    }
                }
            }
        });
    }

    row.append(&details);
    row.append(&enabled);

    if entry.user_managed && entry.path.parent() == Some(user_dir) {
        let remove = Button::with_label("Hapus");
        remove.connect_clicked({
            let path = entry.path.clone();
            let filename = entry.filename.clone();
            let status = status.clone();
            let list = list.clone();
            let user_dir = user_dir.to_path_buf();
            let system_dir = system_dir.to_path_buf();
            move |_| match remove_user_entry(&path, &user_dir) {
                Ok(()) => {
                    status.set_text(&format!("Entri {filename} berhasil dihapus."));
                    refresh_entries(&list, &status, &user_dir, &system_dir);
                }
                Err(error) => status.set_text(&error),
            }
        });
        row.append(&remove);
    }

    list.append(&row);
}

fn set_entry_enabled(path: &Path, enabled: bool) -> Result<(), String> {
    if !is_regular_file(path) {
        return Err("File startup tidak valid atau bukan file biasa.".to_owned());
    }
    let content = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let updated = set_hidden_value(&content, !enabled);
    write_atomic(path, updated.as_bytes())
}

fn set_hidden_value(content: &str, hidden: bool) -> String {
    let replacement = format!("Hidden={}", if hidden { "true" } else { "false" });
    let mut output = Vec::new();
    let mut in_desktop_entry = false;
    let mut found = false;

    for line in content.lines() {
        if line.trim() == "[Desktop Entry]" {
            in_desktop_entry = true;
            output.push(line.to_owned());
            continue;
        }
        if line.trim().starts_with('[') && line.trim().ends_with(']') {
            in_desktop_entry = false;
        }
        if in_desktop_entry && line.trim_start().starts_with("Hidden=") {
            if !found {
                output.push(replacement.clone());
                found = true;
            }
        } else {
            output.push(line.to_owned());
        }
    }

    if !found {
        if let Some(index) = output
            .iter()
            .position(|line| line.trim() == "[Desktop Entry]")
        {
            output.insert(index + 1, replacement);
        }
    }

    let mut result = output.join("\n");
    result.push('\n');
    result
}

fn add_user_entry(directory: &Path, name: &str, exec: &str) -> Result<(), String> {
    let name = name.trim();
    let exec = exec.trim();
    if !valid_name(name) {
        return Err(
            "Nama aplikasi wajib diisi, maksimal 100 karakter, tanpa karakter kontrol.".to_owned(),
        );
    }
    if !valid_exec(exec) {
        return Err("Perintah wajib diisi, maksimal 512 karakter, satu baris, tanpa karakter kontrol.".to_owned());
    }

    fs::create_dir_all(directory)
        .map_err(|error| format!("Tidak dapat membuat direktori startup pengguna: {error}"))?;

    let filename = startup_filename(name);
    if filename.is_empty() {
        return Err("Nama aplikasi tidak menghasilkan nama file yang valid.".to_owned());
    }
    let path = directory.join(filename);
    if path.exists() {
        return Err(
            "Entri dengan nama file tersebut sudah ada. Gunakan nama aplikasi lain.".to_owned(),
        );
    }

    let content = format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={}\nExec={}\nTerminal=false\nHidden=false\nNoDisplay=false\n",
        escape_desktop_value(name),
        exec
    );

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|error| format!("Tidak dapat membuat entri startup: {error}"))?;
    if let Err(error) = file.write_all(content.as_bytes()) {
        let _ = fs::remove_file(&path);
        return Err(format!("Tidak dapat menyimpan entri startup: {error}"));
    }
    Ok(())
}

fn remove_user_entry(path: &Path, user_dir: &Path) -> Result<(), String> {
    if path.parent() != Some(user_dir) || !is_regular_file(path) {
        return Err("Penghapusan hanya diizinkan untuk file startup milik pengguna.".to_owned());
    }
    fs::remove_file(path).map_err(|error| format!("Tidak dapat menghapus entri startup: {error}"))
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_file())
        .unwrap_or(false)
}

fn write_atomic(path: &Path, content: &[u8]) -> Result<(), String> {
    let temporary = path.with_extension(format!("desktop.tmp-{}", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&temporary)
        .map_err(|error| format!("Tidak dapat menyiapkan perubahan startup: {error}"))?;
    if let Err(error) = file.write_all(content) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Tidak dapat menulis perubahan startup: {error}"));
    }
    file.sync_all()
        .map_err(|error| format!("Tidak dapat menyimpan perubahan startup: {error}"))?;
    fs::rename(&temporary, path)
        .map_err(|error| format!("Tidak dapat menerapkan perubahan startup: {error}"))
}

fn valid_name(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 100 && !value.chars().any(char::is_control)
}

fn valid_exec(value: &str) -> bool {
    !value.is_empty() && value.len() <= 512 && !value.chars().any(char::is_control)
}

fn startup_filename(name: &str) -> String {
    let mut slug = String::new();
    let mut previous_dash = false;
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
            previous_dash = false;
        } else if !previous_dash && !slug.is_empty() {
            slug.push('-');
            previous_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        String::new()
    } else {
        format!("{slug}.desktop")
    }
}

fn escape_desktop_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
}

fn clear_list(list: &ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_desktop_entry, set_hidden_value, startup_filename, valid_exec, valid_name};

    #[test]
    fn parses_application_desktop_entry() {
        let content =
            "[Desktop Entry]\nType=Application\nName=Browser\nExec=firefox\nHidden=false\n";
        assert_eq!(
            parse_desktop_entry(content),
            Some(("Browser".to_owned(), "firefox".to_owned(), true))
        );
    }

    #[test]
    fn ignores_non_application_and_no_display_entries() {
        assert_eq!(
            parse_desktop_entry("[Desktop Entry]\nType=Link\nName=Site\nURL=https://example.com\n"),
            None
        );
        assert_eq!(
            parse_desktop_entry(
                "[Desktop Entry]\nType=Application\nName=Agent\nExec=agent\nNoDisplay=true\n"
            ),
            None
        );
    }

    #[test]
    fn hidden_key_can_be_added_or_updated() {
        let original = "[Desktop Entry]\nType=Application\nName=Editor\nExec=editor\n";
        let disabled = set_hidden_value(original, true);
        assert!(disabled.contains("Hidden=true"));
        let enabled = set_hidden_value(&disabled, false);
        assert!(enabled.contains("Hidden=false"));
        assert_eq!(enabled.matches("Hidden=").count(), 1);
    }

    #[test]
    fn validates_names_and_commands() {
        assert!(valid_name("Text Editor"));
        assert!(!valid_name(""));
        assert!(!valid_name("Bad\nName"));
        assert!(valid_exec("firefox --private-window"));
        assert!(!valid_exec("firefox\nrm -rf"));
        assert!(!valid_exec(""));
    }

    #[test]
    fn creates_safe_desktop_filenames() {
        assert_eq!(startup_filename("Text Editor"), "text-editor.desktop");
        assert_eq!(startup_filename("Firefox 123"), "firefox-123.desktop");
        assert_eq!(startup_filename("***"), "");
    }
}
