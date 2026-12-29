//! Şarkının dalgası ve üzerinde iki tutamakla seçilen bölüm.

use crate::bolum::{self, Ozet};
use crate::proje::EN_KISA;
use gtk::prelude::*;
use gtk::{cairo, gdk};
use std::cell::{Cell, RefCell};
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

/// Tutamağın yakalandığı uzaklık (px).
const YAKIN: f64 = 12.0;
/// Seçimin iki yanında tutamaklara kalan boşluk (px).
const KENAR: f64 = 8.0;

pub fn renk(c: &cairo::Context, r: &gdk::RGBA, alfa: f64) {
    c.set_source_rgba(r.red().into(), r.green().into(), r.blue().into(), f64::from(r.alpha()) * alfa);
}

pub fn yuvarlak(c: &cairo::Context, x: f64, y: f64, en: f64, boy: f64, r: f64) {
    let r = r.min(en / 2.0).min(boy / 2.0);
    c.new_sub_path();
    c.arc(x + en - r, y + r, r, -FRAC_PI_2, 0.0);
    c.arc(x + en - r, y + boy - r, r, 0.0, FRAC_PI_2);
    c.arc(x + r, y + boy - r, r, FRAC_PI_2, PI);
    c.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    c.close_path();
}

/// `a..b` arasının (sn) en yüksek dalgası.
pub fn tepe(dalga: &[f32], a: f32, b: f32) -> f32 {
    let i = (a.max(0.0) * bolum::HZ) as usize;
    let s = ((b.max(0.0) * bolum::HZ).ceil() as usize).max(i + 1).min(dalga.len());
    dalga.get(i..s).map_or(0.0, |d| d.iter().copied().fold(0.0, f32::max))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tutulan {
    Bas,
    Son,
    /// Seçimin tamamı kayar; tutulduğu andaki seçim.
    Hepsi((f32, f32)),
    /// Basılan yerden yeni seçim başlar.
    Yeni(f32),
}

/// Basılan yerde (sn) neyin tutulduğu; `pay` tutamağın saniye olarak genişliği.
fn tutulan((a, b): (f32, f32), t: f32, pay: f32, tamami: bool) -> Tutulan {
    let (da, db) = ((t - a).abs(), (t - b).abs());
    if da.min(db) <= pay {
        return if da < db { Tutulan::Bas } else { Tutulan::Son };
    }
    if !tamami && a < t && t < b { Tutulan::Hepsi((a, b)) } else { Tutulan::Yeni(t) }
}

/// Tutulan parça `t` anına çekilince seçimin yeni hâli; `kay` sürüklenen süre.
fn cek(tut: Tutulan, (a, b): (f32, f32), t: f32, kay: f32, sure: f32) -> (f32, f32) {
    let en_kisa = EN_KISA.min(sure);
    let t = t.clamp(0.0, sure);
    match tut {
        Tutulan::Bas => (t.min(b - en_kisa).max(0.0), b),
        Tutulan::Son => (a, t.max(a + en_kisa).min(sure)),
        Tutulan::Hepsi((a, b)) => {
            let boy = b - a;
            let a = (a + kay).clamp(0.0, sure - boy);
            (a, a + boy)
        }
        Tutulan::Yeni(i) if t >= i => {
            let a = i.min(sure - en_kisa);
            (a, t.max(a + en_kisa))
        }
        Tutulan::Yeni(i) => {
            let b = i.max(en_kisa);
            (t.min(b - en_kisa), b)
        }
    }
}

pub struct Dalga {
    pub alan: gtk::DrawingArea,
    ozet: RefCell<Option<Rc<Ozet>>>,
    secim: Cell<(f32, f32)>,
    calan: Cell<Option<f32>>,
    tut: Cell<Option<Tutulan>>,
    degisti: RefCell<Option<Box<dyn Fn()>>>,
}

impl Dalga {
    pub fn yeni() -> Rc<Self> {
        let alan = gtk::DrawingArea::builder()
            .content_height(78)
            .hexpand(true)
            .css_classes(["tellal-dalga"])
            .build();
        let d = Rc::new(Self {
            alan,
            ozet: RefCell::default(),
            secim: Cell::default(),
            calan: Cell::default(),
            tut: Cell::default(),
            degisti: RefCell::default(),
        });
        let z = Rc::downgrade(&d);
        d.alan.set_draw_func(move |a, c, en, boy| {
            if let Some(d) = z.upgrade() {
                d.ciz(a, c, f64::from(en), f64::from(boy));
            }
        });
        let g = gtk::GestureDrag::new();
        let z = Rc::downgrade(&d);
        g.connect_drag_begin(move |_, x, _| {
            let Some(d) = z.upgrade().filter(|d| d.sure() > 0.0) else { return };
            let pay = d.an(YAKIN + KENAR) - d.an(KENAR);
            d.tut.set(Some(tutulan(d.secim.get(), d.an(x), pay, d.bolum().is_none())));
        });
        let z = Rc::downgrade(&d);
        g.connect_drag_update(move |g, dx, _| {
            let (Some(d), Some((x, _))) = (z.upgrade(), g.start_point()) else { return };
            let Some(t) = d.tut.get() else { return };
            // Titreyen el seçimi bozmasın.
            if matches!(t, Tutulan::Yeni(_)) && dx.abs() < 5.0 {
                return;
            }
            let kay = d.an(KENAR + dx.abs()) * dx.signum() as f32;
            d.sec(cek(t, d.secim.get(), d.an(x + dx), kay, d.sure()));
        });
        let z = Rc::downgrade(&d);
        g.connect_drag_end(move |_, _, _| {
            if let Some(d) = z.upgrade() {
                d.tut.set(None);
            }
        });
        d.alan.add_controller(g);
        let h = gtk::EventControllerMotion::new();
        let z = Rc::downgrade(&d);
        h.connect_motion(move |_, x, _| {
            let Some(d) = z.upgrade().filter(|d| d.sure() > 0.0 && d.tut.get().is_none()) else { return };
            let pay = d.an(YAKIN + KENAR) - d.an(KENAR);
            let ad = match tutulan(d.secim.get(), d.an(x), pay, d.bolum().is_none()) {
                Tutulan::Bas | Tutulan::Son => "ew-resize",
                Tutulan::Hepsi(_) => "grab",
                Tutulan::Yeni(_) => "crosshair",
            };
            d.alan.set_cursor_from_name(Some(ad));
        });
        d.alan.add_controller(h);
        d
    }

    pub fn degisince(&self, f: impl Fn() + 'static) {
        self.degisti.replace(Some(Box::new(f)));
    }

    fn sure(&self) -> f32 {
        self.ozet.borrow().as_ref().map_or(0.0, |o| o.sure)
    }

    /// Ekrandaki yerin şarkıdaki anı.
    fn an(&self, x: f64) -> f32 {
        let en = (f64::from(self.alan.width()) - 2.0 * KENAR).max(1.0);
        (((x - KENAR) / en).clamp(0.0, 1.0) * f64::from(self.sure())) as f32
    }

    /// Yeni şarkı: seçim şarkının tamamı olur.
    pub fn yukle(&self, o: Option<Rc<Ozet>>) {
        self.secim.set((0.0, o.as_ref().map_or(0.0, |o| o.sure)));
        self.calan.set(None);
        self.ozet.replace(o);
        self.haber();
    }

    pub fn ozet(&self) -> Option<Rc<Ozet>> {
        self.ozet.borrow().clone()
    }

    /// Seçilen aralık (sn); şarkının tamamı da olabilir.
    pub fn secim(&self) -> (f32, f32) {
        self.secim.get()
    }

    /// Seçilen bölüm; tutamaklara dokunulmadıysa `None`.
    pub fn bolum(&self) -> Option<(f32, f32)> {
        let (a, b) = self.secim.get();
        (a > 0.05 || b < self.sure() - 0.05).then_some((a, b))
    }

    pub fn sec(&self, (a, b): (f32, f32)) {
        let yuvarla = |t: f32| (t * 100.0).round() / 100.0;
        self.secim.set((yuvarla(a.max(0.0)), yuvarla(b).min(self.sure())));
        self.haber();
    }

    pub fn tamami(&self) {
        self.sec((0.0, self.sure()));
    }

    /// Çalınan yerin çizgisi.
    pub fn cal(&self, t: Option<f32>) {
        if self.calan.replace(t) != t {
            self.alan.queue_draw();
        }
    }

    fn haber(&self) {
        self.alan.queue_draw();
        if let Some(f) = &*self.degisti.borrow() {
            f();
        }
    }

    fn ciz(&self, a: &gtk::DrawingArea, c: &cairo::Context, en: f64, boy: f64) {
        let vurgu = a.color();
        let ozet = self.ozet.borrow();
        let Some(o) = ozet.as_ref().filter(|o| o.sure > 0.0) else { return };
        let ic = en - 2.0 * KENAR;
        let x = |t: f32| KENAR + f64::from(t / o.sure) * ic;
        let (sa, sb) = self.secim.get();
        renk(c, &vurgu, 0.12);
        yuvarlak(c, x(sa), 0.0, x(sb) - x(sa), boy, 6.0);
        let _ = c.fill();
        let adim = 3.0;
        for i in 0..(ic / adim) as usize {
            let t = |i: usize| (i as f64 * adim / ic) as f32 * o.sure;
            let h = (f64::from(tepe(&o.dalga, t(i), t(i + 1))).powf(1.3) * (boy - 16.0)).max(2.0);
            let icte = t(i) >= sa && t(i) <= sb;
            renk(c, &vurgu, if icte { 1.0 } else { 0.3 });
            c.rectangle(KENAR + i as f64 * adim, (boy - h) / 2.0, adim - 1.0, h);
            let _ = c.fill();
        }
        renk(c, &vurgu, 1.0);
        for (t, yan) in [(sa, -1.0), (sb, 0.0)] {
            yuvarlak(c, x(t) + yan * 5.0, 0.0, 5.0, boy, 2.5);
            let _ = c.fill();
        }
        if let Some(t) = self.calan.get() {
            c.set_source_rgb(1.0, 0.45, 0.2);
            c.rectangle(x(t) - 1.0, 0.0, 2.0, boy);
            let _ = c.fill();
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn tutamaklar_ve_suruklemek() {
        let s = (20.0, 50.0);
        assert_eq!(tutulan(s, 20.5, 1.0, false), Tutulan::Bas);
        assert_eq!(tutulan(s, 49.5, 1.0, false), Tutulan::Son);
        assert_eq!(tutulan(s, 30.0, 1.0, false), Tutulan::Hepsi(s));
        assert_eq!(tutulan((0.0, 100.0), 30.0, 1.0, true), Tutulan::Yeni(30.0));
        assert_eq!(cek(Tutulan::Bas, s, 49.0, 0.0, 100.0), (47.0, 50.0));
        assert_eq!(cek(Tutulan::Son, s, 130.0, 0.0, 100.0), (20.0, 100.0));
        assert_eq!(cek(Tutulan::Hepsi(s), s, 0.0, 70.0, 100.0), (70.0, 100.0));
        assert_eq!(cek(Tutulan::Yeni(30.0), s, 44.0, 0.0, 100.0), (30.0, 44.0));
        assert_eq!(cek(Tutulan::Yeni(30.0), s, 10.0, 0.0, 100.0), (10.0, 30.0));
        assert_eq!(cek(Tutulan::Yeni(99.0), s, 99.5, 0.0, 100.0), (97.0, 100.0));
        assert_eq!((tepe(&[0.1, 0.9, 0.2], 0.0, 0.03), tepe(&[], 1.0, 2.0)), (0.9, 0.0));
    }
}
