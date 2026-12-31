//! Sözlere göre görselleri seçer, Pixabay'den indirir, sahneye hazırlar.

use crate::anahtar::Anahtarlar;
use crate::cizim::film::{self, Film};
use crate::cizim::foto::{self, Foto};
use crate::cizim::nesne;
use crate::modeller;
use crate::pixabay::{Gorsel as Bulunan, Pixabay, Video};
use crate::sahne::gorsel::{Gorsel, Kaynak, Sus};
use crate::soz::{self, Kelime};
use crate::yonetmen::{self, Hareket, Plan, Secim};
use crate::sozluk;
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// Bir videodaki farklı fotoğraf sayısı; ekran kartı belleğini sınırlar.
const EN_COK: usize = 64;
/// Yinelenen bir arama için en çok bu kadar ayrı fotoğraf alınır.
const CESIT: usize = 4;
/// Pixabay aramaların 24 saat saklanmasını ister.
const TAZE: Duration = Duration::from_secs(24 * 3600);
const DENEME: usize = 6;
/// Aynı anda sürdürülen arama sayısı.
const KOL: usize = 6;

/// Kullanıcının bir kelimenin görseline yaptığı değişiklik.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Degisim {
    /// Videodaki kelimenin sırası.
    pub kelime: usize,
    /// Pixabay numarası; yoksa o kelimede görsel istenmiyor.
    pub foto: Option<u64>,
}

/// Bir kelimede ekrana gelen görselin arayüzde gösterilecek özeti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gorunen {
    pub kelime: usize,
    /// Çizili siluetin numarası yoktur.
    pub foto: Option<u64>,
}

/// İndirilen fotoğrafın önbellekteki yeri.
pub fn foto_yolu(kok: &Path, id: u64) -> PathBuf {
    kok.join(format!("{id}.gorsel"))
}

/// Görsel önbelleğinin klasörü.
pub fn klasor() -> PathBuf {
    modeller::onbellek().join("gorsel")
}

/// Arayüzdeki arama: bulunan fotoğraflardan işe yarayanlar iner, numaraları döner.
pub fn sec_ve_indir(anahtar: &str, sorgu: &str, kok: &Path, adet: usize) -> Result<Vec<u64>> {
    let p = Pixabay::yeni(anahtar)?;
    let mut hepsi = ara(&p, sorgu, kok)?;
    // Kullanıcı aramayı Türkçe de yazabilir.
    if hepsi.len() < adet {
        hepsi.extend(sakla(kok, &format!("{sorgu}|foto|60|tr"), || {
            p.ara(sorgu, &[("image_type", "photo"), ("colors", "transparent"), ("per_page", "60"), ("lang", "tr")])
        })?);
    }
    let mut l = sirala(hepsi.clone(), sorgu, 0);
    // Etiketi tam uymayanlar da sona eklenir: seçimi kullanıcı yapıyor.
    for b in hepsi {
        if l.iter().all(|x| x.id != b.id) {
            l.push(b);
        }
    }
    l.truncate(adet * 2);
    let sonuc = Mutex::new(Vec::new());
    let sira = Mutex::new(l.iter().enumerate());
    std::thread::scope(|s| {
        for _ in 0..KOL {
            s.spawn(|| {
                loop {
                    let Some((i, b)) = sira.lock().unwrap().next() else { return };
                    if sonuc.lock().unwrap().len() >= adet || p.tukendi() {
                        return;
                    }
                    if matches!(foto_al(&p, b, kok), Ok(Ok(_))) {
                        sonuc.lock().unwrap().push((i, b.id));
                    }
                }
            });
        }
    });
    let mut s = sonuc.into_inner().unwrap();
    s.sort();
    s.truncate(adet);
    Ok(s.into_iter().map(|x| x.1).collect())
}

#[derive(Default)]
pub struct Hazir {
    pub gorseller: Vec<Gorsel>,
    pub fotolar: Vec<Foto>,
    /// Fotoğrafların Pixabay numaraları, aynı sırayla.
    pub kimlikler: Vec<u64>,
    /// Kelime sırası ve film sırası.
    pub zeminler: Vec<(usize, u16)>,
    pub filmler: Vec<Film>,
    /// Claude'un seçtiği en vurucu satırın ilk ve son kelimesi.
    pub vurucu: Option<(usize, usize)>,
    /// Kullanıcıya iletilecek aksaklık.
    pub uyari: Option<String>,
}

impl Hazir {
    pub fn sus(&self) -> Sus<'_> {
        Sus { gorseller: &self.gorseller, zeminler: &self.zeminler, vurucu: self.vurucu, ..Default::default() }
    }

    /// Kurguda gerçekten görünen görseller.
    pub fn gorunenler(&self, kelimeler: &[usize]) -> Vec<Gorunen> {
        let foto = |k: &Gorsel| match k.kaynak {
            Some((Kaynak::Foto(n), _)) => self.kimlikler.get(usize::from(n)).copied(),
            _ => None,
        };
        self.gorseller.iter().filter(|g| kelimeler.contains(&g.kelime)).map(|g| Gorunen { kelime: g.kelime, foto: foto(g) }).collect()
    }

    fn degistir(&mut self, d: &Degisim, kok: &Path) {
        let eski = self.gorseller.iter().position(|g| g.kelime == d.kelime).map(|i| self.gorseller.remove(i));
        let Some(id) = d.foto else { return };
        // Dosya silinmişse kelime görselsiz kalır.
        let Some(f) = std::fs::read(foto_yolu(kok, id)).ok().and_then(|v| Foto::yeni(&v).ok()) else { return };
        let kaynak = Some((Kaynak::Foto(self.fotolar.len() as u16), f.boyut));
        self.fotolar.push(f);
        self.kimlikler.push(id);
        const SIRA: [Hareket; 4] = [Hareket::Otur, Hareket::Atar, Hareket::Ucar, Hareket::Duser];
        let (hareket, siren) = eski.map_or((SIRA[d.kelime % SIRA.len()], false), |g| (g.hareket, g.siren));
        self.gorseller.push(Gorsel { kelime: d.kelime, kaynak, hareket, siren, elle: true });
        self.gorseller.sort_by_key(|g| g.kelime);
    }
}

fn oku<T: DeserializeOwned>(y: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(y).ok()?).ok()
}

fn yaz(y: &Path, veri: &[u8]) {
    // Önbellek yazılamazsa iş yine sürer.
    let _ = y.parent().map(std::fs::create_dir_all);
    // Aynı dosyayı iki iş parçacığı birden indirebilir; geçici adlar ayrıdır.
    static SIRA: AtomicUsize = AtomicUsize::new(0);
    let g = y.with_extension(format!("{}-{}.yarim", std::process::id(), SIRA.fetch_add(1, Ordering::Relaxed)));
    if std::fs::write(&g, veri).is_ok() {
        let _ = std::fs::rename(&g, y);
    }
}

/// Claude'a verilen görev değişince artar; eski planlar kullanılmaz.
const PLAN_SURUMU: u32 = 3;

/// Aynı sözler Claude'a bir kez sorulur.
fn claude_sec(anahtar: &str, k: &[Kelime], kok: &Path) -> Result<Plan> {
    let metin: String = k.iter().map(|k| format!("{} {}\n", k.satir, k.metin)).collect();
    let y = kok.join(format!("plan-{PLAN_SURUMU}-{}.json", modeller::ozet(metin.as_bytes())));
    if let Some(s) = oku(&y) {
        return Ok(s);
    }
    let s = yonetmen::sec(anahtar, k)?;
    yaz(&y, &serde_json::to_vec(&s)?);
    Ok(s)
}

/// Aramanın sonucu diskte tazeyse yeniden sorulmaz.
fn sakla<T: Serialize + DeserializeOwned>(kok: &Path, ad: &str, sor: impl FnOnce() -> Result<Vec<T>>) -> Result<Vec<T>> {
    let y = kok.join(format!("ara-{}.json", modeller::ozet(ad.as_bytes())));
    let yas = std::fs::metadata(&y).and_then(|m| m.modified()).ok().and_then(|z| SystemTime::now().duration_since(z).ok());
    if yas.is_some_and(|y| y < TAZE)
        && let Some(s) = oku(&y)
    {
        return Ok(s);
    }
    let s = sor()?;
    yaz(&y, &serde_json::to_vec(&s)?);
    Ok(s)
}

fn ara(p: &Pixabay, sorgu: &str, kok: &Path) -> Result<Vec<Bulunan>> {
    sakla(kok, &format!("{sorgu}|foto|60"), || {
        p.ara(sorgu, &[("image_type", "photo"), ("colors", "transparent"), ("per_page", "60")])
    })
}

/// Aranan yerin videolarından birini bulanık filme çevirir.
fn film_bul(p: &Pixabay, sorgu: &str, kok: &Path, tohum: u64) -> Result<Option<Film>> {
    let mut b: Vec<Video> = sakla(kok, &format!("{sorgu}|video"), || p.video_ara(sorgu))?;
    b.retain(|b| !b.videos.tiny.url.is_empty());
    let ilk = b.len().min(5);
    if ilk > 0 {
        b[..ilk].rotate_left((tohum % ilk as u64) as usize);
    }
    for b in b.iter().take(3) {
        let y = kok.join(format!("{}.film", b.id));
        if !y.exists() {
            match p.film_indir(&b.videos.tiny.url) {
                Ok(v) => yaz(&y, &v),
                Err(e) if p.tukendi() => return Err(e),
                Err(_) => continue,
            }
        }
        match Film::oku(&y) {
            Ok(f) => return Ok(Some(f)),
            // Bozuk inmiş olabilir; bir dahakine yeniden iner.
            Err(_) => drop(std::fs::remove_file(&y)),
        }
    }
    Ok(None)
}

/// Bu etiketlerden biri varsa görsel gerçek bir fotoğraf değildir ya da nesnenin oyuncağıdır.
const ISTENMEYEN: &[&str] = &[
    "toy", "figurine", "miniature", "model", "doll", "plush", "teddy", "caricature", "cartoon", "comic", "funny", "humor",
    "clipart", "clip art", "drawing", "illustration", "vector", "icon", "symbol", "logo", "emoji", "sticker", "sketch",
    "render", "rendering", "3d", "diversity", "people", "collage", "set", "collection", "lego", "playmobil", "sculpture", "statue", "costume", "mask", "embroidered", "wallpapers",
];

/// Pixabay etiketleri önem sırasıyla verir: aranan nesne ilk sıralardaysa fotoğrafın konusu odur.
/// Küçük puan iyidir; nesne geride kalıyorsa ya da istenmeyen etiket varsa görsel elenir.
fn puan(tags: &str, sorgu: &str) -> Option<usize> {
    let sade = |s: &str| s.to_lowercase().replace('-', " ").split_whitespace().map(|s| s.trim_end_matches('s').to_string()).collect::<Vec<_>>();
    let etiketler: Vec<Vec<String>> = tags.split(',').map(sade).collect();
    let aranan = sade(sorgu);
    if etiketler.iter().any(|e| {
        let e = e.join(" ");
        ISTENMEYEN.iter().any(|i| {
            let i = sade(i).join(" ");
            format!(" {e} ").contains(&format!(" {i} ")) && !aranan.contains(&i)
        })
    }) {
        return None;
    }
    // Etiket nesnenin tam adıysa öne geçer; adın sözleri ayrı etiketlere de dağılmış olabilir.
    let tam = etiketler.iter().position(|e| *e == aranan);
    let dagilmis = || {
        let y: Option<Vec<usize>> = aranan.iter().map(|a| etiketler.iter().position(|e| e.contains(a))).collect();
        y.and_then(|y| y.into_iter().max()).map(|y| y + 1)
    };
    tam.or_else(dagilmis).filter(|y| *y <= 2)
}

/// En uygun görseller önde; her video tohumuna göre aralarından başkasıyla başlar.
fn sirala(b: Vec<Bulunan>, sorgu: &str, tohum: u64) -> Vec<Bulunan> {
    let mut p: Vec<(usize, Bulunan)> = b.into_iter().filter_map(|b| Some((puan(&b.tags, sorgu)?, b))).collect();
    p.sort_by_key(|p| p.0);
    let sinir = p.first().map_or(0, |p| p.0 + 1);
    let ilk = p.iter().filter(|x| x.0 <= sinir).count().min(4);
    if ilk > 0 {
        p[..ilk].rotate_left((tohum % ilk as u64) as usize);
    }
    p.into_iter().map(|p| p.1).collect()
}

/// Görseli önbellekten ya da ağdan alıp keser. İç hata yalnız bu görselin işe yaramadığını söyler.
fn foto_al(p: &Pixabay, b: &Bulunan, kok: &Path) -> Result<Result<Foto>> {
    let y = foto_yolu(kok, b.id);
    let v = match std::fs::read(&y) {
        Ok(v) => v,
        Err(_) => {
            let v = p.indir(&b.buyuk)?;
            yaz(&y, &v);
            v
        }
    };
    // Beklenmedik bir dosya bütün videoyu durdurmasın.
    let f = std::panic::catch_unwind(|| Foto::yeni(&v)).unwrap_or_else(|_| Err(anyhow!("Görsel işlenemedi.")));
    if f.is_err() && !foto::acilir(&v) {
        let _ = std::fs::remove_file(&y);
    }
    Ok(f)
}

/// Önce tam ad, yetmezse genel ad denenir. Çizimler oyuncak gibi durduğundan yalnız fotoğraf aranır.
/// Söz yineleniyorsa her gelişine ayrı fotoğraf bulunur.
fn foto_bul(p: &Pixabay, s: &Secim, adet: usize, kok: &Path, tohum: u64) -> Result<Vec<(u64, Foto)>> {
    let mut l: Vec<(u64, Foto)> = Vec::new();
    for sorgu in [&s.arama, &s.yedek] {
        if sorgu.trim().is_empty() {
            continue;
        }
        let adaylar = match ara(p, sorgu, kok) {
            Ok(a) => sirala(a, sorgu, tohum),
            Err(_) if !l.is_empty() => break,
            Err(e) => return Err(e),
        };
        for b in adaylar.iter().take(DENEME + adet) {
            if l.len() >= adet {
                break;
            }
            if l.iter().any(|x| x.0 == b.id) {
                continue;
            }
            match foto_al(p, b, kok) {
                Ok(Ok(f)) => l.push((b.id, f)),
                Err(e) if p.tukendi() && l.is_empty() => return Err(e),
                Err(_) if p.tukendi() => break,
                _ => {}
            }
        }
    }
    Ok(l)
}

/// Aynı görselin `tur`. yeniden gelişindeki hareketi; ilkinde kendi hareketidir.
fn baska_hareket(h: Hareket, tur: usize) -> Hareket {
    use Hareket::*;
    const SIRA: [Hareket; 5] = [Atar, Yagar, Ucar, Duser, Doner];
    if tur == 0 {
        return h;
    }
    let mut l = SIRA.iter().filter(|x| **x != h).cycle();
    *l.nth(tur - 1).unwrap_or(&Otur)
}

/// Videoda yalnız `kapsam` kelimeleri varsa plan bütün sözlerle kurulur, yalnız onların görselleri iner.
pub fn hazirla(
    sozler: &str,
    kapsam: Option<Range<usize>>,
    degisen: &[Degisim],
    a: &Anahtarlar,
    kok: &Path,
    tohum: u64,
    ilerleme: &(dyn Fn(f32) + Sync),
) -> Hazir {
    let mut k = soz::coz(sozler);
    let mut h = Hazir::default();
    if a.kilitli {
        h.uyari = Some("Anahtarlık açılamadı; görseller anahtarlar olmadan seçildi.".into());
    }
    ilerleme(0.0);
    let mut claude = false;
    let mut plan = match &a.claude {
        Some(c) if !k.is_empty() => match claude_sec(c, &k, kok) {
            Ok(p) => {
                claude = true;
                p
            }
            Err(e) => {
                h.uyari = Some(e.to_string());
                sozluk::sec(&k)
            }
        },
        _ => sozluk::sec(&k),
    };
    if let Some(r) = kapsam {
        k = k[r.start.min(k.len())..r.end.min(k.len())].to_vec();
        kapsa(&mut plan, r);
    }
    let Plan { secimler, zeminler, vurucu } = plan;
    h.vurucu = vurucu.map(|v| (v.ilk, v.son));
    ilerleme(0.3);
    // Her ayrı arama ve şarkıda kaç kez geçtiği.
    let mut farkli: Vec<(&Secim, usize)> = Vec::new();
    for s in &secimler {
        if let Some(f) = farkli.iter_mut().find(|f| f.0.arama == s.arama) {
            f.1 = (f.1 + 1).min(CESIT);
        } else if farkli.len() < EN_COK {
            farkli.push((s, 1));
        }
    }
    // Sınır aşılacaksa önce yinelenenlerin çeşidi azalır.
    while farkli.iter().map(|f| f.1).sum::<usize>() > EN_COK {
        farkli.iter_mut().max_by_key(|f| f.1).unwrap().1 -= 1;
    }
    let mut bulunan: Vec<Vec<(u64, Foto)>> = farkli.iter().map(|_| Vec::new()).collect();
    if let Some(p) = a.pixabay.as_ref().and_then(|p| Pixabay::yeni(p).ok()) {
        // Filmler azdır ve bütün zemini doldurur; aramaları önce başlar.
        let mut adlar: Vec<&str> = Vec::new();
        for z in &zeminler {
            if adlar.len() < film::EN_COK && !adlar.contains(&z.arama.as_str()) {
                adlar.push(&z.arama);
            }
        }
        let hata = Mutex::new(None);
        let biten = Mutex::new(0usize);
        let isler = Mutex::new(farkli.iter().zip(&mut bulunan));
        // Film bulunamazsa zemin kendi renginde kalır.
        let inen: Vec<Option<Film>> = std::thread::scope(|k| {
            let filmler: Vec<_> =
                adlar.iter().map(|ad| k.spawn(|| film_bul(&p, ad, kok, tohum).ok().flatten())).collect();
            for _ in 0..KOL {
                k.spawn(|| {
                    loop {
                        let Some((&(s, adet), yer)) = isler.lock().unwrap().next() else { return };
                        // Anahtar ya da ağ sorunluysa kalanları denemenin yararı yoktur.
                        if hata.lock().unwrap().is_some() {
                            return;
                        }
                        match foto_bul(&p, s, adet, kok, tohum) {
                            Ok(f) => *yer = f,
                            Err(e) => *hata.lock().unwrap() = Some(e.to_string()),
                        }
                        let mut b = biten.lock().unwrap();
                        *b += 1;
                        ilerleme(0.3 + 0.7 * *b as f32 / farkli.len() as f32);
                    }
                });
            }
            filmler.into_iter().map(|i| i.join().unwrap_or(None)).collect()
        });
        for (ad, f) in adlar.iter().zip(inen) {
            if let Some(f) = f {
                let no = h.filmler.len() as u16;
                h.filmler.push(f);
                h.zeminler.extend(zeminler.iter().filter(|z| z.arama == *ad).map(|z| (z.kelime, no)));
            }
        }
        h.zeminler.sort();
        let hata = hata.into_inner().unwrap();
        h.uyari = h.uyari.take().or(hata);
    }
    let mut kaynaklar = Vec::new();
    for ((s, _), f) in farkli.iter().zip(bulunan) {
        let k: Vec<(Kaynak, [f32; 2])> = if f.is_empty() {
            // Sözlükten seçildiyse siluet bellidir. Claude'un seçimi ise kelimenin düz anlamına çevrilmez.
            (!claude).then(|| sozluk::kelime_silueti(&soz::sade(&k[s.kelime].metin))).flatten()
                .or_else(|| sozluk::siluet(&s.arama))
                .or_else(|| sozluk::siluet(&s.yedek))
                .and_then(nesne::no)
                .map(|n| (Kaynak::Siluet(n), nesne::boyut(n)))
                .into_iter()
                .collect()
        } else {
            f.into_iter()
                .map(|(id, f)| {
                    let k = (Kaynak::Foto(h.fotolar.len() as u16), f.boyut);
                    h.kimlikler.push(id);
                    h.fotolar.push(f);
                    k
                })
                .collect()
        };
        kaynaklar.push((&s.arama, k));
    }
    let mut gelis: HashMap<&str, usize> = HashMap::new();
    for s in &secimler {
        let n = gelis.entry(&s.arama).or_default();
        let l = kaynaklar.iter().find(|k| *k.0 == s.arama).map_or(&[][..], |k| &k.1);
        // Yinelenen söz her gelişinde başka fotoğraf, fotoğraflar bitince başka hareket alır.
        let k = (!l.is_empty()).then(|| l[*n % l.len()]);
        let hareket = if l.is_empty() || s.siren { s.hareket } else { baska_hareket(s.hareket, *n / l.len()) };
        *n += 1;
        if k.is_some() || s.siren {
            h.gorseller.push(Gorsel { kelime: s.kelime, kaynak: k, hareket, siren: s.siren, elle: false });
        }
    }
    for d in degisen {
        h.degistir(d, kok);
    }
    ilerleme(1.0);
    h
}

/// Görsel istenmeyen video: ağa çıkılmaz, sözler Claude'a gitmez. Siren sözlerinin ışığı ve
/// düzeltme ekranında elle eklenen görseller kalır.
pub fn gorselsiz(sozler: &str, kapsam: Option<Range<usize>>, degisen: &[Degisim], kok: &Path) -> Hazir {
    let mut plan = sozluk::sec(&soz::coz(sozler));
    if let Some(r) = kapsam {
        kapsa(&mut plan, r);
    }
    let isik = |s: &Secim| Gorsel { kelime: s.kelime, kaynak: None, hareket: s.hareket, siren: true, elle: false };
    let mut h = Hazir { gorseller: plan.secimler.iter().filter(|s| s.siren).map(isik).collect(), ..Default::default() };
    for d in degisen {
        h.degistir(d, kok);
    }
    h
}

/// Planı kelime aralığına indirir; numaralar aralığın başından sayılır.
fn kapsa(p: &mut Plan, r: Range<usize>) {
    p.vurucu = p.vurucu.filter(|v| r.contains(&v.ilk) && r.contains(&v.son)).map(|v| yonetmen::Vurucu { ilk: v.ilk - r.start, son: v.son - r.start });
    // Bölüm başlarken süren zemin görüntüsü ilk kelimeyle gelir.
    if let Some(z) = p.zeminler.iter_mut().rev().find(|z| z.kelime <= r.start) {
        z.kelime = r.start;
    }
    p.zeminler.retain(|z| r.contains(&z.kelime));
    p.secimler.retain(|s| r.contains(&s.kelime));
    p.zeminler.iter_mut().for_each(|z| z.kelime -= r.start);
    p.secimler.iter_mut().for_each(|s| s.kelime -= r.start);
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn anahtarsiz_siluet_kullanilir() {
        let g = tempfile::tempdir().unwrap();
        let h = hazirla("Polis geldi kapıya\nyürüdüm gittim", None, &[], &Anahtarlar::default(), g.path(), 1, &|_| ());
        assert_eq!(h.gorseller.iter().map(|g| (g.kelime, g.siren)).collect::<Vec<_>>(), [(0, true), (2, false)]);
        assert!(h.fotolar.is_empty() && h.uyari.is_none());
        assert!(matches!(h.gorseller[0].kaynak, Some((Kaynak::Siluet(_), _))));
    }

    #[test]
    fn gorsel_istenmezse_yalniz_elle_secilen_gelir() {
        let g = tempfile::tempdir().unwrap();
        std::fs::write(foto_yolu(g.path(), 7), foto::ornek_png()).unwrap();
        let hazir = |d: &[Degisim]| gorselsiz("kurt gördüm\npolis geldi\nyürüdüm gittim", Some(2..6), d, g.path());
        let h = hazir(&[]);
        assert_eq!(h.gorseller.iter().map(|g| (g.kelime, g.siren, g.kaynak)).collect::<Vec<_>>(), [(0, true, None)]);
        assert!(h.fotolar.is_empty() && h.filmler.is_empty() && h.zeminler.is_empty());
        let h = hazir(&[Degisim { kelime: 3, foto: Some(7) }]);
        assert_eq!(h.gorunenler(&[3]), [Gorunen { kelime: 3, foto: Some(7) }]);
    }

    #[test]
    fn claude_secimi_kelimenin_duz_anlamina_donmez() {
        let g = tempfile::tempdir().unwrap();
        let sozler = "kurt gördüm\nkurt";
        // Claude'un yanıtı önbellekte; ağa çıkılmaz.
        let metin: String = soz::coz(sozler).iter().map(|k| format!("{} {}\n", k.satir, k.metin)).collect();
        let secim = |kelime, arama: &str| Secim { kelime, arama: arama.into(), yedek: String::new(), hareket: Hareket::Otur, siren: false };
        let p = Plan { secimler: vec![secim(0, "empty chair"), secim(2, "police siren")], ..Default::default() };
        yaz(&g.path().join(format!("plan-{PLAN_SURUMU}-{}.json", modeller::ozet(metin.as_bytes()))), &serde_json::to_vec(&p).unwrap());
        let a = Anahtarlar { claude: Some("x".into()), ..Default::default() };
        let h = hazirla(sozler, None, &[], &a, g.path(), 1, &|_| ());
        let siren = nesne::no("siren").unwrap();
        assert_eq!(h.gorseller.iter().map(|g| (g.kelime, g.kaynak.map(|k| k.0))).collect::<Vec<_>>(), [(2, Some(Kaynak::Siluet(siren)))]);
        assert!(h.uyari.is_none());
    }

    #[test]
    fn bolum_ve_elle_secilen_gorsel() {
        let g = tempfile::tempdir().unwrap();
        std::fs::write(foto_yolu(g.path(), 7), foto::ornek_png()).unwrap();
        let hazir = |d: &[Degisim]| {
            hazirla("kurt gördüm\npolis geldi\nyürüdüm gittim", Some(2..6), d, &Anahtarlar::default(), g.path(), 1, &|_| ())
        };
        // Yalnız bölümün sözleri; numaralar bölümün başından sayılır.
        assert_eq!(hazir(&[]).gorseller.iter().map(|g| g.kelime).collect::<Vec<_>>(), [0]);
        let d = |kelime, foto| Degisim { kelime, foto };
        let h = hazir(&[d(0, None), d(3, Some(7)), d(2, Some(99))]);
        assert_eq!(h.gorunenler(&[0, 1, 2, 3]), [Gorunen { kelime: 3, foto: Some(7) }]);
        assert!(h.gorseller[0].elle && h.gorunenler(&[1]).is_empty());
        let mut p = Plan { zeminler: [1, 3, 9].map(|kelime| yonetmen::Zemin { kelime, arama: "x".into() }).into(), ..Default::default() };
        kapsa(&mut p, 2..6);
        assert_eq!(p.zeminler.iter().map(|z| z.kelime).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn yinelenen_soz_ayni_gorunmez() {
        let g = tempfile::tempdir().unwrap();
        // Arama sonuçları ve dosyalar önbellekte; ağa çıkılmaz.
        let l: Vec<Bulunan> = (0..5)
            .map(|id| Bulunan { id, tur: "photo".into(), tags: "wolf".into(), adres: String::new(), buyuk: String::new() })
            .collect();
        sakla(g.path(), "wolf|foto|60", || Ok(l)).unwrap();
        for i in 0..5 {
            std::fs::write(g.path().join(format!("{i}.gorsel")), foto::ornek_png()).unwrap();
        }
        let p = Pixabay::sinama("http://127.0.0.1:9/");
        let s = &sozluk::sec(&soz::coz("kurt")).secimler[0];
        assert_eq!(foto_bul(&p, s, 3, g.path(), 0).unwrap().len(), 3);

        // Fotoğraf yokken aynı siluet başka hareketlerle gelir.
        let h = hazirla("kurt\nkurt\nkurt\nkurt", None, &[], &Anahtarlar::default(), g.path(), 1, &|_| ());
        let hareketler: Vec<_> = h.gorseller.iter().map(|g| g.hareket).collect();
        assert_eq!(hareketler, [Hareket::Otur, Hareket::Atar, Hareket::Yagar, Hareket::Ucar]);
    }

    #[test]
    fn kesik_baglanti_videoyu_bekletmez() {
        // Aramayı yanıtlar, indirmeleri yarıda keser.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let kok = format!("http://{}/", l.local_addr().unwrap());
        let k = kok.clone();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            for mut s in l.incoming().flatten() {
                let mut t = [0; 2048];
                let n = s.read(&mut t).unwrap_or(0);
                if String::from_utf8_lossy(&t[..n]).contains("q=") {
                    let g: Vec<String> = (0..9)
                        .map(|i| format!(r#"{{"id":{i},"type":"photo","tags":"police car","webformatURL":"","largeImageURL":"{k}{i}"}}"#))
                        .collect();
                    let v = format!(r#"{{"hits":[{}]}}"#, g.join(","));
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{v}", v.len());
                }
            }
        });
        let g = tempfile::tempdir().unwrap();
        let p = Pixabay::sinama(&kok);
        let s = &sozluk::sec(&soz::coz("polis")).secimler[0];
        assert!(foto_bul(&p, s, 1, g.path(), 0).is_err());
        assert!(p.tukendi());
        assert!(std::fs::read_dir(g.path()).unwrap().flatten().all(|d| d.path().extension().is_some_and(|u| u == "json")));
    }

    #[test]
    fn bozuk_dosya_saklanmaz_uygunsuz_saklanir() {
        let g = tempfile::tempdir().unwrap();
        let p = Pixabay::sinama("http://127.0.0.1:9/");
        let b = |id| Bulunan { id, tur: "photo".into(), tags: String::new(), adres: String::new(), buyuk: String::new() };
        std::fs::write(g.path().join("1.gorsel"), b"bozuk").unwrap();
        std::fs::write(g.path().join("2.gorsel"), foto::ornek_png()).unwrap();
        assert!(foto_al(&p, &b(1), g.path()).unwrap().is_err());
        assert!(!g.path().join("1.gorsel").exists());
        assert!(foto_al(&p, &b(2), g.path()).unwrap().is_ok());
        assert!(g.path().join("2.gorsel").exists());
    }

    #[test]
    fn etiketi_uymayan_elenir() {
        assert_eq!(puan("wolf, canine, animal", "wolf"), Some(0));
        assert_eq!(puan("canine, wolf, gray-wolf", "wolf"), Some(1));
        assert_eq!(puan("police, police-car, vintage", "police car"), Some(1));
        assert_eq!(puan("car, police, sheriff", "police cars"), Some(2));
        for (t, s) in [
            ("bag, handbag, tote, felt, wolf", "wolf"),
            ("police, police-car, toy-car", "police car"),
            ("police, police-car, figurine", "police car"),
            ("washing-machine, appliance, laundry, drum", "drum"),
            ("car, road", "police car"),
        ] {
            assert_eq!(puan(t, s), None, "{t}");
        }
        assert_eq!(puan("toy, teddy-bear", "toy"), None);
        let b = |id, tags: &str| Bulunan { id, tur: "photo".into(), tags: tags.into(), adres: String::new(), buyuk: String::new() };
        let l = vec![b(1, "a, b, c, wolf"), b(2, "wolf, animal"), b(3, "animal, wolf"), b(4, "bag")];
        let n = |t| sirala(l.clone(), "wolf", t).iter().map(|b| b.id).collect::<Vec<_>>();
        assert_eq!((n(0), n(1)), (vec![2, 3], vec![3, 2]));
        assert!(sirala(vec![], "wolf", 3).is_empty());
    }
}
