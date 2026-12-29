//! Bir şarkının zamanlanması ve sonucun saklanması.

use crate::hizala::{self, KARE};
use crate::{ayir, modeller, sagla, ses, soz};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Zamanli {
    pub metin: String,
    pub satir: usize,
    pub geri: bool,
    pub bas: f32,
    pub son: f32,
    pub guven: f32,
    pub kuskulu: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sonuc {
    pub kelimeler: Vec<Zamanli>,
    pub vuruslar: Vec<(f32, f32)>,
    pub sure: f32,
    /// Whisper'la sınandı mı ve bunun için kaç kez başarısız denendi.
    pub saglandi: bool,
    pub deneme: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Adim {
    Model,
    Ayirma,
    Hizalama,
    Saglama,
    Gorsel,
    Kayit,
}

/// Sonuç biçimi değişince artar; eski kayıtlar kullanılmaz.
const SURUM: u32 = 3;
/// Bundan uzun kayıtta hizalama tablosu belleğe sığmayabilir (sn).
const EN_UZUN: f32 = 20.0 * 60.0;

pub fn zamanla(
    sarki: &Path,
    sozler: &str,
    ilerleme: impl Fn(Adim, f32) + Clone + Send + 'static,
) -> Result<Sonuc> {
    let kelimeler = soz::coz(sozler);
    if kelimeler.is_empty() {
        bail!("Şarkı sözleri boş.");
    }
    let icerik = std::fs::read(sarki).context("Şarkı dosyası okunamadı.")?;
    let klasor = modeller::onbellek().join(&modeller::ozet(&icerik)[..24]);
    std::fs::create_dir_all(&klasor)?;
    let kayit = klasor.join(format!("{SURUM}-{}.json", &modeller::ozet(sozler.as_bytes())[..16]));
    let eski: Option<Sonuc> =
        std::fs::read(&kayit).ok().and_then(|v| serde_json::from_slice(&v).ok());
    let deneme = match eski {
        Some(mut s) if !yeniden_sina(&s, modeller::whisper().is_some()) => {
            kopuklari_bagla(&mut s.kelimeler);
            return Ok(s);
        }
        Some(s) => s.deneme,
        None => 0,
    };
    let sade: Vec<String> = kelimeler.iter().map(|k| soz::sade(&k.metin)).collect();

    let bildir = ilerleme.clone();
    let model = modeller::hizalama(&|o| bildir(Adim::Model, o))?;
    ilerleme(Adim::Ayirma, 0.0);
    let bildir = ilerleme.clone();
    if ses::sure(sarki).is_some_and(|s| s > EN_UZUN) {
        bail!("Şarkı 20 dakikadan uzun. Yalnız istediğin bölümü kesip ver.");
    }
    let ayrik = ayir::ayir(sarki, &klasor, bildir)?;
    ilerleme(Adim::Hizalama, 0.0);
    let olasilik =
        hizala::olasiliklar(&model, &ayrik.vokal, &|o| ilerleme(Adim::Hizalama, o * 0.95))?;
    let sure = ayrik.vokal.len() as f32 / hizala::HZ as f32;
    let yerler = hizala::yerlestir(&olasilik, &sade, &[]);
    let mut z = topla(&kelimeler, &yerler, sure);

    ilerleme(Adim::Saglama, 0.0);
    // Whisper bir yardımcıdır; çalışmazsa hizalama yine geçerlidir.
    let (duyulan, deneme) = match sagla::dinle(&ayrik.vokal, &klasor) {
        Ok(d) => (d, deneme),
        Err(h) => {
            eprintln!("sağlama atlandı: {h}");
            (None, deneme + 1)
        }
    };
    sagla::duzelt(&mut z, duyulan.as_deref().unwrap_or_default(), &olasilik);
    ac(&mut z, sure);
    sirala(&mut z, sure);
    kopuklari_bagla(&mut z);
    let sonuc =
        Sonuc {
            kelimeler: z,
            vuruslar: ses::vuruslar(&ayrik.davul, ayir::DAVUL_HZ),
            sure,
            saglandi: duyulan.is_some(),
            deneme,
        };
    std::fs::write(&kayit, serde_json::to_vec(&sonuc)?)?;
    Ok(sonuc)
}

/// Girişteki bir gürültüye takılan ilk kelimeyi satırının yanına taşır:
/// aynı satır içinde altı saniye susulmaz. İyi duyulan kelimeye ve birden çok
/// uzun arası olan satıra dokunulmaz; böylece ikinci kez çağrılınca bir şey değişmez.
fn kopuklari_bagla(z: &mut [Zamanli]) {
    let satir = z.iter().take_while(|k| k.satir == z[0].satir).count();
    let aralar: Vec<usize> = (1..satir).filter(|&i| z[i].bas - z[i - 1].son > 6.0).collect();
    let [i] = aralar[..] else { return };
    if i > 3 || z[..i].iter().any(|k| k.guven > 0.4) {
        return;
    }
    let sinir = z[i].bas;
    for n in 0..i {
        let sure = (z[n].son - z[n].bas).clamp(0.1, 0.4);
        z[n].son = sinir - 0.4 * (i - 1 - n) as f32;
        z[n].bas = z[n].son - sure;
        z[n].kuskulu = true;
    }
}

/// Sınanmadan saklanan sonuç, araç artık varsa birkaç kez daha denenir.
fn yeniden_sina(s: &Sonuc, arac_var: bool) -> bool {
    !s.saglandi && arac_var && s.deneme < 3
}

/// Yerleri saniyeye çevirir; yeri bulunamayan kelime komşularının arasına konur.
fn topla(kelimeler: &[soz::Kelime], yerler: &[Option<hizala::Yer>], sure: f32) -> Vec<Zamanli> {
    let mut z: Vec<Zamanli> = kelimeler
        .iter()
        .zip(yerler)
        .map(|(k, y)| {
            let (b, s, guven) = y.unwrap_or((usize::MAX, 0, 0.0));
            Zamanli {
                metin: k.metin.clone(),
                satir: k.satir,
                geri: k.geri,
                bas: if y.is_some() { b as f32 * KARE } else { f32::NAN },
                son: s as f32 * KARE,
                guven,
                kuskulu: y.is_none(),
            }
        })
        .collect();
    let mut i = 0;
    while i < z.len() {
        if !z[i].bas.is_nan() {
            i += 1;
            continue;
        }
        let bit = (i..z.len()).find(|&j| !z[j].bas.is_nan()).unwrap_or(z.len());
        let once = if i > 0 { z[i - 1].son } else { 0.0 };
        let sonra = if bit < z.len() { z[bit].bas } else { sure }.max(once);
        let adim = ((sonra - once) / (bit - i) as f32).min(0.4);
        // Öndeki boşlukta kelimeler sonrakine yakın durur.
        let ilk = if i == 0 { sonra - adim * (bit - i) as f32 } else { once };
        for (n, k) in z[i..bit].iter_mut().enumerate() {
            k.bas = ilk + adim * n as f32;
            k.son = k.bas + adim;
        }
        i = bit;
    }
    z
}

/// Hizalamanın birkaç kareye sıkıştırdığı kelimeleri önceki kelimenin ardına yayar.
/// Bu kadar hızlı söylenemezler; yerleri kestirimdir, o yüzden kuşkulu sayılırlar.
fn ac(z: &mut [Zamanli], sure: f32) {
    let sikisik = |k: &Zamanli| k.son - k.bas < 0.018 * k.metin.chars().count() as f32;
    let mut i = 0;
    while i < z.len() {
        let bit = (i..z.len()).find(|&j| !sikisik(&z[j])).unwrap_or(z.len());
        if bit - i >= 2 {
            let once = if i > 0 { z[i - 1].son } else { z[i].bas };
            let sonra = if bit < z.len() { z[bit].bas } else { sure }.max(once);
            let adim = ((sonra - once) / (bit - i) as f32).min(0.4);
            for (n, k) in z[i..bit].iter_mut().enumerate() {
                k.bas = once + adim * n as f32;
                k.son = k.bas + adim;
                k.kuskulu = true;
            }
        }
        i = bit.max(i + 1);
    }
}

/// Zamanlar hiç geri gitmez, şarkının dışına çıkmaz.
pub fn sirala(z: &mut [Zamanli], sure: f32) {
    let mut son = 0.0;
    for k in z.iter_mut() {
        let bas = k.bas.clamp(son, sure.max(son));
        k.kuskulu |= (bas - k.bas).abs() > 0.3;
        k.bas = bas;
        k.son = k.son.max(k.bas + 0.05);
        son = k.bas + 0.02;
    }
    for i in 1..z.len() {
        z[i - 1].son = z[i - 1].son.min(z[i].bas.max(z[i - 1].bas + 0.02));
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kopuk_ilk_kelime_satirina_doner() {
        let k = |satir, bas: f32| Zamanli { satir, bas, son: bas + 0.2, ..Default::default() };
        let mut z = vec![k(0, 2.7), k(0, 36.9), k(0, 37.3), k(1, 50.0)];
        kopuklari_bagla(&mut z);
        assert!((z[0].son - 36.9).abs() < 1e-4 && z[0].bas < z[0].son && z[1].bas == 36.9);
        // Satır bitip müzik çaldıysa dokunulmaz.
        let mut z = vec![k(0, 2.7), k(1, 36.9)];
        kopuklari_bagla(&mut z);
        assert_eq!(z[0].bas, 2.7);
        // İki uzun ara ya da iyi duyulan kelime: gerçekten böyle söylenmiş olabilir.
        let mut z = vec![k(0, 2.7), k(0, 36.9), k(0, 44.5)];
        kopuklari_bagla(&mut z);
        assert_eq!((z[0].bas, z[1].bas), (2.7, 36.9));
        let mut z = vec![Zamanli { guven: 0.9, ..k(0, 2.7) }, k(0, 20.0)];
        kopuklari_bagla(&mut z);
        assert_eq!(z[0].bas, 2.7);
    }

    #[test]
    fn yeri_olmayan_kelime_araya_girer() {
        let k = soz::coz("bir мир iki");
        let z = topla(&k, &[Some((50, 60, 0.9)), None, Some((100, 110, 0.9))], 5.0);
        assert!(z[1].bas >= z[0].son && z[1].bas < z[2].bas && z[1].kuskulu);
        let mut z = topla(&k, &[None, None, None], 5.0);
        sirala(&mut z, 5.0);
        assert!(z.windows(2).all(|w| w[0].bas < w[1].bas));
    }

    #[test]
    fn sikisan_kelimeler_yayilir() {
        let k = |metin: &str, bas: f32, son: f32| Zamanli { metin: metin.into(), bas, son, ..Default::default() };
        let mut z = [k("dönmek", 5.0, 5.6), k("bizi", 8.3, 8.32), k("harp", 8.32, 8.34), k("sor", 14.5, 14.52), k("bak", 20.0, 20.3)];
        ac(&mut z, 30.0);
        assert!((z[1].bas - 5.6).abs() < 1e-3 && (z[3].bas - 6.4).abs() < 1e-3);
        assert!(z[1..4].iter().all(|k| k.kuskulu) && !z[0].kuskulu && !z[4].kuskulu);
        // Tek kısa kelime yerinde kalır.
        let mut z = [k("dönmek", 5.0, 5.6), k("bizi", 8.3, 8.32), k("bak", 20.0, 20.3)];
        ac(&mut z, 30.0);
        assert_eq!(z[1].bas, 8.3);
    }

    #[test]
    fn zamanlar_geri_gitmez() {
        let mut z: Vec<Zamanli> = [1.0, 3.0, 2.0, 9.0]
            .map(|bas| Zamanli { bas, son: bas + 1.5, ..Default::default() })
            .into();
        sirala(&mut z, 5.0);
        assert!(z.windows(2).all(|w| w[0].bas < w[1].bas && w[0].son <= w[1].bas));
        assert!(z[3].bas <= 5.0 && z[2].kuskulu && !z[1].kuskulu);
        let s = |saglandi, deneme| Sonuc { kelimeler: vec![], vuruslar: vec![], sure: 1.0, saglandi, deneme };
        assert!(yeniden_sina(&s(false, 0), true) && !yeniden_sina(&s(false, 0), false));
        assert!(!yeniden_sina(&s(true, 0), true) && !yeniden_sina(&s(false, 3), true));
    }
}
