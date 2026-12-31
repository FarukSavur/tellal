//! Bir şarkının zamanlanması ve sonucun saklanması.

use crate::hizala::{self, KARE};
use crate::{ayir, eslestir, modeller, sagla, ses, soz};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Zamanli {
    pub metin: String,
    pub satir: usize,
    pub geri: bool,
    /// Düette söyleyenin sırası.
    #[serde(default)]
    pub kisi: Option<u8>,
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
    /// Yalnız bir bölüm istendiyse ilk kelimenin bütün sözlerdeki sırası. Zamanlar bölümün başına göredir.
    #[serde(default)]
    pub ilk: usize,
    /// Bölümün şarkıdaki başı (sn).
    #[serde(default)]
    pub bas: f32,
    /// Bölüm bir satırı ortasından kesiyorsa satırlara uyan en yakın bölüm.
    #[serde(default)]
    pub oneri: Option<(f32, f32)>,
    /// Söylenenler yazılan sözlerin kesintisiz bir parçası değilse söylendiği sırayla sözler.
    /// `kelimeler` ve `ilk` o zaman bu yazıya göredir.
    #[serde(default)]
    pub sozler: Option<String>,
    /// Yazılan sözlerde bulunmayıp seslerden çıkarılan kelime sayısı.
    #[serde(default)]
    pub duyulan: usize,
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
const SURUM: u32 = 4;
/// Saklanan harf olasılıklarının biçimi.
const OLASILIK: u32 = 3;
/// Bundan uzun kayıtta hizalama tablosu belleğe sığmayabilir (sn).
const EN_UZUN: f32 = 20.0 * 60.0;

/// Bölümün iki yanında dinlenen pay (sn): kesilen satırın başı ve sonu bununla bulunur.
const PAY: f32 = 4.0;
/// Bundan kısa bölüm video olmaz (sn).
pub const EN_KISA: f32 = 3.0;

/// Bölümü şarkının içine alır; şarkının tamamıysa `None` döner.
fn bolumu_duzelt(b: Option<(f32, f32)>, sure: f32) -> Result<Option<(f32, f32)>> {
    let Some((a, b)) = b else { return Ok(None) };
    let (a, b) = (a.max(0.0), b.min(sure));
    // Arayüzün en kısa seçimi yuvarlanırken kıl payı kısalabilir.
    if b - a < EN_KISA.min(sure) - 0.02 {
        bail!("Seçilen bölüm çok kısa.");
    }
    Ok((a > 0.3 || b < sure - 0.3).then_some((a, b)))
}

/// Şarkının sözlerini zamanlar. `bolum` verilirse yalnız o aralıkta söylenenler bulunur:
/// sözlerin tamamı da yalnız o bölümünki de verilmiş olabilir. `sabit`: kullanıcı bu sonucu
/// elle düzeltti; saklanan sonuç yeniden sınanmaz, yoksa düzeltmeler başka kelimelere kayar.
pub fn zamanla(
    sarki: &Path,
    sozler: &str,
    bolum: Option<(f32, f32)>,
    sabit: bool,
    ilerleme: impl Fn(Adim, f32) + Clone + Send + 'static,
) -> Result<Sonuc> {
    let kelimeler = soz::coz(sozler);
    if kelimeler.is_empty() {
        bail!("Şarkı sözleri boş.");
    }
    let icerik = std::fs::read(sarki).context("Şarkı dosyası okunamadı.")?;
    let klasor = modeller::onbellek().join(&modeller::ozet(&icerik)[..24]);
    std::fs::create_dir_all(&klasor)?;
    let ek = bolum.map(|(a, b)| format!("-{a:.2}-{b:.2}")).unwrap_or_default();
    let kayit = klasor.join(format!("{SURUM}-{}{ek}.json", &modeller::ozet(sozler.as_bytes())[..16]));
    let eski: Option<Sonuc> =
        std::fs::read(&kayit).ok().and_then(|v| serde_json::from_slice(&v).ok());
    let deneme = match eski {
        Some(mut s) if sabit || !yeniden_sina(&s, modeller::whisper().is_some()) => {
            if bolum.is_none() {
                kopuklari_bagla(&mut s.kelimeler);
            }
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
    let olculen = ses::sure(sarki).unwrap_or(f32::INFINITY);
    if olculen.is_finite() && olculen > EN_UZUN {
        bail!("Şarkı 20 dakikadan uzun. Yalnız istediğin bölümü kesip ver.");
    }
    // Dakikalar süren ayırmadan önce bildirilsin.
    bolumu_duzelt(bolum, olculen)?;
    let ayrik = ayir::ayir(sarki, &klasor, bildir)?;
    ilerleme(Adim::Hizalama, 0.0);
    let tam_sure = ayrik.vokal.len() as f32 / hizala::HZ as f32;
    let bolum = bolumu_duzelt(bolum, tam_sure)?;
    let olasilik = {
        // Başka bölüm seçilince ses yeniden dinlenmez.
        let y = klasor.join(format!("olasilik{OLASILIK}.f32"));
        match ayir::yukle(&y).map(|v| v.as_chunks::<{ hizala::HARF }>().0.to_vec()).filter(|o| !o.is_empty()) {
            Some(o) => o,
            None => {
                let o = hizala::olasiliklar(&model, &ayrik.vokal, &|o| ilerleme(Adim::Hizalama, o * 0.95))?;
                let _ = ayir::yaz(&y, o.as_flattened());
                o
            }
        }
    };
    // Dinlenen kareler: bölümde iki yandan pay bırakılır.
    let kare = match bolum {
        Some((a, b)) => {
            let son = (((b + PAY) / KARE) as usize).min(olasilik.len());
            (((a - PAY).max(0.0) / KARE) as usize).min(son)..son
        }
        None => 0..olasilik.len(),
    };
    let olasilik = &olasilik[kare.clone()];
    let ornek = (hizala::HZ as f32 * KARE) as usize;
    let vokal = &ayrik.vokal[kare.start * ornek..if bolum.is_some() { kare.end * ornek } else { ayrik.vokal.len() }];
    let sure = vokal.len() as f32 / hizala::HZ as f32;
    let mut e = eslestir::bul(olasilik, &kelimeler);
    // Bütün şarkıda yazılan sıra asıldır; ancak belirgin biçimde yanlışsa bırakılır.
    let mut sirali = false;
    if bolum.is_none() {
        let y = hizala::yerlestir(olasilik, &sade, &[]);
        sirali = !e.daha_iyi(&y);
        if sirali {
            e = eslestir::Eslesme { kelimeler: topla(&kelimeler, &y, sure), no: (0..kelimeler.len()).map(Some).collect() };
        }
    }

    ilerleme(Adim::Saglama, 0.0);
    // Whisper bir yardımcıdır; çalışmazsa hizalama yine geçerlidir.
    let (duyulan, deneme) = match sagla::dinle(vokal, &klasor) {
        Ok(d) => (d, deneme),
        Err(h) => {
            eprintln!("sağlama atlandı: {h}");
            (None, deneme + 1)
        }
    };
    let mut eklenen = 0;
    if !sirali {
        e.ele(duyulan.as_deref().unwrap_or_default());
        eklenen = e.doldur(duyulan.as_deref().unwrap_or_default(), olasilik);
    }
    let mut z = std::mem::take(&mut e.kelimeler);
    sagla::duzelt(&mut z, duyulan.as_deref().unwrap_or_default(), olasilik);
    // Yazılmamış sözü kullanıcı gözden geçirsin.
    z.iter_mut().zip(&e.no).for_each(|(k, n)| k.kuskulu |= n.is_none());
    ac(&mut z, sure);
    sirala(&mut z, sure);
    let mut vuruslar = ses::vuruslar(&ayrik.davul, ayir::DAVUL_HZ);
    let mut sure = tam_sure;
    let mut oneri = None;
    if let Some((a, b)) = bolum {
        let kay = kare.start as f32 * KARE;
        z.iter_mut().for_each(|k| (k.bas, k.son) = (k.bas + kay, k.son + kay));
        // Dinlenen payın dışına taşan satırın asıl ucu bilinmez.
        let bitisik = |i: usize, j: usize| kelimeler.get(i).zip(kelimeler.get(j)).is_some_and(|(x, y)| x.satir == y.satir);
        let uc = |n: Option<&Option<usize>>| n.copied().flatten();
        let yarim = (
            uc(e.no.first()).is_some_and(|i| i > 0 && bitisik(i - 1, i)),
            uc(e.no.last()).is_some_and(|i| bitisik(i, i + 1)),
        );
        oneri = satira_uydur(&z, (a, b), yarim, tam_sure);
        let r = bolumdekiler(&z, (a, b));
        z = z[r.clone()].to_vec();
        e.no = e.no[r].to_vec();
        eklenen = e.no.iter().filter(|n| n.is_none()).count();
        sure = b - a;
        for k in &mut z {
            (k.bas, k.son) = ((k.bas - a).max(0.0), (k.son - a).min(sure));
        }
        sirala(&mut z, sure);
        vuruslar.retain(|v| (a..b).contains(&v.0));
        vuruslar.iter_mut().for_each(|v| v.0 -= a);
    } else {
        kopuklari_bagla(&mut z);
    }
    e.kelimeler = z;
    let (ilk, yeni_soz) = match e.bitisik() {
        Some(i) => (i, None),
        None => (0, Some(e.yaziya())),
    };
    let z = e.kelimeler;
    let sonuc = Sonuc { kelimeler: z, vuruslar, sure, saglandi: duyulan.is_some(), deneme, ilk, bas: bolum.map_or(0.0, |b| b.0), oneri, sozler: yeni_soz, duyulan: eklenen };
    std::fs::write(&kayit, serde_json::to_vec(&sonuc)?)?;
    Ok(sonuc)
}

/// Yarısından çoğu bölümün içinde söylenen kelimeler.
fn bolumdekiler(z: &[Zamanli], (a, b): (f32, f32)) -> std::ops::Range<usize> {
    let icte = |k: &Zamanli| (a..b).contains(&((k.bas + k.son) / 2.0));
    match (z.iter().position(icte), z.iter().rposition(icte)) {
        (Some(i), Some(s)) => i..s + 1,
        _ => 0..0,
    }
}

/// `yarim`: ilk satırın başı ya da son satırın sonu dinlenen aralığın dışında kaldı.
/// Bölümün ucu bir satırın ortasındaysa en yakın satır sınırına taşır. Değişiklik gerekmiyorsa `None`.
fn satira_uydur(z: &[Zamanli], (a, b): (f32, f32), yarim: (bool, bool), sure: f32) -> Option<(f32, f32)> {
    let mut satirlar: Vec<(f32, f32)> = Vec::new();
    for (i, k) in z.iter().enumerate() {
        match satirlar.last_mut() {
            Some(s) if z[i - 1].satir == k.satir => s.1 = k.son,
            _ => satirlar.push((k.bas, k.son)),
        }
    }
    let kesik = |x: f32| satirlar.iter().any(|s| s.0 + 0.1 < x && x < s.1 - 0.1);
    let yakin = |x: f32, l: &mut dyn Iterator<Item = f32>| l.min_by(|p, q| (p - x).abs().total_cmp(&(q - x).abs()));
    // Komşu satıra girmeden biraz soluk payı bırakılır.
    let once = |i: usize| (satirlar[i].0 - 0.35).max(if i > 0 { satirlar[i - 1].1 } else { 0.0 });
    let sonra = |i: usize| (satirlar[i].1 + 0.5).min(satirlar.get(i + 1).map_or(sure, |s| s.0));
    let yeni_a = if kesik(a) { yakin(a, &mut (usize::from(yarim.0)..satirlar.len()).map(once))? } else { a };
    let yeni_b = if kesik(b) { yakin(b, &mut (0..satirlar.len() - usize::from(yarim.1)).map(sonra))? } else { b };
    // Arayüz seçimi yüzde bir saniyeye yuvarlar; ikisi aynı kalsın.
    let yuvarla = |x: f32| (x * 100.0).round() / 100.0;
    let (yeni_a, yeni_b) = (yuvarla(yeni_a), yuvarla(yeni_b));
    ((yeni_a - a).abs().max((yeni_b - b).abs()) > 0.02 && yeni_b - yeni_a >= EN_KISA).then_some((yeni_a, yeni_b))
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
                kisi: k.kisi,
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
    fn bolum_satirlara_uyar() {
        let k = |satir, bas: f32| Zamanli { satir, bas, son: bas + 0.5, ..Default::default() };
        let z = [k(0, 10.0), k(0, 11.0), k(0, 12.0), k(1, 14.0), k(1, 15.0), k(2, 20.0), k(2, 21.0)];
        // Başı ilk satırı sonuna yakın kesiyor: bir sonraki satırdan başlanır.
        let (a, b) = satira_uydur(&z, (12.2, 18.0), (false, false), 60.0).unwrap();
        assert!((a - 13.65).abs() < 1e-3 && b == 18.0, "{a} {b}");
        let (a, b) = satira_uydur(&z, (11.4, 21.2), (false, false), 60.0).unwrap();
        assert!((a - 9.65).abs() < 1e-3 && (b - 22.0).abs() < 1e-3, "{a} {b}");
        assert_eq!(satira_uydur(&z, (13.0, 18.0), (false, false), 60.0), None);
        assert_eq!(bolumdekiler(&z, (11.2, 14.2)), 1..3);
        assert_eq!(bolumdekiler(&z, (16.0, 19.0)), 0..0);
        // Başı duyulmayan ilk satıra yaslanılmaz, sonrakinin başına geçilir.
        assert!(satira_uydur(&z, (12.2, 18.0), (true, false), 60.0).is_none_or(|y| y.0 > 12.2));
        assert!(bolumu_duzelt(Some((1.70, 4.70)), 60.0).is_ok());
        assert_eq!(bolumu_duzelt(Some((0.1, 59.9)), 60.0).unwrap(), None);
        assert_eq!(bolumu_duzelt(Some((-1.0, 20.0)), 60.0).unwrap(), Some((0.0, 20.0)));
        assert!(bolumu_duzelt(Some((10.0, 11.0)), 60.0).is_err());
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
        let s = |saglandi, deneme| Sonuc { kelimeler: vec![], vuruslar: vec![], sure: 1.0, saglandi, deneme, ilk: 0, bas: 0.0, oneri: None, sozler: None, duyulan: 0 };
        assert!(yeniden_sina(&s(false, 0), true) && !yeniden_sina(&s(false, 0), false));
        assert!(!yeniden_sina(&s(true, 0), true) && !yeniden_sina(&s(false, 3), true));
    }
}
