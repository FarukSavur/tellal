//! Ekrana yapışık yazılar: söz hemen başlıyorsa ilk saniyelerin ad kartı ve hep duran hesap imzası.

use super::arac::*;
use super::perde::zit;
use super::ses::{BANT, Ses};
use super::{Baslik, Bicim, Marka, hiz::ekran_matrisi};
use crate::cizim::kare::{Bicimli, HarfCiz, Kamera, YaziTipi, sekil};
use crate::cizim::yazi;
use crate::soz;
use glam::{Mat4, Vec3};

/// Kartın kaldığı süre (sn).
pub const SON: f32 = 4.7;
const KUTU: Bicimli = Bicimli { harf: sekil::KUTU, yazi: YaziTipi::Sekil, cizgi: false };

struct Kalem<'a> {
    taban: Mat4,
    olcek: f32,
    cikti: &'a mut Vec<HarfCiz>,
}

impl Kalem<'_> {
    /// `kat` büyüdükçe öne gelir.
    fn koy(&mut self, ag: Bicimli, (x, y): (f32, f32), kat: f32, (en, boy): (f32, f32), renk: Vec3) {
        if en <= 0.001 || boy <= 0.001 {
            return;
        }
        let o = self.olcek;
        let yer = self.taban * Mat4::from_translation(Vec3::new(x * o, y * o, kat * 0.001)) * Mat4::from_scale(Vec3::new(en * o, boy * o, 0.0004));
        self.cikti.push(HarfCiz { duz: true, ..HarfCiz::yeni(ag, yer, renk, 0.0) });
    }
}

/// Kartın görünme oranı: kamera sözlere bu kadar yer açar.
pub fn yer(t: f32) -> f32 {
    yumusak(1.0 - (t - SON + 0.5) / 0.6)
}

pub fn ciz(b: &Baslik, t: f32, k: &Kamera, bicim: Bicim, vurgu: Vec3, cikti: &mut Vec<HarfCiz>) {
    if t >= SON {
        return;
    }
    // İlk karede ad okunmaya başlamıştır.
    let giris = t + 0.22;
    let (taban, olcek) = ekran_matrisi(k, bicim);
    let mut kalem = Kalem { taban, olcek, cikti };
    let (x, y, en_cok) = match bicim {
        Bicim::Yatay => (-8.35, -4.5, 9.0),
        Bicim::Dikey => (-4.45, 4.1, 8.2),
    };
    let koyu = Vec3::splat(0.012);
    let satirlar: [(&String, f32, Vec3); 2] = [(&b.sanatci, 0.50, vurgu), (&b.ad, 0.90, koyu)];
    let mut taban_y = y;
    // Alttan üste: önce şarkının adı, üstünde sanatçı. İlk karede kart zaten açılmaktadır.
    for (i, (metin, boy, zemin)) in satirlar.into_iter().rev().filter(|s| !s.0.trim().is_empty()).enumerate() {
        let gec = 0.16 * i as f32;
        let ac = cik((giris - gec) / 0.55);
        let kapan = gir((t - SON + 0.55 - gec) / 0.4);
        let (h, en) = yazi::diz(&soz::ekran(metin.trim()), YaziTipi::Bebas);
        let boy = boy.min(en_cok / en.max(0.1));
        let (tam, yuk) = (en * boy + 0.44, boy + 0.30);
        // Levha soldan açılır, kapanırken sağa doğru silinir.
        let (sol, sag) = (x + tam * kapan, x + tam * ac);
        kalem.koy(KUTU, ((sol + sag) / 2.0, taban_y + yuk / 2.0), i as f32 * 0.2, (sag - sol, yuk), zemin);
        for (n, h) in h.iter().enumerate() {
            let hx = x + 0.22 + h.x * boy;
            let u = as_((giris - 0.12 - gec - 0.018 * n as f32) / 0.3);
            if giris < 0.12 + gec + 0.018 * n as f32 || hx + h.en * boy / 2.0 > sag || hx - h.en * boy / 2.0 < sol {
                continue;
            }
            let ag = Bicimli { harf: h.harf, yazi: YaziTipi::Bebas, cizgi: false };
            kalem.koy(ag, (hx, taban_y + 0.15 + h.y * boy), 1.0 + i as f32 * 0.2, (boy, boy * u.max(0.05)), zit(zemin));
        }
        taban_y += yuk;
    }
}

/// Hesap adı ve sesle oynayan küçük çubuklar.
pub fn imza(m: &Marka, t: f32, k: &Kamera, bicim: Bicim, ses: &Ses, gor: f32, cikti: &mut Vec<HarfCiz>) {
    if m.hesap.is_empty() || gor <= 0.02 {
        return;
    }
    let (taban, olcek) = ekran_matrisi(k, bicim);
    let mut kalem = Kalem { taban, olcek, cikti };
    let (h, en) = yazi::diz(&m.yazi(), YaziTipi::Anton);
    let boy = if bicim == Bicim::Yatay { 0.34 } else { 0.36 };
    let tam = 0.60 + en * boy;
    // Yatayda sağ üst köşe; dikeyde Reels düğmelerinin örtmediği üst orta.
    let (x, y) = match bicim {
        Bicim::Yatay => (8.45 - tam, 4.25),
        Bicim::Dikey => (-tam / 2.0, 6.55),
    };
    let y = y + 0.4 * (1.0 - gor);
    let mut cift = |ag, yer: (f32, f32), olc: (f32, f32), renk| {
        // Koyu gölge açık zeminde de okutur.
        for (dx, dy) in [(0.022, -0.022), (-0.012, 0.012), (0.022, 0.012), (-0.012, -0.022)] {
            kalem.koy(ag, (yer.0 + dx, yer.1 + dy), 3.0, olc, Vec3::splat(0.012));
        }
        kalem.koy(ag, yer, 3.6, olc, renk);
    };
    for i in 0..4 {
        let guc = ses.bant(t, i * (BANT - 1) / 3);
        let b = boy * (0.30 + 0.75 * guc);
        let renk = if i == 2 { renk(MARKA_KIRMIZI) } else { Vec3::splat(0.92) };
        cift(KUTU, (x + 0.05 + 0.13 * i as f32, y + boy / 2.0), (0.09, b), renk);
    }
    for h in h {
        let ag = Bicimli { harf: h.harf, yazi: YaziTipi::Anton, cizgi: false };
        cift(ag, (x + 0.60 + h.x * boy, y + h.y * boy), (boy, boy), Vec3::splat(0.92));
    }
}

/// Geri sarma işareti: sola bakan iki ok.
pub fn geri_isareti(g: f32, k: &Kamera, bicim: Bicim, cikti: &mut Vec<HarfCiz>) {
    let (taban, olcek) = ekran_matrisi(k, bicim);
    for i in 0..2 {
        let parla = if (g * 6.0 + i as f32 * 0.5).fract() < 0.6 { 1.0 } else { 0.35 };
        for (kat, boy, renk) in [(4.0, 1.55, Vec3::splat(0.012)), (4.4, 1.3, Vec3::splat(0.92 * parla))] {
            let yer = taban
                * Mat4::from_translation(Vec3::new((i as f32 * 1.15 - 0.575) * olcek, 0.0, kat * 0.001))
                * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2)
                * Mat4::from_scale(Vec3::new(boy * olcek, boy * olcek * 0.9, 0.0004));
            let ag = Bicimli { harf: sekil::UCGEN, yazi: YaziTipi::Sekil, cizgi: false };
            cikti.push(HarfCiz { duz: true, ..HarfCiz::yeni(ag, yer, renk, 0.0) });
        }
    }
}
