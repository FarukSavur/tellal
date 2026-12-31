//! Tek pencere: hazırlık, çalışma, sonuç ve düzeltme sayfaları; yapılacak videoların sırası.

use crate::anahtar::Anahtarlar;
use crate::ayar::Ayar;
use crate::calar::{self, Calar};
use crate::dalga::Dalga;
use crate::dil::metin;
use crate::duzelt::Duzelt;
use crate::is::{Cozum, Haber, Istek, Surmekte};
use crate::kayit::{self, Kalite};
use crate::gorseller::Degisim;
use crate::proje::{Adim, Zamanli};
use crate::sahne::perde::{Acilis, Kapanis};
use crate::sahne::{Baslik, Bicim, Kilitler, SahneYeri, Tarz};
use crate::uygulama::KIMLIK;
use crate::{bolum, marka, paket, ses, soz};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Instant;

/// Bitmiş bir video.
#[derive(Clone)]
struct Sonuc {
    video: PathBuf,
    cozum: Cozum,
    notlar: String,
}

enum Durum {
    Bekliyor,
    Suruyor,
    Bitti(Sonuc),
    Olmadi(String),
}

/// Sıradaki bir video.
struct Is {
    no: u64,
    istek: Istek,
    durum: Durum,
    /// Bir sonraki karıştırmada korunacak sahneler.
    kilitler: Kilitler,
}

/// Kullanıcının bir şarkı bölümünde yaptığı düzeltmeler; aynı bölüm yeniden yapılınca geri gelir.
struct Duzeltme {
    sarki: PathBuf,
    sozler: String,
    bolum: Option<(f32, f32)>,
    kelimeler: Option<Vec<Zamanli>>,
    ilk: Option<usize>,
    degisen: Vec<Degisim>,
    /// Düzeltilen videoda görsel ekleme açık mıydı?
    gorsel: bool,
}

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
    dikey: gtk::ToggleButton,
    tarz: adw::ComboRow,
    kalite: adw::ComboRow,
    hiz: adw::SwitchRow,
    gorsel: adw::SwitchRow,
    acilis: adw::ComboRow,
    kapanis: adw::ComboRow,
    kafiye: adw::SwitchRow,
    punch: adw::SwitchRow,
    renk: adw::SwitchRow,
    dugmeler: [gtk::Button; 3],
    dalga_kutusu: gtk::Box,
    pub dalga: Rc<Dalga>,
    dinle: gtk::Button,
    bolum_yazi: gtk::Label,
    bolum_araclari: gtk::Box,
    ornek: RefCell<Rc<Vec<f32>>>,
    /// Geç okunan şarkı bununla ayrılır.
    sarki_no: Cell<u64>,
    calar: Calar,
    adim: gtk::Label,
    yuzde: gtk::Label,
    cubuk: gtk::ProgressBar,
    kalan: gtk::Label,
    calisan: gtk::Label,
    sonuc_baslik: gtk::Label,
    video: gtk::Video,
    video_cerceve: gtk::AspectFrame,
    satir_kesik: adw::Banner,
    kilit: gtk::Button,
    kilit_yazi: gtk::Label,
    paylas: gtk::Button,
    notlar: gtk::Label,
    /// Yalnız önizlemede görünen, yalnız asıl videoda görünen düğmeler.
    onizleme_dugmesi: gtk::Button,
    video_dugmesi: gtk::Button,
    hata: adw::StatusPage,
    pub duzelt: Rc<Duzelt>,
    pub sira_dugme: gtk::MenuButton,
    sira_liste: gtk::ListBox,
    sarki: RefCell<Option<PathBuf>>,
    duzeltme: RefCell<Option<Duzeltme>>,
    sira: RefCell<Vec<Is>>,
    /// Sonuç sayfasında duran iş.
    gosterilen: Cell<Option<u64>>,
    /// Düzeltme sayfasında açık olan iş.
    duzeltilen: Cell<Option<u64>>,
    /// Çalışma sayfasının açılma nedeni olan işler; Vazgeç bunları bırakır.
    izlenen: RefCell<Vec<u64>>,
    son_no: Cell<u64>,
    is: RefCell<Option<Surmekte>>,
    /// Yapılmakta olan iş. Vazgeçilen işin geç gelen haberleri bununla ayrılır.
    suren: Cell<Option<u64>>,
    uyanik: Cell<u32>,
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
fn oran_dugmesi(ad: &str, oranlar: &[(i32, i32)]) -> gtk::ToggleButton {
    let l = kutu(gtk::Orientation::Horizontal, 5);
    for &(en, boy) in oranlar {
        let c = gtk::Box::builder().width_request(en).height_request(boy).css_classes(["tellal-oran"]).build();
        c.set_valign(gtk::Align::Center);
        l.append(&c);
    }
    let yer = gtk::CenterBox::builder().height_request(40).center_widget(&l).build();
    let k = kutu(gtk::Orientation::Vertical, 6);
    k.set_margin_top(8);
    k.set_margin_bottom(6);
    k.append(&yer);
    k.append(&gtk::Label::new(Some(ad)));
    gtk::ToggleButton::builder().child(&k).hexpand(true).build()
}

const ACILISLAR: [Acilis; 5] = [Acilis::Otomatik, Acilis::Vurus, Acilis::Sokak, Acilis::Fragman, Acilis::Kaset];
const KAPANISLAR: [Kapanis; 4] = [Kapanis::Otomatik, Kapanis::Mozaik, Kapanis::GeriSar, Kapanis::SonDarbe];

fn yeni_tohum() -> u64 {
    u64::from(glib::random_int()) + 1
}

/// İsteğin küçük ve hızlı hâli.
fn onizleme(i: Istek) -> Istek {
    Istek { kalite: Kalite::Onizleme, klasor: kayit::onizleme_klasoru(), ..i }
}

/// Sırada görünen ad: "Şarkı (Dikey, 4K)".
fn is_adi(i: &Istek) -> String {
    let m = metin();
    let ad = if i.baslik.ad.is_empty() {
        i.sarki.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    } else {
        i.baslik.ad.clone()
    };
    let bicim = if i.bicim == Bicim::Dikey { m.dikey } else { m.yatay };
    let kalite = match i.kalite {
        Kalite::K4 => "4K",
        Kalite::K1080 => "1080p",
        Kalite::Onizleme => m.onizleme,
    };
    format!("{ad} ({bicim}, {kalite})")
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

        // Şarkının dalgası ve bölüm seçimi; şarkı seçilince görünür.
        let dalga = Dalga::yeni();
        let dinle = gtk::Button::builder().icon_name("media-playback-start-symbolic").tooltip_text(m.dinle).css_classes(["flat"]).build();
        let bolum_yazi = gtk::Label::builder().css_classes(["numeric"]).hexpand(true).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
        let tamami = gtk::Button::builder().label(m.tamami).css_classes(["flat"]).build();
        let boylar = kutu(Vertical, 0);
        let boy_dugmeleri: Vec<_> = [(15.0f32, m.sn15), (30.0, m.sn30), (60.0, m.sn60)]
            .into_iter()
            .map(|(sn, ad)| {
                let d = gtk::Button::builder().label(ad).css_classes(["flat"]).build();
                boylar.append(&d);
                (sn, d)
            })
            .collect();
        let boy_kutusu = gtk::Popover::builder().child(&boylar).build();
        let en_iyi = gtk::MenuButton::builder().label(m.en_iyi).tooltip_text(m.en_iyi_ipucu).popover(&boy_kutusu).css_classes(["flat"]).build();
        let bolum_araclari = kutu(Horizontal, 4);
        bolum_araclari.append(&dinle);
        bolum_araclari.append(&bolum_yazi);
        bolum_araclari.append(&tamami);
        bolum_araclari.append(&en_iyi);
        let dalga_cerceve = kutu(Vertical, 6);
        dalga_cerceve.add_css_class("card");
        for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_top] {
            f(dalga.alan.upcast_ref(), 8);
        }
        dalga_cerceve.append(&dalga.alan);
        dalga_cerceve.append(&bolum_araclari);
        let dalga_kutusu = kutu(Vertical, 6);
        dalga_kutusu.set_visible(false);
        dalga_kutusu.append(&dalga_cerceve);
        let ip = etiket(m.dalga_ipucu, &["dim-label", "caption"]);
        ip.set_xalign(0.0);
        dalga_kutusu.append(&ip);
        sol.append(&dalga_kutusu);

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

        let yatay = oran_dugmesi(m.yatay, &[(52, 30)]);
        let dikey = oran_dugmesi(m.dikey, &[(21, 37)]);
        let ikisi = oran_dugmesi(m.ikisi, &[(37, 21), (17, 30)]);
        dikey.set_group(Some(&yatay));
        ikisi.set_group(Some(&yatay));
        match (ayar.ikisi, ayar.bicim) {
            (true, _) => &ikisi,
            (_, Bicim::Dikey) => &dikey,
            _ => &yatay,
        }
        .set_active(true);
        let bicimler = kutu(Horizontal, 0);
        bicimler.add_css_class("linked");
        bicimler.append(&yatay);
        bicimler.append(&dikey);
        bicimler.append(&ikisi);
        let tarz = adw::ComboRow::builder()
            .title(m.tarz)
            .model(&gtk::StringList::new(&[m.tarz_karisik, m.tarz_duvar]))
            .selected(u32::from(ayar.tarz == Tarz::Duvar))
            .build();
        let kalite = adw::ComboRow::builder()
            .title(m.kalite)
            .model(&gtk::StringList::new(&[m.k4, m.k1080]))
            .selected(u32::from(ayar.kalite == Kalite::K1080))
            .build();
        let kalite_liste = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();
        kalite_liste.append(&tarz);
        kalite_liste.append(&kalite);
        let gorsel = adw::SwitchRow::builder().title(m.gorsel_ekle).subtitle(m.gorsel_ekle_acik).active(ayar.gorsel).build();
        kalite_liste.append(&gorsel);
        let hiz = adw::SwitchRow::builder().title(m.hiz).subtitle(m.hiz_acik).active(ayar.hiz).build();
        kalite_liste.append(&hiz);
        let secmeli = |ad: &str, secenekler: &[&str], secili: Option<usize>| {
            adw::ComboRow::builder().title(ad).model(&gtk::StringList::new(secenekler)).selected(secili.unwrap_or(0) as u32).build()
        };
        let acilis = secmeli(
            m.acilis,
            &[m.otomatik, m.acilis_vurus, m.acilis_sokak, m.acilis_fragman, m.acilis_kaset],
            ACILISLAR.iter().position(|a| *a == ayar.acilis),
        );
        let kapanis = secmeli(
            m.kapanis,
            &[m.otomatik, m.kapanis_mozaik, m.kapanis_geri, m.kapanis_darbe],
            KAPANISLAR.iter().position(|a| *a == ayar.kapanis),
        );
        let anahtar = |ad: &str, acik: &str, deger| adw::SwitchRow::builder().title(ad).subtitle(acik).active(deger).build();
        let kafiye = anahtar(m.kafiye, m.kafiye_acik, ayar.kafiye);
        let punch = anahtar(m.punch, m.punch_acik, ayar.punch);
        let renk = anahtar(m.renk, m.renk_acik, ayar.renk);
        let vurgular = adw::ExpanderRow::builder().title(m.vurgular).build();
        vurgular.add_row(&acilis);
        vurgular.add_row(&kapanis);
        vurgular.add_row(&kafiye);
        vurgular.add_row(&punch);
        vurgular.add_row(&renk);
        kalite_liste.append(&vurgular);
        let yap = gtk::Button::builder().label(m.yap).css_classes(["suggested-action", "pill"]).build();
        let onizle = gtk::Button::builder().label(m.onizle).tooltip_text(m.onizle_ipucu).css_classes(["pill"]).hexpand(true).build();
        let siraya = gtk::Button::builder().label(m.siraya_ekle).css_classes(["pill"]).hexpand(true).build();
        let ic = kutu(Vertical, 16);
        ic.append(&sarki_dugme);
        ic.append(&liste);
        ic.append(&bicimler);
        ic.append(&kalite_liste);
        let sag_kaydir = gtk::ScrolledWindow::builder()
            .child(&ic)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(true)
            .vexpand(true)
            .build();
        let ikili = kutu(Horizontal, 10);
        ikili.append(&onizle);
        ikili.append(&siraya);
        let sag = kutu(Vertical, 10);
        sag.set_width_request(330);
        sag.set_hexpand(false);
        sag.append(&sag_kaydir);
        sag.append(&ikili);
        sag.append(&yap);
        let hazirlik = kutu(Horizontal, 22);
        for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_bottom] {
            f(hazirlik.upcast_ref(), 22);
        }
        hazirlik.append(&sol);
        hazirlik.append(&sag);

        // Çalışma sayfası.
        let adim = etiket("", &["title-2"]);
        let yuzde = etiket("%0", &["tellal-yuzde", "numeric"]);
        let cubuk = gtk::ProgressBar::builder().width_request(380).build();
        let kalan = etiket("", &["dim-label"]);
        let calisan = etiket("", &["dim-label"]);
        let vazgec = gtk::Button::builder().label(m.vazgec).css_classes(["pill"]).build();
        let arkada = gtk::Button::builder().label(m.arkada).css_classes(["pill"]).build();
        let calisma_dugmeleri = kutu(Horizontal, 12);
        calisma_dugmeleri.set_halign(gtk::Align::Center);
        calisma_dugmeleri.set_margin_top(18);
        calisma_dugmeleri.append(&vazgec);
        calisma_dugmeleri.append(&arkada);
        let calisma = kutu(Vertical, 14);
        calisma.set_valign(gtk::Align::Center);
        calisma.set_halign(gtk::Align::Center);
        calisma.append(&calisan);
        calisma.append(&yuzde);
        calisma.append(&adim);
        calisma.append(&cubuk);
        calisma.append(&kalan);
        calisma.append(&calisma_dugmeleri);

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
        let notlar = etiket("", &["dim-label"]);
        notlar.set_justify(gtk::Justification::Center);
        let satir_kesik = adw::Banner::builder().title(m.satir_kesik).button_label(m.satira_uydur).build();
        let karistir = gtk::Button::builder().label(m.karistir).tooltip_text(m.karistir_ipucu).css_classes(["pill"]).build();
        let duzelt_dugme = gtk::Button::builder().label(m.duzelt).tooltip_text(m.duzelt_baslik).css_classes(["pill"]).build();
        let paylas = gtk::Button::builder().label(m.paylas).tooltip_text(m.paylas_ipucu).css_classes(["pill"]).build();
        let klasoru_ac = gtk::Button::builder().label(m.klasoru_ac).css_classes(["pill"]).build();
        let yeni = gtk::Button::builder().label(m.geri).css_classes(["pill"]).build();
        let sonuc_yap = gtk::Button::builder().label(m.yap).css_classes(["pill", "suggested-action"]).build();
        let dugmeler = kutu(Horizontal, 12);
        dugmeler.set_halign(gtk::Align::Center);
        for d in [&yeni, &duzelt_dugme, &karistir, &klasoru_ac, &paylas, &sonuc_yap] {
            dugmeler.append(d);
        }
        let bitti = kutu(Vertical, 14);
        for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_bottom] {
            f(bitti.upcast_ref(), 22);
        }
        let sonuc_baslik = etiket(m.hazir, &["title-2"]);
        bitti.append(&satir_kesik);
        bitti.append(&sonuc_baslik);
        bitti.append(&video_cerceve);
        // Oynatılan sahnenin kilidi, videonun hemen altında.
        let kilit = gtk::Button::builder().css_classes(["flat"]).tooltip_text(m.kilit_ipucu).build();
        let kilit_yazi = gtk::Label::builder().css_classes(["dim-label"]).build();
        let kilit_satiri = kutu(Horizontal, 10);
        kilit_satiri.set_halign(gtk::Align::Center);
        kilit_satiri.append(&kilit);
        kilit_satiri.append(&kilit_yazi);
        bitti.append(&kilit_satiri);
        bitti.append(&notlar);
        bitti.append(&dugmeler);

        let geri = gtk::Button::builder().label(m.geri).css_classes(["pill"]).halign(gtk::Align::Center).build();
        let hata = adw::StatusPage::builder()
            .icon_name("dialog-warning-symbolic")
            .title(m.olmadi)
            .child(&geri)
            .build();

        let zayif: Rc<RefCell<Weak<Self>>> = Rc::default();
        let z = zayif.clone();
        let duzelt = Duzelt::yeni(move |s| {
            if let Some(p) = z.borrow().upgrade() {
                p.duzeltildi(s);
            }
        });

        let yigin = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .vexpand(true)
            .build();
        yigin.add_named(&hazirlik, Some("hazirlik"));
        yigin.add_named(&calisma, Some("calisma"));
        yigin.add_named(&bitti, Some("bitti"));
        yigin.add_named(&hata, Some("hata"));
        yigin.add_named(&duzelt.kok, Some("duzelt"));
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
        let sira_liste = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        let sira_kaydir = gtk::ScrolledWindow::builder()
            .child(&sira_liste)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(420)
            .width_request(340)
            .build();
        let sira_kutusu = gtk::Popover::builder().child(&sira_kaydir).build();
        let sira_dugme = gtk::MenuButton::builder().label(m.sira).popover(&sira_kutusu).visible(false).build();
        ust_cubuk.pack_start(&sira_dugme);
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
            dikey,
            tarz,
            kalite,
            hiz,
            gorsel,
            acilis,
            kapanis,
            kafiye,
            punch,
            renk,
            dugmeler: [onizle, siraya, yap],
            dalga_kutusu,
            dalga,
            dinle,
            bolum_yazi,
            bolum_araclari,
            ornek: RefCell::default(),
            sarki_no: Cell::default(),
            calar: Calar::default(),
            adim,
            yuzde,
            cubuk,
            kalan,
            calisan,
            sonuc_baslik,
            video,
            video_cerceve,
            satir_kesik,
            kilit,
            kilit_yazi,
            paylas,
            notlar,
            onizleme_dugmesi: sonuc_yap,
            video_dugmesi: klasoru_ac,
            hata,
            duzelt,
            sira_dugme,
            sira_liste,
            sarki: RefCell::default(),
            duzeltme: RefCell::default(),
            sira: RefCell::default(),
            gosterilen: Cell::default(),
            duzeltilen: Cell::default(),
            izlenen: RefCell::default(),
            son_no: Cell::default(),
            is: RefCell::default(),
            suren: Cell::default(),
            uyanik: Cell::default(),
        });
        zayif.replace(Rc::downgrade(&p));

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
        bagla(&p.dugmeler[0], |p| p.onizle());
        bagla(&p.dugmeler[1], |p| p.videoyu_yap(false));
        bagla(&p.dugmeler[2], |p| p.videoyu_yap(true));
        bagla(&p.dinle, |p| {
            if p.calar.konum().is_some() {
                p.calar.dur();
            } else {
                p.bolumu_dinle();
            }
        });
        bagla(&tamami, |p| p.dalga.tamami());
        for (sn, d) in boy_dugmeleri {
            let (z, k) = (Rc::downgrade(&p), boy_kutusu.clone());
            d.connect_clicked(move |_| {
                k.popdown();
                if let Some(p) = z.upgrade() {
                    p.en_iyiyi_sec(sn);
                }
            });
        }
        bagla(&vazgec, |p| {
            // Süren iş en sona kalır, yoksa ardından gelen bir an başlardı.
            let mut l = p.izlenen.take();
            l.sort_by_key(|n| p.suren.get() == Some(*n));
            l.into_iter().for_each(|n| p.siradan_cikar(n));
            p.sayfa("hazirlik");
        });
        bagla(&arkada, |p| p.sayfa("hazirlik"));
        bagla(&karistir, |p| {
            if let Some(mut i) = p.gosterilen_istek() {
                i.tohum = yeni_tohum();
                i.paket = false;
                p.kilitleri_tasi(&mut i);
                p.ekle(vec![i], true);
            }
        });
        bagla(&p.kilit, |p| p.kilidi_cevir());
        bagla(&p.paylas, |p| p.paylasima_hazirla());
        bagla(&duzelt_dugme, |p| p.duzeltmeyi_ac());
        bagla(&p.onizleme_dugmesi, |p| {
            if let Some(i) = p.gosterilen_istek() {
                p.ekle(p.asil(i), true);
            }
        });
        bagla(&p.video_dugmesi, |p| {
            let v = p.gosterilen_sonuc().map(|s| s.video);
            p.klasoru_ac(v);
        });
        bagla(&videolar, |p| p.klasoru_ac(None));
        bagla(&ayarlar, |p| crate::ayarlar::ac(&p.kok));
        bagla(&yeni, |p| p.sayfa("hazirlik"));
        bagla(&geri, |p| p.sayfa("hazirlik"));
        let z = Rc::downgrade(&p);
        p.satir_kesik.connect_button_clicked(move |_| {
            if let Some(p) = z.upgrade() {
                p.satira_uydur();
            }
        });
        let z = Rc::downgrade(&p);
        p.dalga.degisince(move || {
            if let Some(p) = z.upgrade() {
                p.calar.dur();
                p.bolumu_yaz();
            }
        });
        let z = Rc::downgrade(&p);
        p.dalga.alan.add_tick_callback(move |_, _| {
            let Some(p) = z.upgrade() else { return glib::ControlFlow::Break };
            let k = p.calar.konum();
            let ad = if k.is_some() { "media-playback-stop-symbolic" } else { "media-playback-start-symbolic" };
            if p.dinle.icon_name().as_deref() != Some(ad) {
                p.dinle.set_icon_name(ad);
            }
            p.dalga.cal(k);
            glib::ControlFlow::Continue
        });

        let z = Rc::downgrade(&p);
        p.video.add_tick_callback(move |_, _| {
            let Some(p) = z.upgrade() else { return glib::ControlFlow::Break };
            p.kilidi_yaz();
            glib::ControlFlow::Continue
        });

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
            if p.suren.get().is_none() {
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
        if ad != "hazirlik" {
            self.calar.dur();
        }
        if ad != "duzelt" {
            self.taslagi_sakla();
            self.duzelt.kapat();
        }
        self.yigin.set_visible_child_name(ad);
    }

    /// Düzeltme sayfasından başka yere geçilince yapılanlar kaybolmaz.
    fn taslagi_sakla(&self) {
        let Some((i, gorseller)) = self.duzelt.taslak() else { return };
        self.duzeltmeyi_sakla(&i);
        let no = self.duzeltilen.get();
        if let Some(x) = self.sira.borrow_mut().iter_mut().find(|x| Some(x.no) == no) {
            if let (Durum::Bitti(s), Some(k)) = (&mut x.durum, &i.kelimeler) {
                (s.cozum.kelimeler, s.cozum.gorseller) = (k.clone(), gorseller);
            }
            (x.istek.kelimeler, x.istek.ilk, x.istek.degisen) = (i.kelimeler, i.ilk, i.degisen);
        }
    }

    fn duzeltmeyi_sakla(&self, i: &Istek) {
        self.duzeltme.replace(Some(Duzeltme {
            sarki: i.sarki.clone(),
            sozler: i.sozler.clone(),
            bolum: i.bolum,
            kelimeler: i.kelimeler.clone(),
            ilk: i.ilk,
            degisen: i.degisen.clone(),
            gorsel: i.gorsel,
        }));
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
        self.dugmeler.iter().for_each(|d| d.set_sensitive(hazir));
    }

    /// Ses dosyası şarkı, metin dosyası söz olur.
    pub fn yukle(self: &Rc<Self>, dosyalar: &[PathBuf]) {
        if dosyalar.is_empty() {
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
            self.dalgayi_oku(y.clone());
            if self.sozler.buffer().char_count() == 0
                && let Some(s) = ses::hazir_sozler(y)
            {
                self.sozleri_koy(&s);
            }
        }
        self.tazele();
    }

    /// Şarkının dalgasını arkada çıkarır; o sırada da video yapılabilir.
    fn dalgayi_oku(self: &Rc<Self>, y: PathBuf) {
        let no = self.sarki_no.get() + 1;
        self.sarki_no.set(no);
        self.ornek.replace(Rc::default());
        self.dalga.yukle(None);
        self.dalga_kutusu.set_visible(true);
        self.bolum_araclari.set_sensitive(false);
        self.bolum_yazi.set_label(metin().ses_okunuyor);
        let z = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let s = gio::spawn_blocking(move || {
                let o = ses::oku(&y, calar::HZ, 1).ok()?;
                let yarim: Vec<f32> = o.as_chunks::<2>().0.iter().map(|c| (c[0] + c[1]) / 2.0).collect();
                let ozet = bolum::olc(&yarim, calar::HZ / 2);
                Some((o, ozet))
            })
            .await;
            let Some(p) = z.upgrade().filter(|p| p.sarki_no.get() == no) else { return };
            let Ok(Some((o, ozet))) = s else {
                // Okunamayan şarkının iletisi video yapılırken verilir.
                p.dalga_kutusu.set_visible(false);
                return;
            };
            p.ornek.replace(Rc::new(o));
            p.bolum_araclari.set_sensitive(true);
            p.dalga.yukle(Some(Rc::new(ozet)));
        });
    }

    fn bolumu_yaz(&self) {
        let (a, b) = self.dalga.secim();
        let yaz = |t: f32| format!("{}:{:02}", t as u32 / 60, t as u32 % 60);
        self.bolum_yazi.set_label(&if self.dalga.bolum().is_some() {
            format!("{} – {} ({})", yaz(a), yaz(b), yaz((b - a).round()))
        } else {
            format!("{} ({})", metin().tamami, yaz(b))
        });
    }

    fn bolumu_dinle(&self) {
        let (a, b) = self.dalga.secim();
        self.calar.cal(&self.ornek.borrow(), a, b);
    }

    pub fn en_iyiyi_sec(&self, sn: f32) {
        if let Some(o) = self.dalga.ozet() {
            self.dalga.sec(o.oner(sn));
            self.bolumu_dinle();
        }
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

    fn klasoru_ac(&self, sonuc: Option<PathBuf>) {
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
        let (sozler, bolum) = (self.soz_metni(), self.dalga.bolum());
        let d = self.duzeltme.borrow();
        let d = d.as_ref().filter(|d| d.sarki == sarki && d.sozler == sozler && d.bolum == bolum);
        let kalite = if self.kalite.selected() == 1 { Kalite::K1080 } else { Kalite::K4 };
        let gorsel = self.gorsel.is_active();
        let i = Istek {
            kelimeler: d.and_then(|d| d.kelimeler.clone()),
            ilk: d.and_then(|d| d.ilk),
            // Görseller sonradan kapatıldıysa görselli videodaki seçimler de gelmez.
            degisen: d.filter(|d| gorsel || !d.gorsel).map(|d| d.degisen.clone()).unwrap_or_default(),
            sarki,
            sozler,
            bolum,
            baslik: Baslik { ad: self.ad.text().trim().into(), sanatci: self.sanatci.text().trim().into() },
            bicim: if self.dikey.is_active() { Bicim::Dikey } else { Bicim::Yatay },
            tarz: if self.tarz.selected() == 1 { Tarz::Duvar } else { Tarz::Karisik },
            kalite,
            tohum: yeni_tohum(),
            klasor: kayit::klasor(),
            anahtarlar: Default::default(),
            hiz: self.hiz.is_active(),
            gorsel,
            acilis: ACILISLAR[(self.acilis.selected() as usize).min(ACILISLAR.len() - 1)],
            kapanis: KAPANISLAR[(self.kapanis.selected() as usize).min(KAPANISLAR.len() - 1)],
            marka: marka::oku(),
            kafiye: self.kafiye.is_active(),
            punch: self.punch.is_active(),
            renk: self.renk.is_active(),
            kilitler: Kilitler::default(),
            paket: false,
        };
        Ayar {
            bicim: i.bicim,
            ikisi: self.ikisi(),
            kalite,
            tarz: i.tarz,
            hiz: i.hiz,
            gorsel,
            acilis: i.acilis,
            kapanis: i.kapanis,
            kafiye: i.kafiye,
            punch: i.punch,
            renk: i.renk,
        }
        .yaz();
        Some(i)
    }

    /// İki biçim birden mi isteniyor?
    fn ikisi(&self) -> bool {
        !self.yatay.is_active() && !self.dikey.is_active()
    }

    /// İsteğin ekranda seçili kalitede ve biçimlerde yapılacak asıl videoları.
    fn asil(&self, mut i: Istek) -> Vec<Istek> {
        i.kalite = if self.kalite.selected() == 1 { Kalite::K1080 } else { Kalite::K4 };
        i.klasor = kayit::klasor();
        i.paket = false;
        if !self.ikisi() {
            return vec![i];
        }
        [Bicim::Yatay, Bicim::Dikey].map(|bicim| Istek { bicim, ..i.clone() }).into()
    }

    pub fn onizle(self: &Rc<Self>) {
        if let Some(i) = self.ekrandaki_istek() {
            self.ekle(vec![onizleme(i)], true);
        }
    }

    /// `izle` ise çalışma sayfası açılır, değilse iş arkada sırasını bekler.
    pub fn videoyu_yap(self: &Rc<Self>, izle: bool) {
        if let Some(i) = self.ekrandaki_istek() {
            self.ekle(self.asil(i), izle);
        }
    }

    fn gosterilen<T>(&self, f: impl FnOnce(&Is) -> Option<T>) -> Option<T> {
        let no = self.gosterilen.get()?;
        self.sira.borrow().iter().find(|i| i.no == no).and_then(f)
    }

    fn gosterilen_istek(&self) -> Option<Istek> {
        self.gosterilen(|i| Some(i.istek.clone()))
    }

    fn gosterilen_sonuc(&self) -> Option<Sonuc> {
        self.gosterilen(|i| if let Durum::Bitti(s) = &i.durum { Some(s.clone()) } else { None })
    }

    pub fn duzeltmeyi_ac(&self) {
        if let (Some(i), Some(s)) = (self.gosterilen_istek(), self.gosterilen_sonuc()) {
            self.sayfa("duzelt");
            self.duzeltilen.set(self.gosterilen.get());
            self.duzelt.ac(&i, &s.cozum);
        }
    }

    fn duzeltildi(self: &Rc<Self>, s: Option<(Istek, bool)>) {
        // Sayfanın kendi düğmeleri: düzeltmeler ya alındı ya bırakıldı.
        self.duzelt.kapat();
        let Some((i, deneme)) = s else {
            self.goster(self.gosterilen.get());
            return;
        };
        self.duzeltmeyi_sakla(&i);
        let l = if deneme { vec![onizleme(i)] } else { self.asil(i) };
        self.ekle(l, true);
    }

    /// Sonuç sayfasında o an oynayan sözlü sahne.
    fn oynayan_sahne(&self) -> Option<SahneYeri> {
        let t = self.video.media_stream()?.timestamp() as f32 / 1e6;
        self.gosterilen(|i| match &i.durum {
            Durum::Bitti(s) => s.cozum.sahneler.iter().find(|s| (s.bas..s.son).contains(&t)).copied(),
            _ => None,
        })
    }

    fn kilidi_yaz(&self) {
        let m = metin();
        let sahne = self.oynayan_sahne();
        let kilitli = sahne.is_some_and(|s| self.gosterilen(|i| Some(i.kilitler.kilitli(s.ilk, s.bit))) == Some(true));
        let ad = if kilitli { m.kilidi_ac } else { m.kilitle };
        if self.kilit.label().as_deref() != Some(ad) {
            self.kilit.set_label(ad);
        }
        self.kilit.set_sensitive(sahne.is_some());
        let n = self.gosterilen(|i| Some(i.kilitler.simdi.len())).unwrap_or(0);
        let yazi = if n > 0 { (m.kilitli)(n) } else { String::new() };
        if self.kilit_yazi.label() != yazi {
            self.kilit_yazi.set_label(&yazi);
        }
        self.kilit_yazi.set_visible(n > 0);
    }

    fn kilidi_cevir(&self) {
        let (Some(s), Some(no)) = (self.oynayan_sahne(), self.gosterilen.get()) else { return };
        if let Some(i) = self.sira.borrow_mut().iter_mut().find(|i| i.no == no) {
            i.kilitler.cevir(s.ilk, s.bit, i.istek.tohum, &i.istek.kilitler.simdi);
        }
        self.kilidi_yaz();
    }

    /// Kilitli sahneleri ve içlerindeki fotoğrafları yeni isteğe geçirir.
    fn kilitleri_tasi(&self, i: &mut Istek) {
        let (Some(k), Some(s)) = (self.gosterilen(|i| Some(i.kilitler.clone())), self.gosterilen_sonuc()) else { return };
        for g in s.cozum.gorseller.iter().filter(|g| g.foto.is_some()) {
            if k.simdi.iter().any(|k| (k.ilk..=k.son).contains(&g.kelime)) && !i.degisen.iter().any(|d| d.kelime == g.kelime) {
                i.degisen.push(Degisim { kelime: g.kelime, foto: g.foto });
            }
        }
        i.kilitler = k;
    }

    /// Dikey ve kısa videoyu hemen paketler; değilse önce dikeyini yaptırır.
    fn paylasima_hazirla(self: &Rc<Self>) {
        let m = metin();
        let (Some(mut i), Some(s)) = (self.gosterilen_istek(), self.gosterilen_sonuc()) else { return };
        if i.paket {
            self.klasoru_ac(Some(s.video));
            return;
        }
        if i.kalite != Kalite::Onizleme && i.bicim == Bicim::Dikey && s.cozum.sure <= paket::EN_UZUN {
            self.paylas.set_sensitive(false);
            self.bildiri.add_toast(adw::Toast::new(m.paylas_suruyor));
            let z = Rc::downgrade(self);
            glib::spawn_future_local(async move {
                let sonuc = gio::spawn_blocking(move || paket::yap(&s.video, s.cozum.kapak, &i.baslik, &i.marka, false)).await;
                let Some(p) = z.upgrade() else { return };
                p.paylas.set_sensitive(true);
                match sonuc {
                    Ok(Ok(v)) => {
                        p.bildiri.add_toast(adw::Toast::new(m.paylas_hazir));
                        p.klasoru_ac(Some(v));
                    }
                    Ok(Err(h)) => p.bildiri.add_toast(adw::Toast::new(&glib::markup_escape_text(&h.to_string()))),
                    Err(_) => p.bildiri.add_toast(adw::Toast::new(m.olmadi)),
                }
            });
            return;
        }
        if s.cozum.sure > paket::EN_UZUN {
            // Uzun şarkının en güçlü otuz saniyesi alınır.
            let ayni = self.sarki.borrow().as_ref() == Some(&i.sarki);
            let Some(o) = self.dalga.ozet().filter(|_| ayni) else {
                self.bildiri.add_toast(adw::Toast::new(m.paylas_bolum));
                return;
            };
            i.bolum = Some(o.oner(30.0));
            (i.kelimeler, i.ilk) = (None, None);
            i.degisen.clear();
            i.kilitler = Kilitler::default();
        }
        // Instagram 1080 satırdan büyüğünü küçültür.
        (i.bicim, i.kalite, i.klasor, i.paket) = (Bicim::Dikey, Kalite::K1080, kayit::klasor(), true);
        self.ekle(vec![i], true);
    }

    /// Satırı ortasından kesen bölümü satır sınırlarına taşıyıp videoyu yeniden yapar.
    fn satira_uydur(self: &Rc<Self>) {
        let (Some(mut i), Some(oneri)) = (self.gosterilen_istek(), self.gosterilen_sonuc().and_then(|s| s.cozum.oneri))
        else {
            return;
        };
        // Ekrandaki seçim hâlâ bu bölümse o da taşınır.
        if self.sarki.borrow().as_ref() == Some(&i.sarki) && self.dalga.bolum() == i.bolum {
            self.dalga.sec(oneri);
            i.bolum = self.dalga.bolum();
        } else {
            i.bolum = Some(oneri);
        }
        // Kelimelerin sırası değişti, düzeltmeler artık uymaz.
        (i.kelimeler, i.ilk) = (None, None);
        i.degisen.clear();
        i.kilitler = Kilitler::default();
        self.ekle(vec![i], true);
    }

    /// İşleri sıraya koyar; önizleme bekleyenlerin önüne geçer.
    fn ekle(self: &Rc<Self>, istekler: Vec<Istek>, izle: bool) {
        let ilk_no = self.son_no.get() + 1;
        {
            let mut s = self.sira.borrow_mut();
            for i in istekler {
                let no = self.son_no.get() + 1;
                self.son_no.set(no);
                let deneme = i.kalite == Kalite::Onizleme;
                let yer = if deneme {
                    // Eski önizlemeler yenisiyle değersizleşir.
                    s.retain(|x| x.istek.kalite != Kalite::Onizleme || matches!(x.durum, Durum::Suruyor));
                    s.iter().position(|x| matches!(x.durum, Durum::Bekliyor)).unwrap_or(s.len())
                } else {
                    s.len()
                };
                s.insert(yer, Is { no, kilitler: i.kilitler.clone(), istek: i, durum: Durum::Bekliyor });
            }
        }
        if izle {
            self.izlenen.replace((ilk_no..=self.son_no.get()).collect());
            self.sayfa("calisma");
            self.calisani_yaz();
        } else {
            self.bildiri.add_toast(adw::Toast::new(metin().siraya_eklendi));
        }
        if self.suren.get().is_none() {
            self.siradakine_gec();
        } else {
            self.sirayi_yaz();
        }
    }

    /// Sırada süren iş var mı?
    pub fn calisiyor(&self) -> bool {
        self.suren.get().is_some()
    }

    fn siradan_cikar(self: &Rc<Self>, no: u64) {
        self.sira.borrow_mut().retain(|i| i.no != no);
        if self.suren.get() == Some(no) {
            self.durdur();
            self.siradakine_gec();
        }
        self.sirayi_yaz();
    }

    /// Bekleyen ilk işi başlatır; kalmadıysa bilgisayarın uyumasına izin verir.
    fn siradakine_gec(self: &Rc<Self>) {
        let is = {
            let mut s = self.sira.borrow_mut();
            s.iter_mut().find(|i| matches!(i.durum, Durum::Bekliyor)).map(|i| {
                i.durum = Durum::Suruyor;
                (i.no, i.istek.clone())
            })
        };
        let Some((no, i)) = is else {
            self.uyusun(true);
            self.sirayi_yaz();
            return;
        };
        self.suren.set(Some(no));
        self.uyusun(false);
        self.calisani_yaz();
        self.haber(&Haber::Ilerleme(Adim::Ayirma, 0.0), Instant::now());
        self.sirayi_yaz();
        self.baslat(no, i);
    }

    /// Çalışma sayfasındaki ad; istenen iş sırada bekliyorsa bu da söylenir.
    fn calisani_yaz(&self) {
        let s = self.sira.borrow();
        let Some(i) = s.iter().find(|i| Some(i.no) == self.suren.get()) else { return };
        let ad = is_adi(&i.istek);
        let bekler = !self.izlenen.borrow().is_empty() && !self.izlenen.borrow().contains(&i.no);
        self.calisan.set_label(&if bekler { format!("{}: {ad}", metin().once_bu) } else { ad });
    }

    fn baslat(self: &Rc<Self>, no: u64, mut i: Istek) {
        let (ver, al) = async_channel::unbounded();
        let program = std::env::current_exe().unwrap_or_else(|_| "tellal".into());
        let z = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            // Anahtarlar ekranda ve saklanan istekte tutulmaz, işe başlarken okunur.
            if i.gorsel {
                i.anahtarlar = Anahtarlar::oku().await;
            }
            {
                let Some(p) = z.upgrade().filter(|p| p.suren.get() == Some(no)) else { return };
                p.is.replace(Some(Surmekte::baslat(&program, i, move |h| drop(ver.send_blocking(h)))));
            }
            let (mut adim, mut bas) = (None, Instant::now());
            while let Ok(h) = al.recv().await {
                let Some(p) = z.upgrade().filter(|p| p.suren.get() == Some(no)) else { return };
                if let Haber::Ilerleme(a, _) = &h
                    && adim != Some(*a)
                {
                    (adim, bas) = (Some(*a), Instant::now());
                }
                p.haber(&h, bas);
            }
        });
    }

    /// Süren iş varsa durdurur.
    fn durdur(&self) {
        self.suren.set(None);
        self.is.replace(None);
    }

    fn uyusun(&self, izin: bool) {
        let Some(app) = self.kok.application() else { return };
        if izin {
            if let u @ 1.. = self.uyanik.replace(0) {
                app.uninhibit(u);
            }
        } else if self.uyanik.get() == 0 {
            let neden = gtk::ApplicationInhibitFlags::SUSPEND;
            self.uyanik.set(app.inhibit(Some(&self.kok), neden, Some("Tellal")));
        }
    }

    fn haber(self: &Rc<Self>, h: &Haber, adim_basi: Instant) {
        let m = metin();
        let durum = match h {
            Haber::Ilerleme(a, o) => {
                self.adim.set_label(match a {
                    Adim::Model => m.adim_model,
                    Adim::Ayirma => m.adim_ayirma,
                    Adim::Hizalama => m.adim_hizalama,
                    Adim::Saglama => m.adim_saglama,
                    Adim::Gorsel => m.adim_gorsel,
                    Adim::Kayit => m.adim_kayit,
                });
                let yuzde = format!("%{:.0}", o * 100.0);
                self.sira_dugme.set_label(&self.sira_adi(Some(&yuzde)));
                self.yuzde.set_label(&yuzde);
                self.cubuk.set_fraction(f64::from(o.clamp(0.0, 1.0)));
                let k = kalan_sn(adim_basi.elapsed().as_secs_f32(), *o);
                self.kalan.set_label(&k.map(m.kalan).unwrap_or_default());
                return;
            }
            Haber::Bitti { video, cozum, pixabay, uyari } => {
                let (kuskulu, hepsi) = (cozum.kelimeler.iter().filter(|k| k.kuskulu).count(), cozum.kelimeler.len());
                let notlar: Vec<String> = [
                    (kuskulu > 0).then(|| {
                        if kuskulu * 2 > hepsi { m.uyusmuyor.to_string() } else { (m.kuskulu)(kuskulu, hepsi) }
                    }),
                    uyari.clone(),
                    pixabay.then(|| m.kaynak.to_string()),
                ]
                .into_iter()
                .flatten()
                .collect();
                Durum::Bitti(Sonuc { video: video.clone(), cozum: cozum.clone(), notlar: notlar.join("\n") })
            }
            Haber::Hata(ileti) => Durum::Olmadi(ileti.clone()),
        };
        let no = self.suren.get();
        self.durdur();
        let mut istek = None;
        if let Some(i) = self.sira.borrow_mut().iter_mut().find(|i| Some(i.no) == no) {
            i.durum = durum;
            istek = Some(i.istek.clone());
        }
        let Some(i) = istek else { return };
        let oldu = matches!(h, Haber::Bitti { .. });
        let yazi = match (oldu, i.kalite) {
            (false, _) => m.olmadi,
            (_, Kalite::Onizleme) => m.onizleme_hazir,
            _ if i.paket => m.paylas_hazir,
            _ => m.hazir,
        };
        let izleniyor = self.yigin.visible_child_name().as_deref() == Some("calisma");
        self.siradakine_gec();
        self.bildir(yazi, &i.baslik.ad);
        // İstenen işlerin hepsi bittiyse sıradaki başka işler beklenmeden sonuç gösterilir.
        let istenen = {
            let (l, s) = (self.izlenen.borrow(), self.sira.borrow());
            no.is_some_and(|n| l.contains(&n))
                && !s.iter().any(|i| l.contains(&i.no) && matches!(i.durum, Durum::Bekliyor | Durum::Suruyor))
        };
        if izleniyor && (istenen || self.suren.get().is_none()) {
            self.goster(no);
        } else {
            let t = adw::Toast::builder().title(glib::markup_escape_text(&format!("{yazi}: {}", is_adi(&i)))).button_label(m.izle).build();
            let z = Rc::downgrade(self);
            t.connect_button_clicked(move |_| {
                if let Some(p) = z.upgrade() {
                    p.goster(no);
                }
            });
            self.bildiri.add_toast(t);
        }
    }

    /// Sıradaki işin sayfasını açar: sürüyorsa ilerlemesi, bittiyse videosu.
    fn goster(self: &Rc<Self>, no: Option<u64>) {
        let m = metin();
        let (istek, durum) = {
            let s = self.sira.borrow();
            let Some(i) = s.iter().find(|i| Some(i.no) == no) else {
                drop(s);
                self.sayfa("hazirlik");
                return;
            };
            let d = match &i.durum {
                Durum::Bitti(s) => Ok(s.clone()),
                Durum::Olmadi(h) => Err(Some(h.clone())),
                _ => Err(None),
            };
            (i.istek.clone(), d)
        };
        let s = match durum {
            Ok(s) => s,
            Err(Some(h)) => {
                self.hata.set_description(Some(&glib::markup_escape_text(&h)));
                self.sayfa("hata");
                return;
            }
            Err(None) => {
                self.izlenen.replace(no.into_iter().collect());
                self.calisani_yaz();
                self.sayfa("calisma");
                return;
            }
        };
        self.gosterilen.set(no);
        let deneme = istek.kalite == Kalite::Onizleme;
        self.sonuc_baslik.set_label(if deneme { m.onizleme_hazir } else if istek.paket { m.paylas_hazir } else { m.hazir });
        self.paylas.set_visible(!istek.paket);
        self.onizleme_dugmesi.set_visible(deneme);
        self.video_dugmesi.set_visible(!deneme);
        self.video.set_loop(deneme);
        self.video_cerceve.set_ratio(if istek.bicim == Bicim::Dikey { 9.0 / 16.0 } else { 16.0 / 9.0 });
        self.satir_kesik.set_revealed(s.cozum.oneri.is_some());
        self.notlar.set_visible(!s.notlar.is_empty());
        self.notlar.set_label(&s.notlar);
        self.sayfa("bitti");
        self.video.set_file(Some(&gio::File::for_path(&s.video)));
    }

    fn sira_adi(&self, yuzde: Option<&str>) -> String {
        let bekleyen = self.sira.borrow().iter().filter(|i| matches!(i.durum, Durum::Bekliyor)).count();
        match (yuzde, bekleyen) {
            (None, _) => metin().sira.into(),
            (Some(y), 0) => y.into(),
            (Some(y), n) => format!("{y} +{n}"),
        }
    }

    /// Başlıktaki sıra düğmesini ve listesini yeniler.
    fn sirayi_yaz(self: &Rc<Self>) {
        let m = metin();
        while let Some(c) = self.sira_liste.first_child() {
            self.sira_liste.remove(&c);
        }
        let s = self.sira.borrow();
        self.sira_dugme.set_visible(!s.is_empty());
        for i in s.iter() {
            let durum = match &i.durum {
                Durum::Bekliyor => m.sira_bekliyor,
                Durum::Suruyor => m.sira_yapiliyor,
                Durum::Bitti(_) => m.sira_hazir,
                Durum::Olmadi(_) => m.olmadi,
            };
            let r = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&is_adi(&i.istek)))
                .subtitle(durum)
                .activatable(!matches!(i.durum, Durum::Bekliyor))
                .build();
            let sil = gtk::Button::builder()
                .icon_name("window-close-symbolic")
                .tooltip_text(m.sira_kaldir)
                .valign(gtk::Align::Center)
                .css_classes(["flat", "circular"])
                .build();
            r.add_suffix(&sil);
            let (z, no) = (Rc::downgrade(self), i.no);
            sil.connect_clicked(move |_| {
                if let Some(p) = z.upgrade() {
                    let acik = p.yigin.visible_child_name();
                    let suruyor = p.suren.get() == Some(no);
                    p.siradan_cikar(no);
                    // Açık sayfanın işi gittiyse hazırlığa dönülür.
                    let gosterilen = p.gosterilen.get() == Some(no) && matches!(acik.as_deref(), Some("bitti" | "duzelt"));
                    if gosterilen || suruyor && acik.as_deref() == Some("calisma") && p.suren.get().is_none() {
                        p.sayfa("hazirlik");
                    }
                }
            });
            let z = Rc::downgrade(self);
            r.connect_activated(move |_| {
                if let Some(p) = z.upgrade() {
                    p.sira_dugme.popdown();
                    p.goster(Some(no));
                }
            });
            self.sira_liste.append(&r);
        }
        drop(s);
        if self.suren.get().is_none() {
            self.sira_dugme.set_label(&self.sira_adi(None));
        }
    }

    /// Pencere önde değilse sonucu bildirimle duyurur.
    fn bildir(&self, yazi: &str, ad: &str) {
        if let (false, Some(app)) = (self.kok.is_active(), self.kok.application()) {
            let b = gio::Notification::new(yazi);
            b.set_body(Some(ad));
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
                p.sira.borrow_mut().clear();
                p.durdur();
                p.uyusun(true);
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
