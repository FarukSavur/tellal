//! Göz denetimi: gerçek bir önizleme yaptırıp pencerenin sayfalarını PNG olarak kaydeder.
//! `ekran klasör şarkı sözler [en boy]`
use adw::prelude::*;
use gtk::{gdk, glib};
use std::time::Duration;
use tellal::{is, pencere::Pencere, uygulama};

fn cek(w: &impl IsA<gtk::Widget>, yol: std::path::PathBuf) {
    let (en, boy) = (w.width(), w.height());
    let r = gtk::WidgetPaintable::new(Some(w));
    let s = gtk::Snapshot::new();
    r.snapshot(s.upcast_ref::<gdk::Snapshot>(), f64::from(en), f64::from(boy));
    let Some(d) = s.to_node() else { return eprintln!("boş: {}", yol.display()) };
    w.native().unwrap().renderer().unwrap().render_texture(d, None).save_to_png(yol).unwrap();
}

/// Koşula uyan ilk görünür düğme.
fn dugme(w: &gtk::Widget, uyar: &dyn Fn(&gtk::Button) -> bool) -> Option<gtk::Button> {
    if let Some(b) = w.downcast_ref::<gtk::Button>().filter(|b| b.is_mapped() && uyar(b)) {
        return Some(b.clone());
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        if let Some(b) = dugme(&x, uyar) {
            return Some(b);
        }
        c = x.next_sibling();
    }
    None
}

fn genislet(w: &gtk::Widget) {
    if let Some(e) = w.downcast_ref::<adw::ExpanderRow>() {
        e.set_expanded(true);
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        genislet(&x);
        c = x.next_sibling();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|a| a == "--is") {
        return is::calis();
    }
    let app = adw::Application::new(Some("io.tellal.Ekran"), gtk::gio::ApplicationFlags::NON_UNIQUE);
    app.connect_activate(move |app| {
        uygulama::bicimi_yukle();
        let p = Pencere::yeni(app);
        if a.len() > 4 {
            p.kok.set_default_size(a[3].parse().unwrap(), a[4].parse().unwrap());
        }
        p.kok.present();
        let a = a.clone();
        let app = app.clone();
        glib::spawn_future_local(async move {
            let bekle = |ms| glib::timeout_future(Duration::from_millis(ms));
            let k = std::path::PathBuf::from(&a[0]);
            let ad = |s: &str| k.join(format!("{s}.png"));
            bekle(900).await;
            cek(&p.kok, ad("e1"));
            p.yukle(&[a[1].clone().into(), a[2].clone().into()]);
            while p.dalga.ozet().is_none() {
                bekle(100).await;
            }
            p.en_iyiyi_sec(15.0);
            bekle(1800).await;
            cek(&p.kok, ad("e2"));
            // AYAR=1: açılan satırlar ve ayarlar penceresi.
            if std::env::var("AYAR").is_ok() {
                genislet(p.kok.upcast_ref());
                bekle(700).await;
                cek(&p.kok, ad("a1"));
                tellal::ayarlar::ac(&p.kok);
                bekle(900).await;
                cek(&p.kok, ad("a2"));
                return app.quit();
            }
            // SADECE=1: yalnız ilk sayfa (README görüntüsü).
            if std::env::var("SADECE").is_ok() {
                return app.quit();
            }
            p.onizle();
            bekle(2500).await;
            // VAZGEC=sn: iş sürerken vazgeçilir.
            if let Some(sn) = std::env::var("VAZGEC").ok().and_then(|s| s.parse::<u64>().ok()) {
                bekle(sn * 1000).await;
                cek(&p.kok, ad("v1"));
                dugme(p.kok.upcast_ref(), &|b| b.label().as_deref() == Some(tellal::dil::metin().vazgec)).unwrap().emit_clicked();
                bekle(2500).await;
                println!("sürüyor mu: {}, sayfa: {:?}", p.calisiyor(), p.yigin.visible_child_name());
                return app.quit();
            }
            cek(&p.kok, ad("e3"));
            let t = std::time::Instant::now();
            while p.yigin.visible_child_name().as_deref() == Some("calisma") {
                bekle(200).await;
            }
            println!("önizleme {:.0} sn", t.elapsed().as_secs_f32() + 2.5);
            bekle(3500).await;
            cek(&p.kok, ad("e4"));
            // KILIT=1: oynayan sahne kilitlenir, karıştırılır, sonra paylaşım paketi istenir.
            if std::env::var("KILIT").is_ok() {
                let m = tellal::dil::metin();
                let bas = |ad: &str| dugme(p.kok.upcast_ref(), &|b| b.label().as_deref() == Some(ad)).map(|b| b.emit_clicked()).is_some();
                let bitsin = async || {
                    bekle(1000).await;
                    while p.calisiyor() {
                        bekle(200).await;
                    }
                    bekle(2500).await;
                };
                println!("kilit {}", bas(m.kilitle));
                bekle(300).await;
                cek(&p.kok, ad("k1"));
                println!("karıştır {}", bas(m.karistir));
                bitsin().await;
                cek(&p.kok, ad("k2"));
                println!("paylaş {}", bas(m.paylas));
                bitsin().await;
                cek(&p.kok, ad("k3"));
                return app.quit();
            }
            p.sira_dugme.popup();
            bekle(900).await;
            cek(&p.sira_dugme.popover().unwrap(), ad("e5"));
            p.sira_dugme.popdown();
            p.duzeltmeyi_ac();
            bekle(2500).await;
            p.duzelt.sec(Some(5), true);
            bekle(500).await;
            cek(&p.kok, ad("e6"));
            // ARA=kedi: görsel araması; VIDEO=1: seçili biçimlerin asıl videoları.
            if let Ok(s) = std::env::var("ARA") {
                p.duzelt.ara.set_text(&s);
                p.duzelt.ara.emit_activate();
                bekle(6000).await;
                cek(&p.kok, ad("e7"));
                // Sonuçlardan biri seçilir, sayfadan dosya bırakılarak çıkılır; düzeltme kalmalıdır.
                if let Some(b) = dugme(p.duzelt.kok.upcast_ref(), &|b| b.has_css_class("tellal-kare")) {
                    b.emit_clicked();
                    let once = p.duzelt.taslak().map(|t| t.1);
                    p.yukle(&[a[2].clone().into()]);
                    p.duzeltmeyi_ac();
                    bekle(2500).await;
                    p.duzelt.sec(Some(5), true);
                    bekle(800).await;
                    cek(&p.kok, ad("e7b"));
                    println!("seçilen görsel: {:?}", once.and_then(|g| g.into_iter().find(|g| g.kelime == 5)));
                }
            }
            if std::env::var("VIDEO").is_ok() {
                let t = std::time::Instant::now();
                p.videoyu_yap(true);
                bekle(1500).await;
                while p.calisiyor() {
                    bekle(300).await;
                }
                println!("videolar {:.0} sn", t.elapsed().as_secs_f32());
                bekle(1500).await;
                cek(&p.kok, ad("e8"));
                p.sira_dugme.popup();
                bekle(900).await;
                cek(&p.sira_dugme.popover().unwrap(), ad("e9"));
            }
            app.quit();
        });
    });
    app.run_with_args::<&str>(&[]);
}
