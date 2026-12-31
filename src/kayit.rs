//! Kurguyu şarkının sesiyle birlikte video dosyasına yazar.

use crate::cizim::kare::Kare;
use crate::cizim::film::Film;
use crate::cizim::foto::Foto;
use crate::cizim::motor::{Cikti, Motor};
use crate::sahne::{Bicim, Kurgu};
use crate::surec;
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::sync_channel;


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kalite {
    K4,
    K1080,
    /// Hızlı bakış: küçük, saniyede 30 kare.
    Onizleme,
}

impl Kalite {
    pub fn fps(self) -> u32 {
        if self == Self::Onizleme { 30 } else { 60 }
    }
}

pub fn boyut(b: Bicim, k: Kalite) -> (u32, u32) {
    let (u, kisa) = match k {
        Kalite::K4 => (3840, 2160),
        Kalite::K1080 => (1920, 1080),
        Kalite::Onizleme => (960, 540),
    };
    match b {
        Bicim::Yatay => (u, kisa),
        Bicim::Dikey => (kisa, u),
    }
}

/// Videoların klasörü: `~/Videolar/Tellal`.
pub fn klasor() -> PathBuf {
    let v = gtk::glib::user_special_dir(gtk::glib::UserDirectory::Videos)
        .unwrap_or_else(|| gtk::glib::home_dir().join("Videolar"));
    v.join("Tellal")
}

/// Önizlemelerin klasörü; yenisi yapılırken eskiler silinir.
pub fn onizleme_klasoru() -> PathBuf {
    crate::modeller::onbellek().join("onizleme")
}

/// Dosya adında sorun çıkaran karakterleri ayıklar.
fn temiz_ad(ad: &str) -> String {
    let t: String =
        ad.chars().map(|c| if r#"/\:*?"<>|"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.trim_start_matches(['.', ' ']).chars().take(80).collect();
    let mut t = t;
    // Dosya adı bayt sayısıyla sınırlıdır.
    while t.len() > 200 {
        t.pop();
    }
    if t.trim().is_empty() { "Video".into() } else { t.trim().into() }
}

/// Var olan dosyanın üstüne yazmayan ad.
fn bos_yer(klasor: &Path, ad: &str) -> PathBuf {
    let ad = temiz_ad(ad);
    (1..)
        .map(|n| klasor.join(if n == 1 { format!("{ad}.mp4") } else { format!("{ad} ({n}).mp4") }))
        .find(|y| !y.exists())
        .unwrap()
}

/// Bu boyutta çalışan ilk kodlayıcı; hiçbiri çalışmazsa işlemciyle kodlanır.
fn kodlayici(en: u32, boy: u32) -> Vec<&'static str> {
    let nvenc: &[&str] = if en.max(boy) > 1920 {
        &["-c:v", "hevc_nvenc", "-preset", "p4", "-rc", "vbr", "-cq", "27", "-b:v", "0", "-tag:v", "hvc1"]
    } else {
        &["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", "25", "-b:v", "0"]
    };
    let calisir = surec::komut("ffmpeg")
        .args(["-v", "quiet", "-nostdin", "-f", "lavfi", "-i"])
        .arg(format!("color=s={en}x{boy}:r=60"))
        .args(["-frames:v", "2"])
        .args(nvenc)
        .args(["-f", "null", "-"])
        .status()
        .is_ok_and(|s| s.success());
    if calisir {
        nvenc.to_vec()
    } else {
        vec!["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"]
    }
}

pub struct Istek<'a> {
    pub kurgu: &'a Kurgu,
    pub fotolar: &'a [Foto],
    pub filmler: &'a [Film],
    pub sarki: &'a Path,
    pub boyut: (u32, u32),
    pub klasor: &'a Path,
    pub ad: &'a str,
    /// Kurgunun kaydedilecek bölümü (sn).
    pub aralik: (f32, f32),
    /// Kurgu şarkının ortasından başlıyorsa başladığı an (sn); ses yumuşakça açılıp kapanır.
    pub kayma: Option<f32>,
    pub fps: u32,
}

/// Yarım dosyayı ardında bırakmaz.
struct Yarim(PathBuf);
impl Drop for Yarim {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Yarım kalan kaydın adı; süreç öldürülürse arayüz bunu siler.
pub fn yarim_yol(klasor: &Path, surec: u32) -> PathBuf {
    klasor.join(format!(".tellal-{surec}.yarim"))
}

/// Çökmüş ya da öldürülmüş kayıtlardan kalan yarım dosyaları siler.
pub fn yarimlari_sil(klasor: &Path) {
    for d in std::fs::read_dir(klasor).into_iter().flatten().flatten() {
        let ad = d.file_name();
        let no = ad.to_str().and_then(|a| a.strip_prefix(".tellal-")?.strip_suffix(".yarim")?.parse::<u32>().ok());
        if no.is_some_and(|n| !Path::new("/proc").join(n.to_string()).exists()) {
            let _ = std::fs::remove_file(d.path());
        }
    }
}

/// Durdurulan işlerin önbellekteki şarkı klasörlerinde bıraktığı büyük geçici dosyaları siler.
pub fn artiklari_sil(kok: &Path) {
    let no = |ad: &str| -> Option<u32> {
        let w = |s: &str| s.strip_prefix('w')?.strip_suffix(".wav").or(s.strip_prefix('w')?.strip_suffix(".json"))?.parse().ok();
        let yarim = |s: &str| s.strip_suffix(".yarim")?.rsplit('.').next()?.parse().ok();
        ad.strip_prefix("ayirma").and_then(|n| n.parse().ok()).or_else(|| w(ad)).or_else(|| yarim(ad))
    };
    for k in std::fs::read_dir(kok).into_iter().flatten().flatten() {
        for d in std::fs::read_dir(k.path()).into_iter().flatten().flatten() {
            let Some(n) = d.file_name().to_str().and_then(no) else { continue };
            if Path::new("/proc").join(n.to_string()).exists() {
                continue;
            }
            let _ = if d.path().is_dir() { std::fs::remove_dir_all(d.path()) } else { std::fs::remove_file(d.path()) };
        }
    }
}

/// Videoyu kaydeder, dosyanın yerini döner. `ilerleme` yanlış dönerse durur.
pub fn kaydet(i: &Istek, ilerleme: &mut dyn FnMut(f32) -> bool) -> Result<PathBuf> {
    let (en, boy) = i.boyut;
    std::fs::create_dir_all(i.klasor).context("Videolar klasörü açılamadı.")?;
    let yarim = Yarim(yarim_yol(i.klasor, std::process::id()));
    let mut motor = Motor::yeni(en, boy, Cikti::Nv12)?;
    motor.fotolar(i.fotolar);
    motor.filmler(i.filmler);
    let (bas, son) = i.aralik;
    let fps = i.fps;
    let adet = ((son - bas) * fps as f32).round().max(1.0) as usize;
    let sure = adet as f32 / fps as f32;
    let solma = i.kayma.map(|_| {
        let d = (sure / 6.0).min(1.6);
        format!("afade=t=in:d=0.12,afade=t=out:st={}:d={d},", sure - d)
    });
    // Son kart şarkıdan uzun sürebilir; kalan yer sessizdir.
    let solma = ["-af".to_string(), format!("{}apad=whole_dur={sure}", solma.unwrap_or_default())];
    let mut f = surec::komut("ffmpeg")
        .args(["-v", "error", "-nostdin", "-y", "-f", "rawvideo", "-pix_fmt", "nv12"])
        .args(["-color_range", "tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"])
        .args(["-s", &format!("{en}x{boy}"), "-r", &fps.to_string(), "-thread_queue_size", "8", "-i", "pipe:0"])
        .args(["-ss", &(bas + i.kayma.unwrap_or(0.0)).to_string(), "-t", &sure.to_string(), "-i"])
        .arg(i.sarki)
        .args(["-map", "0:v:0", "-map", "1:a:0"])
        .args(&solma)
        .args(kodlayici(en, boy))
        .args(["-color_range", "tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"])
        .args(["-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart", "-f", "mp4"])
        .arg(&yarim.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("ffmpeg çalışmadı.")?;
    let mut boru = f.stdin.take().unwrap();
    // Bozuk şarkı yüzlerce ileti yazdırabilir; okunmazsa boru dolar, ffmpeg durur.
    let hata_borusu = f.stderr.take().unwrap();
    let iletiler = std::thread::spawn(move || {
        let mut son = String::new();
        let mut oku = BufReader::new(hata_borusu);
        let mut satir = Vec::new();
        while oku.read_until(b'\n', &mut satir).is_ok_and(|n| n > 0) {
            let s = String::from_utf8_lossy(&satir).trim().to_string();
            if !s.is_empty() {
                son = s;
            }
            satir.clear();
        }
        son
    });

    // Kare hazırlama, çizim ve yazma aynı anda yürür.
    let alt = if fps < 60 { 3 } else if en.max(boy) > 1920 { 5 } else { 8 };
    let (kare_ver, kare_al) = sync_channel::<Vec<Kare>>(4);
    let (veri_ver, veri_al) = sync_channel::<Vec<u8>>(3);
    let cizim: Result<bool> = std::thread::scope(|s| {
        s.spawn(move || {
            for n in 0..adet {
                // Perde yarı açık: hareket izi kare süresinin yarısı kadardır.
                let kareler = (0..alt)
                    .map(|a| i.kurgu.kare(bas + (n as f32 + 0.5 * a as f32 / alt as f32) / fps as f32))
                    .collect();
                if kare_ver.send(kareler).is_err() {
                    return;
                }
            }
        });
        let yazan = s.spawn(move || {
            for v in veri_al {
                boru.write_all(&v)?;
            }
            boru.flush()
        });
        let yaz = |motor: &mut Motor| -> Result<bool> {
            let mut n = 0usize;
            for k in kare_al {
                if let Some(v) = motor.ciz(&k)?
                    && veri_ver.send(v).is_err()
                {
                    return Ok(true); // Neden, ffmpeg'in iletisindedir.
                }
                n += 1;
                if n % 15 == 0 && !ilerleme(n as f32 / adet as f32) {
                    return Ok(false);
                }
            }
            while let Some(v) = motor.al()? {
                if veri_ver.send(v).is_err() {
                    break;
                }
            }
            Ok(true)
        };
        let sonuc = yaz(&mut motor);
        drop(veri_ver);
        let _ = yazan.join();
        sonuc
    });
    let tamam = match cizim {
        Ok(true) => true,
        diger => {
            let _ = f.kill();
            let _ = f.wait();
            diger?
        }
    };
    if !tamam {
        bail!("Kayıt durduruldu.");
    }
    let basarili = f.wait()?.success();
    let son = iletiler.join().unwrap_or_default();
    if !basarili {
        return Err(anyhow!("Video yazılamadı: {son}"));
    }
    let yol = bos_yer(i.klasor, i.ad);
    std::fs::rename(&yarim.0, &yol).context("Video yerine taşınamadı.")?;
    ilerleme(1.0);
    Ok(yol)
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::sahne::{self, Baslik};

    fn ses(k: &Path) -> PathBuf {
        let y = k.join("a.wav");
        crate::ayir::wav(&y, &vec![0.1; 44100 * 3], 44100, 1).unwrap();
        y
    }

    #[test]
    fn kayit_boyut_hiz_ses_ve_ad() {
        let g = tempfile::tempdir().unwrap();
        let sarki = ses(g.path());
        for (b, boyut) in [(Bicim::Yatay, (640, 360)), (Bicim::Dikey, (360, 640))] {
            let k = sahne::kur(&[], &[(0.5, 1.0)], 3.0, b, 1, &Baslik::default(), Default::default());
            let kl = g.path().join(format!("{b:?}"));
            let i = Istek { kurgu: &k, fotolar: &[], filmler: &[], sarki: &sarki, boyut, klasor: &kl, ad: "Bir/ Şarkı", aralik: (0.0, 1.0), kayma: Some(0.5), fps: 60 };
            let bir = kaydet(&i, &mut |_| true).unwrap();
            let iki = kaydet(&i, &mut |_| true).unwrap();
            assert_eq!(bir, kl.join("Bir Şarkı.mp4"));
            assert_eq!(iki, kl.join("Bir Şarkı (2).mp4"));
            let c = std::process::Command::new("ffprobe")
                .args(["-v", "error", "-count_frames", "-show_entries"])
                .args(["stream=codec_type,width,height,r_frame_rate,nb_read_frames", "-of", "csv=p=0"])
                .arg(&bir)
                .output()
                .unwrap();
            let c = String::from_utf8(c.stdout).unwrap();
            assert!(c.contains(&format!("video,{},{},60/1,60", boyut.0, boyut.1)), "{c}");
            assert!(c.contains("audio"), "{c}");
        }
    }

    #[test]
    fn durdurulan_ve_bozuk_kayit_iz_birakmaz() {
        let g = tempfile::tempdir().unwrap();
        let sarki = ses(g.path());
        let k = sahne::kur(&[], &[], 3.0, Bicim::Yatay, 1, &Baslik::default(), Default::default());
        let kl = g.path().join("v");
        let mut i = Istek { kurgu: &k, fotolar: &[], filmler: &[], sarki: &sarki, boyut: (320, 180), klasor: &kl, ad: "a", aralik: (0.0, 2.0), kayma: None, fps: 30 };
        assert!(kaydet(&i, &mut |_| false).is_err());
        let yok = g.path().join("yok.mp3");
        i.sarki = &yok;
        assert!(kaydet(&i, &mut |_| true).unwrap_err().to_string().contains("yazılamadı"));
        assert_eq!(std::fs::read_dir(&kl).unwrap().count(), 0);
    }

    #[test]
    fn yalniz_olu_islerin_artigi_silinir() {
        let g = tempfile::tempdir().unwrap();
        let k = g.path().join("sarki");
        let canli = std::process::id();
        for d in ["ayirma4194999".to_string(), format!("ayirma{canli}")] {
            std::fs::create_dir_all(k.join(d).join("ic")).unwrap();
        }
        let olu = ["w4194999.wav", "w4194999.json", "vokal.4194999.yarim"].map(String::from);
        let kalan = ["vokal.f32".to_string(), "3-abc.json".into(), format!("w{canli}.wav"), format!("davul.{canli}.yarim")];
        olu.iter().chain(&kalan).for_each(|a| std::fs::write(k.join(a), "").unwrap());
        artiklari_sil(g.path());
        let mut l: Vec<String> = std::fs::read_dir(&k).unwrap().map(|d| d.unwrap().file_name().into_string().unwrap()).collect();
        let mut beklenen: Vec<String> = kalan.into_iter().chain([format!("ayirma{canli}")]).collect();
        l.sort();
        beklenen.sort();
        assert_eq!(l, beklenen);
    }

    #[test]
    fn adlar() {
        assert_eq!(temiz_ad("../a\n b"), "a b");
        assert_eq!(temiz_ad(" / "), "Video");
        assert_eq!(temiz_ad("Neden? 1:2"), "Neden 1 2");
        assert!(temiz_ad(&"😀".repeat(80)).len() <= 200);
        let g = tempfile::tempdir().unwrap();
        for a in [".tellal-4194999.yarim", ".tellal-x.yarim", "a.mp4"] {
            std::fs::write(g.path().join(a), "").unwrap();
        }
        std::fs::write(yarim_yol(g.path(), std::process::id()), "").unwrap();
        yarimlari_sil(g.path());
        assert_eq!(std::fs::read_dir(g.path()).unwrap().count(), 3);
        assert_eq!(boyut(Bicim::Dikey, Kalite::K4), (2160, 3840));
    }
}
