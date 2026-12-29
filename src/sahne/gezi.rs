//! Söz duvarı: sözler büyük bir duvara yan yana dizilir, kamera sözden söze gezer.

use super::arac::*;
use super::oyun::Durus;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

/// Kameranın durduğu yer: birlikte okunan birkaç kelime.
#[derive(Debug, Clone)]
pub struct Durak {
    pub an: f32,
    /// Son kelimesinin söylendiği an.
    son_an: f32,
    /// Sahnedeki kelimeleri.
    pub kelimeler: Range<usize>,
    /// Öbeğin duvardaki yeri, dönüşü ve boyu.
    yer: Vec2,
    aci: f32,
    olcek: f32,
    yarim: Vec2,
}

#[derive(Debug, Clone)]
pub struct Gezi {
    pub duraklar: Vec<Durak>,
    /// Kameranın bütün duvarı göstermek için geri çekilmeye başladığı an ve çekilmenin süresi.
    pub cekil: Option<(f32, f32)>,
    alan: Vec2,
}

#[derive(Debug, Clone, Copy)]
struct Bakis {
    yer: Vec2,
    aci: f32,
    /// Büyütmenin logaritması: yaklaşma her boyda aynı hızda görünür.
    yakin: f32,
}

impl Bakis {
    fn karis(self, b: Self, o: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * o;
        Self { yer: self.yer.lerp(b.yer, o), aci: l(self.aci, b.aci), yakin: l(self.yakin, b.yakin) }
    }
}

/// İki öbek arasındaki boşluk.
const ARA: f32 = 0.45;

impl Gezi {
    /// `obekler`: öbeğin ilk ve son kelimesinin söylendiği anlar, kelimeleri ve düz dururken boyutu.
    pub fn yeni(obekler: Vec<((f32, f32), Range<usize>, Vec2)>, alan: Vec2, r: &mut Rast) -> Self {
        let mut duraklar: Vec<Durak> = Vec::new();
        for ((an, son_an), kelimeler, boyut) in obekler {
            let once = duraklar.last().map_or(0.0, |d| d.aci);
            let aci = if duraklar.is_empty() || r.oran() > 0.34 {
                once
            } else if once == 0.0 {
                r.isaret() * FRAC_PI_2
            } else {
                0.0
            };
            let olcek = if duraklar.is_empty() { 1.0 } else { r.sec(&[1.0, 0.8, 0.62, 0.5, 1.3, 1.6]) };
            let mut yarim = boyut * olcek / 2.0 + ARA * 0.5 * olcek.min(1.0);
            if aci != 0.0 {
                yarim = Vec2::new(yarim.y, yarim.x);
            }
            let yer = bos_yer(&duraklar, yarim, r);
            duraklar.push(Durak { an, son_an, kelimeler, yer, aci, olcek, yarim });
        }
        Self { duraklar, cekil: None, alan }
    }

    fn durak_bakisi(d: &Durak) -> Bakis {
        Bakis { yer: d.yer, aci: d.aci, yakin: -d.olcek.ln() }
    }

    /// Bütün duvarın ekrana sığdığı bakış.
    fn genel(&self) -> Bakis {
        let (mut a, mut b) = (Vec2::MAX, Vec2::MIN);
        for d in &self.duraklar {
            a = a.min(d.yer - d.yarim);
            b = b.max(d.yer + d.yarim);
        }
        let o = self.alan / (b - a).max(Vec2::splat(0.1));
        Bakis { yer: (a + b) / 2.0, aci: 0.0, yakin: o.x.min(o.y).min(1.0).ln() }
    }

    fn bakis(&self, t: f32) -> Bakis {
        let mut b = Self::durak_bakisi(&self.duraklar[0]);
        let (mut son, mut okunan) = (self.duraklar[0].an, self.duraklar[0].son_an);
        for d in &self.duraklar[1..] {
            // Önceki söz okunsun, yenisi söylenirken kamera yerinde olsun.
            let once = ((d.an - okunan) * 0.37).clamp(0.05, 0.32);
            let o = yumusak((t - (d.an - once)) / (once + 0.11));
            if o <= 0.0 {
                break;
            }
            b = b.karis(Self::durak_bakisi(d), o);
            (son, okunan) = (d.an, d.son_an);
        }
        // Dururken ağır ağır yaklaşır.
        b.yakin += 0.05 * cik((t - son) / 3.0);
        if let Some((c, sure)) = self.cekil {
            b = b.karis(self.genel(), yumusak((t - c) / sure));
        }
        b
    }

    fn durak(&self, kelime: usize) -> usize {
        self.duraklar.iter().position(|d| d.kelimeler.contains(&kelime)).unwrap_or(0)
    }

    /// Öbeğin içindeki duruşu duvardaki yerine, oradan ekrana taşır.
    pub fn tasi(&self, kelime: usize, mut d: Durus, t: f32) -> Option<Durus> {
        let o = &self.duraklar[self.durak(kelime)];
        let b = self.bakis(t);
        let buyutme = b.yakin.exp();
        let olcek = o.olcek * buyutme;
        let don = Quat::from_rotation_z(o.aci - b.aci);
        let kose = Quat::from_rotation_z(-b.aci) * (o.yer - b.yer).extend(0.0) * buyutme;
        // Derinlik ekranda kalır: girişler her boyda aynı görünür.
        let ic = don * (d.yer * Vec3::new(olcek, olcek, 1.0));
        d.yer = ic + kose;
        d.don = don * d.don;
        d.olcek *= olcek;
        // Ekranın çok dışında kalan harf çizilmez.
        (d.yer.x.abs() < 24.0 && d.yer.y.abs() < 24.0 && d.olcek < 30.0).then_some(d)
    }

    /// Okunmuş öbekler söner; kamera geri çekilince hepsi yeniden belirir.
    pub fn soluk(&self, kelime: usize, t: f32) -> f32 {
        let i = self.durak(kelime);
        let gecti = self.duraklar.get(i + 1).map_or(0.0, |d| ic((t - d.an) / 0.3));
        let genel = self.cekil.map_or(0.0, |(c, sure)| ic((t - c) / sure));
        0.62 * gecti * (1.0 - genel)
    }
}

/// Son öbeğin yanında, hiçbirine değmeyen yer.
fn bos_yer(var: &[Durak], yarim: Vec2, r: &mut Rast) -> Vec2 {
    if var.is_empty() {
        return Vec2::ZERO;
    }
    let orta = var.iter().map(|d| d.yer).sum::<Vec2>() / var.len() as f32;
    for d in var.iter().rev() {
        let mut iyi: Option<(f32, Vec2)> = None;
        for yon in [Vec2::X, Vec2::NEG_Y, Vec2::NEG_X, Vec2::Y] {
            for hiza in [-1.0, 0.0, 1.0] {
                let yer = d.yer + yon * (d.yarim + yarim) + yon.perp() * hiza * (d.yarim - yarim);
                let bos = var.iter().all(|v| {
                    let u = (v.yer - yer).abs() - (v.yarim + yarim);
                    u.x > -1e-3 || u.y > -1e-3
                });
                // Duvar toplu kalsın ama her seferinde aynı yöne gitmesin.
                let puan = (yer - orta).length() + r.ara(0.0, 5.0);
                if bos && iyi.is_none_or(|i| puan < i.0) {
                    iyi = Some((puan, yer));
                }
            }
        }
        if let Some((_, yer)) = iyi {
            return yer;
        }
    }
    // Buraya gelinmez: en dıştaki öbeğin dışı hep boştur.
    Vec2::new(var.iter().map(|d| d.yer.x + d.yarim.x).fold(0.0, f32::max) + yarim.x, 0.0)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn obekler_carpismaz_ve_genel_sigar() {
        for tohum in 0..40 {
            let mut r = Rast::yeni(tohum);
            let alan = Vec2::new(14.6, 7.7);
            let o = (0..14).map(|i| ((i as f32, i as f32), i..i + 1, Vec2::new(r.ara(3.0, 14.0), r.ara(1.0, 7.0)))).collect();
            let mut g = Gezi::yeni(o, alan, &mut r);
            for (i, a) in g.duraklar.iter().enumerate() {
                for b in &g.duraklar[..i] {
                    let u = (a.yer - b.yer).abs() - (a.yarim + b.yarim);
                    assert!(u.x > -0.01 || u.y > -0.01, "{tohum}: {i} çakışıyor");
                }
            }
            g.cekil = Some((20.0, 0.9));
            let b = g.bakis(25.0);
            for d in &g.duraklar {
                let k = ((d.yer - b.yer).abs() + d.yarim) * b.yakin.exp();
                assert!(k.x <= alan.x / 2.0 + 0.01 && k.y <= alan.y / 2.0 + 0.01);
            }
            // Söylenen öbek ortada ve düz durur.
            let b = g.bakis(5.12);
            assert!((b.yer - g.duraklar[5].yer).length() < 0.01 && (b.aci - g.duraklar[5].aci).abs() < 0.01);
        }
    }
}
