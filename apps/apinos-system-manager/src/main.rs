mod diagnostics;
mod drivers;
mod firewall;
mod hardware;
mod maintenance;
mod network;
mod performance;
mod security;
mod services;
mod startup;
mod storage;
mod system;

use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation, ScrolledWindow,
    Stack,
};
use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "id.apinos.system-manager";

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    install_css();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("ApinOS System Manager")
        .default_width(1180)
        .default_height(780)
        .build();

    let shell = GtkBox::new(Orientation::Horizontal, 0);
    shell.add_css_class("app-shell");

    let sidebar = GtkBox::new(Orientation::Vertical, 12);
    sidebar.add_css_class("sidebar");
    sidebar.set_width_request(244);

    let brand = GtkBox::new(Orientation::Vertical, 3);
    brand.set_margin_top(26);
    brand.set_margin_start(22);
    brand.set_margin_end(18);
    brand.set_margin_bottom(18);

    let brand_title = Label::new(Some("ApinOS"));
    brand_title.add_css_class("brand-title");
    brand_title.set_xalign(0.0);
    let brand_subtitle = Label::new(Some("SYSTEM MANAGER"));
    brand_subtitle.add_css_class("brand-subtitle");
    brand_subtitle.set_xalign(0.0);
    brand.append(&brand_title);
    brand.append(&brand_subtitle);
    sidebar.append(&brand);

    let nav = GtkBox::new(Orientation::Vertical, 4);
    nav.set_margin_start(12);
    nav.set_margin_end(12);
    let stack = Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(140);

    let dashboard = dashboard_page();
    stack.add_named(&dashboard.root, Some("dashboard"));

    let pages = [
        (
            "hardware",
            "Perangkat Keras",
            "Ringkasan prosesor, memori, grafis, firmware, dan perangkat penyimpanan.",
        ),
        (
            "performance",
            "Performa",
            "Pemantauan penggunaan CPU, memori, disk, jaringan, dan proses.",
        ),
        (
            "services",
            "Layanan Sistem",
            "Pengelolaan layanan systemd dengan perlindungan layanan penting.",
        ),
        (
            "network",
            "Jaringan",
            "Informasi koneksi, alamat IP, DNS, dan pemeriksaan jaringan.",
        ),
        (
            "applications",
            "Aplikasi",
            "Pencarian, pemasangan, pembaruan, dan penghapusan paket APT.",
        ),
        (
            "drivers",
            "Driver",
            "Informasi driver perangkat dan firmware yang tersedia.",
        ),
        (
            "firewall",
            "Firewall",
            "Status firewall dan pengelolaan aturan keamanan jaringan.",
        ),
        (
            "startup",
            "Aplikasi Startup",
            "Pengaturan aplikasi yang berjalan saat pengguna masuk.",
        ),
        (
            "storage",
            "Penyimpanan",
            "Informasi disk, partisi, filesystem, dan kesehatan perangkat.",
        ),
        (
            "security",
            "Keamanan",
            "Pemeriksaan konfigurasi keamanan dan pembaruan sistem.",
        ),
        (
            "maintenance",
            "Pemeliharaan",
            "Pemeriksaan paket, cache, ruang disk, dan log sistem.",
        ),
        (
            "diagnostics",
            "Diagnostik",
            "Pemeriksaan sistem dan pembuatan laporan diagnostik.",
        ),
        (
            "about",
            "Tentang ApinOS",
            "Informasi versi dan komponen ApinOS System Manager.",
        ),
    ];

    add_nav_button(
        &nav,
        &stack,
        "dashboard",
        "view-grid-symbolic",
        "Ringkasan",
        true,
    );
    let section = Label::new(Some("PENGELOLAAN SISTEM"));
    section.add_css_class("nav-section");
    section.set_xalign(0.0);
    section.set_margin_start(12);
    section.set_margin_top(18);
    section.set_margin_bottom(6);
    nav.append(&section);

    let performance_widgets = Rc::new(RefCell::new(None));
    for (id, title, description) in pages {
        let page = match id {
            "drivers" => drivers::page(),
            "firewall" => firewall::page(),
            "hardware" => hardware::page(),
            "services" => services::page(),
            "network" => network::page(),
            "maintenance" => maintenance::page(),
            "diagnostics" => diagnostics::page(),
            "storage" => storage::page(),
            "startup" => startup::page(),
            "security" => security::page(),
            "performance" => {
                let (page, widgets) = performance_page();
                *performance_widgets.borrow_mut() = Some(widgets);
                page
            }
            _ => placeholder_page(title, description),
        };
        stack.add_named(&page, Some(id));
        add_nav_button(&nav, &stack, id, nav_icon(id), title, false);
    }

    let sidebar_spacer = GtkBox::new(Orientation::Vertical, 0);
    sidebar_spacer.set_vexpand(true);
    sidebar.append(&nav);
    sidebar.append(&sidebar_spacer);

    let sidebar_footer = Label::new(Some("ApinOS 2.0 · Advanced"));
    sidebar_footer.add_css_class("sidebar-footer");
    sidebar_footer.set_xalign(0.0);
    sidebar_footer.set_margin_start(22);
    sidebar_footer.set_margin_bottom(20);
    sidebar.append(&sidebar_footer);

    let content_shell = GtkBox::new(Orientation::Vertical, 0);
    content_shell.add_css_class("content-shell");

    let topbar = GtkBox::new(Orientation::Horizontal, 0);
    topbar.add_css_class("topbar");
    topbar.set_margin_start(30);
    topbar.set_margin_end(30);
    topbar.set_margin_top(18);
    topbar.set_margin_bottom(18);
    let context = Label::new(Some("PUSAT KONTROL"));
    context.add_css_class("topbar-context");
    context.set_xalign(0.0);
    topbar.append(&context);
    content_shell.append(&topbar);

    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    scroll.set_child(Some(&stack));
    content_shell.append(&scroll);

    shell.append(&sidebar);
    shell.append(&content_shell);
    window.set_child(Some(&shell));
    window.present();

    let cpu_label = dashboard.cpu_value.clone();
    let memory_label = dashboard.memory_value.clone();
    let disk_label = dashboard.disk_value.clone();
    let cpu_previous = Rc::new(RefCell::new(None));
    let cpu_previous_tick = cpu_previous.clone();
    let performance_previous = Rc::new(RefCell::new(None));
    let performance_previous_tick = performance_previous.clone();
    let performance_widgets_tick = performance_widgets.clone();

    gtk::glib::timeout_add_seconds_local(2, move || {
        if let Some(value) = system::cpu_usage(&mut cpu_previous_tick.borrow_mut()) {
            cpu_label.set_text(&format!("{value}%"));
        }
        if let Some((used, total)) = system::memory_usage() {
            memory_label.set_text(&format!(
                "{} / {}",
                system::human_size(used),
                system::human_size(total)
            ));
        }
        let current = system::snapshot();
        disk_label.set_text(&current.disk);

        let metrics = performance::snapshot(&mut performance_previous_tick.borrow_mut());
        if let Some(widgets) = performance_widgets_tick.borrow().as_ref() {
            if let Some(cpu) = metrics.cpu_usage {
                widgets.cpu_value.set_text(&format!("{cpu}%"));
                widgets.cpu_bar.set_fraction(f64::from(cpu) / 100.0);
                widgets.cpu_bar.set_text(Some(&format!("{cpu}%")));
            }
            widgets.memory_value.set_text(&format!(
                "{} / {}",
                performance::format_memory(metrics.memory_used),
                performance::format_memory(metrics.memory_total)
            ));
            let memory_percent = percentage(metrics.memory_used, metrics.memory_total);
            widgets.memory_bar.set_fraction(memory_percent);
            widgets
                .memory_bar
                .set_text(Some(&format!("{:.0}%", memory_percent * 100.0)));

            widgets.swap_value.set_text(&format!(
                "{} / {}",
                performance::format_memory(metrics.swap_used),
                performance::format_memory(metrics.swap_total)
            ));
            let swap_percent = percentage(metrics.swap_used, metrics.swap_total);
            widgets.swap_bar.set_fraction(swap_percent);
            widgets
                .swap_bar
                .set_text(Some(&format!("{:.0}%", swap_percent * 100.0)));

            widgets.load_value.set_text(&metrics.load_average);
            widgets.disk_value.set_text(&format!(
                "Baca {}  ·  Tulis {}",
                performance::format_io(metrics.disk_read_bytes),
                performance::format_io(metrics.disk_written_bytes)
            ));
            widgets
                .process_value
                .set_text(&performance::format_processes(&metrics.processes));
        }
        gtk::glib::ControlFlow::Continue
    });
}

#[derive(Clone)]
struct PerformanceWidgets {
    cpu_value: Label,
    cpu_bar: gtk::ProgressBar,
    memory_value: Label,
    memory_bar: gtk::ProgressBar,
    swap_value: Label,
    swap_bar: gtk::ProgressBar,
    load_value: Label,
    disk_value: Label,
    process_value: Label,
}

fn percentage(value: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (value as f64 / total as f64).clamp(0.0, 1.0)
    }
}

fn performance_page() -> (GtkBox, PerformanceWidgets) {
    let page = GtkBox::new(Orientation::Vertical, 18);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(8);
    page.set_margin_bottom(32);

    let heading = GtkBox::new(Orientation::Vertical, 5);
    let eyebrow = Label::new(Some("PEMANTAUAN LANGSUNG"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let title = Label::new(Some("Performa Sistem"));
    title.add_css_class("page-title");
    title.set_xalign(0.0);
    let subtitle = Label::new(Some(
        "Pantau penggunaan sumber daya dan proses yang paling banyak memakai memori.",
    ));
    subtitle.add_css_class("page-subtitle");
    subtitle.set_xalign(0.0);
    subtitle.set_wrap(true);
    heading.append(&eyebrow);
    heading.append(&title);
    heading.append(&subtitle);
    page.append(&heading);

    let cpu_value = Label::new(Some("Mengukur..."));
    let cpu_bar = gtk::ProgressBar::new();
    cpu_bar.set_show_text(true);
    let memory_value = Label::new(Some("Membaca..."));
    let memory_bar = gtk::ProgressBar::new();
    memory_bar.set_show_text(true);
    let swap_value = Label::new(Some("Membaca..."));
    let swap_bar = gtk::ProgressBar::new();
    swap_bar.set_show_text(true);

    let resource_grid = GtkBox::new(Orientation::Vertical, 12);
    resource_grid.append(&performance_metric("Prosesor", &cpu_value, &cpu_bar));
    resource_grid.append(&performance_metric(
        "Memori fisik",
        &memory_value,
        &memory_bar,
    ));
    resource_grid.append(&performance_metric("Memori swap", &swap_value, &swap_bar));
    page.append(&resource_grid);

    let details = GtkBox::new(Orientation::Horizontal, 12);
    let system_card = GtkBox::new(Orientation::Vertical, 8);
    system_card.add_css_class("panel-card");
    system_card.set_hexpand(true);
    let load_heading = Label::new(Some("Load average (1, 5, 15 menit)"));
    load_heading.add_css_class("card-heading");
    load_heading.set_xalign(0.0);
    let load_value = Label::new(Some("Membaca..."));
    load_value.add_css_class("detail-value");
    load_value.set_xalign(0.0);
    system_card.append(&load_heading);
    system_card.append(&load_value);

    let disk_card = GtkBox::new(Orientation::Vertical, 8);
    disk_card.add_css_class("panel-card");
    disk_card.set_hexpand(true);
    let disk_heading = Label::new(Some("Aktivitas disk sejak boot"));
    disk_heading.add_css_class("card-heading");
    disk_heading.set_xalign(0.0);
    let disk_value = Label::new(Some("Membaca..."));
    disk_value.add_css_class("detail-value");
    disk_value.set_xalign(0.0);
    disk_value.set_wrap(true);
    disk_card.append(&disk_heading);
    disk_card.append(&disk_value);
    details.append(&system_card);
    details.append(&disk_card);
    page.append(&details);

    let process_card = GtkBox::new(Orientation::Vertical, 8);
    process_card.add_css_class("panel-card");
    let process_heading = Label::new(Some("Proses dengan penggunaan RAM terbesar"));
    process_heading.add_css_class("card-heading");
    process_heading.set_xalign(0.0);
    let process_value = Label::new(Some("Mengumpulkan data proses..."));
    process_value.add_css_class("detail-value");
    process_value.set_xalign(0.0);
    process_value.set_selectable(true);
    process_value.set_wrap(false);
    process_value.set_margin_top(4);
    process_card.append(&process_heading);
    process_card.append(&process_value);
    page.append(&process_card);

    (
        page,
        PerformanceWidgets {
            cpu_value,
            cpu_bar,
            memory_value,
            memory_bar,
            swap_value,
            swap_bar,
            load_value,
            disk_value,
            process_value,
        },
    )
}

fn performance_metric(title: &str, value: &Label, progress: &gtk::ProgressBar) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 7);
    card.add_css_class("panel-card");
    let heading = Label::new(Some(title));
    heading.add_css_class("card-heading");
    heading.set_xalign(0.0);
    value.add_css_class("detail-value");
    value.set_xalign(0.0);
    card.append(&heading);
    card.append(value);
    card.append(progress);
    card
}

struct DashboardWidgets {
    root: GtkBox,
    cpu_value: Label,
    memory_value: Label,
    disk_value: Label,
}

fn dashboard_page() -> DashboardWidgets {
    let page = GtkBox::new(Orientation::Vertical, 22);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(8);
    page.set_margin_bottom(32);

    let heading = GtkBox::new(Orientation::Vertical, 5);
    let eyebrow = Label::new(Some("APINOS SYSTEM MANAGER"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let title = Label::new(Some("Ringkasan Sistem"));
    title.add_css_class("page-title");
    title.set_xalign(0.0);
    let subtitle = Label::new(Some(
        "Pantau kondisi komputer dan informasi sistem dari satu tempat.",
    ));
    subtitle.add_css_class("page-subtitle");
    subtitle.set_xalign(0.0);
    subtitle.set_wrap(true);
    heading.append(&eyebrow);
    heading.append(&title);
    heading.append(&subtitle);
    page.append(&heading);

    let data = system::snapshot();
    let cpu_value = Label::new(Some("Mengukur..."));
    let memory_value = Label::new(Some(&data.memory));
    let disk_value = Label::new(Some(&data.disk));

    let metrics = GtkBox::new(Orientation::Horizontal, 14);
    metrics.set_homogeneous(true);
    metrics.append(&metric_card(
        "CPU",
        &data.cpu_model,
        &cpu_value,
        &format!("{} logical core", data.cpu_cores),
    ));
    metrics.append(&metric_card(
        "Memori",
        "RAM terpakai",
        &memory_value,
        "Pemantauan langsung",
    ));
    metrics.append(&metric_card(
        "Penyimpanan",
        "Filesystem utama (/)",
        &disk_value,
        "Kapasitas terpakai",
    ));
    page.append(&metrics);

    let details = GtkBox::new(Orientation::Horizontal, 14);
    let system_card = GtkBox::new(Orientation::Vertical, 12);
    system_card.add_css_class("panel-card");
    system_card.set_hexpand(true);
    let system_heading = Label::new(Some("Informasi Perangkat"));
    system_heading.add_css_class("card-heading");
    system_heading.set_xalign(0.0);
    system_card.append(&system_heading);
    append_detail(&system_card, "Sistem operasi", &data.os_name);
    append_detail(&system_card, "Kernel Linux", &data.kernel);
    append_detail(&system_card, "Waktu aktif", &data.uptime);
    details.append(&system_card);

    let status_card = GtkBox::new(Orientation::Vertical, 12);
    status_card.add_css_class("panel-card");
    status_card.set_width_request(260);
    let status_heading = Label::new(Some("Status Aplikasi"));
    status_heading.add_css_class("card-heading");
    status_heading.set_xalign(0.0);
    status_card.append(&status_heading);
    let status = Label::new(Some("Dashboard aktif"));
    status.add_css_class("status-ok");
    status.set_xalign(0.0);
    status_card.append(&status);
    let note = Label::new(Some("Modul administrasi sistem akan diaktifkan bertahap setelah pemeriksaan keamanan dan integrasi selesai."));
    note.add_css_class("muted-copy");
    note.set_wrap(true);
    note.set_xalign(0.0);
    status_card.append(&note);
    details.append(&status_card);
    page.append(&details);

    DashboardWidgets {
        root: page,
        cpu_value,
        memory_value,
        disk_value,
    }
}

fn metric_card(title: &str, detail: &str, value: &Label, footer: &str) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 9);
    card.add_css_class("metric-card");
    card.set_hexpand(true);
    let heading = Label::new(Some(title));
    heading.add_css_class("metric-title");
    heading.set_xalign(0.0);
    let description = Label::new(Some(detail));
    description.add_css_class("metric-detail");
    description.set_xalign(0.0);
    description.set_wrap(true);
    value.add_css_class("metric-value");
    value.set_xalign(0.0);
    value.set_wrap(true);
    let foot = Label::new(Some(footer));
    foot.add_css_class("metric-footer");
    foot.set_xalign(0.0);
    foot.set_wrap(true);
    card.append(&heading);
    card.append(&description);
    card.append(value);
    card.append(&foot);
    card
}

fn append_detail(parent: &GtkBox, title: &str, value: &str) {
    let row = GtkBox::new(Orientation::Vertical, 3);
    let key = Label::new(Some(title));
    key.add_css_class("detail-key");
    key.set_xalign(0.0);
    let val = Label::new(Some(value));
    val.add_css_class("detail-value");
    val.set_xalign(0.0);
    val.set_wrap(true);
    row.append(&key);
    row.append(&val);
    parent.append(&row);
}

fn placeholder_page(title: &str, description: &str) -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 12);
    page.set_margin_start(30);
    page.set_margin_end(30);
    page.set_margin_top(18);
    page.set_margin_bottom(30);
    let eyebrow = Label::new(Some("MODUL APINOS SYSTEM MANAGER"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let heading = Label::new(Some(title));
    heading.add_css_class("page-title");
    heading.set_xalign(0.0);
    let detail = Label::new(Some(description));
    detail.add_css_class("page-subtitle");
    detail.set_xalign(0.0);
    detail.set_wrap(true);
    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("panel-card");
    card.set_margin_top(12);
    let status = Label::new(Some("Modul belum diaktifkan"));
    status.add_css_class("status-pending");
    status.set_xalign(0.0);
    let message = Label::new(Some("Modul ini masuk dalam rencana ApinOS 2.0. Fungsinya akan ditambahkan setelah implementasi, otorisasi, dan pengujian keamanan selesai."));
    message.add_css_class("muted-copy");
    message.set_xalign(0.0);
    message.set_wrap(true);
    card.append(&status);
    card.append(&message);
    page.append(&eyebrow);
    page.append(&heading);
    page.append(&detail);
    page.append(&card);
    page
}

fn add_nav_button(
    parent: &GtkBox,
    stack: &Stack,
    id: &'static str,
    icon: &str,
    title: &str,
    active: bool,
) {
    let button = Button::new();
    button.add_css_class("nav-button");
    if active {
        button.add_css_class("nav-button-active");
    }
    button.set_halign(gtk::Align::Fill);

    let row = GtkBox::new(Orientation::Horizontal, 12);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(18);
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    row.append(&image);
    row.append(&label);
    button.set_child(Some(&row));

    button.connect_clicked({
        let stack = stack.clone();
        move |_| {
            stack.set_visible_child_name(id);
        }
    });
    parent.append(&button);
}

fn nav_icon(id: &str) -> &'static str {
    match id {
        "hardware" => "computer-symbolic",
        "performance" => "utilities-system-monitor-symbolic",
        "services" => "preferences-system-services-symbolic",
        "network" => "network-wired-symbolic",
        "applications" => "applications-system-symbolic",
        "drivers" => "drive-harddisk-symbolic",
        "firewall" => "security-high-symbolic",
        "startup" => "system-run-symbolic",
        "storage" => "drive-harddisk-symbolic",
        "security" => "changes-prevent-symbolic",
        "maintenance" => "system-software-update-symbolic",
        "diagnostics" => "system-search-symbolic",
        "about" => "help-about-symbolic",
        _ => "applications-system-symbolic",
    }
}

fn install_css() {
    let css = gtk::CssProvider::new();
    css.load_from_data(r#"
        window { background: #f3f6f9; color: #172b3a; }
        .sidebar { background: #102a43; color: #ffffff; }
        .brand-title { color: #ffffff; font-size: 25px; font-weight: 750; }
        .brand-subtitle { color: #a9c0d2; font-size: 10px; letter-spacing: 2px; }
        .nav-section { color: #8fa9bd; font-size: 10px; font-weight: 700; letter-spacing: 1.3px; }
        .nav-button { color: #d7e3ec; background: transparent; border: 0; border-radius: 8px; padding: 10px 12px; font-size: 13px; text-align: left; }
        .nav-button:hover { color: #ffffff; background: #1c3d58; }
        .nav-button-active { color: #ffffff; background: #24516f; font-weight: 700; }
        .sidebar-footer { color: #8fa9bd; font-size: 11px; }
        .content-shell { background: #f3f6f9; }
        .topbar { border-bottom: 1px solid #e0e7ed; }
        .topbar-context { color: #718394; font-size: 10px; font-weight: 700; letter-spacing: 1.5px; }
        .eyebrow { color: #287a9b; font-size: 10px; font-weight: 750; letter-spacing: 1.4px; }
        .page-title { color: #172b3a; font-size: 27px; font-weight: 750; }
        .page-subtitle { color: #647789; font-size: 13px; }
        .metric-card, .panel-card { background: #ffffff; border: 1px solid #e2e9ef; border-radius: 12px; padding: 18px; }
        .metric-title { color: #526779; font-size: 12px; font-weight: 700; }
        .metric-detail, .metric-footer, .detail-key { color: #8293a1; font-size: 11px; }
        .metric-value { color: #173f59; font-size: 19px; font-weight: 750; }
        .card-heading { color: #203b50; font-size: 15px; font-weight: 700; }
        .detail-value { color: #29465b; font-size: 12px; }
        .status-ok { color: #18794e; font-size: 13px; font-weight: 700; }
        .status-pending { color: #9a6b17; font-size: 13px; font-weight: 700; }
        .muted-copy { color: #6f8190; font-size: 12px; }
        scrolledwindow { background: transparent; }
    "#);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
