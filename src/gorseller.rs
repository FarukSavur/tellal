//! Sözlere göre görselleri seçer, Pixabay'den indirir, sahneye hazırlar.

use crate::anahtar::Anahtarlar;
use crate::cizim::{foto::Foto, nesne};
use crate::modeller;
use crate::pixabay::{Gorsel as Bulunan, Pixabay};
use crate::sahne::gorsel::{Gorsel, Kaynak};
use crate::soz::{self, Kelime};
use crate::yonetmen::{self, Secim};
use crate::sozluk;
use anyhow::Result;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Bir videodaki farklı fotoğraf sayısı; ekran kartı belleğini sınırlar.
const EN_COK: usize = 40;
/// Pixabay aramaların 24 saat saklanmasını ister.
const TAZE: Duration = Duration::from_secs(24 * 3600);
const DENEME: usize = 6;

#[derive(Default)]
pub struct Hazir {
    pub gorseller: Vec<Gorsel>,
    pub fotolar: Vec<Foto>,
    /// Kullanıcıya iletilecek aksaklık.
    pub uyari: Option<String>,
}

fn oku<T: serde::de::DeserializeOwned>(y: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(y).ok()?).ok()
}

fn yaz(y: &Path, veri: &[u8]) {
    // Önbellek yazılamazsa iş yine sürer.
    let _ = y.parent().map(std::fs::create_dir_all);
    let g = y.with_extension("yarim");
    if std::fs::write(&g, veri).is_ok() {
        let _ = std::fs::rename(g, y);
    }
}

/// Aynı sözler Claude'a bir kez sorulur.
fn claude_sec(anahtar: &str, k: &[Kelime], kok: &Path) -> Result<Vec<Secim>> {
    let metin: String = k.iter().map(|k| format!("{} {}\n", k.satir, k.metin)).collect();
    let y = kok.join(format!("secim-{}.json", modeller::ozet(metin.as_bytes())));
    if let Some(s) = oku(&y) {
        return Ok(s);
    }
    let s = yonetmen::sec(anahtar, k)?;
    yaz(&y, &serde_json::to_vec(&s)?);
    Ok(s)
}

fn ara(p: &Pixabay, sorgu: &str, tur: &str, kok: &Path) -> Result<Vec<Bulunan>> {
    let y = kok.join(format!("ara-{}.json", modeller::ozet(format!("{sorgu}|{tur}").as_bytes())));
    let yas = std::fs::metadata(&y).and_then(|m| m.modified()).ok().and_then(|z| SystemTime::now().duration_since(z).ok());
    if yas.is_some_and(|y| y < TAZE)
        && let Some(s) = oku(&y)
    {
        return Ok(s);
    }
    let s = p.ara(sorgu, &[("image_type", tur), ("colors", "transparent"), ("per_page", "30")])?;
    yaz(&y, &serde_json::to_vec(&s)?);
    Ok(s)
}

/// Etiketleri aranan nesneyi anan görseller; her video tohumuna göre başkasından başlar.
fn sirala(mut b: Vec<Bulunan>, sorgu: &str, tohum: u64) -> Vec<Bulunan> {
    let sozler: Vec<String> = sorgu.to_lowercase().split_whitespace().map(|s| s.trim_end_matches('s').to_string()).collect();
    b.retain(|b| {
        let e = b.tags.to_lowercase();
        sozler.iter().all(|s| e.contains(s))
    });
    let ilk = b.len().min(5);
    if ilk > 0 {
        b[..ilk].rotate_left((tohum % ilk as u64) as usize);
    }
    b
}

fn indir(p: &Pixabay, b: &Bulunan, kok: &Path) -> Result<Vec<u8>> {
    let y = kok.join(format!("{}.gorsel", b.id));
    if let Ok(v) = std::fs::read(&y) {
        return Ok(v);
    }
    let v = p.indir(&b.buyuk)?;
    yaz(&y, &v);
    Ok(v)
}

/// Önce fotoğraf, sonra çizim; önce tam ad, sonra genel ad denenir.
fn foto_bul(p: &Pixabay, s: &Secim, kok: &Path, tohum: u64) -> Result<Option<Foto>> {
    for (sorgu, tur) in [(&s.arama, "photo"), (&s.yedek, "photo"), (&s.arama, "all"), (&s.yedek, "all")] {
        if sorgu.trim().is_empty() {
            continue;
        }
        for b in sirala(ara(p, sorgu, tur, kok)?, sorgu, tohum).iter().take(DENEME) {
            if let Ok(f) = indir(p, b, kok).and_then(|v| Foto::yeni(&v)) {
                return Ok(Some(f));
            }
        }
    }
    Ok(None)
}

pub fn hazirla(sozler: &str, a: &Anahtarlar, kok: &Path, tohum: u64, ilerleme: &(dyn Fn(f32) + Sync)) -> Hazir {
    let k = soz::coz(sozler);
    let mut h = Hazir::default();
    ilerleme(0.0);
    let secimler = match &a.claude {
        Some(c) if !k.is_empty() => claude_sec(c, &k, kok).unwrap_or_else(|e| {
            h.uyari = Some(e.to_string());
            sozluk::sec(&k)
        }),
        _ => sozluk::sec(&k),
    };
    ilerleme(0.3);
    let mut farkli: Vec<&Secim> = Vec::new();
    for s in &secimler {
        if farkli.len() < EN_COK && farkli.iter().all(|f| f.arama != s.arama) {
            farkli.push(s);
        }
    }
    let mut bulunan: Vec<Option<Foto>> = farkli.iter().map(|_| None).collect();
    if let Some(p) = a.pixabay.as_ref().and_then(|p| Pixabay::yeni(p).ok()) {
        let hata = Mutex::new(None);
        let biten = Mutex::new(0usize);
        let isler = Mutex::new(farkli.iter().zip(&mut bulunan));
        std::thread::scope(|k| {
            for _ in 0..4 {
                k.spawn(|| {
                    loop {
                        let Some((s, yer)) = isler.lock().unwrap().next() else { return };
                        // Anahtar ya da ağ sorunluysa kalanları denemenin yararı yoktur.
                        if hata.lock().unwrap().is_some() {
                            return;
                        }
                        match foto_bul(&p, s, kok, tohum) {
                            Ok(f) => *yer = f,
                            Err(e) => *hata.lock().unwrap() = Some(e.to_string()),
                        }
                        let mut b = biten.lock().unwrap();
                        *b += 1;
                        ilerleme(0.3 + 0.7 * *b as f32 / farkli.len() as f32);
                    }
                });
            }
        });
        h.uyari = h.uyari.take().or(hata.into_inner().unwrap());
    }
    let mut kaynaklar = Vec::new();
    for (s, f) in farkli.iter().zip(bulunan) {
        let k = match f {
            Some(f) => {
                h.fotolar.push(f);
                let f = h.fotolar.last().unwrap();
                Some((Kaynak::Foto(h.fotolar.len() as u16 - 1), f.boyut))
            }
            None => sozluk::siluet(&s.arama)
                .or_else(|| sozluk::siluet(&s.yedek))
                .and_then(nesne::no)
                .map(|n| (Kaynak::Siluet(n), nesne::boyut(n))),
        };
        kaynaklar.push((&s.arama, k));
    }
    h.gorseller = secimler
        .iter()
        .filter_map(|s| {
            let k = kaynaklar.iter().find(|k| *k.0 == s.arama).and_then(|k| k.1);
            (k.is_some() || s.siren).then_some(Gorsel { kelime: s.kelime, kaynak: k, hareket: s.hareket, siren: s.siren })
        })
        .collect();
    ilerleme(1.0);
    h
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn anahtarsiz_siluet_kullanilir() {
        let g = tempfile::tempdir().unwrap();
        let h = hazirla("Polis geldi kapıya\nyürüdüm gittim", &Anahtarlar::default(), g.path(), 1, &|_| ());
        assert_eq!(h.gorseller.iter().map(|g| (g.kelime, g.siren)).collect::<Vec<_>>(), [(0, true), (2, false)]);
        assert!(h.fotolar.is_empty() && h.uyari.is_none());
        assert!(matches!(h.gorseller[0].kaynak, Some((Kaynak::Siluet(_), _))));
    }

    #[test]
    fn etiketi_uymayan_elenir() {
        let b = |id, tags: &str| Bulunan { id, tur: "photo".into(), tags: tags.into(), adres: String::new(), buyuk: String::new() };
        let l = vec![b(1, "flower, red"), b(2, "Police, Car"), b(3, "car, police, usa"), b(4, "car")];
        let n = |t| sirala(l.clone(), "police cars", t).iter().map(|b| b.id).collect::<Vec<_>>();
        assert_eq!((n(0), n(1)), (vec![2, 3], vec![3, 2]));
    }
}
