//! Bilinen sözleri vokale oturtma: Parseh CTC modeli ve Viterbi.

use anyhow::Result;
use ort::session::{Session, builder::GraphOptimizationLevel};
use ort::value::Tensor;
use std::path::Path;

pub const HZ: u32 = 16_000;
const ADIM: usize = 320;
/// Bir karenin süresi (sn).
pub const KARE: f32 = ADIM as f32 / HZ as f32;
pub const HARF: usize = 38;
/// Parça aranırken bir harfi oturtmanın karşılığı: kötü duyulan sözler atlanmasın.
const HARF_PAYI: f32 = 1.5;
/// Sözlerde olmayan sese verilen puan indirimi.
const SERBEST: f32 = -1.5;

pub type Olasilik = [f32; HARF];

fn harf_no(h: char) -> Option<usize> {
    Some(match h {
        'a'..='z' => h as usize - 'a' as usize + 6,
        'ç' => 32,
        'ö' => 33,
        'ü' => 34,
        'ğ' => 35,
        'ı' => 36,
        'ş' => 37,
        _ => return None,
    })
}

/// Her 20 ms için harf olasılıkları (log).
pub fn olasiliklar(model: &Path, ses: &[f32], ilerleme: &dyn Fn(f32)) -> Result<Vec<Olasilik>> {
    const PARCA: usize = 20 * HZ as usize;
    const PAY: usize = 2 * HZ as usize;
    let is = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(2));
    let mut oturum = Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_intra_threads(is)?
        .commit_from_file(model)?;
    let mut hepsi = Vec::with_capacity(ses.len() / ADIM + 1);
    for bas in (0..ses.len()).step_by(PARCA) {
        let s = bas.saturating_sub(PAY);
        let e = (bas + PARCA + PAY).min(ses.len());
        let mut y = ses[s..e].to_vec();
        y.resize(y.len().max(HZ as usize), 0.0);
        let ort_ = y.iter().sum::<f32>() / y.len() as f32;
        let sapma = (y.iter().map(|x| (x - ort_).powi(2)).sum::<f32>() / y.len() as f32 + 1e-7).sqrt();
        y.iter_mut().for_each(|x| *x = (*x - ort_) / sapma);
        let girdi = Tensor::from_array(([1, y.len()], y))?;
        let cikti = oturum.run(ort::inputs!["input_values" => girdi])?;
        let (_, veri) = cikti["logits"].try_extract_tensor::<f32>()?;
        let kareler: Vec<&[f32]> = veri.chunks_exact(HARF).collect();
        let ilk = (bas - s) / ADIM;
        let adet = ((bas + PARCA).min(ses.len()) - bas) / ADIM;
        for i in ilk..ilk + adet {
            let k = kareler[i.min(kareler.len() - 1)];
            let tepe = k.iter().copied().fold(f32::MIN, f32::max);
            let toplam = tepe + k.iter().map(|x| (x - tepe).exp()).sum::<f32>().ln();
            let mut o = [0.0; HARF];
            o.iter_mut().zip(k).for_each(|(o, x)| *o = x - toplam);
            hepsi.push(o);
        }
        ilerleme(((bas + PARCA) as f32 / ses.len() as f32).min(1.0));
    }
    Ok(hepsi)
}

#[derive(Clone, Copy, PartialEq)]
enum Durum {
    /// Kelime arası: sessizlik ya da sözlerde olmayan ses.
    Ara,
    Bos,
    Harf(usize),
}

/// Kelimenin yeri: ilk kare, son karenin sonrası, güven (0-1).
pub type Yer = (usize, usize, f32);

/// Kelimeleri karelere oturtur. `beklenen` verilen kelime o ana (sn) çekilir.
/// Harfi olmayan kelime `None` döner.
pub fn yerlestir(olasilik: &[Olasilik], kelimeler: &[String], beklenen: &[Option<f32>]) -> Vec<Option<Yer>> {
    oturt(olasilik, kelimeler, beklenen, false)
}

/// Sözlerin yalnız bu seste geçen kesintisiz parçasını oturtur; öncesi ve sonrası `None` kalır.
pub fn parcayi_yerlestir(olasilik: &[Olasilik], kelimeler: &[String]) -> Vec<Option<Yer>> {
    oturt(olasilik, kelimeler, &[], true)
}

/// `serbest` ise yol herhangi bir kelimeden başlayıp herhangi birinde bitebilir.
fn oturt(olasilik: &[Olasilik], kelimeler: &[String], beklenen: &[Option<f32>], serbest: bool) -> Vec<Option<Yer>> {
    let mut durum = Vec::new();
    let mut sahibi = Vec::new();
    for (i, k) in kelimeler.iter().enumerate() {
        let harfler: Vec<usize> = k.chars().filter_map(harf_no).collect();
        if harfler.is_empty() {
            continue;
        }
        durum.push(Durum::Ara);
        sahibi.push(i);
        for h in harfler {
            durum.extend([Durum::Bos, Durum::Harf(h)]);
            sahibi.extend([i, i]);
        }
    }
    let mut sonuc = vec![None; kelimeler.len()];
    if durum.is_empty() || olasilik.is_empty() {
        return sonuc;
    }
    durum.push(Durum::Ara);
    sahibi.push(usize::MAX);
    let n = durum.len();
    let harf_mi = |d: Durum| matches!(d, Durum::Harf(_));
    // İki ya da üç durum geriden gelmek serbest mi?
    let atla2: Vec<bool> = (0..n)
        .map(|j| {
            j >= 2
                && match (durum[j - 2], durum[j]) {
                    (Durum::Ara, Durum::Harf(_)) => true,
                    (Durum::Harf(a), Durum::Harf(b)) => a != b,
                    (Durum::Harf(_), Durum::Bos) => durum[j - 1] == Durum::Ara,
                    _ => false,
                }
        })
        .collect();
    let atla3: Vec<bool> = (0..n)
        .map(|j| {
            j >= 3
                && durum[j - 2] == Durum::Ara
                && harf_mi(durum[j])
                && harf_mi(durum[j - 3])
                && durum[j] != durum[j - 3]
        })
        .collect();

    let puan = |t: usize, j: usize, ara: f32| -> f32 {
        let o = &olasilik[t];
        match durum[j] {
            Durum::Ara => ara,
            d => {
                let p = if let Durum::Harf(h) = d { o[h] } else { o[0] };
                let ceza = beklenen.get(sahibi[j]).copied().flatten().map_or(0.0, |b| {
                    ((t as f32 * KARE - b).abs() - 0.4).clamp(0.0, 2.0)
                });
                p - ceza
            }
        }
    };
    let ara_puani = |t: usize| {
        let o = &olasilik[t];
        o[0].max(o.iter().copied().fold(f32::MIN, f32::max) + SERBEST)
    };
    const YOK: f32 = -1e30;
    let kare = olasilik.len();
    let mut iz = vec![0u8; kare * n];
    let ara = ara_puani(0);
    let mut s: Vec<f32> = (0..n)
        .map(|j| {
            // İlk kare arada, kelimenin ilk harfinden önce ya da o harfte olabilir.
            let basta = (0..3).any(|g| j >= g && durum[j - g] == Durum::Ara && (g < 2 || harf_mi(durum[j])));
            if j < 3 || serbest && basta { puan(0, j, ara) } else { YOK }
        })
        .collect();
    let mut yeni = vec![YOK; n];
    for t in 1..kare {
        let ara = ara_puani(t);
        for j in 0..n {
            let (mut en, mut k) = (s[j], 0u8);
            if j >= 1 && s[j - 1] > en {
                (en, k) = (s[j - 1], 1);
            }
            if atla2[j] && s[j - 2] > en {
                (en, k) = (s[j - 2], 2);
            }
            if atla3[j] && s[j - 3] > en {
                (en, k) = (s[j - 3], 3);
            }
            iz[t * n + j] = k;
            // Harfe yeni girildiyse karşılığı bir kez verilir.
            let pay = if serbest && k > 0 && harf_mi(durum[j]) { HARF_PAYI } else { 0.0 };
            yeni[j] = if en <= YOK { YOK } else { en + pay + puan(t, j, ara) };
        }
        std::mem::swap(&mut s, &mut yeni);
    }
    let mut j = if s[n - 1] >= s[n - 2] { n - 1 } else { n - 2 };
    if serbest {
        // Kelimenin son harfi ya da ardındaki ara.
        let bitis = |j: usize| durum[j] == Durum::Ara || durum[j + 1] == Durum::Ara;
        j = (0..n).filter(|&j| bitis(j)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap_or(j);
    }
    if s[j] <= YOK {
        return sonuc; // Ses, sözler için fazla kısa.
    }
    let mut toplam = vec![(0.0f32, 0usize); kelimeler.len()];
    for t in (0..kare).rev() {
        if let Durum::Harf(h) = durum[j] {
            let i = sahibi[j];
            let yer: &mut Yer = sonuc[i].get_or_insert((t, t + 1, 0.0));
            yer.0 = t;
            toplam[i].0 += olasilik[t][h];
            toplam[i].1 += 1;
        }
        j -= iz[t * n + j] as usize;
    }
    for (y, (p, a)) in sonuc.iter_mut().zip(toplam) {
        if let Some(y) = y {
            y.2 = (p / a as f32).exp();
        }
    }
    sonuc
}

#[cfg(test)]
pub(crate) mod testler {
    use super::*;

    /// Verilen harfleri verilen karelere koyan yapay olasılık.
    pub(crate) fn yapay(kare: usize, harfler: &[(usize, char)]) -> Vec<Olasilik> {
        let mut o = vec![[-8.0; HARF]; kare];
        o.iter_mut().for_each(|k| k[0] = -0.01);
        for &(t, h) in harfler {
            o[t][0] = -5.0;
            o[t][harf_no(h).unwrap()] = -0.05;
        }
        o
    }

    pub(crate) fn dizi(t: usize, k: &str) -> Vec<(usize, char)> {
        k.chars().enumerate().map(|(i, h)| (t + i * 2, h)).collect()
    }

    fn sozler(k: &[&str]) -> Vec<String> {
        k.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn kelimeler_yerine_oturur() {
        let h = [dizi(10, "her"), dizi(30, "kurşun"), dizi(80, "eti")].concat();
        let y = yerlestir(&yapay(120, &h), &sozler(&["her", "kurşun", "eti"]), &[]);
        let bas: Vec<_> = y.iter().map(|y| y.unwrap().0).collect();
        assert_eq!(bas, [10, 30, 80]);
        assert!(y.iter().all(|y| y.unwrap().2 > 0.9));
    }

    #[test]
    fn sozlerde_olmayan_ses_kaydirmaz() {
        let h = [dizi(10, "her"), dizi(30, "bakneyo"), dizi(60, "yok")].concat();
        let y = yerlestir(&yapay(90, &h), &sozler(&["her", "yok"]), &[]);
        assert_eq!((y[0].unwrap().0, y[1].unwrap().0), (10, 60));
    }

    #[test]
    fn yalniz_duyulan_parca_yerlesir() {
        // Seste ortadaki iki kelime var; önündeki ve ardındaki sözler hiç söylenmiyor.
        let h = [dizi(10, "kurşun"), dizi(50, "eti")].concat();
        let k = sozler(&["yarın", "her", "kurşun", "eti", "sokak", "bizim"]);
        let y = parcayi_yerlestir(&yapay(90, &h), &k);
        let bas: Vec<_> = y.iter().map(|y| y.map(|y| y.0)).collect();
        assert_eq!(bas, [None, None, Some(10), Some(50), None, None]);
        // Sözlerin hepsi duyuluyorsa hiçbiri atlanmaz, hiçbiri duyulmuyorsa hepsi atlanır.
        assert!(parcayi_yerlestir(&yapay(90, &h), &sozler(&["kurşun", "eti"])).iter().all(Option::is_some));
        assert_eq!(parcayi_yerlestir(&yapay(90, &[]), &sozler(&["her", "yok"])), [None, None]);
    }

    #[test]
    fn harfsiz_kelime_ve_kisa_ses() {
        let y = yerlestir(&yapay(40, &dizi(10, "her")), &sozler(&["", "her"]), &[]);
        assert!(y[0].is_none() && y[1].unwrap().0 == 10);
        assert_eq!(yerlestir(&yapay(2, &[]), &sozler(&["merhaba"]), &[]), [None]);
    }

    #[test]
    fn beklenen_an_tekrarlar_arasinda_secer() {
        let h = [dizi(10, "yok"), dizi(300, "yok")].concat();
        let o = yapay(400, &h);
        let y = yerlestir(&o, &sozler(&["yok"]), &[Some(6.0)]);
        assert_eq!(y[0].unwrap().0, 300);
        let y = yerlestir(&o, &sozler(&["yok"]), &[Some(0.2)]);
        assert_eq!(y[0].unwrap().0, 10);
    }
}
