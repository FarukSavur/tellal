//! Ağır işin yürüdüğü alt süreç: Tellal kendini `--is` ile yeniden başlatır,
//! isteği girdiden okur, ilerlemeyi satır satır yazar. Durdurmak süreci öldürmektir.

use crate::anahtar::Anahtarlar;
use crate::cizim::motor::{Cikti, Motor};
use crate::gorseller;
use crate::kayit::{self, Kalite};
use crate::modeller;
use crate::proje::{self, Adim};
use crate::sahne::{self, Baslik, Bicim};
use crate::sahne::{gorsel::Sus, ses::Ses};
use crate::{ses, surec};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Istek {
    pub sarki: PathBuf,
    pub sozler: String,
    pub baslik: Baslik,
    pub bicim: Bicim,
    pub kalite: Kalite,
    pub tohum: u64,
    pub klasor: PathBuf,
    /// Yalnız bu bölüm kaydedilir (sn); denemeler için.
    #[serde(default)]
    pub aralik: Option<(f32, f32)>,
    #[serde(default)]
    pub anahtarlar: Anahtarlar,
    /// Okuma hızı göstergesi videoya eklenir.
    #[serde(default)]
    pub hiz: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Haber {
    Ilerleme(Adim, f32),
    Bitti { video: PathBuf, kuskulu: usize, toplam: usize, pixabay: bool, uyari: Option<String> },
    Hata(String),
}

fn bildir(h: &Haber) {
    let mut c = std::io::stdout().lock();
    // Dinleyen kalmadıysa iş de gereksizdir.
    if writeln!(c, "{}", serde_json::to_string(h).unwrap()).and_then(|_| c.flush()).is_err() {
        std::process::exit(1);
    }
}

fn yap(i: &Istek) -> Result<Haber> {
    // Ekran kartı uygun değilse dakikalar süren zamanlamadan önce bildirilir.
    drop(Motor::yeni(64, 64, Cikti::Nv12)?);
    let s = proje::zamanla(&i.sarki, &i.sozler, |a, o| bildir(&Haber::Ilerleme(a, o)))?;
    let g = gorseller::hazirla(&i.sozler, &i.anahtarlar, &modeller::onbellek().join("gorsel"), i.tohum, &|o| {
        bildir(&Haber::Ilerleme(Adim::Gorsel, o));
    });
    bildir(&Haber::Ilerleme(Adim::Kayit, 0.0));
    // Ses yalnız şekilleri oynatır; okunamazsa video yine yapılır.
    let ses = ses::oku(&i.sarki, 22050, 1).map(|o| Ses::olc(&o, 22050)).unwrap_or_default();
    let sus = Sus { ses: Some(&ses), hiz: i.hiz, ..g.sus() };
    let kurgu = sahne::kur(&s.kelimeler, &s.vuruslar, s.sure, i.bicim, i.tohum, &i.baslik, sus);
    let (a, b) = i.aralik.unwrap_or((0.0, s.sure));
    let video = kayit::kaydet(
        &kayit::Istek {
            kurgu: &kurgu,
            fotolar: &g.fotolar,
            filmler: &g.filmler,
            sarki: &i.sarki,
            boyut: kayit::boyut(i.bicim, i.kalite),
            klasor: &i.klasor,
            ad: &i.baslik.ad,
            aralik: (a, b.min(s.sure)),
        },
        &mut |o| {
            bildir(&Haber::Ilerleme(Adim::Kayit, o));
            true
        },
    )?;
    let kuskulu = s.kelimeler.iter().filter(|k| k.kuskulu).count();
    Ok(Haber::Bitti { video, kuskulu, toplam: s.kelimeler.len(), pixabay: !(g.fotolar.is_empty() && g.filmler.is_empty()), uyari: g.uyari })
}

/// Alt sürecin giriş noktası.
pub fn calis() {
    let sonuc = serde_json::from_reader(std::io::stdin().lock())
        .map_err(anyhow::Error::from)
        .and_then(|i| yap(&i));
    bildir(&sonuc.unwrap_or_else(|h| Haber::Hata(h.to_string())));
}

/// Arayüzün elindeki sürmekte olan iş. Bırakılınca iş durur.
pub struct Surmekte {
    cocuk: Arc<Mutex<Option<Child>>>,
    klasor: PathBuf,
    durdu: Arc<Mutex<bool>>,
}

impl Surmekte {
    /// `program --is` sürecini başlatır; haberler `haber` işlevine başka bir iş parçacığından gelir.
    pub fn baslat(program: &Path, istek: Istek, haber: impl Fn(Haber) + Send + 'static) -> Self {
        let s = Self { cocuk: Default::default(), klasor: istek.klasor.clone(), durdu: Default::default() };
        let (cocuk, durdu) = (s.cocuk.clone(), s.durdu.clone());
        let program = program.to_path_buf();
        // Çocuğun ömrü onu başlatan iş parçacığına bağlıdır; bu iş parçacığı sonuna dek bekler.
        std::thread::spawn(move || {
            let sonuc = izle(&program, &istek, &cocuk, &durdu, &haber);
            if *durdu.lock().unwrap() {
                return;
            }
            if let Err(h) = sonuc {
                haber(Haber::Hata(h.to_string()));
            }
        });
        s
    }
}

impl Drop for Surmekte {
    fn drop(&mut self) {
        *self.durdu.lock().unwrap() = true;
        if let Some(c) = self.cocuk.lock().unwrap().as_mut() {
            let _ = c.kill();
            let _ = c.wait();
            let _ = std::fs::remove_file(kayit::yarim_yol(&self.klasor, c.id()));
        }
    }
}

fn izle(
    program: &Path,
    istek: &Istek,
    yer: &Mutex<Option<Child>>,
    durdu: &Mutex<bool>,
    haber: &dyn Fn(Haber),
) -> Result<()> {
    let mut c = surec::komut(program)
        .arg("--is")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("Tellal'ın çalışan süreci açılamadı.")?;
    let (girdi, cikti, no) = (c.stdin.take().unwrap(), c.stdout.take().unwrap(), c.id());
    *yer.lock().unwrap() = Some(c);
    // Süreç açılırken vazgeçildiyse hemen durur.
    if *durdu.lock().unwrap()
        && let Some(c) = yer.lock().unwrap().as_mut()
    {
        let _ = c.kill();
    }
    let _ = serde_json::to_writer(girdi, istek);
    let mut bitti = false;
    for satir in BufReader::new(cikti).lines().map_while(Result::ok) {
        // Kütüphanelerin yazdığı satırlar haber değildir.
        if let Ok(h) = serde_json::from_str::<Haber>(&satir) {
            bitti |= !matches!(h, Haber::Ilerleme(..));
            haber(h);
        }
    }
    let cocuk = yer.lock().unwrap().take();
    if let Some(mut c) = cocuk {
        let _ = c.wait();
    }
    // Öldürülen süreç yarım dosyasını silemez.
    let _ = std::fs::remove_file(kayit::yarim_yol(&istek.klasor, no));
    if bitti { Ok(()) } else { anyhow::bail!("İş beklenmedik biçimde durdu.") }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn haber_satiri_gidip_gelir() {
        let h = Haber::Bitti { video: "/a/b.mp4".into(), kuskulu: 3, toplam: 9, pixabay: true, uyari: None };
        assert_eq!(serde_json::from_str::<Haber>(&serde_json::to_string(&h).unwrap()).unwrap(), h);
        let h = Haber::Ilerleme(Adim::Kayit, 0.5);
        assert_eq!(serde_json::from_str::<Haber>(&serde_json::to_string(&h).unwrap()).unwrap(), h);
    }

    fn istek(klasor: &Path) -> Istek {
        Istek {
            sarki: "/yok.mp3".into(),
            sozler: "bir".into(),
            baslik: Baslik::default(),
            bicim: Bicim::Yatay,
            kalite: Kalite::K1080,
            tohum: 1,
            klasor: klasor.into(),
            aralik: None,
            anahtarlar: Default::default(),
            hiz: false,
        }
    }

    fn betik(g: &Path, icerik: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let y = g.join("is.sh");
        std::fs::write(&y, format!("#!/bin/sh\n{icerik}\n")).unwrap();
        std::fs::set_permissions(&y, std::fs::Permissions::from_mode(0o755)).unwrap();
        y
    }

    #[test]
    fn haberler_gelir_cokme_hatadir() {
        let g = tempfile::tempdir().unwrap();
        let (v, a) = std::sync::mpsc::channel();
        let p = betik(g.path(), r#"cat >/dev/null; echo gürültü; echo '{"Ilerleme":["Kayit",0.5]}'; exit 3"#);
        let _s = Surmekte::baslat(&p, istek(g.path()), move |h| v.send(h).unwrap());
        let sure = std::time::Duration::from_secs(5);
        assert_eq!(a.recv_timeout(sure).unwrap(), Haber::Ilerleme(Adim::Kayit, 0.5));
        assert!(matches!(a.recv_timeout(sure).unwrap(), Haber::Hata(_)));
    }

    #[test]
    fn vazgecince_durur_yarim_dosya_silinir() {
        let g = tempfile::tempdir().unwrap();
        let (v, a) = std::sync::mpsc::channel();
        let p = betik(g.path(), &format!(
            r#"cat >/dev/null; touch "{}/.tellal-$$.yarim"; echo '{{"Ilerleme":["Kayit",0.1]}}'; exec sleep 60"#,
            g.path().display()
        ));
        let s = Surmekte::baslat(&p, istek(g.path()), move |h| drop(v.send(h)));
        a.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        drop(s);
        // Bırakma bittiğinde yarım dosya da gitmiştir: uygulama hemen kapanabilir.
        assert_eq!(std::fs::read_dir(g.path()).unwrap().count(), 1);
        // Kanal kapanır: hata haberi gelmez.
        assert!(a.recv_timeout(std::time::Duration::from_secs(5)).is_err());
    }
}
