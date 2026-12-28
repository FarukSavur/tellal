//! Zeminde ağır ağır oynayan bulanık görüntü.

use crate::surec;
use anyhow::{Context, Result, ensure};
use std::path::Path;
use std::process::Stdio;

pub const EN: u32 = 192;
pub const BOY: u32 = 108;
/// Bir filmin kare sayısı ve saniyedeki karesi; aradaki anlar gölgelendiricide karışır.
pub const KARE: u32 = 48;
pub const HIZ: f32 = 8.0;
/// Doku dizisinin her kartta bulunan 256 katmanına sığan film sayısı.
pub const EN_COK: usize = 5;

/// `KARE` adet RGBA kare, art arda.
#[derive(Debug, Clone)]
pub struct Film(pub Vec<u8>);

impl Film {
    pub fn oku(yol: &Path) -> Result<Self> {
        let suzgec = format!(
            "fps={HIZ},scale={EN}:{BOY}:force_original_aspect_ratio=increase,crop={EN}:{BOY},gblur=sigma=2.6"
        );
        let c = surec::komut("ffmpeg")
            .args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-t", "8", "-i"])
            .arg(yol)
            .args(["-an", "-vf", &suzgec, "-frames:v", &KARE.to_string(), "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
            .stderr(Stdio::null())
            .output()
            .context("ffmpeg çalışmadı")?;
        Self::kur(c.stdout)
    }

    /// Kısa film ileri geri oynatılarak uzatılır.
    fn kur(mut v: Vec<u8>) -> Result<Self> {
        let boy = (EN * BOY * 4) as usize;
        let adet = v.len() / boy;
        ensure!(adet >= 8, "Film okunamadı.");
        v.truncate(adet * boy);
        for i in adet..KARE as usize {
            let k = i % (2 * adet - 2);
            let k = if k < adet { k } else { 2 * adet - 2 - k };
            v.extend_from_within(k * boy..(k + 1) * boy);
        }
        Ok(Self(v))
    }
}

/// `t` anında filmin ileri geri oynayan karesi.
pub fn konum(t: f32) -> f32 {
    let son = (KARE - 1) as f32;
    let k = (t.max(0.0) * HIZ) % (2.0 * son);
    if k > son { 2.0 * son - k } else { k }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn film_uzar_ve_ileri_geri_oynar() {
        let boy = (EN * BOY * 4) as usize;
        let f = Film::kur((0..10u8).flat_map(|i| vec![i; boy]).collect()).unwrap();
        let k: Vec<u8> = f.0.chunks(boy).map(|k| k[0]).collect();
        assert_eq!(k.len(), KARE as usize);
        assert!(k.windows(2).all(|w| w[0].abs_diff(w[1]) == 1), "{k:?}");
        assert!(Film::kur(vec![0; boy * 3]).is_err());
        assert!((0..400).all(|i| (0.0..=(KARE - 1) as f32).contains(&konum(i as f32 * 0.1))));
    }
}
