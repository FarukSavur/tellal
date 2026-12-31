//! Göz denetimi: kurgudan seçilen anları tek tabloda gösterir.
//! `kareler sonuc.json yatay|dikey tohum cikti.jpg sutun an...`
use std::io::Write;
use std::process::{Command, Stdio};
use tellal::cizim::motor::{Cikti, Motor};
use tellal::sahne::{self, Baslik, Bicim};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s: tellal::proje::Sonuc = serde_json::from_slice(&std::fs::read(&a[0])?)?;
    let (b, en, boy) =
        if a[1] == "dikey" { (Bicim::Dikey, 270, 480) } else { (Bicim::Yatay, 480, 270) };
    let kat: u32 = std::env::var("KAT").map_or(1, |k| k.parse().unwrap());
    let (en, boy) = (en * kat, boy * kat);
    let a_tohum: u64 = a[2].parse()?;
    let baslik = Baslik {
        ad: std::env::var("AD").unwrap_or("Zeytin Dalı".into()),
        sanatci: std::env::var("SANATCI").unwrap_or("Deneme".into()),
    };
    // GORSEL klasöründeki `.gorsel` önbelleği ve SOZ dosyası verilirse nesneler de gelir.
    let g = match std::env::var("SOZ") {
        Ok(y) => {
            // SAHTE yoksa ve ANAHTAR verilmişse uygulamanın kayıtlı anahtarları kullanılır.
            let a = if std::env::var("ANAHTAR").is_ok() {
                gtk::glib::MainContext::default().block_on(tellal::anahtar::Anahtarlar::oku())
            } else {
                tellal::anahtar::Anahtarlar { pixabay: std::env::var("SAHTE").ok(), claude: None, kilitli: false }
            };
            eprintln!("{a:?}");
            let kok = std::path::PathBuf::from(std::env::var("GORSEL")?);
            tellal::gorseller::hazirla(&std::fs::read_to_string(y)?, None, &[], &a, &kok, a_tohum, &|_| ())
        }
        Err(_) => Default::default(),
    };
    // FILM=dosya.film ve FILMLER=0,12,30: film bu sıradaki kelimelerle başlar.
    let mut g = g;
    if let (Ok(y), Ok(l)) = (std::env::var("FILM"), std::env::var("FILMLER")) {
        g.filmler = vec![tellal::cizim::film::Film::oku(y.as_ref())?];
        g.zeminler = l.split(',').map(|k| (k.parse().unwrap(), 0)).collect();
    }
    eprintln!("{} görsel, {} fotoğraf, {:?} film, {:?}", g.gorseller.len(), g.fotolar.len(), g.zeminler, g.uyari);
    // SARKI verilirse şekiller onun sesiyle oynar; HIZ göstergeyi açar.
    let ses = std::env::var("SARKI").ok().and_then(|y| tellal::ses::oku(y.as_ref(), 22050, 1).ok());
    let ses = ses.map(|o| sahne::ses::Ses::olc(&o, 22050));
    // DUVAR verilirse söz duvarı tarzı.
    let tarz = if std::env::var("DUVAR").is_ok() { sahne::Tarz::Duvar } else { sahne::Tarz::Karisik };
    let sec = |ad: &str| std::env::var(ad).ok().map(|v| serde_json::from_str(&format!("\"{v}\"")).unwrap());
    let marka = sahne::Marka { hesap: std::env::var("HESAP").unwrap_or_default(), kisa: std::env::var("KISA").unwrap_or_default(), ..Default::default() };
    let paletler = std::env::var("KAPAK").map(|y| tellal::kapak::paletler(y.as_ref(), &s.vuruslar, s.sure)).unwrap_or_default();
    eprintln!("paletler {paletler:?}");
    let sus = sahne::gorsel::Sus { acilis: sec("ACILIS").unwrap_or_default(), kapanis: std::env::var("KAPANIS").ok().map(|v| serde_json::from_str(&format!("\"{v}\"")).unwrap()).unwrap_or_default(), marka: Some(&marka), kafiye: std::env::var("KAFIYE").is_ok(), punch: std::env::var("PUNCH").is_ok(), paletler: &paletler,  ses: ses.as_ref(), hiz: std::env::var("HIZ").is_ok(), tarz, ..g.sus() };
    let k = sahne::kur(&s.kelimeler, &s.vuruslar, s.sure, b, a_tohum, &baslik, sus);
    if a[4] == "liste" {
        println!("süre {:.2}", k.sure);
        let u = sahne::siir::kafiyeler(&s.kelimeler);
        println!("kafiyeli {}", u.iter().zip(&s.kelimeler).filter_map(|(u, k)| u.map(|u| format!("{:.1}:{}", k.son, u.0))).collect::<Vec<_>>().join(" "));
        for s in &k.sahneler {
            let ad = format!("{:?}", s.tur);
            let ad: String = ad.chars().take_while(|c| c.is_alphabetic()).collect();
            let soz: Vec<_> = s.sozcukler.iter().map(|w| format!("{:?}", w.giris)).collect();
            let ad = match &s.tur {
                sahne::Tur::Ara(a) => format!("{ad}:{:?}", a.hava),
                sahne::Tur::Pano(p, _) => format!("{ad}:{p:?}"),
                _ => ad,
            };
            println!("{:.2}-{:.2} {ad}{} {:?} p{} {:?} {}", s.bas, s.son, if !s.nesneler.is_empty() { "+N" } else { "" }, s.yuzey, s.palet, s.cikis, soz.join(" "));
        }
        return Ok(());
    }
    // `... tohum sarki.mp3 video klasor`: baştan sona 1080p kayıt.
    if a[4] == "video" {
        let i = tellal::kayit::Istek {
            kurgu: &k,
            fotolar: &g.fotolar,
            filmler: &g.filmler,
            sarki: a[3].as_ref(),
            boyut: tellal::kayit::boyut(b, if kat > 1 { tellal::kayit::Kalite::K4 } else { tellal::kayit::Kalite::K1080 }),
            klasor: a[5].as_ref(),
            ad: &a[1],
            aralik: match std::env::var("ARALIK") {
                Ok(a) => a.split_once('-').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap(),
                Err(_) => (0.0, k.sure),
            },
            kayma: None,
            fps: 60,
        };
        println!("{}", tellal::kayit::kaydet(&i, &mut |_| true)?.display());
        return Ok(());
    }
    let (sutun, anlar) = (a[4].parse::<usize>()?, &a[5..]);
    let mut m = Motor::yeni(en, boy, Cikti::Rgba)?;
    m.fotolar(&g.fotolar);
    m.filmler(&g.filmler);
    let mut f = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{en}x{boy}"))
        .args(["-i", "-", "-frames:v", "1", "-vf"])
        .arg(format!("tile={sutun}x{}:padding=4", anlar.len().div_ceil(sutun)))
        .arg(&a[3])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut g = f.stdin.take().unwrap();
    for t in anlar {
        let t: f32 = t.parse()?;
        let alt: Vec<_> = (0..4).map(|i| k.kare(t + i as f32 / 480.0)).collect();
        g.write_all(&m.hemen(&alt)?)?;
    }
    drop(g);
    f.wait()?;
    Ok(())
}
