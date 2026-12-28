//! Göz denetimi: pencerenin sayfalarını PNG olarak kaydeder. `ekran klasör şarkı sözler video`
use adw::prelude::*;
use gtk::{gdk, glib};
use std::time::{Duration, Instant};
use tellal::{is::Haber, pencere::Pencere, proje::Adim, uygulama};

fn cek(p: &Pencere, yol: std::path::PathBuf) {
    let (en, boy) = (p.kok.width(), p.kok.height());
    let r = gtk::WidgetPaintable::new(Some(&p.kok));
    let s = gtk::Snapshot::new();
    r.snapshot(s.upcast_ref::<gdk::Snapshot>(), f64::from(en), f64::from(boy));
    let t = p.kok.renderer().unwrap().render_texture(s.to_node().unwrap(), None);
    t.save_to_png(yol).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let app = adw::Application::new(Some("io.tellal.Ekran"), gtk::gio::ApplicationFlags::NON_UNIQUE);
    app.connect_activate(move |app| {
        uygulama::bicimi_yukle();
        let p = Pencere::yeni(app);
        p.kok.present();
        let a = a.clone();
        let app = app.clone();
        glib::spawn_future_local(async move {
            let bekle = || glib::timeout_future(Duration::from_millis(900));
            let k = std::path::PathBuf::from(&a[0]);
            bekle().await;
            cek(&p, k.join("e1.png"));
            p.yukle(&[a[1].clone().into(), a[2].clone().into()]);
            bekle().await;
            cek(&p, k.join("e2.png"));
            p.yigin.set_visible_child_name("calisma");
            p.haber(&Haber::Ilerleme(Adim::Kayit, 0.42), Instant::now() - Duration::from_secs(100));
            bekle().await;
            cek(&p, k.join("e3.png"));
            p.haber(&Haber::Bitti { video: a[3].clone().into(), kuskulu: 12, toplam: 319, pixabay: true, uyari: None }, Instant::now());
            glib::timeout_future(Duration::from_secs(4)).await;
            cek(&p, k.join("e4.png"));
            p.haber(&Haber::Hata("Bu dosyada okunabilir ses yok.".into()), Instant::now());
            bekle().await;
            cek(&p, k.join("e5.png"));
            app.quit();
        });
    });
    app.run_with_args::<&str>(&[]);
}
