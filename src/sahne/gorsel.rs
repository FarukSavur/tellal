//! Sözün yanında beliren nesne: yeri ve hareketi.

use super::arac::*;
use super::oyun::{Durus, ONCE};
use super::ses::Ses;
use super::perde::{Acilis, Kapanis};
use super::{Bicim, Kilitler, Marka, Tarz, matris};
use crate::cizim::kare::{Bicimli, HarfCiz, YaziTipi};
use crate::cizim::nesne;
use crate::yonetmen::Hareket;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kaynak {
    /// Motora verilen fotoğrafın sırası.
    Foto(u16),
    Siluet(u16),
}

/// Bir kelimeyle gelecek nesne. Kaynağı yoksa yalnız siren ışığı yanar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gorsel {
    pub kelime: usize,
    pub kaynak: Option<(Kaynak, [f32; 2])>,
    pub hareket: Hareket,
    pub siren: bool,
    /// Kullanıcı seçti: sahne ona göre kurulur, seyreltmede atlanmaz.
    pub elle: bool,
}

/// Sözlere göre seçilmiş, kurguya katılacak görseller.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sus<'a> {
    pub gorseller: &'a [Gorsel],
    /// Kelime sırası ve o kelimeyle zemine gelecek film.
    pub zeminler: &'a [(usize, u16)],
    /// Şarkının anlık sesi; boşsa sözsüz bölümler kendi kendine oynar.
    pub ses: Option<&'a Ses>,
    /// Okuma hızı göstergesi istendi.
    pub hiz: bool,
    pub tarz: Tarz,
    pub acilis: Acilis,
    pub kapanis: Kapanis,
    pub marka: Option<&'a Marka>,
    /// Kafiyeli heceler aynı renkte parlar.
    pub kafiye: bool,
    /// En vurucu satır tek başına, karanlıkta patlar.
    pub punch: bool,
    /// Önceden seçilmiş vurucu satırın ilk ve son kelimesi.
    pub vurucu: Option<(usize, usize)>,
    /// Kullanılacak paletler; boşsa hepsi.
    pub paletler: &'a [usize],
    pub kilit: Option<&'a Kilitler>,
}

/// Nesnenin üst üste gelen katlarından biri.
#[derive(Debug, Clone, Copy)]
struct Kat {
    ag: Bicimli,
    renk: Vec3,
    z: f32,
    derin: f32,
}

#[derive(Debug, Clone)]
pub struct Nesne {
    /// Birlikte geldiği kelimenin sırası.
    pub(super) kelime: usize,
    katlar: Vec<Kat>,
    pub(super) yer: Vec3,
    /// Birim ağın ölçeği.
    olcek: f32,
    pub(super) boyut: Vec3,
    pub(super) bas: f32,
    pub(super) son: f32,
    pub(super) hareket: Hareket,
    /// Dışarının yönü: girişler buradan.
    dis: Vec2,
    /// Sözlerin arkasında, büyük ve soluk durur.
    pub(super) arka: bool,
    /// Arkadayken duvarın rengine karışma oranı.
    soluk: f32,
    /// Sahne sürerken yerini başka görsele bırakır.
    pub(super) ardi: bool,
    tohum: u64,
}

/// Sözlere kalan alan, sözlerin ve nesnenin yeri.
pub(super) fn bol(b: Bicim, alan: Vec2, yan: f32) -> (Vec2, Vec3, Vec3) {
    match b {
        Bicim::Yatay => (alan * Vec2::new(0.60, 1.0), Vec3::X * -yan * 2.95, Vec3::X * yan * 4.7),
        Bicim::Dikey => (alan * Vec2::new(1.0, 0.55), Vec3::Y * -2.3, Vec3::Y * 4.3),
    }
}

impl Nesne {
    pub(super) fn yeni(
        g: &Gorsel,
        (kaynak, boyut): (Kaynak, [f32; 2]),
        b: Bicim,
        yer: Vec3,
        (bas, son): (f32, f32),
        palet: &Palet,
        tohum: u64,
    ) -> Self {
        let olcek = (5.7 / boyut[0].max(0.1)).min(6.0 / boyut[1].max(0.1)).min(7.5);
        let kat = |yazi, harf, renk, z, derin| Kat { ag: Bicimli { harf, yazi, cizgi: false }, renk, z, derin };
        let katlar = match kaynak {
            Kaynak::Foto(n) => vec![kat(YaziTipi::Foto(n), '1', Vec3::ONE, 0.0, 0.34)],
            Kaynak::Siluet(n) => vec![
                kat(YaziTipi::Nesne(n), nesne::TABAN, renk(palet.duvar) * 0.16, -0.16, 0.42),
                kat(YaziTipi::Nesne(n), nesne::ON, renk(palet.vurgu[0]), 0.16, 0.30),
            ],
        };
        Self {
            kelime: g.kelime,
            katlar,
            yer,
            olcek,
            boyut: Vec3::new(boyut[0] * olcek, boyut[1] * olcek, 0.5),
            bas,
            son,
            hareket: g.hareket,
            dis: if b == Bicim::Yatay { Vec2::X * yer.x.signum() } else { Vec2::Y },
            arka: false,
            soluk: 0.0,
            ardi: false,
            tohum,
        }
    }

    /// Nesneyi sözlerin arkasına alır, sahneyi dolduracak kadar büyütür.
    pub(super) fn arkaya(mut self, b: Bicim, soluk: f32) -> Self {
        let sinir = if b == Bicim::Yatay { Vec2::new(12.0, 9.0) } else { Vec2::new(9.0, 12.0) };
        let kat = (sinir.x / self.boyut.x).min(sinir.y / self.boyut.y);
        self.olcek *= kat;
        self.boyut *= Vec3::new(kat, kat, 1.0);
        self.yer = Vec3::Z * -2.0;
        self.dis = if self.tohum & 1 == 0 { Vec2::X } else { -Vec2::X };
        (self.arka, self.soluk) = (true, soluk);
        self
    }

    /// Asıl nesnenin `t` anındaki duruşu.
    pub(super) fn durus(&self, t: f32, vurus: f32) -> Option<Durus> {
        let g = t - self.bas;
        let x = (g + ONCE) / 0.32;
        if x < 0.0 {
            return None;
        }
        let yan = if self.dis.x == 0.0 { 1.0 } else { self.dis.x };
        let mut d = Durus { yer: self.yer, don: Quat::IDENTITY, olcek: 1.0 + 0.03 * vurus, bulanik: 0.0, isik: 0.25 * (-g.max(0.0) * 5.0).exp() };
        let salin = Quat::from_rotation_y(0.22 * (g * 1.5).sin()) * Quat::from_rotation_z(-0.06 * yan + 0.03 * (g * 1.1).sin());
        let giris = 1.0 - as_(x);
        match self.hareket {
            Hareket::Otur | Hareket::Yagar => {
                d.yer += (self.dis * 9.0 * giris).extend(0.0);
                d.don = Quat::from_rotation_z(yan * giris * 0.9) * salin;
            }
            Hareket::Gecer => {
                // Sözlerin arkasından geçip yerine gelir, sahne biterken dışarı çıkar.
                let gel = 1.0 - cik((g + ONCE) / 0.7);
                let git = gir((t - (self.son - 0.45)) / 0.45);
                d.yer.x = self.yer.x - yan * 20.0 * gel + yan * 16.0 * git;
                d.yer.z = -1.3 * ic(gel * 4.0);
                d.yer.y += 0.07 * (g * 17.0).sin().abs();
                d.don = Quat::from_rotation_z(0.012 * (g * 23.0).sin() + yan * 0.10 * (gel - git));
            }
            Hareket::Titrer => {
                let cal = if (g * 1.1).fract() < 0.55 { 1.0 } else { 0.15 };
                d.yer += (self.dis * 9.0 * giris).extend(0.0);
                d.don = salin * Quat::from_rotation_z(0.075 * cal * (g * 58.0).sin());
                d.yer.x += 0.05 * cal * (g * 71.0).sin();
            }
            Hareket::Ucar => {
                let gel = 1.0 - cik((g + ONCE) / 0.8);
                d.yer += Vec3::new(yan * 11.0 * gel, 5.0 * gel, 0.0) + Vec3::new(0.35 * (g * 1.1).sin(), 0.30 * (g * 1.9).sin(), 0.4 * (g * 0.8).sin());
                d.don = Quat::from_rotation_z(0.10 * (g * 1.3).sin() - yan * gel * 0.5) * Quat::from_rotation_y(0.35 * (g * 0.9).sin());
            }
            Hareket::Atar => {
                let v = |m: f32| (-(((g.max(0.0) * 1.35).fract() - m) / 0.07).powi(2)).exp();
                d.olcek = as_(x).max(0.01) * (1.0 + 0.05 * (v(0.1) + 0.7 * v(0.3)) + 0.10 * vurus);
                d.don = salin;
            }
            Hareket::Doner => {
                d.olcek = as_(x).max(0.01) * (1.0 + 0.03 * vurus);
                d.don = Quat::from_rotation_y(0.30 * (g * 0.9).sin()) * Quat::from_rotation_z(-yan * (g * 0.9 + 2.5 * (1.0 - cik(x))));
            }
            Hareket::Duser => {
                let v = ic((g + ONCE) / ONCE);
                let sek = (-g.max(0.0) * 5.0).exp() * (g.max(0.0) * 13.0).sin().abs();
                d.yer.y += 13.0 * (1.0 - v * v) + 0.7 * sek;
                d.don = Quat::from_rotation_z(0.5 * (1.0 - v) + 0.05 * yan) * Quat::from_rotation_y(0.15 * (g * 1.4).sin());
            }
        }
        if self.arka || self.ardi {
            if t >= self.son {
                return None;
            }
            d.olcek *= 1.0 - gir((t - (self.son - 0.35)) / 0.35);
        }
        if self.arka {
            d.yer.z = d.yer.z.min(-1.6);
        }
        Some(d)
    }

    pub(super) fn koy(&self, yer: Vec3, don: Quat, o: f32, (isik, bulanik, sol): (f32, f32, f32), cikti: &mut Vec<HarfCiz>) {
        for k in &self.katlar {
            cikti.push(HarfCiz {
                ag: k.ag,
                yer: matris(yer + don * Vec3::Z * k.z * o, don, Vec3::new(self.olcek * o, self.olcek * o, k.derin * o)),
                renk: k.renk * sol,
                isik,
                bulanik,
                sol: self.soluk,
                duz: false,
            });
        }
    }

    pub(super) fn ciz(&self, t: f32, vurus: f32, bicim: Bicim, cikti: &mut Vec<HarfCiz>) {
        if let Some(d) = self.durus(t, vurus) {
            self.koy(d.yer, d.don, d.olcek, (d.isik, d.bulanik, 1.0), cikti);
        }
        let g = t - self.bas + ONCE;
        if self.hareket != Hareket::Yagar || g < 0.0 {
            return;
        }
        let mut r = Rast::yeni(self.tohum ^ 0x5a);
        let y = bicim.yarim() * 1.35;
        let x = if bicim == Bicim::Yatay { 9.0 } else { 5.0 };
        for i in 0..14 {
            let (a, bas, hiz) = (r.ara(-x, x), r.ara(0.0, 1.1), r.ara(3.6, 6.4));
            let (o, eksen, faz) = (r.ara(0.13, 0.24), r.yon(), r.ara(0.0, TAU));
            let yol = (g - bas) * hiz;
            if yol < 0.0 {
                continue;
            }
            let yer = Vec3::new(a + 0.5 * (t * 1.7 + faz).sin(), y - yol % (2.0 * y), -1.7 - 0.05 * i as f32);
            self.koy(yer, Quat::from_axis_angle(eksen, t * 2.2 + faz), o, (0.0, 0.25, 0.8), cikti);
        }
    }

    pub(super) fn sacik(&self, yer: Vec3, don: Quat, o: f32, g: f32, cikti: &mut Vec<HarfCiz>) {
        self.koy(yer, don, o, (0.0, ic(g * 3.0) * 0.65, 1.0 - 0.45 * ic(g * 2.0)), cikti);
    }
}
