//! Zamanlanmış sözlerden videonun kurgusu: hangi an ekranda ne var.

pub mod ara;
pub mod arac;
mod dizi;
pub mod fizik;
mod gezi;
pub mod gorsel;
mod hiz;
mod kunye;
mod oyun;
pub mod ses;
pub mod yerlesim;

pub use dizi::kur;
pub use oyun::{Sahne, Tur};

use crate::cizim::cam;
use crate::cizim::kare::*;
use arac::*;
use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Videonun genel görünüşü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tarz {
    #[default]
    Karisik,
    /// Kamera, sözlerin yan yana dizildiği koyu bir duvarda gezer.
    Duvar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bicim {
    Yatay,
    Dikey,
}

/// Kameranın sahneye uzaklığı.
pub const UZAKLIK: f32 = 15.86;

impl Bicim {
    /// Sözlerin taşmayacağı alan.
    pub fn alan(self) -> Vec2 {
        match self {
            Bicim::Yatay => Vec2::new(14.6, 7.7),
            Bicim::Dikey => Vec2::new(8.2, 11.6),
        }
    }
    /// Görünen yüksekliğin yarısı.
    pub fn yarim(self) -> f32 {
        match self {
            Bicim::Yatay => 5.0,
            Bicim::Dikey => 5.0 * 16.0 / 9.0,
        }
    }
    pub fn aci(self) -> f32 {
        2.0 * (self.yarim() / UZAKLIK).atan()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Baslik {
    pub ad: String,
    pub sanatci: String,
}

/// Bir noktadan çıkan parçacıklar.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sacilma {
    an: f32,
    yer: Vec3,
    /// Çıktıkları alanın yarı boyu.
    yayilma: Vec2,
    renk: Vec3,
    adet: usize,
    hiz: f32,
    /// Bu sürede sırayla doğarlar; 0 ise hep birlikte.
    dogum: f32,
    cekim: f32,
    tohum: u64,
}

#[derive(Debug, Clone)]
pub struct Kurgu {
    pub sahneler: Vec<Sahne>,
    pub bicim: Bicim,
    pub sure: f32,
    vuruslar: Vec<(f32, f32)>,
    sacilmalar: Vec<Sacilma>,
    /// Parlama anları ve gücü.
    parlamalar: Vec<(f32, f32)>,
    /// Kararan aralıklar.
    kararmalar: Vec<(f32, f32)>,
    /// Kamerayı döndüren anlar.
    donusler: Vec<(f32, f32)>,
    sarsintilar: Vec<(f32, f32)>,
    /// Siren ışığının yandığı aralıklar.
    sirenler: Vec<(f32, f32)>,
    /// Cam gibi kırılan sahnelerin donmuş son kareleri.
    donmus: Vec<Option<Arc<Kare>>>,
    ses: ses::Ses,
    hiz: Option<hiz::Hiz>,
    /// Görüntünün bozulduğu anlar ve gücü.
    bozulmalar: Vec<(f32, f32)>,
    /// Köşede kısa süre duracak ad; girişte zaten yazıyorsa yoktur.
    kunye: Option<Baslik>,
    tohum: u64,
}

/// Olaydan sonra sönen etki toplamı.
fn sonen(olaylar: &[(f32, f32)], t: f32, hiz: f32) -> f32 {
    let son = olaylar.partition_point(|o| o.0 <= t);
    olaylar[..son]
        .iter()
        .rev()
        .take_while(|o| t - o.0 < 6.0 / hiz)
        .map(|o| o.1 * (-(t - o.0) * hiz).exp())
        .fold(0.0, f32::max)
}

impl Kurgu {
    fn sahne_no(&self, t: f32) -> usize {
        self.sahneler.partition_point(|s| s.bas <= t).saturating_sub(1)
    }

    /// Görseli ekrana gelen kelimeler.
    pub fn gorselliler(&self) -> Vec<usize> {
        self.sahneler.iter().flat_map(|s| s.nesneler.iter().map(|n| n.kelime)).collect()
    }

    /// `t` anının çizim tarifi.
    pub fn kare(&self, t: f32) -> Kare {
        let mut k = self.duz_kare(t, true);
        let no = self.sahne_no(t);
        // Yeni sahne kısaysa parçalar ondan sonrakinde de uçmayı sürdürür.
        for i in (0..no).rev() {
            let g = t - self.sahneler[i].son;
            if g >= cam::SURE {
                break;
            }
            if let (true, Some(eski)) = (g >= 0.0, &self.donmus[i]) {
                let mut r = Rast::yeni(self.tohum ^ (i as u64 + 1));
                k.kirik = Some(Kirik {
                    eski: eski.clone(),
                    t: g,
                    merkez: Vec2::new(r.ara(-0.5, 0.5), r.ara(-0.4, 0.4)),
                    tohum: r.sayi(),
                });
                break;
            }
        }
        k
    }

    /// Cam gibi kırılacak karede gösterge bulunmaz; o hep önde ve bütün kalır.
    fn duz_kare(&self, t: f32, gosterge: bool) -> Kare {
        let no = self.sahne_no(t);
        let s = &self.sahneler[no];
        let mut vurus = sonen(&self.vuruslar, t, 9.0);
        if matches!(s.tur, Tur::Ara(_)) {
            // Davul girmemiş olabilir; şekiller müziğin kendisiyle de atar.
            vurus = vurus.max(self.ses.pes(t).powi(2) * 0.8);
        }
        let palet = &PALETLER[s.palet];
        let mut harfler = Vec::new();
        s.ciz(t, vurus, &self.ses, self.bicim, &mut harfler);
        // Biten sahnelerin dağılan harfleri.
        for e in self.sahneler[..no].iter().rev() {
            if t - e.son >= fizik::SURE {
                break;
            }
            e.dagilan(t, &mut harfler);
        }

        let onceki = if no > 0 { &self.sahneler[no - 1] } else { s };
        let gecis = ic((t - s.bas) / 0.55);
        let ayni = onceki.palet == s.palet && onceki.akar == s.akar && onceki.duvar_filmi() == s.duvar_filmi();
        let akis = |s: &Sahne| {
            let p = &PALETLER[s.palet];
            if s.akar { p.akis.map(renk) } else { [renk(p.duvar); 2] }
        };
        let duvar = Duvar {
            renk: renk(palet.duvar),
            onceki: renk(PALETLER[onceki.palet].duvar),
            gecis: if ayni { 1.0 } else { gir(gecis * 0.7 + 0.3 * gecis) },
            akis: akis(s),
            onceki_akis: akis(onceki),
            film: s.duvar_filmi(),
            onceki_film: onceki.duvar_filmi(),
            harf_filmi: s.harf_filmi(),
            desen: if s.akar || s.duvar_filmi().is_some() { 0 } else { palet.desen },
            faz: t,
            z: onceki.duvar_z() + (s.duvar_z() - onceki.duvar_z()) * yumusak(gecis),
        };

        let mut parcaciklar = self.tozlar(t, renk(palet.vurgu[0]) * 0.35 + 0.05);
        for p in &self.sacilmalar {
            sacil(p, t, &mut parcaciklar);
        }
        let karartma = 1.0 - ic(t / 0.6) * ic((self.sure - t) / 1.2);
        let golge = self
            .kararmalar
            .iter()
            .map(|(a, b)| ic((t - a) / 0.15) * ic((b - t) / 0.3) * 0.32)
            .fold(0.0, f32::max);
        let kamera = self.kamera(s, t, vurus);
        if let Some(h) = self.hiz.as_ref().filter(|_| gosterge) {
            h.ciz(t, &kamera, self.bicim, &mut harfler);
        }
        if let Some(b) = self.kunye.as_ref().filter(|_| gosterge) {
            kunye::ciz(b, t, &kamera, self.bicim, (renk(palet.ana), renk(palet.vurgu[0])), &mut harfler);
        }
        Kare {
            kamera,
            isik_yonu: Vec3::new(-0.45 + (t * 0.31).sin() * 0.35, 0.75, 1.0 + (t * 0.23).cos() * 0.15),
            duvar,
            harfler,
            parcaciklar,
            efekt: Efekt {
                parlama: sonen(&self.parlamalar, t, 11.0),
                renk_kayma: vurus * 0.35 + sonen(&self.sarsintilar, t, 7.0) * 1.2,
                karartma: karartma.max(golge),
                siren: self.siren(t),
                bozulma: sonen(&self.bozulmalar, t, 6.0),
            },
            kirik: None,
            an: t,
        }
    }

    /// Işıklar saniyede 1,2 kez yer değiştirir: gözü yormayacak kadar yavaş ve yumuşak.
    fn siren(&self, t: f32) -> [f32; 2] {
        let guc = self.sirenler.iter().map(|(a, b)| ic((t - a) / 0.25) * ic((b - t) / 0.5)).fold(0.0, f32::max);
        let f = (t * std::f32::consts::TAU * 1.2).sin();
        [f, -f].map(|f| guc * (0.08 + 0.92 * yumusak(0.5 + 0.9 * f)))
    }

    fn kamera(&self, s: &Sahne, t: f32, vurus: f32) -> Kamera {
        let g = t - s.bas;
        let mut r = Rast::yeni(s.tohum ^ 77);
        let yan = r.isaret();
        // Sahneye yandan girer, öne gelir, yavaşça salınır.
        let yatay = yan * (0.42 * (1.0 - cik(g / 0.7)) + 0.075 + 0.045 * (t * 0.7).sin());
        let dikey = r.ara(-0.07, 0.1) * (1.0 - 0.5 * cik(g / 0.8)) + 0.02 * (t * 0.9).cos();
        let yakin = 1.05 - 0.05 * ic(g / 4.0) - 0.10 * yumusak((g - 1.5) / 5.0) - 0.022 * vurus;
        // Söz yaklaşırken kamera içeri çekilir.
        let ger = if let Tur::Ara(a) = &s.tur { a.gergin(t, s.son) } else { 0.0 };
        // Yazılı sahnede az yaklaşılır ki ad kenarlardan taşmasın.
        let ice = if s.sozcukler.is_empty() { 0.24 } else { 0.05 };
        // Gösterge köşeye yerleşirken sözler ona yer açar.
        let yer = self.hiz.as_ref().map_or(0.0, |h| h.yer(t));
        let (uzak, acil) = match self.bicim {
            Bicim::Yatay => (0.17, Vec3::X * 1.35),
            Bicim::Dikey => (0.12, Vec3::Y * -1.45),
        };
        let u = UZAKLIK * yakin * (1.0 - ice * ger * ger) * (1.0 + uzak * yer);
        let acil = acil * yer;
        let sars = sonen(&self.sarsintilar, t, 8.0) * s.guc;
        let titre = |a: f32, b: f32| ((t * a).sin() + (t * b + 1.3).sin()) * 0.5 * sars * 0.30;
        let kay = Vec3::new(titre(71.0, 113.0), titre(89.0, 97.0), 0.0);
        Kamera {
            goz: Vec3::new(yatay.sin() * dikey.cos(), dikey.sin(), yatay.cos() * dikey.cos()) * u + kay + acil,
            hedef: kay * 0.6 + acil,
            donus: yan * 0.02 * (t * 0.5).sin()
                + yan * 0.10 * ger * ger
                + titre(61.0, 83.0) * 0.05
                + sonen(&self.donusler, t, 2.6) * yan * 0.28,
            aci: self.bicim.aci(),
        }
    }

    /// Havada süzülen tozlar.
    fn tozlar(&self, t: f32, renk: Vec3) -> Vec<Parcacik> {
        let mut r = Rast::yeni(self.tohum ^ 0x70e5);
        let y = self.bicim.yarim() * 1.2;
        let x = 10.0 * (y / 6.0).recip().max(0.6) * 1.2;
        (0..46)
            .map(|_| {
                let (a, b, h) = (r.oran(), r.oran(), r.ara(0.02, 0.09));
                let yk = (b + t * h).fract();
                Parcacik {
                    yer: Vec3::new(
                        (a * 2.0 - 1.0) * x + (t * h * 9.0 + a * 40.0).sin() * 0.6,
                        (yk * 2.0 - 1.0) * y,
                        r.ara(-2.0, 6.0),
                    ),
                    boy: r.ara(0.02, 0.07),
                    renk: renk * r.ara(0.4, 1.4) * (yk * std::f32::consts::PI).sin(),
                }
            })
            .collect()
    }
}

fn sacil(p: &Sacilma, t: f32, cikti: &mut Vec<Parcacik>) {
    const OMUR: f32 = 1.1;
    if t < p.an || t > p.an + p.dogum + OMUR {
        return;
    }
    let mut r = Rast::yeni(p.tohum);
    for i in 0..p.adet {
        let yer = p.yer + Vec3::new(r.ara(-1.0, 1.0) * p.yayilma.x, r.ara(-1.0, 1.0) * p.yayilma.y, 0.4);
        let hiz = r.yon() * p.hiz * r.ara(0.3, 1.0);
        let (boy, parlak) = (r.ara(0.04, 0.13), r.ara(0.6, 1.8));
        let g = t - p.an - p.dogum * i as f32 / p.adet as f32;
        if !(0.0..OMUR).contains(&g) {
            continue;
        }
        let o = 1.0 - g / OMUR;
        // Havada yavaşlar.
        let yol = (1.0 - (-g * 2.5).exp()) / 2.5;
        cikti.push(Parcacik {
            yer: yer + hiz * yol + Vec3::Y * (-0.5 * p.cekim * g * g),
            boy: boy * (0.4 + 0.6 * o),
            renk: p.renk * parlak * o * o * 2.0,
        });
    }
}

pub(crate) fn matris(yer: Vec3, don: glam::Quat, olcek: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(olcek, don, yer)
}
