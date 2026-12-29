//! Uygulamanın açılışı.

use crate::pencere::Pencere;
use adw::prelude::*;
use gtk::{gdk, gio, glib};

pub const KIMLIK: &str = "io.tellal.Tellal";

pub fn bicimi_yukle() {
    let b = gtk::CssProvider::new();
    b.load_from_string(include_str!("bicim.css"));
    if let Some(e) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&e, &b, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

pub fn calistir() -> glib::ExitCode {
    let app = adw::Application::new(Some(KIMLIK), gio::ApplicationFlags::HANDLES_OPEN);
    app.connect_startup(|_| {
        gtk::Window::set_default_icon_name(KIMLIK);
        bicimi_yukle();
        crate::kayit::yarimlari_sil(&crate::kayit::klasor());
        crate::kayit::yarimlari_sil(&crate::kayit::onizleme_klasoru());
        crate::kayit::artiklari_sil(&crate::modeller::onbellek());
    });
    app.connect_activate(|app| Pencere::ac(app, Vec::new()));
    app.connect_open(|app, dosyalar, _| {
        Pencere::ac(app, dosyalar.iter().filter_map(|d| d.path()).collect());
    });
    app.run()
}
