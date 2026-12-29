//! Okuma hızı göstergesi: o an saniyede kaç hece söylendiği.

use super::{Bicim, arac::*};
use crate::cizim::kare::{Bicimli, HarfCiz, Kamera, YaziTipi, sekil};
use crate::cizim::yazi;
use crate::proje::Zamanli;
use crate::soz;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

const HZ: f32 = 60.0;
/// Hızın ölçüldüğü pencerenin geriye ve ileriye yarı genişliği (sn).
const GERI: f32 = 0.85;
const ILERI: f32 = 0.35;
/// İki hece arasındaki en kısa süre: en hızlı rapçiler saniyede on üç heceyi pek aşmaz.
const SIK: f32 = 1.0 / 13.0;
const SEYREK: f32 = 1.0 / 7.0;
/// Göstergenin kameraya uzaklığı: hiçbir harf araya giremez.
const YAKIN: f32 = 1.0;

#[derive(Debug, Clone)]
pub struct Hiz {
    /// Hecelerin söylendiği anlar.
    heceler: Vec<f32>,
    /// Her karede saniyedeki hece ve o ana kadarki en yükseği.
    olcum: Vec<(f32, f32)>,
    /// Göründüğü aralıklar: uzun sözsüz bölümde çekilir.
    araliklar: Vec<(f32, f32)>,
    /// Kadranın sonu.
    tam: f32,
}

/// Türkçede her ünlü bir hecedir. Ünlüsüz sözler tek hece sayılır.
fn hece(metin: &str) -> usize {
    soz::sade(metin).chars().filter(|h| "aeıioöuüâîû".contains(*h)).count().max(1)
}

/// Üst üste yığılmış heceleri, yerlerinden en az oynatarak söylenebilir aralıklara yayar.
/// Zamanı kuşkulu sözler rekor kırmasın diye daha seyrek dizilir.
fn yay(h: &[(f32, bool)]) -> Vec<f32> {
    let mut kay = Vec::with_capacity(h.len());
    let mut toplam = 0.0;
    for i in 0..h.len() {
        if i > 0 {
            toplam += if h[i].1 || h[i - 1].1 { SEYREK } else { SIK };
        }
        kay.push(toplam);
    }
    // Aralıklar çıkarılınca geriye azalmayan bir dizi kalmalıdır; azalan komşular ortalanır.
    let mut kume: Vec<(f32, usize)> = Vec::new();
    for (x, k) in h.iter().zip(&kay) {
        let mut son = (x.0 - k, 1);
        while let Some(&(o, n)) = kume.last().filter(|o| o.0 > son.0) {
            kume.pop();
            son = ((o * n as f32 + son.0 * son.1 as f32) / (n + son.1) as f32, n + son.1);
        }
        kume.push(son);
    }
    kume.iter().flat_map(|&(o, n)| std::iter::repeat_n(o, n)).zip(kay).map(|(o, k)| (o + k).max(0.0)).collect()
}

impl Hiz {
    pub fn yeni(z: &[Zamanli], sure: f32) -> Option<Self> {
        let ana = || z.iter().filter(|k| !k.geri);
        let mut araliklar: Vec<(f32, f32)> = Vec::new();
        for k in ana() {
            match araliklar.last_mut() {
                Some(a) if k.bas - a.1 < 6.0 => a.1 = a.1.max(k.son),
                _ => araliklar.push((k.bas, k.son)),
            }
        }
        if araliklar.is_empty() {
            return None;
        }
        araliklar.iter_mut().for_each(|a| *a = ((a.0 - 1.2).max(0.0), a.1 + 1.0));
        let mut heceler: Vec<(f32, bool)> = ana()
            .flat_map(|k| {
                let n = hece(&k.metin);
                (0..n).map(move |i| (k.bas + (k.son - k.bas) * (i as f32 + 0.5) / n as f32, k.kuskulu))
            })
            .collect();
        heceler.sort_by(|a, b| a.0.total_cmp(&b.0));
        let heceler = yay(&heceler);
        let mut tepe = 0.0f32;
        let olcum: Vec<(f32, f32)> = (0..(sure * HZ) as usize + 2)
            .map(|i| {
                let t = i as f32 / HZ;
                let a = heceler.partition_point(|h| *h < t - GERI);
                let b = heceler.partition_point(|h| *h < t + ILERI);
                // Tepesi o anda olan yumuşak pencere; toplam ağırlığı GERI + ILERI'nin yarısıdır.
                let v = heceler[a..b]
                    .iter()
                    .map(|h| {
                        let x = if *h < t { (t - h) / GERI } else { (h - t) / ILERI };
                        0.5 + 0.5 * (x * PI).cos()
                    })
                    .sum::<f32>()
                    / ((GERI + ILERI) * 0.5)
                    + 0.0;
                tepe = tepe.max(v);
                (v, tepe)
            })
            .collect();
        let tam = ((tepe / 4.0).ceil() * 4.0).max(12.0);
        Some(Self { heceler, olcum, araliklar, tam })
    }

    /// Saniyedeki hece ve rekor.
    pub fn oku(&self, t: f32) -> (f32, f32) {
        self.olcum[((t.max(0.0) * HZ) as usize).min(self.olcum.len() - 1)]
    }

    /// Göstergenin ekrana girme oranı, 0-1.
    pub fn yer(&self, t: f32) -> f32 {
        self.araliklar
            .iter()
            .map(|a| yumusak((t - a.0) / 0.8) * (1.0 - yumusak((t - a.1) / 0.8)))
            .fold(0.0, f32::max)
    }

    pub fn ciz(&self, t: f32, k: &Kamera, b: Bicim, cikti: &mut Vec<HarfCiz>) {
        let gor = self.yer(t);
        if gor <= 0.0 {
            return;
        }
        let yarim = b.yarim();
        let (x, boy) = match b {
            Bicim::Yatay => (yarim * 16.0 / 9.0, 0.95),
            Bicim::Dikey => (5.0, 1.12),
        };
        let (ekran, olcek) = ekran_matrisi(k, b);
        // Kartın ortası; dışarıdan kayarak gelir.
        let m = Vec3::new(x - 0.3 - 1.65 * boy + 5.0 * (1.0 - gor), -yarim + 0.3 + 1.8 * boy, 0.0);
        let taban = ekran
            * Mat4::from_translation(Vec3::new(m.x * olcek, m.y * olcek, 0.0))
            * Mat4::from_scale(Vec3::splat(olcek * boy));
        let mut koy = |ag: Bicimli, yer: Mat4, renk: Vec3, isik: f32| {
            cikti.push(HarfCiz { duz: true, ..HarfCiz::yeni(ag, taban * yer, renk, isik) });
        };
        let sek = |harf| Bicimli { harf, yazi: YaziTipi::Sekil, cizgi: false };
        let yer = |x: f32, y: f32, z: f32, don: f32, en: f32, boy: f32| {
            Mat4::from_scale_rotation_translation(Vec3::new(en, boy, 0.01), Quat::from_rotation_z(don), Vec3::new(x, y, z))
        };
        let gri = renk(0x8c8f96);
        let (sari, kirmizi) = (renk(0xffcf5c), renk(0xff4a42));
        let (hiz, rekor) = self.oku(t);
        let esik = self.tam * 2.0 / 3.0;
        // Sarıdan kırmızıya eşiğin çevresinde döner.
        let ana = sari.lerp(kirmizi, yumusak((hiz - esik + 0.6) / 1.2));

        koy(Bicimli { harf: '0', yazi: YaziTipi::Levha(33, 36), cizgi: false }, yer(0.0, 0.0, -0.03, 0.0, 1.0, 1.0), renk(0x3a3d45), 0.0);
        koy(Bicimli { harf: '0', yazi: YaziTipi::Levha(33, 36), cizgi: false }, yer(0.0, 0.0, -0.015, 0.0, 0.985, 0.986), renk(0x07080b), 0.0);

        // Kadran solda sıfırdan başlar, tepede biter.
        let mil = Vec3::new(0.95, 0.0, 0.0);
        let aci = |v: f32| PI - FRAC_PI_2 * ic(v / self.tam);
        for i in 0..sekil::DILIMLER {
            let v = (i as f32 + 0.5) / sekil::DILIMLER as f32 * self.tam;
            let yanik = v <= hiz;
            let c = if yanik { ana } else if v > esik { kirmizi * 0.22 } else { gri * 0.10 };
            let don = FRAC_PI_2 + FRAC_PI_2 * (1.0 - (i + 1) as f32 / sekil::DILIMLER as f32);
            koy(sek(sekil::DILIM), yer(mil.x, mil.y, 0.0, don, 1.62, 1.62), c, if yanik { 0.35 } else { 0.0 });
        }
        let kirmizi_mi = |v: f32| if v > esik - 0.01 { kirmizi * 0.8 } else { gri };
        for i in 0..=self.tam as usize {
            let v = i as f32;
            let (s, c) = aci(v).sin_cos();
            let buyuk = i % 4 == 0;
            let r = if buyuk { 1.36 } else { 1.39 };
            koy(sek(sekil::KUTU), yer(mil.x + c * r, mil.y + s * r, 0.0, aci(v), if buyuk { 0.15 } else { 0.09 }, 0.022), kirmizi_mi(v), 0.0);
        }
        let (s, c) = aci(rekor).sin_cos();
        koy(sek(sekil::UCGEN), yer(mil.x + c * 1.71, mil.y + s * 1.71, 0.0, aci(rekor) - FRAC_PI_2, 0.14, 0.13), ana, 0.2);
        // Hız arttıkça ibre titrer.
        let titre = 0.012 * ic(hiz / self.tam) * ((t * 47.0).sin() + (t * 71.0).sin());
        let a = aci(hiz) + titre;
        koy(sek(sekil::KUTU), yer(mil.x + a.cos() * 0.45, mil.y + a.sin() * 0.45, 0.004, a, 0.90, 0.04), Vec3::ONE.lerp(ana, 0.45), 0.2);
        koy(sek(sekil::DAIRE), yer(mil.x, mil.y, 0.008, 0.0, 0.085, 0.085), Vec3::ONE.lerp(ana, 0.6), 0.2);

        // `hiza` 0 sola, 1 sağa dayar.
        let mut yaz = |metin: &str, x: f32, y: f32, boy: f32, ara: f32, hiza: f32, renk: &dyn Fn(usize) -> Vec3, isik: f32| {
            let (h, en) = yazi::diz(metin, YaziTipi::Bebas);
            let tam = (en + ara * (h.len() as f32 - 1.0).max(0.0)) * boy;
            for (i, h) in h.iter().enumerate() {
                let x = x - hiza * tam + (h.x + ara * i as f32) * boy;
                koy(Bicimli { harf: h.harf, yazi: YaziTipi::Bebas, cizgi: false }, yer(x, y + h.y * boy, 0.0, 0.0, boy, boy), renk(i), isik);
            }
        };
        for i in (4..=self.tam as usize).step_by(4) {
            let (s, c) = aci(i as f32).sin_cos();
            yaz(&i.to_string(), mil.x + c * 1.13, mil.y + s * 1.11 - 0.08, 0.17, 0.04, 0.5, &|_| kirmizi_mi(i as f32), 0.0);
        }
        // Rakam saniyede on kez değişir: okunabilsin.
        let (sayi, rekor) = self.oku((t * 10.0).floor() / 10.0);
        yaz(&format!("{sayi:.1}"), 1.42, -0.95, 0.72, 0.03, 1.0, &|_| ana, 0.25);
        yaz("HECE/SANİYE", 1.42, -1.24, 0.19, 0.08, 1.0, &|_| Vec3::splat(0.75), 0.0);
        yaz(&format!("REKOR {rekor:.1}"), 1.42, -1.56, 0.20, 0.07, 1.0, &|i| if i < 5 { gri } else { Vec3::splat(0.85) }, 0.0);
        let toplam = self.heceler.partition_point(|h| *h <= t);
        let sifir = 4usize.saturating_sub(toplam.max(1).to_string().len());
        yaz("TOPLAM HECE", -1.44, -0.42, 0.145, 0.05, 0.0, &|_| gri, 0.0);
        yaz(&format!("{toplam:04}"), -1.44, -0.95, 0.42, 0.03, 0.0, &|i| if i < sifir { ana * 0.12 } else { ana }, 0.15);
    }
}

/// Kameraya yapışık çizimlerin matrisi ve bir birimin oradaki boyu. Ortası sıfırdır.
pub(super) fn ekran_matrisi(k: &Kamera, b: Bicim) -> (Mat4, f32) {
    let ust = Vec3::new(k.donus.sin(), k.donus.cos(), 0.0);
    let kamera = glam::camera::rh::view::look_at_mat4(k.goz, k.hedef, ust).inverse();
    (kamera * Mat4::from_translation(Vec3::Z * -YAKIN), YAKIN * (k.aci / 2.0).tan() / b.yarim())
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kelime(metin: &str, bas: f32, son: f32, geri: bool) -> Zamanli {
        Zamanli { metin: metin.into(), bas, son, geri, ..Default::default() }
    }

    #[test]
    fn yigilan_sozler_rekoru_sisirmez() {
        // Yarım saniyeye sıkışmış yirmi hece: zamanı kuşkulu ya da değil.
        let z = |kuskulu| -> Vec<Zamanli> {
            (0..20)
                .map(|i| {
                    let bas = 5.0 + i as f32 * 0.025;
                    Zamanli { metin: "ve".into(), bas, son: bas + 0.025, kuskulu, ..Default::default() }
                })
                .collect()
        };
        let r = |k| Hiz::yeni(&z(k), 20.0).unwrap().oku(19.0).1;
        assert!((6.0..7.6).contains(&r(true)) && (11.0..13.6).contains(&r(false)), "{} {}", r(true), r(false));
        // Aralıklı heceler yerinde kalır.
        assert_eq!(yay(&[(1.0, false), (1.5, true), (2.0, false)]), [1.0, 1.5, 2.0]);
    }

    #[test]
    fn heceler_sayilir() {
        for (s, n) in [("Çekoslovakyalı", 6), ("aşk", 1), ("Beynim", 2), ("hmm", 1), ("İstanbul'un", 4)] {
            assert_eq!(hece(s), n, "{s}");
        }
    }

    #[test]
    fn hiz_o_anki_sozlere_gore() {
        // Önce saniyede 4, sonra 10 hece; arada ve sonda sessizlik.
        let mut z: Vec<Zamanli> = (0..8).map(|i| kelime("baba", 5.0 + i as f32 * 0.5, 5.5 + i as f32 * 0.5, false)).collect();
        z.extend((0..20).map(|i| kelime("baba", 15.0 + i as f32 * 0.2, 15.2 + i as f32 * 0.2, false)));
        z.push(kelime("arka vokal", 7.0, 7.1, true));
        let h = Hiz::yeni(&z, 30.0).unwrap();
        assert!((h.oku(7.0).0 - 4.0).abs() < 0.4, "{:?}", h.oku(7.0));
        assert!((h.oku(17.0).0 - 10.0).abs() < 0.5, "{:?}", h.oku(17.0));
        assert_eq!(format!("{:.1} {:.1}", h.oku(12.0).0, h.oku(25.0).0), "0.0 0.0");
        assert!(h.oku(12.0).1 < 5.0 && h.oku(99.0).1 > 9.5 && h.tam == 12.0);
        assert_eq!(h.heceler.len(), 56);
        assert!(h.yer(1.0) == 0.0 && h.yer(7.0) == 1.0 && h.yer(12.0) == 0.0 && h.yer(17.0) == 1.0 && h.yer(29.0) == 0.0);
        assert!(Hiz::yeni(&[], 10.0).is_none());
    }
}
