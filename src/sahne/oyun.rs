//! Tek sahne: harflerin yeri, girişi, bekleyişi, dağılması.

use super::ara::Ara;
use super::gezi::Gezi;
use super::perde::Perde;
use super::fizik::{Cikis, Cisim, Iz};
use super::gorsel::Nesne;
use super::ses::Ses;
use super::{Bicim, arac::*, fizik, matris};
use crate::cizim::kare::{Bicimli, FILMLI, HarfCiz};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::PI;

/// Kelimenin söylenmeden önce harekete başladığı süre.
pub const ONCE: f32 = 0.15;
const GIRIS: f32 = 0.22;
/// Çarpışmada gelen kelimenin çıkış uzaklığı ve yol süresi.
pub const CARPMA_X: f32 = 22.0;
pub const CARPMA_SURE: f32 = 0.2;
const TUNEL_SURE: f32 = 0.28;
/// Dağılan parçalar arasında nesnenin sırası.
const NESNE: usize = usize::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Giris {
    /// Yandan fırlar.
    Savur,
    /// Yukarıdan düşüp çarpar.
    Dus,
    /// Kameranın dibinden dev boyda gelir, uzaklaşıp yerine oturur.
    Uzaklas,
    /// Menteşe gibi açılır.
    Kapak,
    /// Harf harf belirir.
    Daktilo,
    /// Dağınık harfler toplanır.
    Topla,
    /// Kendi çevresinde döner.
    Dondur,
}

#[derive(Debug, Clone)]
pub struct Sozcuk {
    /// Kaynak listedeki sırası; başlık kelimelerinde yoktur.
    pub no: Option<usize>,
    pub bas: f32,
    pub son: f32,
    pub giris: Giris,
    pub yan: f32,
    pub etki: Option<Etki>,
    pub merkez: Vec3,
    pub boyut: Vec2,
    /// Blok sahnesinde ikinci yarı.
    pub ikinci: bool,
}

#[derive(Debug, Clone)]
pub struct Tas {
    pub ag: Bicimli,
    pub kelime: usize,
    /// Kelime içindeki sırası ve kelimenin harf sayısı.
    pub sira: (usize, usize),
    pub yer: Vec3,
    pub olcek: Vec3,
    pub boyut: Vec3,
    pub renk: Vec3,
    /// Dev sahnesinde arkadaki yankı katı.
    pub yanki: usize,
    /// Harf değil, sözün yazıldığı levhanın parçası.
    pub levha: bool,
    /// Kafiyeli harfin ek ışığı.
    pub parilti: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanoTuru {
    Balon,
    Telefon,
    Tabela,
    /// Dönerek gelen gazete; sözler başlığıdır.
    Gazete,
}

/// Harflerin görünüşü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Yuzey {
    #[default]
    Duz,
    /// Yanıp sönerek açılan ışıklı çizgi harfler.
    Neon,
    /// Harfler altlarındaki parlak zemine yansır.
    Ayna,
    /// Harflerin içinde film oynar.
    Film,
}

/// Üstünde kelimelerin yazdığı, birlikte hareket eden levha.
#[derive(Debug, Clone)]
pub struct Pano {
    pub kelimeler: std::ops::Range<usize>,
    /// Balonun kuyruğu ya da tabelanın asıldığı nokta.
    pub mil: Vec3,
    pub yan: f32,
}

/// Yana devrilen ilk yarının son duruşu.
#[derive(Debug, Clone, Copy)]
pub struct Devir {
    pub an: f32,
    pub yer: Vec3,
    pub aci: f32,
    pub olcek: f32,
}

#[derive(Debug, Clone)]
pub enum Tur {
    Blok(Option<Devir>),
    /// Her kelime öncekini savurur; `izler[k]`, k. kelimenin savruluşu.
    Carpisma(Vec<Iz>),
    Tunel,
    /// Yarıçap ve her kelimenin halkadaki açısı.
    Halka(f32, Vec<f32>),
    Dev,
    /// Sözler konuşma balonunda, telefonda ya da tabelada.
    Pano(PanoTuru, Vec<Pano>),
    /// Sözler duvarda yan yana, kamera aralarında gezer.
    Gezi(Gezi),
    /// Sözsüz bölüm: şekiller şarkının sesiyle oynar.
    Ara(Ara),
    /// Açılış ya da son kart.
    Perde(Perde),
}

#[derive(Debug, Clone)]
pub struct Sahne {
    pub bas: f32,
    pub son: f32,
    pub tur: Tur,
    pub sozcukler: Vec<Sozcuk>,
    pub taslar: Vec<Tas>,
    pub palet: usize,
    pub yuzey: Yuzey,
    /// Yansıtan zeminin yüksekliği.
    pub ayna: f32,
    pub nesneler: Vec<Nesne>,
    /// Nesneye yer açmak için sözlerin kayması.
    pub kay: Vec3,
    /// Zeminde renkler akar.
    pub akar: bool,
    /// Zeminde oynayan film.
    pub zemin: Option<u16>,
    pub cikis: Cikis,
    pub(super) dagilma: (Vec<usize>, Iz),
    pub guc: f32,
    pub tohum: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct Durus {
    pub yer: Vec3,
    pub don: Quat,
    /// Harfin kendi ölçeğine çarpan.
    pub olcek: f32,
    pub bulanik: f32,
    pub isik: f32,
}

/// Toza dönen harfin sırası (0-1) ile dağılmaya başlaması arasındaki süre (sn).
const KUM: f32 = 0.55;

impl Sahne {
    /// Duvarda oynayan film.
    pub fn duvar_filmi(&self) -> Option<u16> {
        self.zemin.filter(|_| self.yuzey != Yuzey::Film)
    }

    pub fn harf_filmi(&self) -> Option<u16> {
        self.zemin.filter(|_| self.yuzey == Yuzey::Film)
    }

    /// Sahnenin sonunda ekranda duran harflerin yeri, boyu, rengi ve toza dönme gecikmesi.
    pub(super) fn tozlar(&self) -> Vec<(Vec3, Vec2, Vec3, f32)> {
        self.dagilma
            .0
            .iter()
            .filter_map(|&i| self.taslar.get(i))
            .filter_map(|tas| {
                let d = self.durus(tas, self.son)?;
                Some((d.yer, tas.boyut.truncate() * d.olcek, tas.renk, self.kum_sirasi(d.yer.x)))
            })
            .collect()
    }

    fn kum_sirasi(&self, x: f32) -> f32 {
        ic((x / 16.0) + 0.5) * KUM
    }

    pub fn duvar_z(&self) -> f32 {
        match self.tur {
            Tur::Tunel | Tur::Halka(..) => -14.0,
            _ => -2.6,
        }
    }

    /// Harfin `t` anındaki duruşu; görünmüyorsa `None`.
    pub fn durus(&self, tas: &Tas, t: f32) -> Option<Durus> {
        let mut d = self.ortada(tas, t)?;
        d.yer += self.kay;
        Some(d)
    }

    /// Sözler ortadaymış gibi.
    fn ortada(&self, tas: &Tas, t: f32) -> Option<Durus> {
        let s = &self.sozcukler[tas.kelime];
        let sonraki = self.sozcukler.get(tas.kelime + 1);
        match &self.tur {
            Tur::Carpisma(izler) => {
                if let Some(n) = sonraki {
                    let g = t - (n.bas - CARPMA_SURE);
                    if g >= 0.0 {
                        let i = self.taslar[..].iter().filter(|x| x.kelime == tas.kelime);
                        let sira = i.take_while(|x| !std::ptr::eq(*x, tas)).count();
                        let (yer, don) = izler[tas.kelime].an(sira, g)?;
                        return Some(Durus { yer, don, olcek: 1.0, bulanik: ic((g - 0.2) * 1.5) * 0.7, isik: 0.0 });
                    }
                }
                if tas.kelime == 0 {
                    return self.girmis(tas, s, t);
                }
                let g = (t - (s.bas - CARPMA_SURE)) / CARPMA_SURE;
                if g < 0.0 {
                    return None;
                }
                let x = s.yan * CARPMA_X * (1.0 - ic(g).powi(2));
                let ez = sars((t - s.bas) / 0.5) * -s.yan * 0.35;
                Some(Durus { yer: tas.yer + Vec3::X * (x + ez), don: Quat::IDENTITY, olcek: 1.0, bulanik: 0.0, isik: self.vurgu(s, t) })
            }
            Tur::Tunel => {
                let g = (t - (s.bas - TUNEL_SURE)) / TUNEL_SURE;
                if g < 0.0 {
                    return None;
                }
                let mut z = -46.0 * (1.0 - cik(g)) + (t - s.bas).max(0.0) * 0.7;
                let mut b = (1.0 - ic(g * 1.4)) * 0.6;
                if let Some(n) = sonraki {
                    let c = ic((t - (n.bas - 0.10)) / 0.24);
                    z += c * c * 24.0;
                    b = b.max(c * 1.2).min(1.0);
                }
                if z > super::UZAKLIK - 3.0 {
                    return None;
                }
                let egim = s.yan * 0.07 * (1.0 + (1.0 - cik(g)) * 12.0);
                let don = Quat::from_rotation_z(egim);
                Some(Durus { yer: don * tas.yer + Vec3::Z * z, don, olcek: 1.0, bulanik: b, isik: self.vurgu(s, t) })
            }
            Tur::Halka(r, acilar) => {
                let g = (t - (s.bas - ONCE)) / 0.16;
                if g < 0.0 {
                    return None;
                }
                let mut faz = acilar[0];
                for (k, w) in self.sozcukler.iter().enumerate().skip(1) {
                    faz += (acilar[k] - acilar[k - 1]) * yumusak((t - (w.bas - 0.17)) / 0.24);
                }
                faz += 0.05 * ((t - self.bas) * 1.3).sin();
                let a = acilar[tas.kelime] + tas.yer.x / r - faz;
                // Sarmal: her turda bir kat aşağı iner.
                let y = tas.yer.y - a * r * 0.12;
                let yer = Vec3::new(a.sin() * r, y, a.cos() * r - r);
                let uzak = 1.0 - a.cos();
                Some(Durus {
                    yer,
                    don: Quat::from_rotation_y(a),
                    olcek: as_(g).max(0.01),
                    bulanik: ic(uzak * 0.7 - 0.2),
                    isik: self.vurgu(s, t) - ic(uzak) * 0.25,
                })
            }
            Tur::Dev => {
                let mut d = self.girmis(tas, s, t - tas.yanki as f32 * 0.07)?;
                let y = tas.yanki as f32;
                d.yer.z -= y * 0.75;
                d.yer = (d.yer.truncate() * (1.0 + 0.05 * y)).extend(d.yer.z);
                let don = Quat::from_rotation_y(0.16 * ((t - self.bas) * 1.6).sin());
                d.yer = don * d.yer;
                d.don = don * d.don;
                Some(d)
            }
            Tur::Blok(devir) => {
                let mut d = self.girmis(tas, s, t)?;
                if let (Some(v), false) = (devir, s.ikinci) {
                    let o = yumusak((t - (v.an - 0.22)) / 0.34);
                    let don = Quat::from_rotation_z(v.aci * o);
                    let olc = 1.0 + (v.olcek - 1.0) * o;
                    d.yer = don * (d.yer * olc) + v.yer * o;
                    d.don = don * d.don;
                    d.olcek *= olc;
                }
                Some(d)
            }
            Tur::Pano(tur, panolar) => {
                let p = panolar.iter().find(|p| p.kelimeler.contains(&tas.kelime))?;
                let g = t - (self.sozcukler[p.kelimeler.start].bas - ONCE - 0.03);
                if g < 0.0 {
                    return None;
                }
                let mut d = if tas.levha {
                    Durus { yer: tas.yer, don: Quat::IDENTITY, olcek: 1.0, bulanik: 0.0, isik: 0.0 }
                } else {
                    self.girmis(tas, s, t)?
                };
                let don;
                let (mut kay, mut o) = (Vec3::ZERO, 1.0);
                match tur {
                    PanoTuru::Balon => {
                        o = as_(g / 0.30).max(0.01);
                        don = Quat::from_rotation_z(p.yan * (0.25 * (1.0 - ic(g / 0.2)) + 0.012 * (g * 1.7).sin()));
                        kay.y = 0.06 * (g * 1.3 + p.yan).sin();
                    }
                    PanoTuru::Telefon => {
                        let u = 1.0 - cik(g / 0.5);
                        kay.y = -13.0 * u;
                        don = Quat::from_rotation_y(p.yan * (0.16 * (g * 0.9 + 1.2).sin() + u))
                            * Quat::from_rotation_z(p.yan * 0.035);
                    }
                    PanoTuru::Gazete => {
                        let u = 1.0 - cik(g / 0.5);
                        o = (1.0 - u).max(0.02) * (1.0 + 0.015 * g);
                        don = Quat::from_rotation_z(p.yan * (0.055 - 11.0 * u * u));
                    }
                    PanoTuru::Tabela => {
                        kay.y = 9.0 * (1.0 - cik(g / 0.35));
                        let a = 0.20 * (-g * 0.9).exp() * (g * 3.4).cos() + 0.015 * (g * 1.6).sin();
                        don = Quat::from_rotation_z(p.yan * a) * Quat::from_rotation_y(0.10 * (g * 1.2).sin());
                    }
                }
                d.yer = p.mil + don * ((d.yer - p.mil) * o) + kay;
                d.don = don * d.don;
                d.olcek *= o;
                Some(d)
            }
            Tur::Perde(_) => None,
            Tur::Gezi(g) => g.tasi(tas.kelime, self.girmis(tas, s, t)?, t),
            Tur::Ara(a) => {
                let mut d = self.girmis(tas, s, t)?;
                a.yaziyi_ayarla(&mut d, t, s.son);
                Some(d)
            }
        }
    }

    /// Söylenirken yanan ışık.
    fn vurgu(&self, s: &Sozcuk, t: f32) -> f32 {
        let g = t - s.bas;
        let sicak = if s.etki == Some(Etki::Ates) { 0.7 } else { 0.0 };
        if g < 0.0 { 0.0 } else { (0.35 + sicak) * (-g * 5.0).exp() + sicak * 0.3 }
    }

    fn girmis(&self, tas: &Tas, s: &Sozcuk, t: f32) -> Option<Durus> {
        let x = (t - (s.bas - ONCE)) / GIRIS;
        if x < 0.0 {
            return None;
        }
        let mut r = Rast::yeni(self.tohum ^ ((tas.kelime as u64) << 20 | (tas.sira.0 as u64) << 4));
        let mut d = Durus { yer: tas.yer, don: Quat::IDENTITY, olcek: 1.0, bulanik: 0.0, isik: self.vurgu(s, t) };
        let k = 1.0 - ic(x);
        match s.giris {
            Giris::Savur => {
                let u = 1.0 - as_(x);
                d.yer.x += s.yan * 19.0 * u;
                d.don = Quat::from_rotation_y(s.yan * u * 0.9);
            }
            Giris::Dus => {
                // Çarpma anı söylenme anıdır.
                let v = ic(x * GIRIS / ONCE);
                d.yer.y += 12.0 * (1.0 - v * v);
                d.don = Quat::from_rotation_x((1.0 - v) * 0.8);
                d.yer.y -= sars((t - s.bas) / 0.4) * 0.12;
            }
            Giris::Uzaklas => {
                let u = 1.0 - cik(x);
                d.yer.z += 13.4 * u;
                d.yer = (d.yer.truncate() * (1.0 - 0.75 * u)).extend(d.yer.z);
                d.don = Quat::from_rotation_z(s.yan * u * 0.35);
                d.bulanik = ic(u * 1.3 - 0.25);
            }
            Giris::Kapak => {
                let don = Quat::from_rotation_x(-(1.0 - as_(x)) * 1.9);
                let taban = s.merkez.y - s.boyut.y / 2.0;
                let kol = Vec3::new(0.0, tas.yer.y - taban, 0.0);
                d.yer = Vec3::new(tas.yer.x, taban, tas.yer.z) + don * kol;
                d.don = don;
            }
            Giris::Daktilo => {
                let yay = (s.son - s.bas).clamp(0.06, 0.2) * 0.7;
                let b = s.bas - 0.08 + yay * tas.sira.0 as f32 / tas.sira.1.max(1) as f32;
                let g = (t - b) / 0.13;
                if g < 0.0 {
                    return None;
                }
                d.olcek = 1.9 - 0.9 * as_(g);
                d.yer.z += 2.0 * (1.0 - as_(g));
            }
            Giris::Topla => {
                let u = k * k * k;
                d.yer += r.yon() * Vec3::new(9.0, 6.0, 7.0) * u;
                d.don = Quat::from_axis_angle(r.yon(), u * 4.0);
            }
            Giris::Dondur => {
                let don = Quat::from_rotation_y(s.yan * (1.0 - cik(x)) * 1.5 * PI);
                d.yer = s.merkez + don * (tas.yer - s.merkez);
                d.don = don;
                d.olcek = 0.4 + 0.6 * cik(x);
            }
        }
        // Sonradan gelen kelimeler yerindekileri iter.
        for n in self.sozcukler[tas.kelime + 1..].iter().filter(|n| n.ikinci == s.ikinci) {
            let g = (t - n.bas) / 0.45;
            if !(0.0..1.0).contains(&g) {
                continue;
            }
            let g = sars(g) * 0.16 * self.guc;
            match n.giris {
                Giris::Savur => d.yer.x -= n.yan * g,
                Giris::Dus => {
                    d.yer.y -= g;
                    d.don *= Quat::from_rotation_z(g * 0.3 * (r.oran() - 0.5));
                }
                Giris::Uzaklas => d.yer.z -= g * 2.0,
                _ => {}
            }
        }
        match s.etki {
            Some(Etki::Kalp) => {
                let g = ((t - s.bas).max(0.0) * 1.35).fract();
                let v = |m: f32| (-((g - m) / 0.06).powi(2)).exp();
                let o = 1.0 + 0.10 * (v(0.1) + 0.7 * v(0.3));
                d.yer = s.merkez + (d.yer - s.merkez) * o;
                d.olcek *= o;
            }
            Some(Etki::Kirilma) => {
                // Ortasından ayrılır.
                let g = cik((t - s.bas - 0.22) / 0.25);
                let y = if tas.yer.x < s.merkez.x { -1.0 } else { 1.0 };
                d.yer.x += y * g * 0.14 * s.boyut.y;
                d.don = Quat::from_rotation_z(-y * g * 0.09) * d.don;
            }
            Some(Etki::Dusus) => {
                let g = ic((t - s.bas - 0.3) / 0.5);
                d.don *= Quat::from_rotation_z((r.oran() - 0.5) * 0.35 * as_(g));
            }
            _ => {}
        }
        Some(d)
    }

    pub(super) fn ciz(&self, t: f32, vurus: f32, ses: &Ses, bicim: Bicim, cikti: &mut Vec<HarfCiz>) {
        for n in &self.nesneler {
            n.ciz(t, vurus, bicim, cikti);
        }
        if let Tur::Ara(a) = &self.tur {
            a.ciz((self.bas, self.son), t, vurus, ses, bicim, self.tohum, cikti);
        }
        if let Tur::Perde(p) = &self.tur {
            p.ciz(t - self.bas, self.son - self.bas, vurus, ses, t, bicim, cikti);
        }
        for tas in &self.taslar {
            let Some(d) = self.durus(tas, t) else { continue };
            let nabiz = 1.0 + 0.022 * vurus * self.guc;
            let (mut renk, mut isik, mut sol) = (tas.renk, d.isik + vurus * 0.12 - tas.yanki as f32 * 0.12 + tas.parilti * (1.0 + 0.6 * vurus), 0.0);
            let harf = !tas.levha && tas.yanki == 0;
            match self.yuzey {
                Yuzey::Neon if harf => {
                    let y = self.neon(tas, t);
                    renk *= 0.12 + 0.88 * y;
                    isik = isik.max(0.0) + y * (1.7 + 0.5 * vurus);
                }
                Yuzey::Film if harf => (sol, isik) = (FILMLI, isik + 0.2),
                _ => {}
            }
            if let Tur::Gezi(g) = &self.tur {
                sol = g.soluk(tas.kelime, t);
            }
            let yer = matris(d.yer * Vec3::new(nabiz, nabiz, 1.0), d.don, tas.olcek * d.olcek * nabiz);
            cikti.push(HarfCiz { ag: tas.ag, yer, renk, isik, bulanik: d.bulanik, sol, duz: false });
            if self.yuzey == Yuzey::Ayna && d.yer.y > self.ayna {
                // Harfin derinliği bakışıktır: önü arkası değişince ağ tersine dönmez.
                let ters = Mat4::from_translation(Vec3::Y * 2.0 * self.ayna) * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
                let yer = ters * yer * Mat4::from_scale(Vec3::new(1.0, 1.0, -1.0));
                let dalga = 0.02 * (t * 2.3 + d.yer.x * 1.7).sin();
                cikti.push(HarfCiz {
                    ag: tas.ag,
                    yer: Mat4::from_translation(Vec3::X * dalga) * yer,
                    renk: renk * 0.55,
                    isik: isik * 0.3,
                    bulanik: d.bulanik.max(0.32),
                    sol: 0.55,
                    duz: false,
                });
            }
        }
    }

    /// Neon borunun yanma oranı: kesik kesik açılır, sonra ara sıra göz kırpar.
    fn neon(&self, tas: &Tas, t: f32) -> f32 {
        let g = t - self.sozcukler[tas.kelime].bas + ONCE;
        let zar = |k: f32| Rast::yeni(self.tohum ^ (tas.kelime as u64) << 32 ^ (tas.sira.0 as u64 / 3) << 48 ^ k as u64).oran();
        if g < 0.34 {
            return if zar((g * 30.0).floor()) < 0.25 + g * 1.6 { 1.0 } else { 0.08 };
        }
        let k = (t * 9.0).floor();
        if zar(k + 1e4) > 0.985 { 0.35 } else { 1.0 }
    }

    /// Sahnenin sonunda duran harfleri dağıtır; sahne kurulduktan sonra çağrılır.
    pub(super) fn dagilmayi_kur(&mut self, alt: f32) {
        let mut r = Rast::yeni(self.tohum ^ 0xd1);
        let (mut no, mut cisim) = (Vec::new(), Vec::new());
        for (i, tas) in self.taslar.iter().enumerate() {
            let Some(d) = self.durus(tas, self.son) else { continue };
            if d.yer.z > 9.0 || d.yer.x.abs() > 14.0 || d.yer.z < -20.0 {
                continue;
            }
            no.push(i);
            cisim.push(Cisim { yer: d.yer, don: d.don, boyut: tas.boyut * d.olcek });
        }
        if let Some((n, d)) = self.nesneler.last().filter(|n| !n.arka).and_then(|n| Some((n, n.durus(self.son, 0.0)?)))
            && d.yer.x.abs() < 12.0
        {
            no.push(NESNE);
            cisim.push(Cisim { yer: d.yer, don: d.don, boyut: n.boyut * d.olcek });
        }
        let duvar = if self.duvar_z() < -5.0 { -20.0 } else { self.duvar_z() };
        self.dagilma = (no, fizik::dagit(&cisim, self.cikis, alt, duvar, &mut r));
    }

    pub(super) fn dagilan(&self, t: f32, cikti: &mut Vec<HarfCiz>) {
        let g = t - self.son;
        for (k, &i) in self.dagilma.0.iter().enumerate() {
            if self.cikis == Cikis::Kum {
                self.kumlasan(i, g, cikti);
                continue;
            }
            let Some((yer, don)) = self.dagilma.1.an(k, g) else { continue };
            if i == NESNE {
                if let Some(n) = self.nesneler.last() {
                    let o = n.durus(self.son, 0.0).map_or(1.0, |d| d.olcek);
                    n.sacik(yer, don, o, g, cikti);
                }
                continue;
            }
            let tas = &self.taslar[i];
            let olcek = self.durus(tas, self.son).map_or(1.0, |d| d.olcek);
            cikti.push(HarfCiz {
                ag: tas.ag,
                yer: matris(yer, don, tas.olcek * olcek),
                renk: tas.renk * (1.0 - 0.45 * ic(g * 2.0)),
                isik: 0.0,
                bulanik: ic(g * 3.0) * 0.65,
                sol: 0.0,
                duz: false,
            });
        }
    }
}

impl Sahne {
    /// Toza dönen harf: tozlar ayrıca saçılır, harfin kendisi duvara karışıp erir.
    fn kumlasan(&self, i: usize, g: f32, cikti: &mut Vec<HarfCiz>) {
        // Nesne tozlaşmaz, geri çekilip kaybolur.
        let Some(tas) = self.taslar.get(i) else {
            if let Some((n, d)) = self.nesneler.last().and_then(|n| Some((n, n.durus(self.son, 0.0)?))) {
                let o = 1.0 - gir(g / 0.4);
                if o > 0.02 {
                    n.sacik(d.yer, d.don, d.olcek * o, g * 0.5, cikti);
                }
            }
            return;
        };
        let Some(d) = self.durus(tas, self.son) else { return };
        let u = ic((g - self.kum_sirasi(d.yer.x)) / 0.32);
        if u >= 1.0 {
            return;
        }
        // Sırası gelmeyen harfler de geri çekilip soluklaşır: yeni sahnenin sözünü örtmesin.
        let geri = ic(g / 0.22);
        cikti.push(HarfCiz {
            ag: tas.ag,
            yer: matris(d.yer + Vec3::new(0.5, 0.15, -0.6) * u * u - Vec3::Z * 1.6 * geri, d.don, tas.olcek * d.olcek * Vec3::new(1.0 - 0.25 * u, 1.0 - 0.7 * u, 1.0 - 0.9 * u)),
            renk: tas.renk,
            isik: 0.2 * u,
            bulanik: u.max(geri * 0.5) * 0.9,
            sol: u.max(geri * 0.72),
            duz: false,
        });
    }
}

/// Çarpma sonrası sönen titreşim; 0 ile 1 dışında sıfırdır.
fn sars(x: f32) -> f32 {
    if (0.0..1.0).contains(&x) { (x * 13.0).sin() * (-x * 4.0).exp() * (1.0 - x) } else { 0.0 }
}
