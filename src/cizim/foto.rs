//! Arka planı saydam fotoğraftan beyaz kenarlı, kalın kesik parça üretir.

use super::yazi::{Ag, govde};
use anyhow::{Context, Result, ensure};
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use lyon_tessellation::math::point;
use lyon_tessellation::path::Path;
use std::collections::HashMap;
use std::io::Cursor;

/// Dokunun kenarı (piksel).
pub const KENAR: u32 = 1024;
/// Kesim çizgisinin arandığı ızgara.
const IZGARA: usize = 256;
/// Beyaz kenarın kalınlığı (ızgara birimi).
const PAY: f32 = 5.0;

/// Ağ ile doku aynı birim kareyi paylaşır: merkez sıfır, kenar 1.
#[derive(Debug, Clone)]
pub struct Foto {
    pub ag: Ag,
    /// Beyaz zemine oturtulmuş RGBA katları, büyükten küçüğe.
    pub katlar: Vec<Vec<u8>>,
    /// Parçanın kapladığı en ve boy, 0-1.
    pub boyut: [f32; 2],
}

/// Dosya başka biçimde adlandırılmış olabilir; tür içeriğinden anlaşılır.
fn ac(veri: &[u8]) -> Result<RgbaImage> {
    let mut o = image::ImageReader::new(Cursor::new(veri)).with_guessed_format()?;
    let mut sinir = image::Limits::default();
    (sinir.max_image_width, sinir.max_image_height) = (Some(6000), Some(6000));
    o.limits(sinir);
    Ok(o.decode().context("Görsel açılamadı")?.to_rgba8())
}

/// Dosya sağlam bir görsel mi?
pub fn acilir(veri: &[u8]) -> bool {
    ac(veri).is_ok()
}

/// Saydam kenarları atar; zemini saydam değilse ya da neredeyse boşsa hata verir.
fn kirp(g: RgbaImage) -> Result<RgbaImage> {
    let (en, boy) = g.dimensions();
    let (mut a, mut b, mut c, mut d, mut dolu) = (en, boy, 0, 0, 0u64);
    for (x, y, p) in g.enumerate_pixels() {
        if p[3] > 127 {
            (a, b, c, d) = (a.min(x), b.min(y), c.max(x), d.max(y));
            dolu += 1;
        }
    }
    ensure!(dolu > 0, "Görsel boş.");
    let oran = dolu as f64 / (f64::from(en) * f64::from(boy));
    ensure!((0.02..0.93).contains(&oran), "Görselin zemini saydam değil.");
    let (e, y) = (c - a + 1, d - b + 1);
    ensure!(e.min(y) >= 60 && e.max(y) >= 250, "Görsel çok küçük.");
    Ok(DynamicImage::ImageRgba8(g).crop_imm(a, b, e, y).to_rgba8())
}

/// Her ızgara noktasının dolu alana uzaklığı.
fn uzaklik(dolu: &[bool]) -> Vec<f32> {
    let n = IZGARA as isize;
    let r = PAY as isize + 3;
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let mut en_az = r as f32;
            for dy in -r..=r {
                for dx in -r..=r {
                    let (a, b) = (x + dx, y + dy);
                    if (0..n).contains(&a) && (0..n).contains(&b) && dolu[(b * n + a) as usize] {
                        en_az = en_az.min(((dx * dx + dy * dy) as f32).sqrt());
                    }
                }
            }
            en_az
        })
        .collect()
}

/// `PAY` uzaklığındaki kapalı çizgiler. Delikler ters yönde döner.
fn kontur(u: &[f32]) -> Vec<Vec<[f32; 2]>> {
    let v = |x: usize, y: usize| PAY - u[y * IZGARA + x];
    // Her kesişim bir ızgara kenarındadır; anahtar kenarın kendisidir.
    type Uc = (usize, usize, bool);
    let mut sonra: HashMap<Uc, Uc> = HashMap::new();
    for y in 0..IZGARA - 1 {
        for x in 0..IZGARA - 1 {
            let k = [v(x, y), v(x + 1, y), v(x + 1, y + 1), v(x, y + 1)].map(|k| k > 0.0);
            let e: [Uc; 4] = [(x, y, false), (x + 1, y, true), (x, y + 1, false), (x, y, true)];
            // Dolu yan hep aynı elde kalır: çıkış kenarından giriş kenarına.
            let gir: Vec<usize> = (0..4).filter(|&i| k[i] && !k[(i + 1) % 4]).collect();
            for &i in &gir {
                let c = (1..4).map(|d| (i + 4 - d) % 4).find(|&j| !k[j] && k[(j + 1) % 4]);
                if let Some(j) = c {
                    sonra.insert(e[i], e[j]);
                }
            }
        }
    }
    let yer = |(x, y, dik): Uc| {
        let (a, b) = (v(x, y), if dik { v(x, y + 1) } else { v(x + 1, y) });
        let o = (a / (a - b)).clamp(0.0, 1.0);
        if dik { [x as f32, y as f32 + o] } else { [x as f32 + o, y as f32] }
    };
    let mut hepsi = Vec::new();
    let mut baslar: Vec<Uc> = sonra.keys().copied().collect();
    baslar.sort();
    for b in baslar {
        let mut h = Vec::new();
        let mut c = b;
        while let Some(n) = sonra.remove(&c) {
            h.push(yer(c));
            c = n;
        }
        if h.len() > 7 && c == b {
            hepsi.push(h);
        }
    }
    hepsi
}

fn alan(h: &[[f32; 2]]) -> f32 {
    (0..h.len()).map(|i| (h[i], h[(i + 1) % h.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>() / 2.0
}

/// Köşeleri yumuşatır ve nokta sayısını azaltır.
fn duzelt(h: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = h.len();
    let yum: Vec<_> = (0..n)
        .map(|i| {
            let (a, b, c) = (h[(i + n - 1) % n], h[i], h[(i + 1) % n]);
            [0, 1].map(|k| (a[k] + 2.0 * b[k] + c[k]) / 4.0)
        })
        .collect();
    yum.into_iter().step_by(2).collect()
}

impl Foto {
    pub fn yeni(veri: &[u8]) -> Result<Self> {
        let g = kirp(ac(veri)?)?;
        let (en, boy) = g.dimensions();
        // Beyaz kenara yer kalsın diye görsel karenin içine biraz küçük konur.
        let ic = 1.0 - 2.0 * (PAY + 2.0) / IZGARA as f32;
        let o = KENAR as f32 * ic / en.max(boy) as f32;
        let (e, b) = (((en as f32 * o) as u32).max(1), ((boy as f32 * o) as u32).max(1));
        let g = image::imageops::resize(&carp(g), e, b, FilterType::Triangle);
        let mut kare = RgbaImage::new(KENAR, KENAR);
        image::imageops::replace(&mut kare, &g, i64::from((KENAR - e) / 2), i64::from((KENAR - b) / 2));

        let adim = KENAR / IZGARA as u32;
        let dolu: Vec<bool> = (0..IZGARA * IZGARA)
            .map(|i| {
                let (x, y) = ((i % IZGARA) as u32 * adim, (i / IZGARA) as u32 * adim);
                kare.get_pixel(x + adim / 2, y + adim / 2)[3] > 110
            })
            .collect();
        let mut h = kontur(&uzaklik(&dolu));
        let buyuk = h.iter().map(|h| alan(h).abs()).fold(0.0, f32::max);
        let yon = h.iter().max_by(|a, b| alan(a).abs().total_cmp(&alan(b).abs())).map_or(1.0, |h| alan(h).signum());
        h.retain(|h| alan(h).abs() > buyuk * if alan(h) * yon > 0.0 { 0.012 } else { 0.004 });
        ensure!(!h.is_empty() && h.len() <= 40, "Görselin kenarı belirgin değil.");

        let mut yol = Path::builder();
        let mut en_cok = [0.0f32; 2];
        for h in &h {
            // Izgara noktası kendi karesinin ortasını örnekler.
            let n = |p: [f32; 2]| [(p[0] + 0.5) / IZGARA as f32 - 0.5, 0.5 - (p[1] + 0.5) / IZGARA as f32];
            let d = duzelt(h);
            for (i, p) in d.iter().enumerate() {
                let p = n(*p);
                en_cok = [en_cok[0].max(p[0].abs()), en_cok[1].max(p[1].abs())];
                let p = point(p[0], p[1]);
                let _ = if i == 0 { yol.begin(p) } else { yol.line_to(p) };
            }
            yol.end(true);
        }
        // Renk önceden saydamlıkla çarpılıdır; kalanı beyaz kenar doldurur.
        for p in kare.pixels_mut() {
            let bos = 255 - p[3];
            *p = image::Rgba([p[0].saturating_add(bos), p[1].saturating_add(bos), p[2].saturating_add(bos), 255]);
        }
        let mut katlar = Vec::new();
        let mut boy = KENAR;
        while boy >= 1 {
            katlar.push(kare.as_raw().clone());
            boy /= 2;
            if boy > 0 {
                kare = image::imageops::resize(&kare, boy, boy, FilterType::Triangle);
            }
        }
        Ok(Self { ag: govde(&yol.build(), false), katlar, boyut: en_cok.map(|e| e * 2.0) })
    }
}

fn carp(mut g: RgbaImage) -> RgbaImage {
    for p in g.pixels_mut() {
        let a = u32::from(p[3]);
        for k in 0..3 {
            p[k] = (u32::from(p[k]) * a / 255) as u8;
        }
    }
    g
}

/// Denemeler için: ortası delik, kırmızı bir halka.
#[cfg(test)]
pub fn ornek_png() -> Vec<u8> {
    let g = RgbaImage::from_fn(400, 300, |x, y| {
        let r = ((x as f32 - 200.0).powi(2) + (y as f32 - 150.0).powi(2)).sqrt();
        image::Rgba([220, 20, 30, if (60.0..130.0).contains(&r) { 255 } else { 0 }])
    });
    let mut v = Vec::new();
    g.write_to(&mut Cursor::new(&mut v), image::ImageFormat::Png).unwrap();
    v
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn halkanin_deligi_acik_kalir() {
        let f = Foto::yeni(&ornek_png()).unwrap();
        assert_eq!(f.katlar.len(), 11);
        assert!(f.boyut.iter().all(|b| (0.95..1.0).contains(b)), "{:?}", f.boyut);
        let on: Vec<_> = f.ag.koseler.iter().filter(|k| k.yon[2] == 1.0).map(|k| k.yer).collect();
        let r = |p: &[f32; 3]| (p[0] * p[0] + p[1] * p[1]).sqrt();
        let (az, cok) = on.iter().fold((9.0f32, 0.0f32), |(a, c), p| (a.min(r(p)), c.max(r(p))));
        assert!((0.15..0.24).contains(&az) && (0.47..0.5).contains(&cok), "{az} {cok}");
        // Ön yüzün alanı halkanın alanıdır: delik kapanmamıştır.
        let a: f32 = f.ag.sira.chunks_exact(3)
            .map(|u| [0, 1, 2].map(|i| &f.ag.koseler[u[i] as usize]))
            .filter(|u| u.iter().all(|k| k.yon[2] == 1.0))
            .map(|u| {
                let (p, q, s) = (u[0].yer, u[1].yer, u[2].yer);
                ((q[0] - p[0]) * (s[1] - p[1]) - (s[0] - p[0]) * (q[1] - p[1])).abs() / 2.0
            })
            .sum();
        let beklenen = std::f32::consts::PI * (cok * cok - az * az);
        assert!((a / beklenen - 1.0).abs() < 0.05, "{a} {beklenen}");
    }

    #[test]
    fn uygunsuz_gorsel_geri_cevrilir() {
        let kaydet = |g: RgbaImage| {
            let mut v = Vec::new();
            g.write_to(&mut Cursor::new(&mut v), image::ImageFormat::Png).unwrap();
            v
        };
        assert!(Foto::yeni(&kaydet(RgbaImage::from_pixel(300, 300, image::Rgba([9, 9, 9, 255])))).is_err());
        assert!(Foto::yeni(&kaydet(RgbaImage::new(300, 300))).is_err());
        assert!(Foto::yeni(b"bozuk").is_err());
    }
}
