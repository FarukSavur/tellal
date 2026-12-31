//! Sözsüz bölümler: giriş, solo ve kapanış. Şekiller şarkının sesiyle oynar,
//! söz yaklaşırken sahne gerilir.

use super::gorsel::Nesne;
use super::oyun::Durus;
use super::ses::{BANT, Ses};
use super::{Bicim, arac::*, matris, yerlesim};
use crate::cizim::kare::{Bicimli, HarfCiz, YaziTipi, sekil};
use crate::cizim::yazi;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hava {
    /// Şarkının harfleri bir girdapta döner.
    Girdap,
    /// Kameranın içinden geçtiği kapılar.
    Kapilar,
    /// Sesin geriye doğru aktığı küp tarlası.
    Dalga,
    /// Dönen plak ve çevresinde ses çubukları.
    Plak,
    /// Şarkının görselleri çevremizde döner.
    Galeri,
    /// Bütün sözler uçup şarkının adını örer.
    Mozaik,
}

/// Girdabın ya da mozaiğin bir harfi.
#[derive(Debug, Clone, Copy)]
struct Zerre {
    ag: Bicimli,
    /// Girdaptaki yarıçap, açı ve yükseklik.
    yol: Vec3,
    boy: Vec2,
    renk: Vec3,
    /// Mozaikteki yeri ve oraya varma anı (sahne başından).
    hedef: Vec3,
    varis: f32,
}

#[derive(Debug, Clone)]
pub struct Ara {
    pub hava: Hava,
    /// Gerilimin başladığı an; söz gelmiyorsa sonsuz.
    pub gerilim: f32,
    zerreler: Vec<Zerre>,
    galeri: Vec<Nesne>,
    /// Mozaiğin arkasındaki dolu harfler.
    levha: Vec<(Bicimli, Vec3, f32)>,
    renkler: [Vec3; 3],
    /// Ortada şarkının adı ya da sanatçısı var.
    yazili: bool,
}

/// Mozaikteki harf sayısının sınırı.
const EN_COK: usize = 1900;
/// Mozaik harfinin yolculuğu (sn).
const UCUS: f32 = 1.3;

/// Koyu levhanın üstünde seçilmeyen rengi açar.
fn acik(c: Vec3) -> Vec3 {
    if c.dot(Vec3::new(0.21, 0.72, 0.07)) < 0.18 { c.lerp(Vec3::ONE, 0.6) } else { c }
}

/// Harfin ön yüzünün `y` yüksekliğindeki dolu aralıkları.
fn kesit(ucgenler: &[[Vec2; 3]], y: f32) -> Vec<(f32, f32)> {
    let mut a: Vec<(f32, f32)> = Vec::new();
    for u in ucgenler {
        let (mut sol, mut sag) = (f32::MAX, f32::MIN);
        for i in 0..3 {
            let (p, q) = (u[i], u[(i + 1) % 3]);
            if (p.y <= y) != (q.y <= y) {
                let x = p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y);
                (sol, sag) = (sol.min(x), sag.max(x));
            }
        }
        if sag > sol {
            a.push((sol, sag));
        }
    }
    a.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut b: Vec<(f32, f32)> = Vec::new();
    for (p, q) in a {
        match b.last_mut() {
            Some(s) if p <= s.1 + 0.002 => s.1 = s.1.max(q),
            _ => b.push((p, q)),
        }
    }
    b
}

fn kesis(a: &[(f32, f32)], b: &[(f32, f32)]) -> Vec<(f32, f32)> {
    a.iter()
        .flat_map(|p| b.iter().map(move |q| (p.0.max(q.0), p.1.min(q.1))))
        .filter(|p| p.1 > p.0)
        .collect()
}

/// Her harf için önden görünen üçgenler, birim boyda.
fn on_yuz(ag: Bicimli) -> Vec<[Vec2; 3]> {
    let a = yazi::ag(ag);
    a.sira
        .chunks_exact(3)
        .filter(|u| a.koseler[u[0] as usize].yon[2] > 0.5)
        .map(|u| [u[0], u[1], u[2]].map(|i| Vec2::from_slice(&a.koseler[i as usize].yer[..2])))
        .collect()
}

/// Harfin `adet` dikey dilimindeki dolu yerler, birim boyda alttan üste.
pub(super) fn dilimle(harf: char, adet: usize) -> Vec<Vec<(f32, f32)>> {
    // Yan çevrilen harfin yatay kesiti, dikey dilimidir.
    let yuz: Vec<[Vec2; 3]> = on_yuz(Bicimli { harf, yazi: YaziTipi::Bebas, cizgi: false })
        .into_iter()
        .map(|u| u.map(|p| Vec2::new(p.y, p.x)))
        .collect();
    let (a, b) = yuz.iter().flatten().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    (0..adet)
        .map(|i| kesit(&yuz, a + (b - a) * (i as f32 + 0.5) / adet as f32).into_iter().map(|(p, q)| (p + 0.5, q + 0.5)).collect())
        .collect()
}

/// Sözlerin harfleri: harf, birim boydaki eni ve boyu, kelime sırası.
fn akis(sozler: &[String]) -> Vec<(char, f32, f32, usize)> {
    sozler
        .iter()
        .enumerate()
        .flat_map(|(n, s)| yazi::diz(s, YaziTipi::Bebas).0.into_iter().map(move |h| (h.harf, h.en, h.boy, n)))
        // Noktalama işaretleri küçük harf boyunda lekeye benzer.
        .filter(|h| h.0.is_alphanumeric())
        .collect()
}

impl Ara {
    pub(super) fn yeni(
        hava: Hava,
        sozler: &[String],
        ad: &[yerlesim::Yerli],
        kay: Vec2,
        galeri: Vec<Nesne>,
        (sure, yazili): (f32, bool),
        p: &Palet,
        r: &mut Rast,
    ) -> Self {
        let duvar = renk(p.duvar);
        let renkler = [renk(p.vurgu[0]), renk(p.vurgu[1]), renk(p.ana)];
        let h = akis(sozler);
        let bebas = |harf| Bicimli { harf, yazi: YaziTipi::Bebas, cizgi: false };
        let mut a = Self { hava, gerilim: f32::INFINITY, zerreler: Vec::new(), galeri, levha: Vec::new(), renkler, yazili };
        let yol = |r: &mut Rast| {
            let u = r.oran().sqrt();
            let ic = if yazili { 2.6 } else { 1.0 };
            Vec3::new(ic + (12.0 - ic) * u, r.ara(0.0, TAU) + u * 5.0, r.ara(-1.0, 1.0) * (1.5 - u))
        };
        match hava {
            Hava::Girdap if !h.is_empty() => {
                for _ in 0..if yazili { 230 } else { 420 } {
                    let (harf, ..) = h[r.sayi() as usize % h.len()];
                    let boy = r.ara(0.35, if yazili { 0.95 } else { 1.25 });
                    let renk = r.sec(&[renkler[0], renkler[1], renkler[2], renkler[2]]);
                    a.zerreler.push(Zerre { ag: bebas(harf), yol: yol(r), boy: Vec2::splat(boy), renk, hedef: Vec3::ZERO, varis: 0.0 });
                }
            }
            Hava::Mozaik if !h.is_empty() => {
                let yuzler: Vec<Vec<_>> =
                    ad.iter().map(|y| y.harfler.iter().map(|h| on_yuz(bebas(h.harf))).collect()).collect();
                // Satır yüksekliği, harf sayısı sınıra sığana dek büyür.
                let mut kat = 0.052;
                let yerler = loop {
                    let y = or(ad, &yuzler, &h, kat);
                    if y.len() <= EN_COK {
                        break y;
                    }
                    kat *= 1.07;
                };
                let n = yerler.len().max(1) as f32;
                let topla = (sure * 0.42).min(3.0);
                for (i, (k, yer, boy)) in yerler.into_iter().enumerate() {
                    let (harf, _, _, kelime) = h[k];
                    a.zerreler.push(Zerre {
                        ag: bebas(harf),
                        yol: yol(r),
                        boy,
                        // Komşu kelimeler renkle ayrılır.
                        renk: acik([renkler[2], renkler[0], renkler[2], renkler[1]][kelime % 4]),
                        hedef: (yer + kay).extend(0.0),
                        varis: 0.5 + UCUS + topla * i as f32 / n,
                    });
                }
                for y in ad {
                    a.levha.extend(y.harfler.iter().map(|h| (bebas(h.harf), (y.harf_yeri(h) + kay).extend(-0.22), y.boy)));
                }
                a.renkler[0] = duvar * 0.35 + renkler[0] * 0.06;
            }
            _ => {}
        }
        a
    }

    /// Sona yaklaşırken 0'dan 1'e çıkar.
    pub fn gergin(&self, t: f32, son: f32) -> f32 {
        if self.gerilim.is_finite() { ic((t - self.gerilim) / (son - self.gerilim).max(0.1)) } else { 0.0 }
    }

    pub(super) fn ciz(&self, (bas, son): (f32, f32), t: f32, vurus: f32, ses: &Ses, b: Bicim, tohum: u64, cikti: &mut Vec<HarfCiz>) {
        let g = t - bas;
        let ger = self.gergin(t, son);
        let hizli = ger * ger * ger;
        let ac = cik(g / 0.8);
        let yatay = b == Bicim::Yatay;
        let [a_, b_, c_] = self.renkler;
        match self.hava {
            Hava::Girdap => {
                let egim = Quat::from_rotation_x(-0.95) * Quat::from_rotation_y(0.12 * (g * 0.4).sin());
                for (i, z) in self.zerreler.iter().enumerate() {
                    let guc = ses.bant(t, i % BANT);
                    let r = z.yol.x * (1.0 + 0.10 * guc) * (1.0 - 0.92 * hizli) * (0.3 + 0.7 * ac);
                    let aci = z.yol.y + (g * 2.6 + 9.0 * hizli) / z.yol.x.sqrt();
                    let duz = Vec3::new(aci.cos() * r, z.yol.z + (g * 0.9 + z.yol.y).sin() * 0.25, aci.sin() * r);
                    let yer = egim.inverse() * duz + Vec3::Z * -2.0;
                    let don = Quat::from_rotation_y(-aci * 0.5 + 0.6) * Quat::from_rotation_z((g * 0.7 + z.yol.y).sin() * 0.5);
                    let boy = z.boy.x * (0.8 + 0.7 * guc) * ac;
                    cikti.push(HarfCiz {
                        bulanik: ic((yer.z.abs() - 4.0) * 0.12) * 0.8,
                        ..HarfCiz::yeni(z.ag, matris(yer, don, Vec3::new(boy, boy, 0.3 * boy)), z.renk, guc * guc * 0.7 + hizli)
                    });
                }
            }
            Hava::Kapilar => {
                const ARA: f32 = 3.6;
                const ADET: i32 = 16;
                let yol = g * 5.5 + 34.0 * hizli;
                for i in 0..ADET {
                    let sira = (yol / ARA).floor() as i32 - i;
                    let z = 13.0 - (i as f32 + 1.0 - (yol / ARA).fract()) * ARA;
                    let guc = ses.bant(t, (sira.rem_euclid(7) * 3) as usize);
                    let don = Quat::from_rotation_z(sira as f32 * 0.16 + g * 0.12 + 0.05 * guc);
                    let (x, y) = if yatay { (8.6, 6.0) } else { (5.6, 8.8) };
                    let o = (0.94 + 0.10 * guc + 0.05 * vurus) * (0.5 + 0.5 * ac);
                    let c = if sira.rem_euclid(3) == 0 { a_ } else if sira.rem_euclid(3) == 1 { b_ } else { c_ };
                    let uzak = ic((-z - 8.0) / 34.0);
                    let kalin = 0.34 + 0.25 * guc;
                    for (yer, en, boy) in [
                        (Vec3::new(0.0, y, 0.0), 2.0 * x + kalin, kalin),
                        (Vec3::new(0.0, -y, 0.0), 2.0 * x + kalin, kalin),
                        (Vec3::new(x, 0.0, 0.0), kalin, 2.0 * y),
                        (Vec3::new(-x, 0.0, 0.0), kalin, 2.0 * y),
                    ] {
                        let m = matris(don * (yer * o) + Vec3::Z * z, don, Vec3::new(en * o, boy * o, 0.5));
                        cikti.push(HarfCiz {
                            sol: uzak * 0.85,
                            bulanik: ic((z - 3.0) / 8.0) * 0.8,
                            ..HarfCiz::sekil(sekil::KUTU, m, c, 0.7 * guc * guc + 0.5 * hizli)
                        });
                    }
                }
            }
            Hava::Dalga => {
                let (sutun, en) = if yatay { (30, 0.86) } else { (18, 0.80) };
                let taban = if yatay { -4.6 } else { -7.4 };
                for i in 0..sutun {
                    let o = (i as f32 + 0.5) / sutun as f32 * 2.0 - 1.0;
                    // Pes ortada, tiz kenarlarda.
                    let bant = (o.abs() * (BANT - 1) as f32) as usize;
                    for j in 0..18 {
                        let gec = j as f32 * 0.075;
                        let guc = if t - gec < bas { 0.0 } else { ses.bant(t - gec, bant) };
                        let boy = (0.15 + (2.4 + 2.2 * hizli) * guc.powf(1.4)) * ic(g * 2.5 - j as f32 * 0.12);
                        if boy < 0.01 {
                            continue;
                        }
                        let yer = Vec3::new(o * sutun as f32 * en * 0.5, taban + boy * 0.5 + j as f32 * 0.17, 3.0 - j as f32 * 1.0);
                        let c = a_.lerp(b_, j as f32 / 18.0).lerp(c_, guc * guc * 0.35);
                        // Yazı yoksa tavan da sesle oynar.
                        for yon in if self.yazili { &[1.0][..] } else { &[1.0, -1.0] } {
                            let m = matris(yer * Vec3::new(1.0, *yon, 1.0), Quat::IDENTITY, Vec3::new(en * 0.78, boy, 0.62));
                            cikti.push(HarfCiz {
                                sol: j as f32 / 18.0 * 0.6,
                                ..HarfCiz::sekil(sekil::KUTU, m, c, guc * guc * 0.6)
                            });
                        }
                    }
                }
            }
            Hava::Plak => {
                let don = Quat::from_rotation_x(-0.42 + 0.06 * (g * 0.7).sin()) * Quat::from_rotation_y(0.22 * (g * 0.45).sin());
                let boy = (if yatay { 3.6 } else { 3.3 }) * as_(g / 0.6).max(0.01) * (1.0 + 0.03 * vurus) * (1.0 - 0.35 * hizli);
                let aci = -(g * 3.5 + 22.0 * hizli);
                let m = Vec3::new(0.0, 0.0, -1.6);
                let mut koy = |tur, yer: Vec3, z_aci: f32, olcek: Vec3, renk: Vec3, isik: f32| {
                    let d = don * Quat::from_rotation_z(z_aci);
                    cikti.push(HarfCiz::sekil(tur, matris(m + d * (yer * boy), d, olcek * boy), renk, isik));
                };
                koy(sekil::DAIRE, Vec3::ZERO, 0.0, Vec3::new(1.0, 1.0, 0.07), Vec3::splat(0.012), 0.0);
                for i in 0..5 {
                    let o = 0.94 - i as f32 * 0.11;
                    koy(sekil::HALKA, Vec3::Z * 0.036, 0.0, Vec3::new(o, o, 0.012), Vec3::splat(0.045), ses.bant(t, i * 4) * 0.8);
                }
                koy(sekil::DAIRE, Vec3::Z * 0.045, 0.0, Vec3::new(0.36, 0.36, 0.03), a_, 0.1);
                for i in 0..3 {
                    // Etiketteki çizgiler dönüşü gösterir.
                    koy(sekil::KUTU, Vec3::new(0.0, 0.16 + 0.055 * i as f32, 0.062), aci, Vec3::new(0.30 - 0.07 * i as f32, 0.022, 0.012), b_, 0.0);
                }
                koy(sekil::DAIRE, Vec3::Z * 0.07, 0.0, Vec3::new(0.04, 0.04, 0.03), Vec3::splat(0.7), 0.0);
                let n = 72;
                for i in 0..n {
                    let o = i as f32 / n as f32;
                    // Bantlar iki yanda bakışıktır.
                    let guc = ses.bant(t, ((0.5 - (o - 0.5).abs()) * 2.0 * (BANT - 1) as f32) as usize);
                    let uz = 0.05 + (0.62 + 0.5 * hizli) * guc.powf(1.3);
                    let c = a_.lerp(b_, (o * TAU).sin() * 0.5 + 0.5);
                    koy(sekil::KUTU, Vec3::Y * (1.10 + uz * 0.5), -o * TAU + g * 0.15, Vec3::new(0.055, uz, 0.08), c, guc * 0.6);
                }
            }
            Hava::Galeri => {
                let n = self.galeri.len().max(1) as f32;
                let r = if yatay { 7.6 } else { 5.2 };
                let faz = g * 0.75 + 7.0 * hizli;
                for (i, x) in self.galeri.iter().enumerate() {
                    let a = i as f32 / n * TAU + faz;
                    // Önden geçen büyür; ses her birini ayrı oynatır.
                    // Dar ekranda üç kat olurlar ki üst üste binmesinler.
                    let kat = if yatay { 0.0 } else { [3.4, 0.0, -3.4][i % 3] };
                    let yer = Vec3::new(a.sin() * r, 0.9 * (a + g * 0.6).sin() + 0.3 + kat, a.cos() * 5.0 - 4.4);
                    let uzak = 0.5 - 0.5 * a.cos();
                    let o = (0.62 + 0.14 * ses.bant(t, (i * 3) % BANT)) * as_((g - 0.06 * i as f32) / 0.4).max(0.0) * (1.0 - 0.6 * hizli);
                    if o <= 0.01 {
                        continue;
                    }
                    let don = Quat::from_rotation_y(a.sin() * 0.55) * Quat::from_rotation_z(0.08 * (g * 1.4 + i as f32).sin());
                    let ilk = cikti.len();
                    x.koy(yer, don, o, (0.10 * vurus, ic(uzak * 1.2 - 0.35) * 0.8, 1.0), cikti);
                    cikti[ilk..].iter_mut().for_each(|h| h.sol = uzak * 0.6);
                }
            }
            Hava::Mozaik => self.mozaik((bas, son), t, vurus, ses, tohum, cikti),
        }
    }

    fn mozaik(&self, (bas, son): (f32, f32), t: f32, vurus: f32, ses: &Ses, tohum: u64, cikti: &mut Vec<HarfCiz>) {
        let g = t - bas;
        let egim = Quat::from_rotation_x(0.95);
        let tamam = self.zerreler.last().map_or(0.0, |z| z.varis);
        // Ad örülünce üstünden ışık geçer, sonunda harfler uzaklara dağılır.
        let isik_x = -9.0 + (g - tamam).max(0.0) * 9.0 % 26.0;
        let git = gir((t - (son - 0.7)) / 0.7);
        // Ad okunduktan sonra kamera harflerin arasına dalar, son vuruşta hepsi patlar.
        let dal = yumusak((g - tamam - 0.6) / (son - bas - tamam - 0.6).max(0.6));
        let dolu = yumusak((g - tamam * 0.45) / (tamam * 0.55).max(0.5)) * (1.0 - ic(dal * 5.0));
        if dolu > 0.0 {
            for &(ag, yer, boy) in &self.levha {
                let m = matris(yer - Vec3::Z * 1.2 * (1.0 - dolu), Quat::IDENTITY, Vec3::new(boy, boy, 0.2));
                cikti.push(HarfCiz { sol: 1.0 - dolu, ..HarfCiz::yeni(ag, m, self.renkler[0], 0.0) });
            }
        }
        let mut r = Rast::yeni(tohum ^ 0x30);
        for (i, z) in self.zerreler.iter().enumerate() {
            let kac = r.yon();
            let guc = ses.bant(t, i % BANT);
            let aci = z.yol.y + g * 1.9 / z.yol.x.sqrt();
            let duz = Vec3::new(aci.cos() * z.yol.x, z.yol.z, aci.sin() * z.yol.x);
            let uzak = egim * duz - Vec3::Z * 2.5;
            let u = yumusak((g - (z.varis - UCUS)) / UCUS);
            let mut yer = uzak.lerp(z.hedef, u);
            // Yolda öne doğru kavis çizer.
            yer.z += (u * (1.0 - u)) * 14.0;
            let derin = 0.5 + 0.5 * kac.z;
            yer *= Vec3::new(1.0 + 1.5 * dal, 1.0 + 1.5 * dal, 1.0);
            yer.z += dal * (22.0 * derin - 5.0);
            if yer.z > 13.5 {
                continue;
            }
            yer += kac * Vec3::new(16.0, 11.0, 9.0) * git;
            let don = Quat::from_axis_angle(kac, (1.0 - u) * 3.5 + dal * 1.6 + git * 4.0);
            let parla = if u >= 1.0 { (-((yer.x - isik_x + yer.y * 0.3) / 0.9).powi(2)).exp() * 0.9 + vurus * 0.18 } else { guc * 0.3 };
            let konma = (-(g - z.varis).max(0.0) * 6.0).exp() * f32::from(u8::from(u >= 1.0)) * 0.7;
            let boy = z.boy * (0.55 + 0.45 * u).max(0.0) * ic(g * 1.6 - i as f32 / self.zerreler.len() as f32 * 0.6);
            cikti.push(HarfCiz {
                bulanik: (ic((yer.z - 3.0) / 6.0) + ic(git * 1.5) * 0.5).min(0.8),
                ..HarfCiz::yeni(z.ag, matris(yer, don, boy.extend(0.12)), z.renk, parla + konma)
            });
        }
    }

    /// Kalabalık havalarda yazı öne alınır.
    pub(super) fn yaziyi_ayarla(&self, d: &mut Durus, t: f32, son: f32) {
        if self.hava != Hava::Mozaik {
            // Gerilim artarken yazı biraz geri çekilir ki kenarlardan taşmasın.
            let g = self.gergin(t, son);
            d.yer.z += 1.2 - 0.8 * g * g;
        }
    }
}

/// Harf akışını adın harflerinin içine satır satır dizer: akış sırası, yer, ölçek.
fn or(ad: &[yerlesim::Yerli], yuzler: &[Vec<Vec<[Vec2; 3]>>], h: &[(char, f32, f32, usize)], kat: f32) -> Vec<(usize, Vec2, Vec2)> {
    let mut cikti = Vec::new();
    let mut k = 0;
    let satir_sayisi = ad.last().map_or(0, |y| y.satir + 1);
    for satir in 0..satir_sayisi {
        let kelimeler: Vec<_> = ad.iter().zip(yuzler).filter(|(y, _)| y.satir == satir).collect();
        let Some((ilk, _)) = kelimeler.first() else { continue };
        let adim = ilk.boy * kat;
        let boy = adim * 0.80;
        let uc = |yon: f32| {
            kelimeler.iter().flat_map(move |(y, _)| y.harfler.iter().map(move |h| y.harf_yeri(h).y + yon * h.boy * y.boy * 0.5))
        };
        let (ust, alt) = (uc(1.0).fold(f32::MIN, f32::max), uc(-1.0).fold(f32::MAX, f32::min));
        let mut y0 = ust - adim * 0.5;
        while y0 > alt {
            for (y, yuz) in &kelimeler {
                for (d, u) in y.harfler.iter().zip(*yuz) {
                    let m = y.harf_yeri(d);
                    let al = |kay: f32| kesit(u, (y0 + kay * boy - m.y) / y.boy);
                    for (a, b) in kesis(&kesis(&al(-0.46), &al(0.0)), &al(0.46)) {
                        let (a, b) = (m.x + a * y.boy, m.x + b * y.boy);
                        let pay = boy * 0.10;
                        let en = b - a;
                        let mut n = 0;
                        let mut tam = 0.0;
                        while n < 60 {
                            let e = h[(k + n) % h.len()].1 * boy + pay;
                            if n > 0 && tam + e * 0.6 > en {
                                break;
                            }
                            tam += e;
                            n += 1;
                        }
                        // Bir harfin sığmadığı kıymıklar boş kalır.
                        let oran = en / tam;
                        if oran < 0.45 {
                            continue;
                        }
                        let oran = oran.min(1.5);
                        let mut x = (a + b) / 2.0 - tam * oran / 2.0;
                        for _ in 0..n {
                            let i = k % h.len();
                            let e = (h[i].1 * boy + pay) * oran;
                            // Şapkalı ve kuyruklu harfler satırdan taşmasın diye basılır.
                            let olcek = Vec2::new(boy * oran, boy / h[i].2.max(1.0));
                            cikti.push((i, Vec2::new(x + e / 2.0, y0), olcek));
                            x += e;
                            k += 1;
                        }
                    }
                }
            }
            y0 -= adim;
        }
    }
    cikti
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn mozaik_adin_icinde_kalir() {
        let ad: Vec<String> = ["ZEYTİN", "DALI"].map(String::from).into();
        let sozler: Vec<String> = ["HER", "YOLUN", "SONU", "GÖRÜNMEZ", "ŞÇ"].map(String::from).into();
        for alan in [Vec2::new(14.0, 6.0), Vec2::new(8.0, 9.0)] {
            let y = yerlesim::blok(&ad, YaziTipi::Bebas, alan, &mut Rast::yeni(2));
            let a = Ara::yeni(Hava::Mozaik, &sozler, &y, Vec2::ZERO, Vec::new(), (11.0, true), &PALETLER[0], &mut Rast::yeni(3));
            assert!((600..=EN_COK).contains(&a.zerreler.len()), "{}", a.zerreler.len());
            assert!(a.zerreler.iter().all(|z| z.hedef.x.abs() < alan.x / 2.0 + 0.1 && z.hedef.y.abs() < alan.y / 2.0 + 0.3));
            assert!(a.zerreler.windows(2).all(|z| z[0].varis <= z[1].varis));
            // Her harfin ortası adın dolu yerindedir.
            for z in &a.zerreler {
                let ic = y.iter().any(|y| {
                    y.harfler.iter().any(|h| {
                        let p = (z.hedef.truncate() - y.harf_yeri(h)) / y.boy;
                        let u = on_yuz(Bicimli { harf: h.harf, yazi: YaziTipi::Bebas, cizgi: false });
                        kesit(&u, p.y).iter().any(|k| k.0 - 0.03 <= p.x && p.x <= k.1 + 0.03)
                    })
                });
                assert!(ic, "{}", z.hedef);
            }
        }
    }

    #[test]
    fn sozsuz_sarkida_cokmez() {
        for hava in [Hava::Girdap, Hava::Kapilar, Hava::Dalga, Hava::Plak, Hava::Galeri, Hava::Mozaik] {
            let a = Ara::yeni(hava, &[], &[], Vec2::ZERO, Vec::new(), (5.0, false), &PALETLER[1], &mut Rast::yeni(3));
            let mut c = Vec::new();
            a.ciz((0.0, 5.0), 2.0, 0.5, &Ses::default(), Bicim::Dikey, 1, &mut c);
            assert!(c.iter().all(|h| h.yer.is_finite()));
        }
    }
}
