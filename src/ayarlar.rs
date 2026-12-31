//! Ayarlar penceresi: marka ve hizmet anahtarları.

use crate::dil::metin;
use crate::anahtar::{self, Hizmet};
use crate::sahne::Marka;
use crate::{marka, pixabay::Pixabay, yonetmen};
use adw::prelude::*;
use gtk::{gio, glib};

fn durum_yaz((satir, resim): &(adw::ActionRow, gtk::Image), yazi: &str, simge: &str) {
    satir.set_title(&glib::markup_escape_text(yazi));
    resim.set_icon_name(Some(simge));
}

/// Bir hizmetin anahtar kutusu ve durum satırı.
fn bolum(h: Hizmet, baslik: &str, aciklama: &str, kutu_adi: &str) -> adw::PreferencesGroup {
    let m = metin();
    let kutu = adw::PasswordEntryRow::builder().title(kutu_adi).show_apply_button(true).build();
    let sil = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text(m.anahtar_sil)
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    let durum = adw::ActionRow::builder().title(m.anahtar_bakiliyor).build();
    durum.add_suffix(&sil);
    let resim = gtk::Image::new();
    durum.add_prefix(&resim);
    let grup = adw::PreferencesGroup::builder().title(baslik).description(aciklama).build();
    grup.add(&kutu);
    grup.add(&durum);
    let durum = (durum, resim);

    let goster = {
        let (durum, sil) = (durum.clone(), sil.clone());
        move |var: bool| {
            sil.set_visible(var);
            if var {
                durum_yaz(&durum, m.anahtar_var, "object-select-symbolic");
            } else {
                durum_yaz(&durum, m.anahtar_yok, "dialog-information-symbolic");
            }
        }
    };
    let g = goster.clone();
    glib::spawn_future_local(async move { g(anahtar::oku(h).await.is_some()) });

    let g = goster.clone();
    kutu.connect_apply(move |k| {
        let a = k.text().trim().to_string();
        if a.is_empty() {
            return;
        }
        let (k, g, durum) = (k.clone(), g.clone(), durum.clone());
        k.set_sensitive(false);
        durum_yaz(&durum, m.anahtar_deneniyor, "content-loading-symbolic");
        glib::spawn_future_local(async move {
            let denenen = a.clone();
            let sonuc = gio::spawn_blocking(move || match h {
                Hizmet::Pixabay => Pixabay::yeni(&denenen)?.sina(),
                Hizmet::Claude => yonetmen::sina(&denenen),
            })
            .await;
            k.set_sensitive(true);
            match sonuc {
                Ok(Ok(())) => match anahtar::yaz(h, &a).await {
                    Ok(()) => {
                        k.set_text("");
                        g(true);
                    }
                    Err(_) => durum_yaz(&durum, m.anahtarlik_yok, "dialog-warning-symbolic"),
                },
                Ok(Err(e)) => durum_yaz(&durum, &e.to_string(), "dialog-warning-symbolic"),
                Err(_) => durum_yaz(&durum, m.olmadi, "dialog-warning-symbolic"),
            }
        });
    });
    sil.connect_clicked(move |_| {
        let g = goster.clone();
        glib::spawn_future_local(async move {
            let _ = anahtar::sil(h).await;
            g(anahtar::oku(h).await.is_some());
        });
    });
    grup
}

/// Her videoya konan hesap bilgisi; yazıldıkça saklanır.
fn marka_bolumu() -> adw::PreferencesGroup {
    let m = metin();
    let simdi = marka::oku();
    let kutu = |ad: &str, deger: &str| adw::EntryRow::builder().title(ad).text(deger).build();
    let l = [kutu(m.marka_hesap, &simdi.hesap), kutu(m.marka_kisa, &simdi.kisa), kutu(m.marka_etiket, &simdi.etiketler)];
    let grup = adw::PreferencesGroup::builder().title(m.marka).description(m.marka_acik).build();
    for k in &l {
        grup.add(k);
        let hepsi = l.each_ref().map(|k| k.downgrade());
        k.connect_changed(move |_| {
            let [Some(hesap), Some(kisa), Some(etiketler)] = hepsi.each_ref().map(|k| k.upgrade().map(|k| k.text().trim().to_string())) else { return };
            marka::yaz(&Marka { hesap, kisa, etiketler });
        });
    }
    grup
}

pub fn ac(ust: &impl IsA<gtk::Widget>) {
    let m = metin();
    let kutu = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(24).build();
    kutu.set_margin_top(12);
    kutu.set_margin_bottom(24);
    kutu.set_margin_start(18);
    kutu.set_margin_end(18);
    kutu.append(&marka_bolumu());
    kutu.append(&bolum(Hizmet::Pixabay, "Pixabay", m.pixabay_acik, m.pixabay_anahtar));
    kutu.append(&bolum(Hizmet::Claude, "Claude", m.claude_acik, m.claude_anahtar));
    let sayfa = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&kutu)
        .build();
    let govde = adw::ToolbarView::new();
    govde.add_top_bar(&adw::HeaderBar::new());
    govde.set_content(Some(&sayfa));
    let d = adw::Dialog::builder().title(m.ayarlar).content_width(480).child(&govde).build();
    d.present(Some(ust));
}
