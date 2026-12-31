//! Bölüm eşleştirmesini önbellekteki şarkılarda ölçer: `bolumolc [sn]`
//! Tam şarkının zamanlarını doğru sayar, rastgele bölümlerde sözleri eksik ve yinelemesiz vererek dener.
use std::collections::HashSet;
use tellal::{eslestir, hizala::{self, KARE}, proje, sahne::arac::Rast, soz};

fn main() -> anyhow::Result<()> {
    let boy: f32 = std::env::args().nth(1).map_or(20.0, |a| a.parse().unwrap());
    let mut toplam = vec![[0usize; 6]; 5];
    let adlar = ["sözlerin tamamı", "yalnız bölümün sözleri", "tamamı, nakarat bir kez", "bölümün sözlerinin yarısı", "bölümde olmayan sözler"];
    let mut isler = Vec::new();
    for d in std::fs::read_dir(tellal::modeller::onbellek())?.flatten() {
        let Ok(v) = std::fs::read(d.path().join("olasilik3.f32")) else { continue };
        let f: Vec<f32> = v.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        let o: Vec<hizala::Olasilik> = f.as_chunks::<{ hizala::HARF }>().0.to_vec();
        let s = std::fs::read_dir(d.path())?.flatten()
            .filter(|d| { let a = d.file_name().to_string_lossy().into_owned(); a.ends_with(".json") && a.matches('-').count() == 1 })
            .filter_map(|d| serde_json::from_slice::<proje::Sonuc>(&std::fs::read(d.path()).ok()?).ok())
            .next();
        let Some(s) = s else { continue };
        let g = s.kelimeler.iter().map(|k| k.guven).sum::<f32>() / s.kelimeler.len() as f32;
        if g > 0.45 { isler.push((o, s)); }
    }
    println!("{} şarkı", isler.len());
    let t0 = std::time::Instant::now();
    let sonuclar: Vec<_> = std::thread::scope(|sc| {
        let h: Vec<_> = isler.iter().enumerate().map(|(si, (o, s))| sc.spawn(move || {
            let mut toplam = vec![[0usize; 6]; 5];
            let mut r = Rast::yeni(si as u64);
            for _ in 0..4 {
                let a = r.ara(0.0, s.sure - boy);
                let ic = |k: &proje::Zamanli| (a..a + boy).contains(&((k.bas + k.son) / 2.0));
                let gercek: Vec<_> = s.kelimeler.iter().filter(|k| ic(k) && !k.kuskulu).collect();
                if gercek.len() < 8 { continue }
                let satirlar: HashSet<usize> = s.kelimeler.iter().filter(|k| ic(k)).map(|k| k.satir).collect();
                let metin = |n: usize| s.kelimeler.iter().filter(|k| k.satir == n).map(|k| soz::sade(&k.metin)).collect::<Vec<_>>().join(" ");
                let hepsi: Vec<usize> = (0..=s.kelimeler.last().unwrap().satir).collect();
                let mut l: Vec<usize> = satirlar.iter().copied().collect();
                l.sort();
                let tekil = |l: &[usize]| { let mut g = HashSet::new(); l.iter().copied().filter(|n| g.insert(metin(*n))).collect::<Vec<_>>() };
                let bolumde: HashSet<String> = l.iter().map(|n| metin(*n)).collect();
                let durumlar = [hepsi.clone(), l.clone(), tekil(&hepsi), l.iter().copied().step_by(2).collect(), hepsi.iter().copied().filter(|n| !bolumde.contains(&metin(*n))).collect()];
                for (di, satirlar) in durumlar.iter().enumerate() {
                    let k: Vec<soz::Kelime> = satirlar.iter().enumerate().flat_map(|(yeni, n)| s.kelimeler.iter().filter(move |k| k.satir == *n).map(move |k| soz::Kelime { metin: k.metin.clone(), satir: yeni, geri: k.geri , kisi: None})).collect();
                    let verilen: HashSet<String> = satirlar.iter().map(|n| metin(*n)).collect();
                    let b = ((a - 4.0).max(0.0) / KARE) as usize..(((a + boy + 4.0) / KARE) as usize).min(o.len());
                    let y = { let mut e = eslestir::bul(&o[b.clone()], &k); e.ele(&[]); e.no.iter().zip(&e.kelimeler).map(|(n, k)| (n.unwrap(), ((k.bas / KARE).round() as usize, 0usize, k.guven))).collect::<Vec<_>>() };
                    let kay = b.start as f32 * KARE;
                    let bulunan: Vec<_> = y.iter().map(|(i, y)| (soz::sade(&k[*i].metin), y.0 as f32 * KARE + kay)).filter(|b| (a..a + boy).contains(&b.1)).collect();
                    let beklenen: Vec<_> = gercek.iter().filter(|g| verilen.contains(&metin(g.satir))).collect();
                    let tam = beklenen.iter().filter(|g| bulunan.iter().any(|b| b.0 == soz::sade(&g.metin) && (b.1 - g.bas).abs() < 0.3)).count();
                    let yanlis = bulunan.iter().filter(|b| !s.kelimeler.iter().any(|g| b.0 == soz::sade(&g.metin) && (b.1 - g.bas).abs() < 0.5)).count();
                    if di == 0 && std::env::var("AYRINTI").is_ok() {
                        let yan: Vec<String> = y.iter().map(|(i, y)| (i, y.0 as f32 * KARE + kay, y.2)).filter(|b| (a..a + boy).contains(&b.1))
                            .filter(|b| !s.kelimeler.iter().any(|g| soz::sade(&k[*b.0].metin) == soz::sade(&g.metin) && (b.1 - g.bas).abs() < 0.5))
                            .map(|b| { let o = s.kelimeler.iter().filter(|g| g.bas < b.1 + 0.3 && g.son > b.1).map(|g| format!("{}{:.2}", if g.kuskulu { "?" } else { "" }, g.guven)).collect::<Vec<_>>().join("+"); format!("{}@{:.1}:{:.2}[{}]", k[*b.0].satir, b.1 - a, b.2, o) }).collect();
                        println!("şarkı {si} {a:.0}: {} yanlış: {}", yan.len(), yan.join(" "));
                    }
                    let t = &mut toplam[di];
                    t[0] += beklenen.len(); t[1] += tam; t[2] += bulunan.len(); t[3] += yanlis;
                }
            }
            toplam
        })).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for s in sonuclar { for (t, s) in toplam.iter_mut().zip(s) { t.iter_mut().zip(s).for_each(|(a, b)| *a += b); } }
    for (a, t) in adlar.iter().zip(&toplam) {
        println!("{a:28} beklenen {:4}, yerinde %{:.0}, ekrana gelen {:4}, yanlış %{:.0}", t[0], 100.0 * t[1] as f32 / t[0].max(1) as f32, t[2], 100.0 * t[3] as f32 / t[2].max(1) as f32);
    }
    println!("{:.0} sn", t0.elapsed().as_secs_f32());
    Ok(())
}
