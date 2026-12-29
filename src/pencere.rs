//! Tek pencere: hazırlık, çalışma ve sonuç sayfaları.

use crate::ayar::Ayar;
use crate::dil::metin;
use crate::anahtar::Anahtarlar;
use crate::is::{Haber, Istek, Surmekte};
use crate::kayit::{self, Kalite};
use crate::proje::Adim;
use crate::sahne::{Baslik, Bicim};
use crate::uygulama::KIMLIK;
use crate::{ses, soz};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

pub struct Pencere {
    pub kok: adw::ApplicationWindow,
    pub yigin: gtk::Stack,
    bildiri: adw::ToastOverlay,
    sarki_dugme: gtk::Button,
    sarki_ad: gtk::Label,
    sarki_alt: gtk::Label,
    ad: adw::EntryRow,
    sanatci: adw::EntryRow,
    pub sozler: gtk::TextView,
    yatay: gtk::ToggleButton,
    kalite: adw::ComboRow,
    hiz: adw::SwitchRow,
    yap: gtk::Button,
    adim: gtk::Label,
    yuzde: gtk::Label,
    cubuk: gtk::ProgressBar,
    kalan: gtk::Label,
    video: gtk::Video,
    video_cerceve: gtk::AspectFrame,
    kuskulu: gtk::Label,
    hata: adw::StatusPage,
    sarki: RefCell<Option<PathBuf>>,
    istek: RefCell<Option<Istek>>,
    is: RefCell<Option<Surmekte>>,
    /// Vazgeçilen işin geç gelen haberleri bununla ayrılır.
    is_no: Cell<u64>,
    /// Anahtarlar okunurken süreç daha yoktur ama iş başlamıştır.
    calisiyor: Cell<bool>,
    uyanik: Cell<u32>,
    sonuc: RefCell<Option<PathBuf>>,
}

thread_local! {
    static ACIK: RefCell<Option<Rc<Pencere>>> = const { RefCell::new(None) };
}

fn kutu(yon: gtk::Orientation, ara: i32) -> gtk::Box {
    gtk::Box::new(yon, ara)
}

fn etiket(yazi: &str, siniflar: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(yazi).css_classes(siniflar.to_vec()).wrap(true).build()
}

/// Biçim düğmesi: ekranın oranını gösteren küçük çerçeve ve adı.
fn oran_dugmesi(ad: &str, en: i32, boy: i32) -> gtk::ToggleButton {
    let c = gtk::Box::builder().width_request(en).height_request(boy).css_classes(["tellal-oran"]).build();
    c.set_halign(gtk::Align::Center);
    c.set_valign(gtk::Align::Center);
    let yer = gtk::CenterBox::builder().height_request(40).center_widget(&c).build();
    let k = kutu(gtk::Orientation::Vertical, 6);
    k.set_margin_top(8);
    k.set_margin_bottom(6);
    k.append(&yer);
    k.append(&gtk::Label::new(Some(ad)));
    gtk::ToggleButton::builder().child(&k).hexpand(true).build()
}

fn metin_mi(y: &Path) -> bool {
    y.extension().is_some_and(|u| ["txt", "lrc", "md"].iter().any(|t| u.eq_ignore_ascii_case(t)))
}

/// Kalan süre: bu adımda geçen süreden; başta ve kısa adımda bilinmez.
fn kalan_sn(gecen: f32, oran: f32) -> Option<u64> {
    (oran > 0.03 && gecen > 4.0).then(|| (gecen / oran * (1.0 - oran)) as u64)
}

impl Pencere {
    /// Pencereyi açar ya da öne getirir, verilen dosyaları yükler.
    pub fn ac(app: &adw::Application, dosyalar: Vec<PathBuf>) {
        let var = ACIK.with_borrow(Clone::clone);
        let p = var.unwrap_or_else(|| {
            let p = Self::yeni(app);
            ACIK.set(Some(p.clone()));
            p
        });
        p.kok.present();
        p.yukle(&dosyalar);
    }

    pub fn yeni(app: &adw::Application) -> Rc<Self> {
        let m = metin();
        let ayar = Ayar::oku();
        use gtk::Orientation::{Horizontal, Vertical};

        // Hazırlık sayfası: solda sözler, sağda şarkı ve seçenekler.
        let sozler = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .left_margin(16)
            .right_margin(16)
            .top_margin(14)
            .bottom_margin(14)
            .pixels_above_lines(2)
            .pixels_below_lines(2)
            .build();
        let ipucu = gtk::Label::builder()
            .label(m.sozler_ipucu)
            .css_classes(["tellal-ipucu"])
            .wrap(true)
            .xalign(0.0)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Start)
            .margin_start(17)
            .margin_end(16)
            .margin_top(16)
            .can_target(false)
            .build();
        let kaydir = gtk::ScrolledWindow::builder()
            .child(&sozler)
            .hexpand(true)
            .vexpand(true)
            .css_classes(["card", "tellal-sozler"])
            .overflow(gtk::Overflow::Hidden)
            .build();
        let ust = gtk::Overlay::builder().child(&kaydir).build();
        ust.add_overlay(&ipucu);
        let dosyadan = gtk::Button::builder().label(m.dosyadan).css_classes(["flat"]).build();
        let soz_baslik = gtk::CenterBox::new();
        soz_baslik.set_start_widget(Some(&etiket(m.sozler, &["heading"])));
        soz_baslik.set_end_widget(Some(&dosyadan));
        let sol = kutu(Vertical, 8);
        sol.append(&soz_baslik);
        sol.append(&ust);

        let sarki_ad = etiket(m.sarki_sec, &["title-4"]);
        let sarki_alt = etiket(m.sarki_ipucu, &["dim-label", "caption"]);
        for e in [&sarki_ad, &sarki_alt] {
            e.set_justify(gtk::Justification::Center);
            e.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            e.set_max_width_chars(26);
        }
        let ic = kutu(Vertical, 4);
        ic.append(&gtk::Image::builder().icon_name("folder-music-symbolic").pixel_size(32).margin_bottom(6).build());
        ic.append(&sarki_ad);
        ic.append(&sarki_alt);
        let sarki_dugme =
            gtk::Button::builder().child(&ic).css_classes(["flat", "tellal-birakma"]).build();

        let ad = adw::EntryRow::builder().title(m.sarki_adi).build();
        let sanatci = adw::EntryRow::builder().title(m.sanatci).build();
        let liste = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();
        liste.append(&ad);
        liste.append(&sanatci);

        let yatay = oran_dugmesi(m.yatay, 56, 32);
        let dikey = oran_dugmesi(m.dikey, 22, 38);
        dikey.set_group(Some(&yatay));
        if ayar.bicim == Bicim::Dikey { &dikey } else { &yatay }.set_active(true);
        let bicimler = kutu(Horizontal, 0);
        bicimler.add_css_class("linked");
        bicimler.append(&yatay);
        bicimler.append(&dikey);
        let kalite = adw::ComboRow::builder()
            .title(m.kalite)
            .model(&gtk::StringList::new(&[m.k4, m.k1080]))
            .selected(u32::from(ayar.kalite == Kalite::K1080))
            .build();
        let kalite_liste = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();
        kalite_liste.append(&kalite);
        let hiz = adw::SwitchRow::builder().title(m.hiz).subtitle(m.hiz_acik).active(ayar.hiz).build();
        kalite_liste.append(&hiz);
        let yap = gtk::Button::builder()
            .label(m.yap)
            .css_classes(["suggested-action", "pill"])
            .sensitive(false)
            .build();
        let sag = kutu(Vertical, 16);
        sag.set_width_request(310);
        sag.append(&sarki_dugme);
        sag.append(&liste);
        sag.append(&bicimler);
        sag.append(&kalite_liste);
        let bosluk = gtk::Box::builder().vexpand(true).build();
        sag.append(&bosluk);
        sag.append(&yap);
        let sag_kaydir = gtk::ScrolledWindow::builder()
            .child(&sag)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(true)
            .build();
        sag_kaydir.set_hexpand(false);
        let hazirlik = kutu(Horizontal, 22);
        for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_bottom] {
            f(hazirlik.upcast_ref(), 22);
        }
        hazirlik.append(&sol);
        hazirlik.append(&sag_kaydir);

        // Çalışma sayfası.
        let adim = etiket("", &["title-2"]);
        let yuzde = etiket("%0", &["tellal-yuzde", "numeric"]);
        let cubuk = gtk::ProgressBar::builder().width_request(380).build();
        let kalan = etiket("", &["dim-label"]);
        let vazgec = gtk::Button::builder()
            .label(m.vazgec)
            .css_classes(["pill"])
            .halign(gtk::Align::Center)
            .margin_top(18)
            .build();
        let calisma = kutu(Vertical, 14);
        calisma.set_valign(gtk::Align::Center);
        calisma.set_halign(gtk::Align::Center);
        calisma.append(&yuzde);
        calisma.append(&adim);
        calisma.append(&cubuk);
        calisma.append(&kalan);
        calisma.append(&vazgec);

        // Sonuç sayfası.
        let video = gtk::Video::builder()
            .autoplay(true)
            .css_classes(["tellal-video"])
            .overflow(gtk::Overflow::Hidden)
            .build();
        let video_cerceve = gtk::AspectFrame::builder()
            .ratio(16.0 / 9.0)
            .obey_child(false)
            .vexpand(true)
            .hexpand(true)
            .child(&video)
            .build();
        let kuskulu = etiket("", &["dim-label"]);
        let karistir = gtk::Button::builder().label(m.karistir).tooltip_text(m.karistir_ipucu).css_classes(["pill"]).build();
        let klasoru_ac = gtk::Button::builder().label(m.klasoru_ac).css_classes(["pill"]).build();
        let yeni = gtk::Button::builder().label(m.yeni).css_classes(["pill", "suggested-action"]).build();
        let dugmeler = kutu(Horizontal, 12);
        dugmeler.set_halign(gtk::Align::Center);
        for d in [&karistir, &klasoru_ac, &yeni] {
            dugmeler.append(d);
        }
        let bitti = kutu(Vertical, 14);
        for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_bottom] {
            f(bitti.upcast_ref(), 22);
        }
        bitti.append(&etiket(m.hazir, &["title-2"]));
        bitti.append(&video_cerceve);
        bitti.append(&kuskulu);
        bitti.append(&dugmeler);

        let geri = gtk::Button::builder().label(m.geri).css_classes(["pill"]).halign(gtk::Align::Center).build();
        let hata = adw::StatusPage::builder()
            .icon_name("dialog-warning-symbolic")
            .title(m.olmadi)
            .child(&geri)
            .build();

        let yigin = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .vexpand(true)
            .build();
        yigin.add_named(&hazirlik, Some("hazirlik"));
        yigin.add_named(&calisma, Some("calisma"));
        yigin.add_named(&bitti, Some("bitti"));
        yigin.add_named(&hata, Some("hata"));
        let bildiri = adw::ToastOverlay::new();
        bildiri.set_child(Some(&yigin));

        let ust_cubuk = adw::HeaderBar::new();
        let videolar = gtk::Button::builder()
            .icon_name("folder-videos-symbolic")
            .tooltip_text(m.videolar)
            .build();
        ust_cubuk.pack_end(&videolar);
        let ayarlar = gtk::Button::builder().icon_name("emblem-system-symbolic").tooltip_text(m.ayarlar).build();
        ust_cubuk.pack_end(&ayarlar);
        let govde = adw::ToolbarView::new();
        govde.add_top_bar(&ust_cubuk);
        govde.set_content(Some(&bildiri));
        let kok = adw::ApplicationWindow::builder()
            .application(app)
            .title("Tellal")
            .default_width(900)
            .default_height(680)
            .width_request(720)
            .height_request(480)
            .content(&govde)
            .build();

        let p = Rc::new(Self {
            kok,
            yigin,
            bildiri,
            sarki_dugme,
            sarki_ad,
            sarki_alt,
            ad,
            sanatci,
            sozler,
            yatay,
            kalite,
            hiz,
            yap,
            adim,
            yuzde,
            cubuk,
            kalan,
            video,
            video_cerceve,
            kuskulu,
            hata,
            sarki: RefCell::default(),
            istek: RefCell::default(),
            is: RefCell::default(),
            is_no: Cell::default(),
            calisiyor: Cell::default(),
            uyanik: Cell::default(),
            sonuc: RefCell::default(),
        });

        let bagla = |d: &gtk::Button, f: fn(&Rc<Self>)| {
            let z = Rc::downgrade(&p);
            d.connect_clicked(move |_| {
                if let Some(p) = z.upgrade() {
                    f(&p);
                }
            });
        };
        bagla(&p.sarki_dugme, |p| p.dosya_sec(false));
        bagla(&dosyadan, |p| p.dosya_sec(true));
        bagla(&p.yap, |p| p.baslat(None));
        bagla(&vazgec, |p| {
            p.durdur();
            p.sayfa("hazirlik");
        });
        bagla(&karistir, |p| {
            let i = p.istek.borrow().clone();
            p.baslat(i);
        });
        bagla(&klasoru_ac, |p| p.klasoru_ac());
        bagla(&videolar, |p| {
            p.sonuc.replace(None);
            p.klasoru_ac();
        });
        bagla(&ayarlar, |p| crate::ayarlar::ac(&p.kok));
        bagla(&yeni, |p| p.sayfa("hazirlik"));
        bagla(&geri, |p| p.sayfa("hazirlik"));

        let z = Rc::downgrade(&p);
        p.sozler.buffer().connect_changed(move |b| {
            ipucu.set_visible(b.char_count() == 0);
            if let Some(p) = z.upgrade() {
                p.tazele();
            }
        });
        let z = Rc::downgrade(&p);
        p.sozler.buffer().connect_paste_done(move |_, _| {
            if let Some(p) = z.upgrade() {
                p.sozleri_ayikla();
            }
        });
        let birakma = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let (z, k) = (Rc::downgrade(&p), p.kok.downgrade());
        birakma.connect_drop(move |_, deger, _, _| {
            if let Some(k) = k.upgrade() {
                k.remove_css_class("tellal-uzerinde");
            }
            let (Some(p), Ok(l)) = (z.upgrade(), deger.get::<gdk::FileList>()) else { return false };
            let d: Vec<_> = l.files().iter().filter_map(|d| d.path()).collect();
            p.yukle(&d);
            !d.is_empty()
        });
        let k = p.kok.downgrade();
        birakma.connect_enter(move |_, _, _| {
            if let Some(k) = k.upgrade() {
                k.add_css_class("tellal-uzerinde");
            }
            gdk::DragAction::COPY
        });
        let k = p.kok.downgrade();
        birakma.connect_leave(move |_| {
            if let Some(k) = k.upgrade() {
                k.remove_css_class("tellal-uzerinde");
            }
        });
        // Yazı alanı bırakılan dosyayı kendi almasın diye önce pencere bakar.
        birakma.set_propagation_phase(gtk::PropagationPhase::Capture);
        p.kok.add_controller(birakma);
        let z = Rc::downgrade(&p);
        p.kok.connect_close_request(move |_| {
            let Some(p) = z.upgrade() else { return glib::Propagation::Proceed };
            if !p.calisiyor.get() {
                ACIK.take();
                return glib::Propagation::Proceed;
            }
            p.kapanis_sor();
            glib::Propagation::Stop
        });
        p
    }

    fn sayfa(&self, ad: &str) {
        if ad != "bitti" {
            self.video.set_file(None::<&gio::File>);
        }
        self.yigin.set_visible_child_name(ad);
    }

    fn soz_metni(&self) -> String {
        let b = self.sozler.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    }

    fn sozleri_koy(&self, s: &str) {
        self.sozler.buffer().set_text(s);
        self.sozleri_ayikla();
    }

    /// Bölüm adlarını ve tekrar yazılarını kutudan temizler; geri alınabilir.
    pub fn sozleri_ayikla(&self) {
        let eski = self.soz_metni();
        let yeni = soz::ayikla(&eski);
        let ayni = |a: &str, b: &str| a.split_whitespace().eq(b.split_whitespace());
        // Her şey silinecekse ya da yalnız boşluk değişecekse dokunulmaz.
        if yeni.is_empty() || ayni(&eski, &yeni) {
            return;
        }
        let b = self.sozler.buffer();
        b.begin_user_action();
        b.delete(&mut b.start_iter(), &mut b.end_iter());
        b.insert(&mut b.start_iter(), &yeni);
        b.end_user_action();
        let t = adw::Toast::builder().title(metin().ayiklandi).button_label(metin().geri_al).build();
        t.connect_button_clicked(move |_| b.undo());
        self.bildiri.add_toast(t);
    }

    fn tazele(&self) {
        let hazir = self.sarki.borrow().is_some() && !soz::coz(&self.soz_metni()).is_empty();
        self.yap.set_sensitive(hazir);
    }

    /// Ses dosyası şarkı, metin dosyası söz olur.
    pub fn yukle(&self, dosyalar: &[PathBuf]) {
        // İş sürerken bırakılan dosya hazırlığı bozmaz.
        if self.calisiyor.get() || dosyalar.is_empty() {
            return;
        }
        self.sayfa("hazirlik");
        for y in dosyalar {
            if metin_mi(y) {
                match std::fs::read(y) {
                    Ok(v) => self.sozleri_koy(&soz::yazi(&v)),
                    Err(_) => self.bildiri.add_toast(adw::Toast::new(metin().okunamadi)),
                }
                continue;
            }
            let b = ses::baslik(y);
            self.sarki_ad.set_label(&y.file_name().unwrap_or_default().to_string_lossy());
            self.sarki_alt.set_label(metin().sarki_degistir);
            self.sarki_dugme.add_css_class("dolu");
            self.ad.set_text(&b.ad);
            self.sanatci.set_text(&b.sanatci);
            self.sarki.replace(Some(y.clone()));
            if self.sozler.buffer().char_count() == 0
                && let Some(s) = ses::hazir_sozler(y)
            {
                self.sozleri_koy(&s);
            }
        }
        self.tazele();
    }

    fn dosya_sec(self: &Rc<Self>, soz: bool) {
        let m = metin();
        let s = gtk::FileFilter::new();
        s.set_name(Some(if soz { m.metin_dosyalari } else { m.ses_dosyalari }));
        if soz {
            s.add_mime_type("text/plain");
        } else {
            s.add_mime_type("audio/*");
        }
        let suz = gio::ListStore::new::<gtk::FileFilter>();
        suz.append(&s);
        let d = gtk::FileDialog::builder()
            .title(if soz { m.sozler } else { m.sarki_sec })
            .filters(&suz)
            .modal(true)
            .build();
        let z = Rc::downgrade(self);
        d.open(Some(&self.kok), gio::Cancellable::NONE, move |c| {
            if let (Some(p), Some(y)) = (z.upgrade(), c.ok().and_then(|d| d.path())) {
                p.yukle(&[y]);
            }
        });
    }

    fn klasoru_ac(&self) {
        let sonuc = self.sonuc.borrow().clone();
        let yol = sonuc.clone().unwrap_or_else(kayit::klasor);
        if sonuc.is_none() {
            let _ = std::fs::create_dir_all(&yol);
        }
        let a = gtk::FileLauncher::new(Some(&gio::File::for_path(yol)));
        if sonuc.is_some() {
            a.open_containing_folder(Some(&self.kok), gio::Cancellable::NONE, |_| ());
        } else {
            a.launch(Some(&self.kok), gio::Cancellable::NONE, |_| ());
        }
    }

    fn ekrandaki_istek(&self) -> Option<Istek> {
        let sarki = self.sarki.borrow().clone()?;
        Some(Istek {
            sarki,
            sozler: self.soz_metni(),
            baslik: Baslik { ad: self.ad.text().trim().into(), sanatci: self.sanatci.text().trim().into() },
            bicim: if self.yatay.is_active() { Bicim::Yatay } else { Bicim::Dikey },
            kalite: if self.kalite.selected() == 1 { Kalite::K1080 } else { Kalite::K4 },
            tohum: 0,
            klasor: kayit::klasor(),
            aralik: None,
            anahtarlar: Default::default(),
            hiz: self.hiz.is_active(),
        })
    }

    /// İşi başlatır. Eski istek verilirse yalnız sahneler değişir.
    fn baslat(self: &Rc<Self>, eski: Option<Istek>) {
        let Some(mut i) = eski.or_else(|| self.ekrandaki_istek()) else { return };
        i.tohum = u64::from(glib::random_int()) + 1;
        Ayar { bicim: i.bicim, kalite: i.kalite, hiz: i.hiz }.yaz();
        self.durdur();
        self.calisiyor.set(true);
        self.istek.replace(Some(i.clone()));
        self.sonuc.replace(None);
        self.haber(&Haber::Ilerleme(Adim::Ayirma, 0.0), Instant::now());
        self.sayfa("calisma");
        let no = self.is_no.get();
        if let Some(app) = self.kok.application() {
            let neden = gtk::ApplicationInhibitFlags::SUSPEND;
            self.uyanik.set(app.inhibit(Some(&self.kok), neden, Some("Tellal")));
        }
        let (ver, al) = async_channel::unbounded();
        let program = std::env::current_exe().unwrap_or_else(|_| "tellal".into());
        let z = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            // Anahtarlar ekranda ve saklanan istekte tutulmaz, işe başlarken okunur.
            i.anahtarlar = Anahtarlar::oku().await;
            {
                let Some(p) = z.upgrade().filter(|p| p.is_no.get() == no) else { return };
                p.is.replace(Some(Surmekte::baslat(&program, i, move |h| drop(ver.send_blocking(h)))));
            }
            let (mut adim, mut bas) = (None, Instant::now());
            while let Ok(h) = al.recv().await {
                let Some(p) = z.upgrade().filter(|p| p.is_no.get() == no) else { return };
                if let Haber::Ilerleme(a, _) = &h
                    && adim != Some(*a)
                {
                    (adim, bas) = (Some(*a), Instant::now());
                }
                p.haber(&h, bas);
            }
        });
    }

    /// Süren iş varsa durdurur, bilgisayarın uyumasına yeniden izin verir.
    fn durdur(&self) {
        self.is_no.set(self.is_no.get() + 1);
        self.calisiyor.set(false);
        self.is.replace(None);
        if let (Some(app), u @ 1..) = (self.kok.application(), self.uyanik.replace(0)) {
            app.uninhibit(u);
        }
    }

    pub fn haber(&self, h: &Haber, adim_basi: Instant) {
        let m = metin();
        match h {
            Haber::Ilerleme(a, o) => {
                self.adim.set_label(match a {
                    Adim::Model => m.adim_model,
                    Adim::Ayirma => m.adim_ayirma,
                    Adim::Hizalama => m.adim_hizalama,
                    Adim::Saglama => m.adim_saglama,
                    Adim::Gorsel => m.adim_gorsel,
                    Adim::Kayit => m.adim_kayit,
                });
                self.yuzde.set_label(&format!("%{:.0}", o * 100.0));
                self.cubuk.set_fraction(f64::from(o.clamp(0.0, 1.0)));
                let k = kalan_sn(adim_basi.elapsed().as_secs_f32(), *o);
                self.kalan.set_label(&k.map(m.kalan).unwrap_or_default());
            }
            Haber::Bitti { video, kuskulu, toplam, pixabay, uyari } => {
                self.durdur();
                let bicim = self.istek.borrow().as_ref().map(|i| i.bicim);
                self.video_cerceve.set_ratio(if bicim == Some(Bicim::Dikey) { 9.0 / 16.0 } else { 16.0 / 9.0 });
                let notlar: Vec<String> = [
                    (*kuskulu > 0).then(|| (m.kuskulu)(*kuskulu, *toplam)),
                    uyari.clone(),
                    pixabay.then(|| m.kaynak.to_string()),
                ]
                .into_iter()
                .flatten()
                .collect();
                self.kuskulu.set_visible(!notlar.is_empty());
                self.kuskulu.set_label(&notlar.join("\n"));
                self.sonuc.replace(Some(video.clone()));
                self.sayfa("bitti");
                self.video.set_file(Some(&gio::File::for_path(video)));
                self.bildir(m.hazir);
            }
            Haber::Hata(ileti) => {
                self.durdur();
                self.hata.set_description(Some(&glib::markup_escape_text(ileti)));
                self.sayfa("hata");
                self.bildir(m.olmadi);
            }
        }
    }

    /// Pencere önde değilse sonucu bildirimle duyurur.
    fn bildir(&self, yazi: &str) {
        if let (false, Some(app)) = (self.kok.is_active(), self.kok.application()) {
            let b = gio::Notification::new(yazi);
            if let Some(i) = &*self.istek.borrow() {
                b.set_body(Some(&i.baslik.ad));
            }
            app.send_notification(Some(KIMLIK), &b);
        }
    }

    fn kapanis_sor(self: &Rc<Self>) {
        let m = metin();
        let d = adw::AlertDialog::new(Some(m.kapansin_mi), Some(m.kapansin_acik));
        d.add_responses(&[("surdur", m.surdur), ("kapat", m.kapat)]);
        d.set_response_appearance("kapat", adw::ResponseAppearance::Destructive);
        d.set_close_response("surdur");
        let z = Rc::downgrade(self);
        d.connect_response(Some("kapat"), move |_, _| {
            if let Some(p) = z.upgrade() {
                // Süreç kapanana dek bekler; yarım video silinmiş olur.
                p.durdur();
                p.kok.close();
            }
        });
        d.present(Some(&self.kok));
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dosya_turu_ve_kalan_sure() {
        assert!(metin_mi(Path::new("a/B.TXT")) && !metin_mi(Path::new("a.mp3")) && !metin_mi(Path::new("a")));
        assert_eq!(kalan_sn(10.0, 0.5), Some(10));
        assert_eq!((kalan_sn(1.0, 0.5), kalan_sn(10.0, 0.0)), (None, None));
    }
}
