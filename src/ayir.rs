//! Şarkıyı vokal ve davula ayırma.

use crate::{hizala, ses};
use crate::modeller;
use crate::proje::Adim;
use anyhow::{Context, Result, anyhow};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use stem_splitter_core::{ModelManifest, SplitOptions, SplitProgress, split_file};

pub struct Ayrik {
    /// 16 kHz tek kanal.
    pub vokal: Vec<f32>,
    /// 22,05 kHz tek kanal.
    pub davul: Vec<f32>,
}

pub const DAVUL_HZ: u32 = 22_050;

pub(crate) fn yaz(yol: &Path, o: &[f32]) -> Result<()> {
    let gecici = yol.with_extension(format!("{}.yarim", std::process::id()));
    std::fs::write(&gecici, bytemuck::cast_slice::<f32, u8>(o))?;
    Ok(std::fs::rename(gecici, yol)?)
}

pub(crate) fn yukle(yol: &Path) -> Option<Vec<f32>> {
    let v = std::fs::read(yol).ok()?;
    Some(v.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

/// Sonuç `klasor` içinde saklanır; ikinci kez hemen döner. Ayırma kitaplığının
/// ilerleme bildirimi süreç boyunca bir kez kurulabilir, bu yüzden ayrı süreçte çağrılır.
pub fn ayir(sarki: &Path, klasor: &Path, ilerleme: impl Fn(Adim, f32) + Clone + Send + 'static) -> Result<Ayrik> {
    let (v, d) = (klasor.join("vokal.f32"), klasor.join("davul.f32"));
    if let (Some(vokal), Some(davul)) = (yukle(&v), yukle(&d)) {
        return Ok(Ayrik { vokal, davul });
    }
    let gecici = klasor.join(format!("ayirma{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gecici);
    std::fs::create_dir_all(&gecici)?;
    let girdi = gecici.join("s.wav");
    wav_yaz(&girdi, &ses::oku(sarki, 44_100, 2)?)?;
    let bildir = ilerleme.clone();
    stem_splitter_core::set_split_progress_callback(move |p| {
        if let SplitProgress::Chunks { percent, .. } = p {
            bildir(Adim::Ayirma, percent / 100.0);
        }
    });
    stem_splitter_core::set_download_progress_callback(move |inen, tum| {
        ilerleme(if inen < tum { Adim::Model } else { Adim::Ayirma }, if inen < tum { inen as f32 / tum as f32 } else { 0.0 });
    });
    let bilgi = model_bilgisi(&modeller::veri().join("tellal/modeller/htdemucs.json"))?;
    let c = split_file(
        &girdi.to_string_lossy(),
        SplitOptions { 
            output_dir: gecici.to_string_lossy().into(),
            manifest_url_override: Some(sun(bilgi)?),
            ..Default::default()
        },
    )
    .map_err(|h| anyhow!("Vokal ayrılamadı: {h}"))?;
    let vokal = ses::oku(Path::new(&c.vocals_path), hizala::HZ, 1)?;
    let davul = ses::oku(Path::new(&c.drums_path), DAVUL_HZ, 1)?;
    yaz(&v, &vokal)?;
    yaz(&d, &davul)?;
    std::fs::remove_dir_all(gecici)?;
    Ok(Ayrik { vokal, davul })
}

/// Ayırma modelinin tanımı. Kitaplık bunu her şarkıda internetten ister; ilk inen
/// saklanır, böylece sonraki şarkılar bağlantısız da çalışır.
fn model_bilgisi(yer: &PathBuf) -> Result<Vec<u8>> {
    if let Some(v) = std::fs::read(yer).ok().filter(|v| serde_json::from_slice::<ModelManifest>(v).is_ok()) {
        return Ok(v);
    }
    let adres = stem_splitter_core::model::registry::resolve_manifest_url("htdemucs_ort_v1")
        .map_err(|h| anyhow!("{h}"))?;
    let v = reqwest::blocking::get(adres)
        .and_then(|y| y.error_for_status()?.bytes())
        .context("Ayırma modeli indirilemedi. İnternet bağlantını denetle.")?
        .to_vec();
    serde_json::from_slice::<ModelManifest>(&v).context("Ayırma modelinin tanımı bozuk.")?;
    std::fs::create_dir_all(yer.parent().context("klasör yok")?)?;
    std::fs::write(yer, &v)?;
    Ok(v)
}

/// Veriyi yalnız bu bilgisayardan erişilen bir adreste tek istek için sunar.
fn sun(veri: Vec<u8>) -> Result<String> {
    let d = TcpListener::bind("127.0.0.1:0")?;
    let adres = format!("http://{}/m.json", d.local_addr()?);
    std::thread::spawn(move || {
        if let Ok((mut b, _)) = d.accept() {
            let _ = b.read(&mut [0; 4096]);
            let bas = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", veri.len());
            let _ = b.write_all(bas.as_bytes()).and_then(|_| b.write_all(&veri));
        }
    });
    Ok(adres)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn model_tanimi_yerelden_sunulur() {
        let g = tempfile::tempdir().unwrap();
        let y = g.path().join("m.json");
        let m = r#"{"name":"a","version":"1","backend":"onnx","sample_rate":44100,"window":1,"hop":1,"stems":[],"input_layout":"x","output_layout":"y"}"#;
        std::fs::write(&y, m).unwrap();
        let gelen = reqwest::blocking::get(sun(m.as_bytes().to_vec()).unwrap()).unwrap().text().unwrap();
        assert_eq!(gelen, m);
        assert_eq!(model_bilgisi(&y).unwrap(), m.as_bytes());
    }
}

/// 44,1 kHz çift kanal 16 bit WAV.
fn wav_yaz(yol: &Path, o: &[f32]) -> Result<()> {
    wav(yol, o, 44_100, 2)
}

pub fn wav(yol: &Path, o: &[f32], hz: u32, kanal: u16) -> Result<()> {
    let boy = (o.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + o.len() * 2);
    b.extend(b"RIFF");
    b.extend((36 + boy).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    b.extend(kanal.to_le_bytes());
    b.extend(hz.to_le_bytes());
    b.extend((hz * kanal as u32 * 2).to_le_bytes());
    b.extend((kanal * 2).to_le_bytes());
    b.extend(b"\x10\0data");
    b.extend(boy.to_le_bytes());
    o.iter().for_each(|x| b.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    Ok(std::fs::write(yol, b)?)
}
