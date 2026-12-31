//! Bölüm eşleme denemesi: `bolumdene sarki.mp3 sozler.txt bas son [tam|yari|yok]`
//! `yari` her ikinci satırı, `yok` bölümde söylenen bütün satırları sözlerden çıkarır; sözler yazılmaz.
use tellal::{proje, soz};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let sozler = std::fs::read_to_string(&a[1])?;
    let bolum = Some((a[2].parse()?, a[3].parse()?));
    let zamanla = |s: &str| proje::zamanla(a[0].as_ref(), s, bolum, false, |_, _| ());
    let tam = zamanla(&sozler)?;
    let sade = |s: &proje::Sonuc| s.kelimeler.iter().map(|k| (soz::sade(&k.metin), k.bas)).collect::<Vec<_>>();
    let soylenen = sade(&tam);
    let satir = |s: &str| s.split_whitespace().map(soz::sade).collect::<Vec<_>>();
    let sozler: Vec<&str> = match a.get(4).map(String::as_str) {
        Some("yari") => sozler.lines().step_by(2).collect(),
        Some("yok") => sozler.lines().filter(|s| satir(s).iter().filter(|k| soylenen.iter().any(|b| b.0 == **k)).count() * 2 < satir(s).len()).collect(),
        _ => sozler.lines().collect(),
    };
    let t = std::time::Instant::now();
    let s = zamanla(&sozler.join("\n"))?;
    let b = sade(&s);
    let ayni = soylenen.iter().filter(|x| b.iter().any(|y| (x.1 - y.1).abs() < 0.4 && soz::benzerlik(&x.0, &y.0) >= 0.6)).count();
    println!(
        "{} {:?}: söylenen {}, bulunan {}, aynı yerde {ayni}, sesten eklenen {}, kuşkulu {}, güven {:.2}, yeni yazı {}, {:.0} sn",
        a[1].rsplit('/').next().unwrap(), a.get(4), soylenen.len(), b.len(), s.duyulan, s.kelimeler.iter().filter(|k| k.kuskulu).count(),
        s.kelimeler.iter().map(|k| k.guven).sum::<f32>() / s.kelimeler.len().max(1) as f32, s.sozler.is_some(), t.elapsed().as_secs_f32()
    );
    Ok(())
}
