//! Kelimeleri eşit genişlikte satırlara dizme.

use super::arac::Rast;
use crate::cizim::kare::YaziTipi;
use crate::cizim::yazi::{self, Dizili};
use glam::Vec2;

const ARALIK: f32 = 0.26;
const SATIR_ARASI: f32 = 0.16;

#[derive(Debug, Clone, PartialEq)]
pub struct Yerli {
    pub harfler: Vec<Dizili>,
    /// Kelimenin sol alt köşesi (büyük harf tabanı).
    pub sol: Vec2,
    /// Büyük harf boyu.
    pub boy: f32,
    pub en: f32,
    pub satir: usize,
}

impl Yerli {
    pub fn harf_yeri(&self, h: &Dizili) -> Vec2 {
        self.sol + Vec2::new(h.x, h.y) * self.boy
    }
}

/// Kelimeleri ortası sıfırda olan, `alan` içine sığan bir bloğa dizer.
/// Aynı bloğun satırları eşit genişliktedir.
pub fn blok(kelimeler: &[String], yazi: YaziTipi, alan: Vec2, r: &mut Rast) -> Vec<Yerli> {
    let dizili: Vec<(Vec<Dizili>, f32)> = kelimeler.iter().map(|k| yazi::diz(k, yazi)).collect();
    let n = dizili.len();
    if n == 0 {
        return Vec::new();
    }
    // Uzun gruplarda bölme sayısı sınırlanır.
    let secenek = 1usize << (n - 1).min(10);
    let satirlar = |maske: usize| {
        let mut s = vec![0..0];
        for i in 0..n {
            let son = s.len() - 1;
            s[son].end = i + 1;
            if i + 1 < n && i < 10 && maske >> i & 1 == 1 {
                s.push(i + 1..i + 1);
            }
        }
        s
    };
    let en = |s: &std::ops::Range<usize>| {
        s.clone().map(|i| dizili[i].1).sum::<f32>() + ARALIK * (s.len() as f32 - 1.0)
    };
    // Satırın büyük harf boyunu aşan işaretleri (İ, Ş): üstte ve altta ne kadar taşıyor.
    let tasma = |s: &std::ops::Range<usize>| {
        s.clone().flat_map(|i| &dizili[i].0).fold((0.0f32, 0.0f32), |(u, a), h| {
            (u.max(h.y + h.boy / 2.0 - 1.0), a.max(h.boy / 2.0 - h.y))
        })
    };
    let mut iyi = (f32::MIN, vec![0..n], 1.0);
    for m in 0..secenek {
        let s = satirlar(m);
        // Birim genişlikte satır boyları.
        let boylar: Vec<f32> = s.iter().map(|s| 1.0 / en(s).max(0.2)).collect();
        let (kucuk, buyuk) =
            boylar.iter().fold((f32::MAX, 0.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
        let dolgu: f32 = s.iter().zip(&boylar).map(|(s, b)| (1.0 + tasma(s).0 + tasma(s).1) * b).sum();
        let yuk: f32 = dolgu + kucuk.min(0.2) * SATIR_ARASI * (s.len() - 1) as f32;
        let g = alan.x.min(alan.y / yuk);
        let dolu = g * g * yuk / (alan.x * alan.y);
        let fark = (buyuk / kucuk - 1.0).max(0.0);
        let puan = dolu.sqrt() + kucuk * g * 0.16 - (fark - 2.5).max(0.0) * 0.12 + r.oran() * 0.16;
        if puan > iyi.0 {
            iyi = (puan, s, g);
        }
    }
    let (_, s, g) = iyi;
    let boylar: Vec<f32> = s.iter().map(|s| g / en(s).max(0.2)).collect();
    let ara = boylar.iter().copied().fold(f32::MAX, f32::min).min(1.6) * SATIR_ARASI;
    let tasan: Vec<(f32, f32)> =
        s.iter().zip(&boylar).map(|(s, b)| (tasma(s).0 * b, tasma(s).1 * b)).collect();
    let yuk = boylar.iter().zip(&tasan).map(|(b, t)| b + t.0 + t.1).sum::<f32>() + ara * (s.len() - 1) as f32;
    let olcek = (alan.y / yuk).min(1.0);
    let mut y = yuk / 2.0;
    let mut sonuc = Vec::new();
    for (no, (s, b)) in s.iter().zip(&boylar).enumerate() {
        y -= b + tasan[no].0;
        let mut x = -g / 2.0;
        for i in s.clone() {
            sonuc.push(Yerli {
                harfler: dizili[i].0.clone(),
                sol: Vec2::new(x, y) * olcek,
                boy: b * olcek,
                en: dizili[i].1 * b * olcek,
                satir: no,
            });
            x += (dizili[i].1 + ARALIK) * b;
        }
        y -= ara + tasan[no].1;
    }
    sonuc
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn satirlar_esit_ve_alanda() {
        let k: Vec<String> =
            ["BU", "MERMİLER", "İSE", "YERLİ", "KUŞ", "VE", "ĞÇ"].map(String::from).into();
        for alan in [Vec2::new(15.0, 8.0), Vec2::new(8.4, 12.5)] {
            for t in 0..20 {
                let y = blok(&k, YaziTipi::Bebas, alan, &mut Rast::yeni(t));
                assert_eq!(y.len(), k.len());
                let enler: Vec<f32> = (0..=y.last().unwrap().satir)
                    .map(|s| {
                        let u: Vec<_> = y.iter().filter(|k| k.satir == s).collect();
                        u.last().unwrap().sol.x + u.last().unwrap().en - u[0].sol.x
                    })
                    .collect();
                assert!(enler.iter().all(|e| (e - enler[0]).abs() < 0.01), "{enler:?}");
                assert!(enler[0] <= alan.x + 0.01);
                assert!(y[0].sol.y + y[0].boy <= alan.y / 2.0 + 0.01);
                // Harfler işaretleriyle birlikte komşu satıra binmez.
                let uc = |s: usize, ust: bool| {
                    y.iter().filter(move |k| k.satir == s).flat_map(move |k| {
                        k.harfler.iter().map(move |h| k.harf_yeri(h).y + h.boy * k.boy * if ust { 0.5 } else { -0.5 })
                    })
                };
                for s in 1..enler.len() {
                    let alt = uc(s - 1, false).fold(f32::MAX, f32::min);
                    let ust = uc(s, true).fold(f32::MIN, f32::max);
                    assert!(ust <= alt + 0.01, "{ust} {alt}");
                }
                assert!(y.last().unwrap().sol.y >= -alan.y / 2.0 - 0.01);
            }
        }
    }

    #[test]
    fn cok_uzun_kelime_sigar() {
        let k = vec!["ÇEKOSLOVAKYALILAŞTIRAMADIKLARIMIZDANMISINIZ".to_string()];
        let y = blok(&k, YaziTipi::Anton, Vec2::new(8.4, 12.5), &mut Rast::yeni(1));
        assert!(y[0].en <= 8.41 && y[0].boy > 0.1);
        assert!(blok(&[], YaziTipi::Bebas, Vec2::ONE, &mut Rast::yeni(1)).is_empty());
    }
}
