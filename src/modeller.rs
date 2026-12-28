//! Model ve araçların yerleri, hizalama modelinin indirilmesi.

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const ADRES: &str = "https://huggingface.co/parseh/aligner-tr/resolve/main/model.int8.onnx";
const OZET: &str = "6ba1e92e5bdeb2d9b4c23d555728f18313c89fe630bf9c55f9d0e09a62c87c74";
const BOY: u64 = 356_292_447;

fn ev() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

pub fn veri() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map_or_else(|| ev().join(".local/share"), PathBuf::from)
}

pub fn onbellek() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map_or_else(|| ev().join(".cache"), PathBuf::from)
        .join("tellal")
}

pub fn ozet(veri: &[u8]) -> String {
    Sha256::digest(veri).iter().map(|b| format!("{b:02x}")).collect()
}

/// Hizalama modelinin yolu; yoksa indirir ve denetler.
pub fn hizalama(ilerleme: &dyn Fn(f32)) -> Result<PathBuf> {
    let yol = veri().join("tellal/modeller/parseh-tr.int8.onnx");
    if yol.metadata().is_ok_and(|m| m.len() == BOY) {
        return Ok(yol);
    }
    std::fs::create_dir_all(yol.parent().context("klasör yok")?)?;
    indir(ADRES, &yol, BOY, OZET, ilerleme)?;
    Ok(yol)
}

fn indir(adres: &str, hedef: &Path, boy: u64, beklenen: &str, ilerleme: &dyn Fn(f32)) -> Result<()> {
    let yarim = hedef.with_extension("yarim");
    let sonuc = (|| {
        let istemci = reqwest::blocking::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(None)
            .build()?;
        let mut yanit = istemci
            .get(adres)
            .send()
            .and_then(|y| y.error_for_status())
            .context("Model indirilemedi. İnternet bağlantını denetle.")?;
        let mut dosya = std::fs::File::create(&yarim)?;
        let (mut ozet, mut alinan, mut tampon) = (Sha256::new(), 0u64, vec![0; 1 << 20]);
        loop {
            let n = yanit.read(&mut tampon).context("Model indirilirken bağlantı koptu.")?;
            if n == 0 {
                break;
            }
            dosya.write_all(&tampon[..n])?;
            ozet.update(&tampon[..n]);
            alinan += n as u64;
            ilerleme(alinan as f32 / boy as f32);
        }
        let bulunan: String = ozet.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if alinan != boy || bulunan != beklenen {
            bail!("İnen model beklenenle aynı değil, silindi.");
        }
        dosya.sync_all()?;
        std::fs::rename(&yarim, hedef)?;
        Ok(())
    })();
    if sonuc.is_err() {
        let _ = std::fs::remove_file(&yarim);
    }
    sonuc
}

/// Sağlama için Whisper programı ve modeli; biri yoksa `None`.
pub fn whisper() -> Option<(PathBuf, PathBuf)> {
    let program = veri().join("tellal/araclar/whisper-cli");
    let ad = "modeller/whisper-large-v3-turbo-q5_0.bin";
    let model = ["tellal", "yaver"]
        .into_iter()
        .map(|u| veri().join(u).join(ad))
        .find(|y| y.is_file())?;
    program.is_file().then_some((program, model))
}
