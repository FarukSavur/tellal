//! Ağır işin yürüdüğü alt süreç: Tellal kendini `--is` ile yeniden başlatır,
//! isteği girdiden okur, ilerlemeyi satır satır yazar. Durdurmak süreci öldürmektir.

use crate::anahtar::Anahtarlar;
use crate::cizim::motor::{Cikti, Motor};
use crate::gorseller::{self, Degisim, Gorunen};
use crate::kayit::{self, Kalite};
use crate::proje::{self, Adim, Zamanli};
use crate::sahne::perde::{Acilis, Kapanis};
use crate::sahne::{self, Baslik, Bicim, Kilitler, Marka, SahneYeri, Tarz};
use crate::sahne::{gorsel::Sus, ses::Ses};
use crate::{kapak, paket, ses, surec};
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
    #[serde(default)]
    pub tarz: Tarz,
    pub kalite: Kalite,
    pub tohum: u64,
    pub klasor: PathBuf,
    /// Şarkının yalnız bu bölümü video olur (sn).
    #[serde(default)]
    pub bolum: Option<(f32, f32)>,
    /// Kullanıcının düzelttiği kelime zamanları.
    #[serde(default)]
    pub kelimeler: Option<Vec<Zamanli>>,
    /// Düzeltilen videonun ilk kelimesinin sözlerdeki sırası.
    #[serde(default)]
    pub ilk: Option<usize>,
    /// Kullanıcının değiştirdiği görseller.
    #[serde(default)]
    pub degisen: Vec<Degisim>,
    #[serde(default)]
    pub anahtarlar: Anahtarlar,
    /// Okuma hızı göstergesi videoya eklenir.
    #[serde(default)]
    pub hiz: bool,
    /// Sözlere görsel eklenir. Kapalıysa yalnız `degisen` içindekiler gelir.
    #[serde(default = "acik")]
    pub gorsel: bool,
    #[serde(default)]
    pub acilis: Acilis,
    #[serde(default)]
    pub kapanis: Kapanis,
    #[serde(default)]
    pub marka: Marka,
    /// Kafiyeli heceler parlar.
    #[serde(default = "acik")]
    pub kafiye: bool,
    /// En vurucu satır tek başına patlar.
    #[serde(default = "acik")]
    pub punch: bool,
    /// Renkler kapak resminden ya da şarkının havasından gelir.
    #[serde(default = "acik")]
    pub renk: bool,
    /// Karıştırılınca değişmeyecek sahneler.
    #[serde(default)]
    pub kilitler: Kilitler,
    /// Video, kapak ve açıklamasıyla paylaşım klasörüne konur.
    #[serde(default)]
    pub paket: bool,
}

fn acik() -> bool {
    true
}

/// Videoda hangi sözün ne zaman, hangi görselle geldiği; düzeltme ekranı bunu gösterir.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cozum {
    pub kelimeler: Vec<Zamanli>,
    /// İlk kelimenin sözlerdeki sırası.
    pub ilk: usize,
    pub gorseller: Vec<Gorunen>,
    /// Bölüm bir satırı kesiyorsa satırlara uyan bölüm (sn).
    pub oneri: Option<(f32, f32)>,
    /// Sözlü sahnelerin yerleri; beğenilen sahne bunlarla kilitlenir.
    #[serde(default)]
    pub sahneler: Vec<SahneYeri>,
    #[serde(default)]
    pub kapak: f32,
    #[serde(default)]
    pub sure: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Haber {
    Ilerleme(Adim, f32),
    Bitti { video: PathBuf, cozum: Cozum, pixabay: bool, uyari: Option<String> },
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
    let mut s = proje::zamanla(&i.sarki, &i.sozler, i.bolum, i.ilk.is_some(), |a, o| bildir(&Haber::Ilerleme(a, o)))?;
    let sozler = s.sozler.as_ref().unwrap_or(&i.sozler);
    let kapsam = i.bolum.map(|_| s.ilk..s.ilk + s.kelimeler.len());
    // Saklanan sonuç silinip sözler başka türlü eşlendiyse düzeltmeler başka kelimelere düşerdi.
    let uyar = i.ilk.is_none_or(|n| n == s.ilk) && i.kelimeler.as_ref().is_none_or(|k| k.len() == s.kelimeler.len());
    if let Some(k) = i.kelimeler.as_ref().filter(|_| uyar) {
        s.kelimeler = k.clone();
        proje::sirala(&mut s.kelimeler, s.sure);
    }
    let degisen = if uyar { &i.degisen[..] } else { &[] };
    let kok = gorseller::klasor();
    let mut g = if i.gorsel {
        gorseller::hazirla(sozler, kapsam, degisen, &i.anahtarlar, &kok, i.tohum, &|o| bildir(&Haber::Ilerleme(Adim::Gorsel, o)))
    } else {
        gorseller::gorselsiz(sozler, kapsam, degisen, &kok)
    };
    let mut not = |u: String| g.uyari = Some(g.uyari.take().map_or(u.clone(), |e| format!("{u}\n{e}")));
    if !uyar {
        not("Sözler bu kez başka türlü eşlendi, düzeltmelerin uygulanamadı.".into());
    }
    if s.kelimeler.is_empty() {
        not("Bu bölümde söz duyulmadı; video sözsüz yapıldı.".into());
    } else if s.duyulan > 0 && i.kelimeler.is_none() {
        not(format!("{} kelime yazdığın sözlerde yoktu, şarkıdan duyulduğu gibi eklendi. Düzelt sayfasından bakabilirsin.", s.duyulan));
    }
    bildir(&Haber::Ilerleme(Adim::Kayit, 0.0));
    let kayma = i.bolum.map(|_| s.bas);
    // Ses yalnız şekilleri oynatır; okunamazsa video yine yapılır.
    let ses = ses::oku(&i.sarki, 22050, 1)
        .map(|o| {
            let ilk = (kayma.unwrap_or(0.0) * 22050.0) as usize;
            // Son kart bölümü biraz aşabilir.
            Ses::olc(&o[ilk.min(o.len())..((ilk as f32 + (s.sure + 12.0) * 22050.0) as usize).min(o.len())], 22050)
        })
        .unwrap_or_default();
    let paletler = if i.renk { kapak::paletler(&i.sarki, &s.vuruslar, s.sure) } else { Vec::new() };
    let sus = Sus {
        ses: Some(&ses),
        hiz: i.hiz,
        tarz: i.tarz,
        acilis: i.acilis,
        kapanis: i.kapanis,
        marka: Some(&i.marka),
        kafiye: i.kafiye,
        punch: i.punch,
        paletler: &paletler,
        kilit: uyar.then_some(&i.kilitler),
        ..g.sus()
    };
    let kurgu = sahne::kur(&s.kelimeler, &s.vuruslar, s.sure, i.bicim, i.tohum, &i.baslik, sus);
    if i.kalite == Kalite::Onizleme {
        eskileri_sil(&i.klasor);
    }
    let video = kayit::kaydet(
        &kayit::Istek {
            kurgu: &kurgu,
            fotolar: &g.fotolar,
            filmler: &g.filmler,
            sarki: &i.sarki,
            boyut: kayit::boyut(i.bicim, i.kalite),
            klasor: &i.klasor,
            ad: &video_adi(i),
            aralik: (0.0, kurgu.sure),
            kayma,
            fps: i.kalite.fps(),
        },
        &mut |o| {
            bildir(&Haber::Ilerleme(Adim::Kayit, o));
            true
        },
    )?;
    let cozum = Cozum { gorseller: g.gorunenler(&kurgu.gorselliler()), kelimeler: s.kelimeler, ilk: s.ilk, oneri: s.oneri, sahneler: kurgu.sahne_yerleri(), kapak: kurgu.kapak_ani(), sure: kurgu.sure };
    // Paket olmazsa bitmiş video yine de kullanıcınındır.
    let video = match i.paket.then(|| paket::yap(&video, cozum.kapak, &i.baslik, &i.marka, true)) {
        Some(Ok(v)) => v,
        Some(Err(h)) => {
            g.uyari = Some(g.uyari.take().map_or(h.to_string(), |e| format!("{h}\n{e}")));
            video
        }
        None => video,
    };
    Ok(Haber::Bitti { video, cozum, pixabay: !(g.fotolar.is_empty() && g.filmler.is_empty()), uyari: g.uyari })
}

/// Önceki önizlemeleri siler; bir günden yenisi başka bir pencerede açık olabilir.
fn eskileri_sil(klasor: &Path) {
    let eski = |d: &std::fs::DirEntry| {
        let yas = d.metadata().ok()?.modified().ok()?.elapsed().ok()?;
        Some(yas.as_secs() > 24 * 3600)
    };
    for d in std::fs::read_dir(klasor).into_iter().flatten().flatten() {
        if d.path().extension().is_some_and(|u| u == "mp4") && eski(&d) == Some(true) {
            let _ = std::fs::remove_file(d.path());
        }
    }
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
    kayit::artiklari_sil(&crate::modeller::onbellek());
    if bitti { Ok(()) } else { anyhow::bail!("İş beklenmedik biçimde durdu.") }
}

/// Dikey videonun adı yatayından ayrılır.
fn video_adi(i: &Istek) -> String {
    match i.bicim {
        crate::sahne::Bicim::Yatay => i.baslik.ad.clone(),
        crate::sahne::Bicim::Dikey => format!("{} {}", i.baslik.ad, crate::dil::metin().dikey).trim().to_string(),
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn haber_satiri_gidip_gelir() {
        let h = Haber::Bitti { video: "/a/b.mp4".into(), cozum: Cozum { oneri: Some((1.0, 2.5)), ..Default::default() }, pixabay: true, uyari: None };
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
            tarz: Tarz::Karisik,
            kalite: Kalite::K1080,
            tohum: 1,
            klasor: klasor.into(),
            bolum: None,
            ilk: None,
            kelimeler: None,
            degisen: Vec::new(),
            anahtarlar: Default::default(),
            hiz: false,
            gorsel: true,
            acilis: Acilis::Otomatik,
            kapanis: Kapanis::Otomatik,
            marka: Marka::default(),
            kafiye: true,
            punch: true,
            renk: true,
            kilitler: Kilitler::default(),
            paket: false,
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
