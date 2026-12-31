//! Sözün şiir yanı: kafiyeler ve şarkının en vurucu satırı.

use super::arac::{durak_mi, etki};
use crate::proje::Zamanli;
use crate::soz;
use std::ops::Range;

/// Kafiye bundan uzak satırda aranmaz.
const UZAK: usize = 4;

/// Art arda söylenen aynı satırın kelimeleri.
fn satirlar(z: &[Zamanli]) -> Vec<Range<usize>> {
    let mut l: Vec<Range<usize>> = Vec::new();
    for i in 0..z.len() {
        match l.last_mut() {
            Some(s) if z[i].satir == z[i - 1].satir => s.end = i + 1,
            _ => l.push(i..i + 1),
        }
    }
    l
}

fn unlu(h: char) -> bool {
    "aeıioöuü".contains(h)
}

/// İki kelimenin kafiyeli son harflerinin sayısı; kafiye yoksa 0.
fn uyak(a: &str, b: &str) -> usize {
    if a == b {
        return 0;
    }
    let ortak: Vec<char> = a.chars().rev().zip(b.chars().rev()).take_while(|(x, y)| x == y).map(|x| x.0).collect();
    if ortak.iter().any(|h| unlu(*h)) && (ortak.len() >= 3 || ortak.len() == 2 && !unlu(ortak[0])) {
        return ortak.len().min(4);
    }
    // Yarım kafiye: son iki ünlü ve son harf aynıdır (geldi, verdi; kalem, gazel değil).
    let unluler = |s: &str| s.chars().rev().filter(|h| unlu(*h)).take(2).collect::<Vec<_>>();
    let (x, y) = (unluler(a), unluler(b));
    let yarim = x.len() == 2 && x == y && !ortak.is_empty() && (ortak.len() == 2 || !unlu(ortak[0]));
    if yarim { 2 } else { 0 }
}

/// Her kelime için kafiye kümesi ve parlayacak son harf sayısı.
pub fn kafiyeler(z: &[Zamanli]) -> Vec<Option<(usize, usize)>> {
    let mut sonuc = vec![None; z.len()];
    let sonlar: Vec<(usize, String)> = satirlar(z)
        .into_iter()
        .filter_map(|s| s.rev().find(|&i| !z[i].geri))
        .map(|i| (i, soz::sade(&z[i].metin)))
        .collect();
    let mut kume = 0;
    for n in 1..sonlar.len() {
        let en_iyi = (n.saturating_sub(UZAK)..n).rev().map(|m| (m, uyak(&sonlar[m].1, &sonlar[n].1))).max_by_key(|x| (x.1, x.0));
        let Some((m, boy)) = en_iyi.filter(|x| x.1 > 0) else { continue };
        let (a, b) = (sonlar[m].0, sonlar[n].0);
        let (no, eski) = sonuc[a].unwrap_or_else(|| {
            kume += 1;
            (kume - 1, 0)
        });
        sonuc[a] = Some((no, boy.max(eski)));
        sonuc[b] = Some((no, boy));
    }
    sonuc
}

/// Claude seçmediyse en vurucu satır: anlamı güçlü, benzetmeli, kafiyeyi bağlayan ve ardı boş olan.
pub fn vurucu_satir(z: &[Zamanli]) -> Option<Range<usize>> {
    let l = satirlar(z);
    if l.len() < 5 {
        return None;
    }
    let yazi = |s: &Range<usize>| z[s.clone()].iter().map(|k| soz::sade(&k.metin)).collect::<Vec<_>>();
    let hepsi: Vec<Vec<String>> = l.iter().map(yazi).collect();
    let uyakli = kafiyeler(z);
    let (ilk, son) = (z[0].bas, z[z.len() - 1].son);
    let puan = |n: usize| {
        let s = &l[n];
        let yer = (z[s.start].bas - ilk) / (son - ilk).max(1.0);
        let sure = z[s.end - 1].son - z[s.start].bas;
        // Yinelenen satır nakarattır; ilk satırlarda dinleyici daha hazır değildir.
        if !(3..=9).contains(&s.len()) || !(0.9..6.0).contains(&sure) || yer < 0.25 || z[s.clone()].iter().any(|k| k.geri) || hepsi.iter().filter(|h| **h == hepsi[n]).count() > 1 {
            return None;
        }
        let k = &hepsi[n];
        let guclu = k.iter().filter(|k| etki(k).is_some()).count() as f32;
        let agir = k.iter().filter(|k| !durak_mi(k) && k.chars().count() >= 5).count() as f32 / k.len() as f32;
        let benzet = f32::from(u8::from(k.iter().any(|k| k == "gibi" || k == "kadar" || k == "sanki")));
        let ardi = if s.end < z.len() { z[s.end].bas - z[s.end - 1].son } else { 1.0 };
        let bagli = f32::from(u8::from(uyakli[s.end - 1].is_some()));
        Some(guclu * 1.6 + agir * 1.5 + benzet * 1.2 + ardi.clamp(0.0, 1.0) * 1.4 + bagli * 1.2 + yer)
    };
    (0..l.len()).filter_map(|n| Some((n, puan(n)?))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(n, _)| l[n].clone())
}

/// Seçilen kelimelerin satırı; ekrana tek başına sığacak kadar kısalır.
pub fn sigdir(z: &[Zamanli], s: Range<usize>) -> Option<Range<usize>> {
    if s.start >= s.end || s.end > z.len() {
        return None;
    }
    let ilk = s.clone().rev().take_while(|&i| i + 9 >= s.end && z[s.end - 1].bas - z[i].bas < 6.0 && z[i].kisi == z[s.end - 1].kisi).last()?;
    Some(ilk..s.end)
}

#[cfg(test)]
mod testler {
    use super::*;

    fn z(sozler: &str) -> Vec<Zamanli> {
        soz::coz(sozler)
            .into_iter()
            .enumerate()
            .map(|(i, k)| Zamanli { metin: k.metin, satir: k.satir, geri: k.geri, bas: i as f32 * 0.4, son: i as f32 * 0.4 + 0.35, ..Default::default() })
            .collect()
    }

    #[test]
    fn kafiyeli_satir_sonlari_bulunur() {
        let z = z("Yol uzar geceden\nSes gelir bacadan\nBen bir masa\nIşık sızar nereden (hey)\nBen bir masa");
        let k = kafiyeler(&z);
        let son = |s: &str| k[z.iter().position(|x| x.metin == s).unwrap()];
        assert_eq!(son("geceden").unwrap().0, son("nereden").unwrap().0);
        assert_eq!(son("nereden").unwrap().1, 4);
        // Aynı kelime kendisiyle kafiye olmaz, geri vokal satır sonu sayılmaz.
        assert_eq!((son("masa"), son("hey")), (None, None));
        assert_eq!((uyak("yan", "kan"), uyak("kapı", "yapı"), uyak("oda", "ada"), uyak("ev", "su")), (2, 3, 0, 0));
        assert_eq!((uyak("geldi", "verdi"), uyak("ateş", "beleş"), uyak("kalem", "gazel")), (2, 2, 0));
        assert!(kafiyeler(&[]).is_empty());
    }

    #[test]
    fn vurucu_satir_nakarat_degildir() {
        let nakarat = "Yangın gibi yanar ortalık\n";
        let s = format!("{nakarat}Sabah oldu yine burada\n{nakarat}Yol aldım biraz\nPatlar içimde bomba gibi sözlerim\nSonra yine sustum\n{nakarat}");
        let z = z(&s);
        let v = vurucu_satir(&z).unwrap();
        assert_eq!(z[v.start].metin, "Patlar");
        assert_eq!(v.len(), 5);
        assert_eq!(vurucu_satir(&z[..6]), None);
        assert_eq!(sigdir(&z, 0..z.len()).unwrap().len(), 9);
        assert_eq!(sigdir(&z, 3..3), None);
        assert_eq!(sigdir(&z, 3..999), None);
    }
}
