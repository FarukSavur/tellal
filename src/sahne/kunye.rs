//! Giriş sahnesi olmayan videoda ilk saniyelerde köşede duran şarkı adı.

use super::arac::*;
use super::{Baslik, Bicim, hiz::ekran_matrisi};
use crate::cizim::kare::{Bicimli, HarfCiz, Kamera, YaziTipi, sekil};
use crate::cizim::yazi;
use crate::soz;
use glam::{Mat4, Vec3};

const BAS: f32 = 0.4;
pub const SON: f32 = 4.2;

pub fn ciz(b: &Baslik, t: f32, k: &Kamera, bicim: Bicim, (ana, vurgu): (Vec3, Vec3), cikti: &mut Vec<HarfCiz>) {
    if !(BAS..SON).contains(&t) {
        return;
    }
    let gor = cik((t - BAS) / 0.5) * (1.0 - gir((t - SON + 0.4) / 0.4));
    let (taban, olcek) = ekran_matrisi(k, bicim);
    let (x, y) = match bicim {
        Bicim::Yatay => (-8.35, -4.45),
        Bicim::Dikey => (-4.5, -7.6),
    };
    let mut koy = |ag: Bicimli, x: f32, y: f32, en: f32, boy: f32, renk: Vec3| {
        let yer = taban
            * Mat4::from_translation(Vec3::new(x * olcek, y * olcek, 0.0))
            * Mat4::from_scale(Vec3::new(en * olcek, boy * olcek, 0.0005));
        cikti.push(HarfCiz { duz: true, ..HarfCiz::yeni(ag, yer, renk, 0.0) });
    };
    // Soldaki çizgi uzar, yazılar arkasından kayarak gelir.
    let kutu = Bicimli { harf: sekil::KUTU, yazi: YaziTipi::Sekil, cizgi: false };
    let kay = (1.0 - gor) * -0.7;
    let tek = b.ad.is_empty() || b.sanatci.is_empty();
    let yuk = if tek { 0.5 } else { 0.92 };
    koy(kutu, x, y + yuk / 2.0, 0.07, yuk * gor, vurgu);
    if gor < 0.35 {
        return;
    }
    let en_cok = bicim.yarim() * if bicim == Bicim::Yatay { 16.0 / 9.0 } else { 9.0 / 16.0 } * 1.6;
    let mut yaz = |metin: &str, taban_y: f32, boy: f32, renk: Vec3| {
        let (h, en) = yazi::diz(&soz::ekran(metin), YaziTipi::Bebas);
        let boy = boy.min(en_cok / en.max(0.1));
        for h in h {
            let ag = Bicimli { harf: h.harf, yazi: YaziTipi::Bebas, cizgi: false };
            koy(ag, x + 0.25 + kay + h.x * boy, taban_y + h.y * boy, boy, boy, renk);
        }
    };
    if tek {
        yaz(if b.ad.is_empty() { &b.sanatci } else { &b.ad }, y, 0.5, ana);
    } else {
        yaz(&b.ad, y + 0.44, 0.48, ana);
        yaz(&b.sanatci, y, 0.30, vurgu);
    }
}
