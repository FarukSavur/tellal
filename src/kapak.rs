//! Videonun renkleri: şarkı dosyasındaki kapak resmine, resim yoksa müziğin havasına uyan paletler.

use crate::sahne::palet_renkleri;
use crate::surec;
use std::path::Path;
use std::process::Stdio;

const EN: usize = 32;
/// Bir videoda dönüşümlü kullanılan palet sayısı.
const ADET: usize = 4;

/// Dosyaya gömülü kapağın küçültülmüş hâli.
fn kapak(sarki: &Path) -> Option<Vec<[f32; 3]>> {
    let c = surec::komut("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(sarki)
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf", &format!("scale={EN}:{EN}:flags=area"), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    (c.stdout.len() == EN * EN * 3).then(|| c.stdout.chunks_exact(3).map(|p| [p[0], p[1], p[2]].map(|b| f32::from(b) / 255.0)).collect())
}

fn doygunluk(p: [f32; 3]) -> f32 {
    p.iter().fold(0.0f32, |a, b| a.max(*b)) - p.iter().fold(1.0f32, |a, b| a.min(*b))
}

/// Kapağın renklerine en yakın paletler, yakından uzağa.
fn yakinlar(noktalar: &[[f32; 3]]) -> Vec<usize> {
    let uzak = |a: [f32; 3], b: [f32; 3]| {
        // Parlaklık farkı renk farkından az önemlidir.
        let (ta, tb) = (a.iter().sum::<f32>() / 3.0, b.iter().sum::<f32>() / 3.0);
        (0..3).map(|i| ((a[i] - ta) - (b[i] - tb)).powi(2)).sum::<f32>().sqrt() * 1.6 + (ta - tb).abs() * 0.6
    };
    let mut l: Vec<(f32, usize)> = palet_renkleri()
        .into_iter()
        .enumerate()
        .map(|(i, renkler)| {
            let (mut toplam, mut agirlik) = (0.0, 0.0);
            for &n in noktalar {
                let w = 0.12 + doygunluk(n);
                // Duvar ekranın çoğudur; vurgular daha az sayılır.
                let en_az = renkler.iter().enumerate().map(|(k, r)| uzak(n, *r) + if k == 0 { 0.0 } else { 0.10 }).fold(f32::MAX, f32::min);
                toplam += w * en_az;
                agirlik += w;
            }
            (toplam / agirlik.max(1e-6), i)
        })
        .collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    l.into_iter().take(ADET).map(|x| x.1).collect()
}

/// Vuruşu sık ve sert şarkı koyu ve sıcak, sakin şarkı yumuşak renkler alır.
fn hava(vuruslar: &[(f32, f32)], sure: f32) -> Vec<usize> {
    let sert = vuruslar.iter().filter(|v| v.1 > 0.5).count() as f32 / sure.max(1.0);
    if sert > 1.2 { vec![0, 5, 6, 3] } else { vec![7, 4, 0, 8] }
}

pub fn paletler(sarki: &Path, vuruslar: &[(f32, f32)], sure: f32) -> Vec<usize> {
    kapak(sarki).map_or_else(|| hava(vuruslar, sure), |k| yakinlar(&k))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kapaga_uyan_palet_once_gelir() {
        assert_eq!(yakinlar(&[[0.77, 0.12, 0.18]; 9])[0], 6);
        assert_eq!(yakinlar(&[[0.18, 0.66, 0.42]; 9])[0], 2);
        let l = yakinlar(&[[0.1, 0.1, 0.1]; 9]);
        assert_eq!(l.len(), ADET);
        assert!(l.iter().enumerate().all(|(i, p)| !l[..i].contains(p)));
        assert_ne!(hava(&[(0.0, 1.0); 40], 20.0), hava(&[], 20.0));
        // Şarkı okunamazsa da palet vardır.
        assert_eq!(paletler(Path::new("/yok.mp3"), &[], 10.0).len(), 4);
    }
}
