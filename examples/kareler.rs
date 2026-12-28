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
    let baslik = Baslik { ad: "Zeytin Dalı".into(), sanatci: "Deneme".into() };
    let k = sahne::kur(&s.kelimeler, &s.vuruslar, s.sure, b, a[2].parse()?, &baslik);
    if a[4] == "liste" {
        for s in &k.sahneler {
            let ad = format!("{:?}", s.tur);
            let ad: String = ad.chars().take_while(|c| c.is_alphabetic()).collect();
            let soz: Vec<_> = s.sozcukler.iter().map(|w| format!("{:?}", w.giris)).collect();
            println!("{:.2}-{:.2} {ad} p{} {:?} {}", s.bas, s.son, s.palet, s.cikis, soz.join(" "));
        }
        return Ok(());
    }
    let (sutun, anlar) = (a[4].parse::<usize>()?, &a[5..]);
    let mut m = Motor::yeni(en, boy, Cikti::Rgba)?;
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
