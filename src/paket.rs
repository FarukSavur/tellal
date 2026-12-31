//! Paylaşım paketi: Instagram'a yüklenecek video, kapak resmi ve açıklama tek klasörde.

use crate::dil::metin;
use crate::sahne::{Baslik, Marka};
use crate::{soz, surec};
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Instagram bir gönderide bundan çok etiketi saymaz.
const ETIKET: usize = 5;
/// Reels için uygun en uzun süre (sn).
pub const EN_UZUN: f32 = 90.0;

/// Yazıdan etiket: boşluk ve noktalama gider, harfler küçülür.
fn etiket(s: &str) -> Option<String> {
    let k: String = soz::kucult(s).chars().filter(|h| h.is_alphanumeric()).collect();
    (!k.is_empty()).then(|| format!("#{k}"))
}

/// Gönderi açıklaması. Şarkının sözleri konmaz.
pub fn aciklama(b: &Baslik, m: &Marka) -> String {
    let mut etiketler: Vec<String> = Vec::new();
    let sabit = if m.etiketler.trim().is_empty() { metin().sabit_etiketler } else { &m.etiketler };
    let hepsi = [&b.sanatci, &b.ad].into_iter().filter_map(|s| etiket(s)).chain(sabit.split([' ', ',', '#']).filter_map(etiket));
    for e in hepsi {
        if etiketler.len() < ETIKET && !etiketler.contains(&e) {
            etiketler.push(e);
        }
    }
    let ad = [&b.ad, &b.sanatci].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
    let hesap = if m.hesap.trim().is_empty() { String::new() } else { m.yazi() };
    [ad, metin().aciklama.to_string(), hesap, etiketler.join(" ")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n") + "\n"
}

/// Boş bir paket klasörü açar; aynı adlısı varsa numara ekler.
fn klasor_ac(video: &Path) -> Result<PathBuf> {
    let ad = format!("{} {}", video.file_stem().unwrap_or_default().to_string_lossy(), metin().paket_eki);
    let ust = video.parent().context("Videonun klasörü bulunamadı.")?;
    for n in 1..1000 {
        let y = ust.join(if n == 1 { ad.clone() } else { format!("{ad} {n}") });
        match std::fs::create_dir(&y) {
            Ok(()) => return Ok(y),
            Err(h) if h.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(h) => return Err(h).context("Paylaşım klasörü açılamadı."),
        }
    }
    anyhow::bail!("Paylaşım klasörü açılamadı.")
}

/// Paketi hazırlar, içindeki videonun yerini verir. `tasi` ise video eski yerinde kalmaz.
pub fn yap(video: &Path, kapak_ani: f32, b: &Baslik, m: &Marka, tasi: bool) -> Result<PathBuf> {
    let k = klasor_ac(video)?;
    let yeni = k.join("reels.mp4");
    let sonuc = (|| {
        let c = surec::komut("ffmpeg")
            .args(["-v", "error", "-y", "-ss", &format!("{kapak_ani:.3}"), "-i"])
            .arg(video)
            .args(["-frames:v", "1", "-vf", "scale=1080:-2", "-q:v", "2"])
            .arg(k.join(metin().kapak_dosyasi))
            .stdin(Stdio::null())
            .status()?;
        ensure!(c.success(), "Kapak resmi çıkarılamadı.");
        std::fs::write(k.join(metin().aciklama_dosyasi), aciklama(b, m))?;
        if tasi {
            std::fs::rename(video, &yeni)?;
        } else {
            std::fs::copy(video, &yeni)?;
        }
        Ok(yeni)
    })();
    if sonuc.is_err() {
        // Yarım paket kalmasın; video taşınmadıysa yerindedir.
        let _ = std::fs::remove_dir_all(&k);
    }
    sonuc
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn aciklama_ve_etiketler() {
        let b = Baslik { ad: "Yol Uzar".into(), sanatci: "Ada İnce".into() };
        let m = Marka { hesap: "ornek".into(), etiketler: "#rap müzik, #rap #dört #beş #altı".into(), ..Default::default() };
        let a = aciklama(&b, &m);
        assert!(a.starts_with("Yol Uzar, Ada İnce\n\n") && a.contains("\n@ornek\n"));
        assert!(a.ends_with("#adaince #yoluzar #rap #müzik #dört\n"));
        let a = aciklama(&Baslik::default(), &Marka::default());
        assert!(!a.contains('@') && !a.starts_with('\n') && a.contains('#'));
    }

    #[test]
    fn paket_tek_klasorde_toplanir() {
        let g = tempfile::tempdir().unwrap();
        let v = g.path().join("Şarkı.mp4");
        let c = surec::komut("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=s=90x160:d=1", "-pix_fmt", "yuv420p"])
            .arg(&v)
            .status()
            .unwrap();
        assert!(c.success());
        let (b, m) = (Baslik::default(), Marka::default());
        let ilk = yap(&v, 0.5, &b, &m, false).unwrap();
        assert!(v.exists());
        let iki = yap(&v, 0.5, &b, &m, true).unwrap();
        assert!(!v.exists() && ilk.parent() != iki.parent());
        for p in [ilk, iki] {
            assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 3);
        }
        // Olmayan videodan yarım klasör kalmaz.
        assert!(yap(&v, 0.5, &b, &m, true).is_err());
        assert_eq!(std::fs::read_dir(g.path()).unwrap().count(), 2);
    }
}
