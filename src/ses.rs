//! Ses dosyasını okuma ve vuruş bulma.

use crate::surec;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Stdio;

/// Dosyayı ffmpeg ile çözer; örnekler kanal sırasıyla iç içedir.
pub fn oku(yol: &Path, hz: u32, kanal: u16) -> Result<Vec<f32>> {
    let c = surec::komut("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(yol)
        .args(["-vn", "-f", "f32le", "-ac", &kanal.to_string()])
        .args(["-ar", &hz.to_string(), "-"])
        .stderr(Stdio::piped())
        .output()
        .context("ffmpeg çalışmadı")?;
    let ornekler: Vec<f32> = c
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    if !c.status.success() || ornekler.is_empty() {
        bail!("Bu dosyada okunabilir ses yok.");
    }
    Ok(ornekler)
}

/// Şarkının adı ve sanatçısı: önce dosyadaki etiketten, yoksa "Sanatçı - Ad.mp3" adından.
pub fn baslik(yol: &Path) -> crate::sahne::Baslik {
    let c = surec::komut("ffprobe")
        .args(["-v", "error", "-of", "json", "-show_entries", "format_tags=title,artist"])
        .arg(yol)
        .output();
    let v: serde_json::Value =
        c.ok().and_then(|c| serde_json::from_slice(&c.stdout).ok()).unwrap_or_default();
    let etiket = |ad: &str| {
        let e = v["format"]["tags"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(ad))?;
        Some(e.1.as_str()?.trim().to_string()).filter(|e| !e.is_empty())
    };
    let dosya = yol.file_stem().unwrap_or_default().to_string_lossy().replace('_', " ");
    let (sanatci, ad) = ayikla(&etiket("title").unwrap_or(dosya));
    crate::sahne::Baslik { ad, sanatci: sanatci.or_else(|| etiket("artist")).unwrap_or_default() }
}

/// "Sanatçı - Ad (Official Video)" yazısını sanatçı ve ada ayırır.
fn ayikla(yazi: &str) -> (Option<String>, String) {
    let mut ad = yazi.trim();
    // Sondaki ayraçlı ekler şarkının adı değildir.
    while let Some(b) = ad.ends_with([')', ']']).then(|| ad.rfind(['(', '['])).flatten() {
        if ad[..b].trim().is_empty() {
            break;
        }
        ad = ad[..b].trim_end();
    }
    match ad.split_once(" - ") {
        Some((s, a)) if !s.trim().is_empty() && !a.trim().is_empty() => {
            (Some(s.trim().into()), a.trim().into())
        }
        _ => (None, ad.into()),
    }
}

/// Dosyanın süresi (sn).
pub fn sure(yol: &Path) -> Option<f32> {
    let c = surec::komut("ffprobe")
        .args(["-v", "error", "-of", "csv=p=0", "-show_entries", "format=duration"])
        .arg(yol)
        .output()
        .ok()?;
    String::from_utf8_lossy(&c.stdout).trim().parse().ok()
}

/// Şarkının yanında aynı adlı `.txt` ya da dosyanın içinde söz etiketi varsa sözler.
pub fn hazir_sozler(yol: &Path) -> Option<String> {
    let metin = std::fs::read(yol.with_extension("txt")).ok().map(|v| crate::soz::yazi(&v)).or_else(|| {
        let c = surec::komut("ffprobe")
            .args(["-v", "error", "-of", "json", "-show_entries", "format_tags"])
            .arg(yol)
            .output()
            .ok()?;
        let v: serde_json::Value = serde_json::from_slice(&c.stdout).ok()?;
        let e = v["format"]["tags"].as_object()?;
        let (_, m) = e.iter().find(|(k, _)| k.to_lowercase().starts_with("lyrics"))?;
        Some(m.as_str()?.replace('\r', "\n"))
    })?;
    Some(metin.trim().to_string()).filter(|m| !m.is_empty())
}

/// Davul kaydındaki vuruşlar: an (sn) ve güç (0-1).
pub fn vuruslar(ses: &[f32], hz: u32) -> Vec<(f32, f32)> {
    const ADIM: f32 = 0.01;
    let n = (hz as f32 * ADIM) as usize;
    let enerji: Vec<f32> = ses
        .chunks(n)
        .map(|p| (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt())
        .collect();
    let artis: Vec<f32> = (0..enerji.len())
        .map(|i| {
            let once = enerji[i.saturating_sub(3)..i].iter().copied().fold(0.0, f32::max);
            (enerji[i] - once).max(0.0)
        })
        .collect();
    let mut sirali: Vec<f32> = artis.iter().copied().filter(|x| *x > 0.0).collect();
    if sirali.is_empty() {
        return Vec::new();
    }
    sirali.sort_by(f32::total_cmp);
    let tepe = sirali[(sirali.len() - 1) * 98 / 100].max(1e-6);
    let mut bulunan: Vec<(f32, f32)> = Vec::new();
    for (i, &a) in artis.iter().enumerate() {
        let cevre = &artis[i.saturating_sub(5)..(i + 6).min(artis.len())];
        if a < tepe * 0.3 || a < 0.01 || cevre.iter().any(|x| *x > a) {
            continue;
        }
        let t = i as f32 * ADIM;
        if bulunan.last().is_none_or(|(s, _)| t - s >= 0.12) {
            bulunan.push((t, (a / tepe).min(1.0)));
        }
    }
    bulunan
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn baslik_dosya_adindan() {
        let b = baslik(Path::new("/yok/Musab_Can - Zeytin Dalı.mp3"));
        assert_eq!((b.ad.as_str(), b.sanatci.as_str()), ("Zeytin Dalı", "Musab Can"));
        assert_eq!(baslik(Path::new("/yok/deneme.mp3")).ad, "deneme");
        assert_eq!(ayikla("A B - C (2018) [Official Video]"), (Some("A B".into()), "C".into()));
        assert_eq!(ayikla("(Giriş)"), (None, "(Giriş)".into()));
    }

    #[test]
    fn tiklar_bulunur() {
        let hz = 8000;
        let mut ses = vec![0.0; hz * 4];
        for v in 1..8 {
            for i in 0..400 {
                ses[v * hz / 2 + i] = (i as f32 * 0.7).sin() * (-(i as f32) / 100.0).exp();
            }
        }
        let v = vuruslar(&ses, hz as u32);
        assert_eq!(v.len(), 7, "{v:?}");
        for (i, (t, _)) in v.iter().enumerate() {
            assert!((t - (i + 1) as f32 * 0.5).abs() < 0.03, "{v:?}");
        }
        assert!(vuruslar(&vec![0.0; 8000], 8000).is_empty());
    }

    #[test]
    fn sessiz_olmayan_dosya_degilse_hata() {
        let k = tempfile::tempdir().unwrap();
        let y = k.path().join("a.mp3");
        std::fs::write(&y, "ses değil").unwrap();
        assert!(oku(&y, 16000, 1).is_err());
    }
}
