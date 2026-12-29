//! Düzeltme sayfası: kelimelerin zamanı ve görselleri.

use crate::anahtar::{self, Hizmet};
use crate::calar::{self, Calar};
use crate::dalga::{renk, tepe, yuvarlak};
use crate::dil::metin;
use crate::gorseller::{self, Degisim, Gorunen};
use crate::is::{Cozum, Istek};
use crate::proje::Zamanli;
use crate::{bolum, ses};
use adw::prelude::*;
use gtk::{cairo, gdk, gdk_pixbuf, gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

const DALGA_BOY: f64 = 58.0;
const SERIT: usize = 3;
const SERIT_BOY: f64 = 30.0;
/// Kelimenin kenarı bu kadar yakından tutulur (px).
const KENAR: f64 = 6.0;
/// En kısa kelime ve iki kelime başı arası (sn).
const EN_KISA: f32 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tutulan {
    Bas,
    Son,
    Hepsi,
}

/// `i` kelimesini yeni yerine koyar; yoluna çıkan komşuları iter. Sıra hiç bozulmaz.
fn yerlestir(z: &mut [Zamanli], i: usize, bas: f32, son: f32, sure: f32) {
    // Önündeki ve ardındaki her kelimeye en az yer kalır.
    let en_az = i as f32 * EN_KISA;
    let en_cok = sure - (z.len() - i) as f32 * EN_KISA;
    let bas = bas.clamp(en_az.min(en_cok), en_cok.max(en_az));
    let son = son.clamp(bas + EN_KISA, sure.max(bas + EN_KISA));
    z[i] = Zamanli { bas, son, kuskulu: false, ..z[i].clone() };
    for j in i + 1..z.len() {
        let once = z[j - 1].son.min(sure - (z.len() - j) as f32 * EN_KISA);
        if z[j].bas >= once {
            break;
        }
        let boy = (z[j].son - z[j].bas).max(EN_KISA);
        z[j].bas = once.max(z[j - 1].bas + EN_KISA);
        z[j].son = if j == i + 1 && z[j].son > z[j].bas + EN_KISA { z[j].son } else { (z[j].bas + boy).min(sure) };
    }
    for j in (0..i).rev() {
        let sonra = z[j + 1].bas;
        if z[j].son <= sonra {
            break;
        }
        z[j].son = sonra;
        z[j].bas = z[j].bas.min(sonra - EN_KISA).max(j as f32 * EN_KISA);
    }
    for j in 1..z.len() {
        z[j - 1].son = z[j - 1].son.min(z[j].bas).max(z[j - 1].bas + 0.02);
    }
}

fn sure_yaz(t: f32) -> String {
    let s = (t.max(0.0) * 100.0).round() as u32;
    format!("{}:{:02}.{:02}", s / 6000, s / 100 % 60, s % 100)
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Hal {
    kelimeler: Vec<Zamanli>,
    /// Kelimede görünen görsel; çizimin numarası yoktur.
    gorseller: BTreeMap<usize, Option<u64>>,
    degisen: BTreeMap<usize, Option<u64>>,
}

pub struct Duzelt {
    pub kok: gtk::Box,
    alan: gtk::DrawingArea,
    kayma: gtk::Adjustment,
    /// Bir saniyenin ekrandaki genişliği (px).
    buyutme: Cell<f64>,
    hal: RefCell<Hal>,
    eskiler: RefCell<Vec<Hal>>,
    secili: Cell<Option<usize>>,
    tut: Cell<Option<(Tutulan, f32, f32)>>,
    calar: Calar,
    ornek: RefCell<Rc<Vec<f32>>>,
    dalga: RefCell<Vec<f32>>,
    sure: Cell<f32>,
    istek: RefCell<Option<Istek>>,
    /// Geç gelen ses ve arama sonuçları bununla ayrılır.
    no: Cell<u64>,
    /// Son görsel araması; eskisinin sonucu yenisinin ızgarasına karışmaz.
    arama: Cell<u64>,
    cal: gtk::Button,
    kelime: gtk::Label,
    zaman: gtk::Label,
    sonraki: gtk::Button,
    geri_al: gtk::Button,
    resim: gtk::Picture,
    resim_yok: gtk::Label,
    kaldir: gtk::Button,
    pub ara: gtk::SearchEntry,
    durum: gtk::Label,
    izgara: gtk::FlowBox,
    baslik: gtk::Label,
    hepsi: gtk::Button,
}

fn dugme(ad: &str, siniflar: &[&str]) -> gtk::Button {
    gtk::Button::builder().label(ad).css_classes(siniflar.to_vec()).build()
}

fn simge(ad: &str, ipucu: &str) -> gtk::Button {
    gtk::Button::builder().icon_name(ad).tooltip_text(ipucu).build()
}

thread_local! {
    /// Küçültülmüş görseller.
    static RESIMLER: RefCell<HashMap<u64, gdk::Texture>> = RefCell::default();
}

/// Görselin küçüğünü arkada hazırlayıp `koy` işlevine verir; hazırsa hemen verir.
fn kucuk_resim(id: u64, koy: impl FnOnce(&gdk::Texture) + 'static) {
    if let Some(d) = RESIMLER.with_borrow(|r| r.get(&id).cloned()) {
        return koy(&d);
    }
    glib::spawn_future_local(async move {
        let s = gio::spawn_blocking(move || {
            let p = gdk_pixbuf::Pixbuf::from_file_at_scale(gorseller::foto_yolu(&gorseller::klasor(), id), 320, 320, true).ok()?;
            let p = p.add_alpha(false, 0, 0, 0).ok()?;
            Some((p.read_pixel_bytes(), p.width(), p.height(), p.rowstride() as usize))
        });
        if let Ok(Some((v, en, boy, satir))) = s.await {
            let d: gdk::Texture = gdk::MemoryTexture::new(en, boy, gdk::MemoryFormat::R8g8b8a8, &v, satir).upcast();
            RESIMLER.with_borrow_mut(|r| r.insert(id, d.clone()));
            koy(&d);
        }
    });
}

/// Izgaradaki görsel düğmesi.
fn kare(id: Option<u64>, alt: Option<&str>) -> gtk::Button {
    let k = gtk::Box::new(gtk::Orientation::Vertical, 4);
    match id {
        Some(id) => {
            let p = gtk::Image::builder().pixel_size(84).build();
            k.append(&p);
            kucuk_resim(id, move |d| p.set_paintable(Some(d)));
        }
        None => {
            let i = gtk::Image::builder().icon_name("image-x-generic-symbolic").pixel_size(36).height_request(84).width_request(84).build();
            k.append(&i);
        }
    }
    if let Some(a) = alt {
        let e = gtk::Label::builder().label(a).css_classes(["caption"]).ellipsize(pango::EllipsizeMode::End).max_width_chars(12).build();
        k.append(&e);
    }
    gtk::Button::builder().child(&k).css_classes(["flat", "tellal-kare"]).build()
}

impl Duzelt {
    /// `bitir`: düzeltilmiş istek ve önizleme mi istendiği. `None` vazgeçmedir.
    pub fn yeni(bitir: impl Fn(Option<(Istek, bool)>) + 'static) -> Rc<Self> {
        use gtk::Orientation::{Horizontal, Vertical};
        let m = metin();
        let kok = gtk::Box::new(Vertical, 12);
        for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_bottom] {
            f(kok.upcast_ref(), 22);
        }
        let ust = gtk::Box::new(Horizontal, 8);
        let cal = simge("media-playback-start-symbolic", m.dinle);
        let kucult = simge("zoom-out-symbolic", m.uzaklas);
        let buyut = simge("zoom-in-symbolic", m.yaklas);
        let geri_al = simge("edit-undo-symbolic", m.geri_al);
        let sonraki = dugme("", &["flat"]);
        let bos = gtk::Box::builder().hexpand(true).build();
        for w in [&cal, &kucult, &buyut, &geri_al] {
            ust.append(w);
        }
        ust.append(&bos);
        ust.append(&sonraki);
        kok.append(&ust);

        let alan = gtk::DrawingArea::builder()
            .content_height((DALGA_BOY + SERIT as f64 * SERIT_BOY + 6.0) as i32)
            .hexpand(true)
            .css_classes(["tellal-dalga"])
            .build();
        let kayma = gtk::Adjustment::new(0.0, 0.0, 1.0, 0.5, 2.0, 1.0);
        let cubuk = gtk::Scrollbar::new(Horizontal, Some(&kayma));
        let cerceve = gtk::Box::new(Vertical, 0);
        cerceve.add_css_class("card");
        cerceve.set_overflow(gtk::Overflow::Hidden);
        cerceve.append(&alan);
        cerceve.append(&cubuk);
        kok.append(&cerceve);
        kok.append(&gtk::Label::builder().label(m.duzelt_ipucu).css_classes(["dim-label", "caption"]).wrap(true).xalign(0.0).build());

        // Solda seçili kelime, sağda görseller.
        let kelime = gtk::Label::builder().css_classes(["title-2"]).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
        let zaman = gtk::Label::builder().css_classes(["dim-label", "numeric"]).xalign(0.0).build();
        let resim = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).height_request(130).build();
        let resim_yok = gtk::Label::builder().css_classes(["dim-label"]).wrap(true).height_request(130).build();
        let kaldir = dugme(m.gorsel_kaldir, &[]);
        let sol = gtk::Box::new(Vertical, 8);
        sol.set_width_request(230);
        for w in [kelime.upcast_ref::<gtk::Widget>(), zaman.upcast_ref(), resim.upcast_ref(), resim_yok.upcast_ref(), kaldir.upcast_ref()] {
            sol.append(w);
        }
        let ara = gtk::SearchEntry::builder().placeholder_text(m.gorsel_ara).hexpand(true).build();
        let hepsi = dugme(m.gorseller_hepsi, &["flat"]);
        let baslik = gtk::Label::builder().css_classes(["heading"]).xalign(0.0).hexpand(true).build();
        let sag_ust = gtk::Box::new(Horizontal, 8);
        sag_ust.append(&baslik);
        sag_ust.append(&hepsi);
        let durum = gtk::Label::builder().css_classes(["dim-label"]).wrap(true).xalign(0.0).visible(false).build();
        let izgara = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .column_spacing(6)
            .row_spacing(6)
            .halign(gtk::Align::Start)
            .max_children_per_line(12)
            .min_children_per_line(2)
            .valign(gtk::Align::Start)
            .build();
        let kaydir = gtk::ScrolledWindow::builder().child(&izgara).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        let sag = gtk::Box::new(Vertical, 8);
        sag.set_hexpand(true);
        sag.append(&ara);
        sag.append(&sag_ust);
        sag.append(&durum);
        sag.append(&kaydir);
        let orta = gtk::Box::new(Horizontal, 22);
        orta.set_vexpand(true);
        orta.append(&sol);
        orta.append(&sag);
        kok.append(&orta);

        let vazgec = dugme(m.vazgec, &["pill"]);
        let onizle = dugme(m.onizle, &["pill"]);
        let yap = dugme(m.yap, &["pill", "suggested-action"]);
        let alt = gtk::Box::new(Horizontal, 12);
        alt.set_halign(gtk::Align::Center);
        for d in [&vazgec, &onizle, &yap] {
            alt.append(d);
        }
        kok.append(&alt);

        let d = Rc::new(Self {
            kok,
            alan,
            kayma,
            buyutme: Cell::new(150.0),
            hal: RefCell::default(),
            eskiler: RefCell::default(),
            secili: Cell::default(),
            tut: Cell::default(),
            calar: Calar::default(),
            ornek: RefCell::default(),
            dalga: RefCell::default(),
            sure: Cell::default(),
            istek: RefCell::default(),
            no: Cell::default(),
            arama: Cell::default(),
            cal,
            kelime,
            zaman,
            sonraki,
            geri_al,
            resim,
            resim_yok,
            kaldir,
            ara,
            durum,
            izgara,
            baslik,
            hepsi,
        });
        d.olaylar();
        let bitir = Rc::new(bitir);
        for (b, ne) in [(&vazgec, None), (&onizle, Some(true)), (&yap, Some(false))] {
            let (z, f) = (Rc::downgrade(&d), bitir.clone());
            b.connect_clicked(move |_| {
                if let Some(d) = z.upgrade() {
                    d.calar.dur();
                    f(ne.and_then(|o| Some((d.duzeltilmis()?, o))));
                }
            });
        }
        let bagla = |b: &gtk::Button, f: fn(&Rc<Self>)| {
            let z = Rc::downgrade(&d);
            b.connect_clicked(move |_| {
                if let Some(d) = z.upgrade() {
                    f(&d);
                }
            });
        };
        bagla(&kucult, |d| d.yaklas(1.0 / 1.5));
        bagla(&buyut, |d| d.yaklas(1.5));
        bagla(&d.cal, |d| {
            if d.calar.konum().is_some() {
                d.calar.dur();
            } else {
                let a = d.secili.get().map_or(d.kayma.value() as f32, |i| d.hal.borrow().kelimeler[i].bas - 0.5);
                d.dinle(a, d.sure.get());
            }
        });
        bagla(&d.geri_al, |d| {
            let eski = d.eskiler.borrow_mut().pop();
            if let Some(h) = eski {
                let onceki = d.hal.replace(h);
                if onceki.gorseller != d.hal.borrow().gorseller {
                    d.gorselleri_goster();
                }
                d.tazele();
            }
        });
        bagla(&d.sonraki, |d| {
            let i = {
                let h = d.hal.borrow();
                let ilk = d.secili.get().map_or(0, |i| i + 1);
                let n = h.kelimeler.len();
                (0..n).map(|k| (ilk + k) % n).find(|&i| h.kelimeler[i].kuskulu)
            };
            if let Some(i) = i {
                d.sec(Some(i), true);
            }
        });
        bagla(&d.kaldir, |d| {
            if let Some(i) = d.secili.get() {
                d.gorsel_koy(i, None);
            }
        });
        bagla(&d.hepsi, |d| d.gorselleri_goster());
        d
    }

    fn olaylar(self: &Rc<Self>) {
        let z = Rc::downgrade(self);
        self.alan.set_draw_func(move |a, c, en, boy| {
            if let Some(d) = z.upgrade() {
                d.ciz(a, c, f64::from(en), f64::from(boy));
            }
        });
        let z = Rc::downgrade(self);
        self.alan.connect_resize(move |_, _, _| {
            if let Some(d) = z.upgrade() {
                d.sigdir(d.kayma.value());
            }
        });
        let a = self.alan.clone();
        self.kayma.connect_value_changed(move |_| a.queue_draw());
        let g = gtk::GestureDrag::new();
        let z = Rc::downgrade(self);
        g.connect_drag_begin(move |_, x, y| {
            let Some(d) = z.upgrade() else { return };
            let Some((i, t)) = d.nerede(x, y) else {
                // Dalgaya basılınca oradan çalar.
                if y < DALGA_BOY {
                    d.dinle(d.an(x), d.sure.get());
                }
                return;
            };
            d.sec(Some(i), false);
            let (bas, son) = {
                let h = d.hal.borrow();
                (h.kelimeler[i].bas, h.kelimeler[i].son)
            };
            d.tut.set(Some((t, bas, son)));
        });
        let z = Rc::downgrade(self);
        g.connect_drag_update(move |_, dx, _| {
            let Some(d) = z.upgrade() else { return };
            let (Some((t, bas, son)), Some(i)) = (d.tut.get(), d.secili.get()) else { return };
            let suruyor = d.eskiler.borrow().last().is_some_and(|h| h.kelimeler.is_empty());
            if dx.abs() < 3.0 && !suruyor {
                return;
            }
            if !suruyor {
                d.sakla();
                // Boş kayıt: sürükleme sürüyor, bitince silinir.
                d.eskiler.borrow_mut().push(Hal::default());
            }
            let k = (dx / d.buyutme.get()) as f32;
            let (bas, son) = match t {
                Tutulan::Bas => ((bas + k).min(son - EN_KISA), son),
                Tutulan::Son => (bas, son + k),
                Tutulan::Hepsi => (bas + k, son + k),
            };
            {
                // İtilen komşular el geri gelince yerine dönsün diye hep ilk hâlden hesaplanır.
                let e = d.eskiler.borrow();
                let ilk = &e[e.len() - 2];
                let mut h = d.hal.borrow_mut();
                h.kelimeler.clone_from(&ilk.kelimeler);
                yerlestir(&mut h.kelimeler, i, bas, son, d.sure.get());
            }
            d.kelimeyi_yaz();
            d.alan.queue_draw();
        });
        let z = Rc::downgrade(self);
        g.connect_drag_end(move |_, _, _| {
            let Some(d) = z.upgrade() else { return };
            if d.tut.take().is_none() {
                return;
            }
            let mut e = d.eskiler.borrow_mut();
            if e.last().is_some_and(|h| h.kelimeler.is_empty()) {
                e.pop();
            }
            drop(e);
            d.tazele();
            d.kelimeyi_dinle();
        });
        self.alan.add_controller(g);
        let h = gtk::EventControllerMotion::new();
        let z = Rc::downgrade(self);
        h.connect_motion(move |_, x, y| {
            let Some(d) = z.upgrade().filter(|d| d.tut.get().is_none()) else { return };
            d.alan.set_cursor_from_name(match d.nerede(x, y) {
                Some((_, Tutulan::Hepsi)) => Some("grab"),
                Some(_) => Some("ew-resize"),
                None => None,
            });
        });
        self.alan.add_controller(h);
        let t = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        let z = Rc::downgrade(self);
        t.connect_scroll(move |t, dx, dy| {
            let Some(d) = z.upgrade() else { return glib::Propagation::Proceed };
            if t.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) {
                d.yaklas(0.85f64.powf(dy));
            } else {
                d.kayma.set_value(d.kayma.value() + (dx + dy) * d.kayma.page_size() * 0.12);
            }
            glib::Propagation::Stop
        });
        self.alan.add_controller(t);
        let z = Rc::downgrade(self);
        self.ara.connect_activate(move |_| {
            if let Some(d) = z.upgrade() {
                d.gorsel_ara();
            }
        });
        // Çalarken çizgi yürür.
        let z = Rc::downgrade(self);
        self.alan.add_tick_callback(move |_, _| {
            let Some(d) = z.upgrade() else { return glib::ControlFlow::Break };
            let k = d.calar.konum();
            let ad = if k.is_some() { "media-playback-stop-symbolic" } else { "media-playback-start-symbolic" };
            if d.cal.icon_name().as_deref() != Some(ad) {
                d.cal.set_icon_name(ad);
                d.alan.queue_draw();
            }
            if let Some(t) = k {
                let (v, s) = (d.kayma.value(), d.kayma.page_size());
                if f64::from(t) > v + s * 0.92 || f64::from(t) < v {
                    d.kayma.set_value(f64::from(t) - s * 0.1);
                }
                d.alan.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }

    /// Bitmiş bir işin sözlerini ve görsellerini açar.
    pub fn ac(self: &Rc<Self>, istek: &Istek, cozum: &Cozum) {
        self.kapat();
        let no = self.no.get();
        let degisen = istek.degisen.iter().map(|d| (d.kelime, d.foto)).collect();
        let gorseller = cozum.gorseller.iter().map(|g: &Gorunen| (g.kelime, g.foto)).collect();
        self.hal.replace(Hal { kelimeler: cozum.kelimeler.clone(), gorseller, degisen });
        self.sure.set(cozum.kelimeler.last().map_or(1.0, |k| k.son + 0.5));
        self.istek.replace(Some(Istek { ilk: Some(cozum.ilk), ..istek.clone() }));
        self.kayma.set_value(0.0);
        self.sigdir(0.0);
        self.gorselleri_goster();
        self.sec(None, false);
        let (sarki, bolum) = (istek.sarki.clone(), istek.bolum);
        let z = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let s = gio::spawn_blocking(move || {
                let mut o = ses::oku(&sarki, calar::HZ, 1).ok()?;
                if let Some((a, b)) = bolum {
                    let yer = |t: f32| ((t.max(0.0) * calar::HZ as f32) as usize).min(o.len());
                    o = o[yer(a)..yer(b)].to_vec();
                }
                let d = bolum::dalga(&o, calar::HZ);
                Some((o, d))
            })
            .await;
            let Some(d) = z.upgrade().filter(|d| d.no.get() == no) else { return };
            if let Ok(Some((o, dalga))) = s {
                d.sure.set(o.len() as f32 / calar::HZ as f32);
                d.ornek.replace(Rc::new(o));
                d.dalga.replace(dalga);
                d.sigdir(d.kayma.value());
                // İlk kuşkulu kelimeyle başlanır; yoksa ilk kelimeyle.
                let i = d.hal.borrow().kelimeler.iter().position(|k| k.kuskulu).unwrap_or(0);
                if d.secili.get().is_none() && !d.hal.borrow().kelimeler.is_empty() {
                    d.sec(Some(i), false);
                }
            }
        });
    }

    /// Sayfadan çıkılırken: ses susar, bellekteki şarkı bırakılır.
    pub fn kapat(&self) {
        self.calar.dur();
        self.no.set(self.no.get() + 1);
        self.secili.set(None);
        self.tut.set(None);
        self.eskiler.borrow_mut().clear();
        self.ornek.replace(Rc::default());
        self.dalga.borrow_mut().clear();
    }

    /// Kaydedilmeden bırakılan düzeltmeler; değişiklik yoksa `None`.
    pub fn taslak(&self) -> Option<(Istek, Vec<Gorunen>)> {
        if self.eskiler.borrow().is_empty() {
            return None;
        }
        let g = self.hal.borrow().gorseller.iter().map(|(&kelime, &foto)| Gorunen { kelime, foto }).collect();
        Some((self.duzeltilmis()?, g))
    }

    fn duzeltilmis(&self) -> Option<Istek> {
        let mut i = self.istek.borrow().clone()?;
        let h = self.hal.borrow();
        i.kelimeler = Some(h.kelimeler.clone());
        i.degisen = h.degisen.iter().map(|(&kelime, &foto)| Degisim { kelime, foto }).collect();
        Some(i)
    }

    fn sakla(&self) {
        let h = self.hal.borrow().clone();
        self.eskiler.borrow_mut().push(h);
    }

    fn an(&self, x: f64) -> f32 {
        (self.kayma.value() + x / self.buyutme.get()) as f32
    }

    fn yer(&self, t: f32) -> f64 {
        (f64::from(t) - self.kayma.value()) * self.buyutme.get()
    }

    /// Fare altındaki kelime ve tutulan yanı.
    fn nerede(&self, x: f64, y: f64) -> Option<(usize, Tutulan)> {
        let s = ((y - DALGA_BOY) / SERIT_BOY).floor();
        if !(0.0..SERIT as f64).contains(&s) {
            return None;
        }
        let h = self.hal.borrow();
        let uzak = |k: &Zamanli| (self.yer(k.bas) - x).max(x - self.yer(k.son)).max(0.0);
        let (i, k) = h
            .kelimeler
            .iter()
            .enumerate()
            .skip(s as usize)
            .step_by(SERIT)
            .min_by(|a, b| uzak(a.1).total_cmp(&uzak(b.1)))
            .filter(|k| uzak(k.1) < KENAR)?;
        let (a, b) = (self.yer(k.bas), self.yer(k.son));
        // Dar kelimede ortası da tutulabilsin.
        let pay = KENAR.min((b - a) / 4.0);
        let t = if x < a + pay { Tutulan::Bas } else if x > b - pay { Tutulan::Son } else { Tutulan::Hepsi };
        Some((i, t))
    }

    /// Kaydırma çubuğunu görünen genişliğe uydurur.
    fn sigdir(&self, bas: f64) {
        let gorunen = f64::from(self.alan.width().max(1)) / self.buyutme.get();
        let sure = f64::from(self.sure.get()).max(gorunen);
        self.kayma.configure(bas.clamp(0.0, sure - gorunen), 0.0, sure, 0.5, gorunen * 0.8, gorunen);
        self.alan.queue_draw();
    }

    fn yaklas(&self, k: f64) {
        let orta = self.kayma.value() + self.kayma.page_size() / 2.0;
        let en = f64::from(self.alan.width().max(1));
        self.buyutme.set((self.buyutme.get() * k).clamp(30.0, 600.0));
        self.sigdir(orta - en / self.buyutme.get() / 2.0);
    }

    fn dinle(&self, a: f32, b: f32) {
        self.calar.cal(&self.ornek.borrow(), a, b);
    }

    fn kelimeyi_dinle(&self) {
        if let Some(i) = self.secili.get() {
            let (a, b) = {
                let h = self.hal.borrow();
                (h.kelimeler[i].bas, h.kelimeler[i].son)
            };
            self.dinle(a - 0.05, b + 0.1);
        }
    }

    pub fn sec(self: &Rc<Self>, i: Option<usize>, git: bool) {
        self.secili.set(i);
        if let (Some(i), true) = (i, git) {
            let bas = self.hal.borrow().kelimeler[i].bas;
            self.kayma.set_value(f64::from(bas) - self.kayma.page_size() / 2.0);
            self.kelimeyi_dinle();
        }
        self.tazele();
    }

    fn kelimeyi_yaz(&self) {
        let h = self.hal.borrow();
        let k = self.secili.get().and_then(|i| h.kelimeler.get(i));
        self.kelime.set_label(k.map_or(metin().kelime_sec, |k| &k.metin));
        self.zaman.set_label(&k.map(|k| format!("{} – {}", sure_yaz(k.bas), sure_yaz(k.son))).unwrap_or_default());
    }

    fn tazele(self: &Rc<Self>) {
        let m = metin();
        self.kelimeyi_yaz();
        self.geri_al.set_sensitive(!self.eskiler.borrow().is_empty());
        let (kuskulu, gorsel) = {
            let h = self.hal.borrow();
            let n = h.kelimeler.iter().filter(|k| k.kuskulu).count();
            (n, self.secili.get().and_then(|i| h.gorseller.get(&i).copied()))
        };
        self.sonraki.set_visible(kuskulu > 0);
        self.sonraki.set_label(&(m.sonraki_kuskulu)(kuskulu));
        let resim = gorsel.flatten();
        self.resim.set_visible(resim.is_some());
        self.resim.set_paintable(None::<&gdk::Texture>);
        self.resim_yok.set_visible(resim.is_none());
        if let Some(id) = resim {
            let z = Rc::downgrade(self);
            kucuk_resim(id, move |t| {
                // Bu arada başka kelime seçilmiş olabilir.
                if let Some(d) = z.upgrade()
                    && d.secili.get().and_then(|i| d.hal.borrow().gorseller.get(&i).copied()).flatten() == Some(id)
                {
                    d.resim.set_paintable(Some(t));
                }
            });
        }
        self.resim_yok.set_label(if gorsel.is_some() { m.gorsel_cizim } else { m.gorsel_yok });
        self.kaldir.set_visible(gorsel.is_some());
        self.ara.set_sensitive(self.secili.get().is_some());
        self.alan.queue_draw();
    }

    fn izgarayi_bosalt(&self) {
        while let Some(c) = self.izgara.first_child() {
            self.izgara.remove(&c);
        }
    }

    /// Videoda görünen görseller ve kelimeleri.
    fn gorselleri_goster(self: &Rc<Self>) {
        let m = metin();
        self.arama.set(self.arama.get() + 1);
        self.izgarayi_bosalt();
        self.baslik.set_label(m.gorseller);
        self.hepsi.set_visible(false);
        let l: Vec<(usize, Option<u64>, String)> = {
            let h = self.hal.borrow();
            h.gorseller.iter().filter_map(|(&i, &g)| Some((i, g, h.kelimeler.get(i)?.metin.clone()))).collect()
        };
        self.durum.set_visible(l.is_empty());
        self.durum.set_label(m.gorsel_hic);
        for (i, g, ad) in l {
            let b = kare(g, Some(&ad));
            let z = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(d) = z.upgrade() {
                    d.sec(Some(i), true);
                }
            });
            self.izgara.append(&b);
        }
    }

    /// Seçili kelimenin görselini değiştirir; `None` görseli kaldırır.
    fn gorsel_koy(self: &Rc<Self>, i: usize, foto: Option<u64>) {
        self.sakla();
        {
            let mut h = self.hal.borrow_mut();
            h.degisen.insert(i, foto);
            match foto {
                Some(_) => h.gorseller.insert(i, foto),
                None => h.gorseller.remove(&i),
            };
        }
        self.gorselleri_goster();
        self.tazele();
    }

    fn gorsel_ara(self: &Rc<Self>) {
        let sorgu = self.ara.text().trim().to_string();
        if sorgu.is_empty() || self.secili.get().is_none() {
            return;
        }
        let m = metin();
        self.izgarayi_bosalt();
        self.baslik.set_label(m.gorsel_sonuclar);
        self.hepsi.set_visible(true);
        self.durum.set_visible(true);
        self.durum.set_label(m.gorsel_araniyor);
        self.arama.set(self.arama.get() + 1);
        let no = (self.no.get(), self.arama.get());
        let z = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let anahtar = anahtar::oku(Hizmet::Pixabay).await;
            let var = anahtar.is_some();
            let sonuc = gio::spawn_blocking(move || {
                anahtar.map(|a| gorseller::sec_ve_indir(&a, &sorgu, &gorseller::klasor(), 18))
            })
            .await;
            let Some(d) = z.upgrade() else { return };
            // Bu arada başka video açıldı, listeye dönüldü ya da yeniden arandı.
            if (d.no.get(), d.arama.get()) != no {
                return;
            }
            let l = match sonuc {
                Ok(Some(Ok(l))) => l,
                Ok(Some(Err(e))) => {
                    d.durum.set_label(&e.to_string());
                    return;
                }
                _ => Vec::new(),
            };
            d.durum.set_visible(l.is_empty());
            d.durum.set_label(if var { m.gorsel_bulunmadi } else { m.gorsel_anahtar });
            for id in l {
                let b = kare(Some(id), None);
                let z = Rc::downgrade(&d);
                b.connect_clicked(move |_| {
                    if let Some(d) = z.upgrade()
                        && let Some(i) = d.secili.get()
                    {
                        d.gorsel_koy(i, Some(id));
                    }
                });
                d.izgara.append(&b);
            }
        });
    }

    fn ciz(&self, a: &gtk::DrawingArea, c: &cairo::Context, en: f64, _boy: f64) {
        let vurgu = a.color();
        let yazi = a.parent().map_or(vurgu, |p| p.color());
        let dalga = self.dalga.borrow();
        for i in 0..(en / 3.0) as usize {
            let x = i as f64 * 3.0;
            let h = (f64::from(tepe(&dalga, self.an(x), self.an(x + 3.0))).powf(1.3) * (DALGA_BOY - 12.0)).max(1.0);
            renk(c, &vurgu, 0.55);
            c.rectangle(x, (DALGA_BOY - h) / 2.0, 2.0, h);
            let _ = c.fill();
        }
        let h = self.hal.borrow();
        let duzen = a.create_pango_layout(None);
        duzen.set_ellipsize(pango::EllipsizeMode::End);
        for (i, k) in h.kelimeler.iter().enumerate() {
            let (x, son) = (self.yer(k.bas), self.yer(k.son));
            // Yazı, aynı şeritteki sonraki kelimeye kadar taşabilir.
            let sinir = h.kelimeler.get(i + SERIT).map_or(en, |s| self.yer(s.bas) - 4.0);
            if sinir < 0.0 || x > en {
                continue;
            }
            let y = DALGA_BOY + (i % SERIT) as f64 * SERIT_BOY;
            let secili = self.secili.get() == Some(i);
            let sari = gdk::RGBA::new(0.95, 0.62, 0.1, 1.0);
            let r = if k.kuskulu { &sari } else { &vurgu };
            if secili {
                // Sesin neresine düştüğü dalgada da görünür.
                renk(c, r, 0.25);
                c.rectangle(x, 0.0, (son - x).max(1.0), DALGA_BOY);
                let _ = c.fill();
            }
            yuvarlak(c, x, y + 2.0, (son - x).max(3.0), SERIT_BOY - 4.0, 5.0);
            renk(c, r, if secili { 0.8 } else { 0.3 });
            let _ = c.fill();
            let gorselli = h.gorseller.contains_key(&i);
            if gorselli {
                renk(c, r, 1.0);
                c.rectangle(x, y + SERIT_BOY - 5.0, (son - x).max(3.0), 3.0);
                let _ = c.fill();
            }
            duzen.set_text(&k.metin);
            let yer = (sinir - x - 5.0).max(8.0);
            duzen.set_width((yer * f64::from(pango::SCALE)) as i32);
            renk(c, &yazi, 1.0);
            c.move_to(x + 5.0, y + 5.0);
            pangocairo::functions::show_layout(c, &duzen);
        }
        if let Some(t) = self.calar.konum() {
            c.set_source_rgb(1.0, 0.45, 0.2);
            c.rectangle(self.yer(t) - 1.0, 0.0, 2.0, DALGA_BOY + SERIT as f64 * SERIT_BOY);
            let _ = c.fill();
        }
    }
}


#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn itilen_kelimeler_sirasini_korur() {
        let k = |bas: f32| Zamanli { bas, son: bas + 0.4, kuskulu: true, ..Default::default() };
        let ilk = vec![k(1.0), k(1.5), k(2.0), k(2.5), k(9.0)];
        let dene = |i, bas, son| {
            let mut z = ilk.clone();
            yerlestir(&mut z, i, bas, son, 10.0);
            for c in z.windows(2) {
                assert!(c[0].bas < c[1].bas && c[0].son <= c[1].bas + 1e-4 && c[0].bas < c[0].son, "{z:?}");
            }
            assert!(z[0].bas >= 0.0 && z[4].son <= 10.0 + 1e-4 && !z[i].kuskulu);
            z
        };
        // Boşluğa taşınan kelime komşularına dokunmaz.
        let z = dene(1, 1.55, 1.9);
        assert_eq!((z[0].bas, z[2].bas), (1.0, 2.0));
        // İleri itilen kelime öndekileri iter, uzaktakine dokunmaz.
        let z = dene(1, 2.6, 3.0);
        assert!(z[2].bas >= 2.99 && z[3].bas > z[2].bas && z[4].bas == 9.0);
        // Geri çekilen kelime arkadakileri sıkıştırır.
        let z = dene(2, 0.9, 1.3);
        assert!(z[1].son <= 0.9 + 1e-4 && z[3].bas == 2.5);
        dene(0, 50.0, 60.0);
        dene(4, -5.0, 1.0);
        dene(2, 2.0, 99.0);
        assert_eq!((sure_yaz(65.249), sure_yaz(-1.0)), ("1:05.25".into(), "0:00.00".into()));
    }
}
