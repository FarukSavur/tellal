//! Hizalamayı Whisper'ın ayrıca duyduklarıyla sınama.

use crate::hizala::{self, KARE, Olasilik};
use crate::proje::Zamanli;
use crate::{ayir, modeller, soz, surec};
use anyhow::{Context, Result, bail};
use std::path::Path;

/// Bundan çok ayrılan kelime yeniden hizalanır (sn).
const FARK: f32 = 0.5;

/// Whisper'ın duyduğu kelimeler ve anları. Araç kurulu değilse `None`.
pub fn dinle(vokal: &[f32], klasor: &Path) -> Result<Option<Vec<(String, f32)>>> {
    let Some((program, model)) = modeller::whisper() else {
        return Ok(None);
    };
    let (girdi, cikti) = {
        // Aynı şarkıda iki iş birden yürüyebilir.
        let ad = format!("w{}", std::process::id());
        (klasor.join(format!("{ad}.wav")), klasor.join(ad))
    };
    ayir::wav(&girdi, vokal, hizala::HZ, 1)?;
    let c = surec::komut(program)
        .arg("-m")
        .arg(model)
        .args(["-l", "tr", "-ojf", "-np", "-nf", "-mc", "0", "-f"])
        .arg(&girdi)
        .arg("-of")
        .arg(&cikti)
        .output()
        .context("Whisper çalışmadı")?;
    let _ = std::fs::remove_file(&girdi);
    if !c.status.success() {
        bail!("Whisper durdu: {}", String::from_utf8_lossy(&c.stderr));
    }
    let json = cikti.with_extension("json");
    let metin = String::from_utf8_lossy(&std::fs::read(&json)?).into_owned();
    let _ = std::fs::remove_file(json);
    coz(&metin).map(Some)
}

fn coz(json: &str) -> Result<Vec<(String, f32)>> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    let mut kelimeler: Vec<(String, f32)> = Vec::new();
    for p in v["transcription"].as_array().into_iter().flatten() {
        let mut yeni = true;
        for t in p["tokens"].as_array().into_iter().flatten() {
            let m = t["text"].as_str().unwrap_or_default();
            if m.starts_with("[_") {
                continue;
            }
            let an = t["offsets"]["from"].as_f64().unwrap_or(0.0) as f32 / 1000.0;
            if yeni || m.starts_with(' ') {
                kelimeler.push((m.to_string(), an));
                yeni = false;
            } else if let Some(k) = kelimeler.last_mut() {
                k.0.push_str(m);
            }
        }
    }
    kelimeler.iter_mut().for_each(|k| k.0 = soz::sade(&k.0));
    kelimeler.retain(|k| !k.0.is_empty());
    Ok(kelimeler)
}

/// Her sözün Whisper'daki karşılığının anı. Sıra korunur; benzemeyen eşleşmez.
pub fn esle(sozler: &[(String, f32)], duyulan: &[(String, f32)]) -> Vec<Option<f32>> {
    let (n, m) = (sozler.len(), duyulan.len());
    let gen_ = m + 1;
    let mut p = vec![0.0f32; (n + 1) * gen_];
    let puan = |i: usize, j: usize| {
        let b = soz::benzerlik(&sozler[i].0, &duyulan[j].0);
        if b < 0.6 {
            return -1.0;
        }
        b - ((sozler[i].1 - duyulan[j].1).abs() * 0.03).min(0.55)
    };
    for i in 1..=n {
        for j in 1..=m {
            p[i * gen_ + j] = (p[(i - 1) * gen_ + j - 1] + puan(i - 1, j - 1))
                .max(p[(i - 1) * gen_ + j])
                .max(p[i * gen_ + j - 1]);
        }
    }
    let mut es = vec![None; n];
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        let b = p[i * gen_ + j];
        if b == p[(i - 1) * gen_ + j] {
            i -= 1;
        } else if b == p[i * gen_ + j - 1] {
            j -= 1;
        } else {
            (i, j) = (i - 1, j - 1);
            es[i] = Some(duyulan[j].1);
        }
    }
    es
}

/// Whisper'la ayrışan kelimeleri yeniden hizalar, kuşkulu kalanları işaretler.
pub fn duzelt(z: &mut [Zamanli], duyulan: &[(String, f32)], olasilik: &[Olasilik]) {
    let sade: Vec<String> = z.iter().map(|k| soz::sade(&k.metin)).collect();
    let cift: Vec<_> = sade.iter().cloned().zip(z.iter().map(|k| k.bas)).collect();
    let es = esle(&cift, duyulan);
    let ayrik = |k: &Zamanli, e: Option<f32>| e.is_some_and(|e| (k.bas - e).abs() > FARK);
    if z.iter().zip(&es).any(|(k, e)| ayrik(k, *e)) {
        let yeni = hizala::yerlestir(olasilik, &sade, &es);
        let degisti = |i: usize, z: &[Zamanli]| {
            yeni[i].is_some_and(|(b, ..)| (b as f32 * KARE - z[i].bas).abs() > 0.1)
        };
        // Yeri değişen komşu kelimeler birlikte kabul ya da reddedilir: tek kelime
        // eski yerinde kalsaydı ardından gelenlerin hepsi ona yığılırdı.
        let mut i = 0;
        while i < z.len() {
            if !degisti(i, z) {
                i += 1;
                continue;
            }
            let bit = (i..z.len()).find(|&j| !degisti(j, z)).unwrap_or(z.len());
            let eski: f32 = z[i..bit].iter().map(|k| k.guven).sum();
            let yeni_guven: f32 = yeni[i..bit].iter().flatten().map(|y| y.2).sum();
            // Yeni yer sese de uyuyorsa kabul edilir.
            if yeni_guven >= eski * 0.5 {
                for (k, y) in z[i..bit].iter_mut().zip(&yeni[i..bit]) {
                    let Some((b, s, g)) = *y else { continue };
                    (k.bas, k.son, k.guven) = (b as f32 * KARE, s as f32 * KARE, g);
                }
            }
            i = bit;
        }
    }
    for (k, e) in z.iter_mut().zip(&es) {
        k.kuskulu = match e {
            Some(_) => ayrik(k, *e),
            None => k.guven < 0.15,
        };
    }
    // Tanığı olmayan kelime iki kuşkulunun arasındaysa onlar kadar kuşkuludur.
    for i in 1..z.len().saturating_sub(1) {
        if es[i].is_none() && z[i].guven < 0.5 && z[i - 1].kuskulu && z[i + 1].kuskulu {
            z[i].kuskulu = true;
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::hizala::testler::{dizi, yapay};

    fn z(metin: &str, bas: f32, guven: f32) -> Zamanli {
        Zamanli { metin: metin.into(), bas, son: bas + 0.2, guven, ..Default::default() }
    }

    fn d(k: &[(&str, f32)]) -> Vec<(String, f32)> {
        k.iter().map(|(a, b)| (a.to_string(), *b)).collect()
    }

    #[test]
    fn whisper_ciktisi_kelimelere_ayrilir() {
        let j = r#"{"transcription":[{"tokens":[{"text":"[_BEG_]","offsets":{"from":0}},
            {"text":" Ö","offsets":{"from":1000}},{"text":"lmek","offsets":{"from":1100}},
            {"text":" var,","offsets":{"from":1500}}]}]}"#;
        assert_eq!(coz(j).unwrap(), d(&[("ölmek", 1.0), ("var", 1.5)]));
    }

    #[test]
    fn eslesme_sirayi_ve_yakini_gozetir() {
        let s = d(&[("her", 1.0), ("kuşun", 1.5), ("her", 11.0), ("kurşun", 11.5)]);
        let w = d(&[("bak", 9.0), ("her", 11.1), ("kurşun", 11.6)]);
        assert_eq!(esle(&s, &w), [None, None, Some(11.1), Some(11.6)]);
    }

    #[test]
    fn tasinan_bolum_bolunmez() {
        // İlk hizalama nakaratı 6. saniyeye koymuş; doğrusu 0,2. saniyede ama ortadaki kelime orada zayıf.
        let mut ilk = dizi(10, "yok");
        ilk.extend(dizi(40, "bak").into_iter().take(1));
        ilk.extend(dizi(70, "sor"));
        let o = yapay(500, &[ilk, dizi(300, "yok"), dizi(330, "bak"), dizi(360, "sor")].concat());
        let mut a = [z("yok", 6.0, 0.9), z("bak", 6.6, 0.9), z("sor", 7.2, 0.9)];
        duzelt(&mut a, &d(&[("yok", 0.2), ("bak", 0.8), ("sor", 1.4)]), &o);
        let once: Vec<f32> = a.iter().map(|k| k.bas).collect();
        assert!(once.windows(2).all(|w| w[0] < w[1]), "{once:?}");
        assert!(once.iter().all(|b| *b < 2.0) || a.iter().all(|k| k.kuskulu), "{once:?}");
    }

    #[test]
    fn ayrisan_kelime_duzelir_ya_da_isaretlenir() {
        // Ses 0,2. ve 6. saniyede "yok" diyor; hizalama ilkini seçmiş, Whisper ikincisini duymuş.
        let o = yapay(400, &[dizi(10, "yok"), dizi(300, "yok")].concat());
        let mut a = [z("yok", 0.2, 0.9)];
        duzelt(&mut a, &d(&[("yok", 6.0)]), &o);
        assert!((a[0].bas - 6.0).abs() < 0.05 && !a[0].kuskulu);
        // Whisper'ın dediği yerde ses yok: eski yer kalır, işaretlenir.
        let o = yapay(400, &dizi(10, "yok"));
        let mut a = [z("yok", 0.2, 0.9)];
        duzelt(&mut a, &d(&[("yok", 6.0)]), &o);
        assert!(a[0].bas == 0.2 && a[0].kuskulu);
        // Tanık yoksa yalnız güvene bakılır.
        let mut a = [z("yok", 0.2, 0.05), z("var", 1.0, 0.8)];
        duzelt(&mut a, &[], &o);
        assert!(a[0].kuskulu && !a[1].kuskulu);
        let mut a = [z("yok", 0.2, 0.05), z("var", 1.0, 0.4), z("yok", 2.0, 0.05), z("var", 3.0, 0.4)];
        duzelt(&mut a, &[], &o);
        assert!(a[1].kuskulu && !a[3].kuskulu);
    }
}
