//! Bölüm eşleme denemesi: `bolumdene sarki.mp3 sozler.txt bas son [ilk-satir son-satir]`
//! Bölümün zamanlarını bütün şarkının zamanlarıyla karşılaştırır; sözler yazılmaz.
use tellal::{bolum, proje, ses, soz};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let sozler = std::fs::read_to_string(&a[1])?;
    let t = std::time::Instant::now();
    let o = bolum::olc(&ses::oku(a[0].as_ref(), 11025, 1)?, 11025);
    println!("öneriler ({:.1} sn): {:?} {:?} {:?} / {:.1}", t.elapsed().as_secs_f32(), o.oner(15.0), o.oner(30.0), o.oner(60.0), o.sure);
    let tam = proje::zamanla(a[0].as_ref(), &sozler, None, false, |_, _| ())?;
    let (x, y): (f32, f32) = (a[2].parse()?, a[3].parse()?);
    let sozler = if a.len() > 5 {
        let (i, s): (usize, usize) = (a[4].parse()?, a[5].parse()?);
        let k = soz::coz(&sozler);
        (i..=s).map(|n| k.iter().filter(|k| k.satir == n).map(|k| k.metin.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
    } else {
        sozler
    };
    let t = std::time::Instant::now();
    let b = proje::zamanla(a[0].as_ref(), &sozler, Some((x, y)), false, |_, _| ())?;
    let icte: Vec<_> = tam.kelimeler.iter().filter(|k| (x..y).contains(&((k.bas + k.son) / 2.0))).collect();
    let ayni = b.kelimeler.iter().filter(|k| icte.iter().any(|i| i.metin == k.metin && (i.bas - x - k.bas).abs() < 0.3)).count();
    // Yerleşmeyen kelimeler: tam şarkıdaki anı ve güveni.
    for i in &icte {
        if !b.kelimeler.iter().any(|k| i.metin == k.metin && (i.bas - x - k.bas).abs() < 0.3) {
            print!("{:.1}:{:.2} ", i.bas, i.guven);
        }
    }
    println!();
    let g = |k: &[&proje::Zamanli]| k.iter().map(|k| k.guven - 0.12).sum::<f32>();
    println!("puan: bölüm {:.2}, tam {:.2}", g(&b.kelimeler.iter().collect::<Vec<_>>()), g(&icte));
    println!(
        "bölüm {:.1} sn'de: verilen {}, {} kelime (ilk {}), tam şarkıda bu aralıkta {}, aynı yerde {ayni}, kuşkulu {}, öneri {:?}, satırlar {:?}",
        t.elapsed().as_secs_f32(), soz::coz(&sozler).len(), b.kelimeler.len(), b.ilk, icte.len(), b.kelimeler.iter().filter(|k| k.kuskulu).count(), b.oneri,
        icte.first().map(|k| k.satir).zip(icte.last().map(|k| k.satir)),
    );
    Ok(())
}
