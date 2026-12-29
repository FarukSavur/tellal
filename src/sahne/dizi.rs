//! Sözleri sahnelere bölme ve her sahneyi kurma.

use super::ara::{Ara, Hava};
use super::gorsel::{Gorsel, Kaynak, Nesne, Sus, bol};
use super::hiz::Hiz;
use super::fizik::{self, Cikis, Cisim, Iz};
use super::oyun::{CARPMA_SURE, CARPMA_X, Devir, Giris, ONCE, Pano, PanoTuru, Sahne, Sozcuk, Tas, Tur};
use super::{Baslik, Bicim, Kurgu, Sacilma, arac::*, yerlesim};
use crate::cizim::kare::{Bicimli, YaziTipi};
use crate::cizim::yazi;
use crate::proje::Zamanli;
use crate::soz;
use crate::sozluk::kokten as soz_kokten;
use crate::yonetmen::Hareket;
use glam::{Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::ops::Range;

/// Bundan uzun sözsüz bölüme ara sahne konur.
const UZUN: f32 = 2.0;
/// Kapanışta adı sözlere ördürmek için gereken süre.
const MOZAIK: f32 = 6.1;

/// Birlikte gösterilecek kelimeler.
fn grupla(z: &[Zamanli]) -> Vec<Range<usize>> {
    let bosluk = |i: usize| z[i].bas - z[i - 1].son;
    let mut g: Vec<Range<usize>> = Vec::new();
    for i in 0..z.len() {
        let yeni = i == 0 || z[i].satir != z[i - 1].satir || bosluk(i) > 1.2;
        match g.last_mut() {
            Some(s) if !yeni => s.end = i + 1,
            _ => g.push(i..i + 1),
        }
    }
    // Uzun satır, ortaya yakın en belirgin duraktan bölünür.
    let mut bolunmus = Vec::new();
    let mut yigin: Vec<_> = g.into_iter().rev().collect();
    while let Some(s) = yigin.pop() {
        if s.len() <= 9 {
            bolunmus.push(s);
            continue;
        }
        let orta = (s.start + s.end) as f32 / 2.0;
        let k = (s.start + 3..s.end - 2)
            .max_by(|&a, &b| {
                let p = |i: usize| bosluk(i) - (i as f32 - orta).abs() * 0.06;
                p(a).total_cmp(&p(b))
            })
            .unwrap_or(s.start + s.len() / 2);
        yigin.push(k..s.end);
        yigin.push(s.start..k);
    }
    // Kısa komşu satırlar birleşir.
    let mut son: Vec<Range<usize>> = Vec::new();
    for s in bolunmus {
        match son.last_mut() {
            Some(o)
                if o.len() + s.len() <= 6
                    && (o.len() <= 2 || s.len() <= 2)
                    && bosluk(s.start) < 0.4
                    && z[s.end - 1].son - z[o.start].bas < 2.6 =>
            {
                o.end = s.end;
            }
            _ => son.push(s),
        }
    }
    son
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Secim {
    Blok,
    Carpisma,
    Tunel,
    Halka,
    Dev,
    Pano(PanoTuru),
}

/// Sözü konuşma balonuna, telefona ya da tabelaya yazdıran kelimeler.
fn pano_sozu(sade: &str) -> Option<PanoTuru> {
    let bas = |l: &[&str]| l.iter().any(|b| sade.starts_with(b));
    if bas(&["konuş", "söyle", "anlat", "sordu", "dedi", "diyor", "cevap"]) {
        Some(PanoTuru::Balon)
    } else if soz_kokten(sade, &["telefon", "mesaj", "ekran", "internet", "instagram"]) {
        Some(PanoTuru::Telefon)
    } else if soz_kokten(sade, &["sokak", "sokağ", "cadde", "mahalle", "şehir", "şehr", "durak", "durağ", "dükkan", "istanbul", "ankara"]) {
        Some(PanoTuru::Tabela)
    } else {
        None
    }
}

/// Zemin üstünde okunan yazı rengi.
fn ustune(c: Vec3) -> Vec3 {
    if isiklilik(c) > 0.22 { Vec3::splat(0.015) } else { Vec3::splat(0.9) }
}

fn isiklilik(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.21, 0.72, 0.07))
}

/// İki nesne arasında en az bu kadar süre geçer.
const NESNE_ARASI: f32 = 1.5;

struct Kurucu<'a> {
    z: &'a [Zamanli],
    bicim: Bicim,
    alan: Vec2,
}

fn tas_ekle(
    taslar: &mut Vec<Tas>,
    kelime: usize,
    y: &yerlesim::Yerli,
    yazi: YaziTipi,
    kay: Vec2,
    renk: Vec3,
    (cizgi, derin, yanki): (bool, f32, usize),
) {
    let n = y.harfler.len();
    for (i, h) in y.harfler.iter().enumerate() {
        let derin = if cizgi { 0.06 } else { derin * y.boy };
        taslar.push(Tas {
            ag: Bicimli { harf: h.harf, yazi, cizgi },
            kelime,
            sira: (i, n),
            yer: (y.harf_yeri(h) + kay).extend(0.0),
            olcek: Vec3::new(y.boy, y.boy, derin),
            boyut: Vec3::new(h.en * y.boy, h.boy * y.boy, derin),
            renk,
            yanki,
            levha: false,
        });
    }
}

fn kutu(y: &yerlesim::Yerli) -> (Vec3, Vec2) {
    let b = Vec2::new(y.en, y.boy);
    ((y.sol + b / 2.0).extend(0.0), b)
}

/// Bloğun ortası ve boyutu.
fn blok_kutusu(y: &[yerlesim::Yerli]) -> Vec2 {
    let sag = y.iter().map(|k| k.sol.x + k.en).fold(0.0, f32::max);
    let ust = y.iter().map(|k| k.sol.y + k.boy).fold(0.0, f32::max);
    Vec2::new(sag * 2.0, ust * 2.0)
}

impl Kurucu<'_> {
    fn metin(&self, s: Range<usize>) -> Vec<String> {
        self.z[s].iter().map(|k| soz::ekran(&k.metin)).collect()
    }

    fn sozcukler(&self, s: Range<usize>, girisler: &[Giris], r: &mut Rast) -> Vec<Sozcuk> {
        let yan = r.isaret();
        s.enumerate()
            .map(|(n, i)| {
                let k = &self.z[i];
                let etki = etki(&soz::sade(&k.metin));
                Sozcuk {
                    no: Some(i),
                    bas: k.bas,
                    son: k.son,
                    giris: match etki {
                        Some(Etki::Dusus) => Giris::Dus,
                        Some(Etki::Donus) => Giris::Dondur,
                        Some(Etki::Patlama) => Giris::Uzaklas,
                        _ => girisler[n % girisler.len()],
                    },
                    yan: if n % 2 == 0 { yan } else { -yan },
                    etki,
                    merkez: Vec3::ZERO,
                    boyut: Vec2::ONE,
                    ikinci: false,
                }
            })
            .collect()
    }

    /// Kelime renkleri: ağır basan kelimeler vurgulanır, geri vokal soluktur.
    fn renkler(&self, s: Range<usize>, p: &Palet, r: &mut Rast) -> Vec<Vec3> {
        let uzun = |i: usize| self.z[i].metin.chars().count();
        let en_uzun = s.clone().filter(|i| !durak_mi(&soz::sade(&self.z[*i].metin))).max_by_key(|i| uzun(*i));
        let kac = r.sec(&[0usize, 1]);
        s.map(|i| {
            let v = etki(&soz::sade(&self.z[i].metin)).is_some();
            let c = if Some(i) == en_uzun {
                renk(p.vurgu[kac])
            } else if v {
                renk(p.vurgu[1 - kac])
            } else {
                renk(p.ana)
            };
            if self.z[i].geri { c * 0.45 + renk(p.duvar) * 0.4 } else { c }
        })
        .collect()
    }

    /// Kelimelerin en kısa aralığı.
    fn aralik(&self, s: &Range<usize>) -> f32 {
        self.z[s.clone()].windows(2).map(|w| w[1].bas - w[0].bas).fold(9.0, f32::min)
    }

    fn uygun(&self, s: &Range<usize>, t: Secim) -> bool {
        let (n, a) = (s.len(), self.aralik(s));
        let sure = self.z[s.end - 1].son - self.z[s.start].bas;
        match t {
            Secim::Blok => true,
            Secim::Dev => n <= 2 && sure > 0.55,
            Secim::Carpisma => (2..=6).contains(&n) && a >= 0.30,
            Secim::Tunel => (3..=8).contains(&n) && a >= 0.30,
            Secim::Halka => (3..=8).contains(&n) && a >= 0.24,
            Secim::Pano(_) => (2..=9).contains(&n) && sure > 1.2,
        }
    }

    fn kur(&self, s: Range<usize>, secim: Secim, palet: usize, tohum: u64) -> Sahne {
        let mut r = Rast::yeni(tohum);
        let p = &PALETLER[palet];
        let yazi = if r.oran() < 0.72 { YaziTipi::Bebas } else { YaziTipi::Anton };
        let girisler: &[Giris] = r.sec(&[
            &[Giris::Uzaklas][..],
            &[Giris::Dus],
            &[Giris::Savur],
            &[Giris::Kapak],
            &[Giris::Daktilo],
            &[Giris::Topla],
            &[Giris::Uzaklas, Giris::Dus],
            &[Giris::Savur, Giris::Uzaklas],
            &[Giris::Dondur, Giris::Kapak],
        ]);
        let mut soz_ = self.sozcukler(s.clone(), girisler, &mut r);
        let renkler = self.renkler(s.clone(), p, &mut r);
        let metin = self.metin(s.clone());
        let mut taslar = Vec::new();
        let derin = r.ara(0.28, 0.5);
        let duz = |g: bool| (g, derin, 0);
        let tek = |k: usize, alan: Vec2, r: &mut Rast| yerlesim::blok(&metin[k..=k], yazi, alan, r);

        let tur = match secim {
            Secim::Blok => {
                // Uzun gruplar ikiye bölünür: ilk yarı yana devrilir.
                let bol = (s.len() >= 5).then(|| {
                    (2..s.len() - 1)
                        .max_by(|&a, &b| {
                            let p = |k: usize| {
                                self.z[s.start + k].bas - self.z[s.start + k - 1].son
                                    - (k as f32 - s.len() as f32 / 2.0).abs() * 0.05
                            };
                            p(a).total_cmp(&p(b))
                        })
                        .unwrap_or(s.len() / 2)
                });
                let ilk = bol.unwrap_or(s.len());
                let a = yerlesim::blok(&metin[..ilk], yazi, self.alan, &mut r);
                let devir = bol.map(|k| {
                    let yatay = self.bicim == Bicim::Yatay;
                    let alan = self.alan * if yatay { Vec2::new(0.70, 1.0) } else { Vec2::new(1.0, 0.64) };
                    let b = yerlesim::blok(&metin[k..], yazi, alan, &mut r);
                    let (ka, kb) = (blok_kutusu(&a), blok_kutusu(&b));
                    let ara = 0.35;
                    let yon = r.isaret();
                    let (olcek, yer_a, yer_b, aci) = if yatay {
                        let o = (kb.y / ka.x).min((self.alan.x - kb.x - ara) / ka.y);
                        let kol = ka.y * o;
                        (o, Vec2::new(yon * (kb.x + ara) / 2.0, 0.0), Vec2::new(-yon * (kol + ara) / 2.0, 0.0),
                            -yon * std::f32::consts::FRAC_PI_2)
                    } else {
                        let o = (kb.x / ka.x).min((self.alan.y - kb.y - ara) / ka.y);
                        let kol = ka.y * o;
                        (o, Vec2::new(0.0, (kb.y + ara) / 2.0), Vec2::new(0.0, -(kol + ara) / 2.0), 0.0)
                    };
                    for (n, y) in b.iter().enumerate() {
                        let i = k + n;
                        let (m, boy) = kutu(y);
                        soz_[i].merkez = m + yer_b.extend(0.0);
                        soz_[i].boyut = boy;
                        soz_[i].ikinci = true;
                        tas_ekle(&mut taslar, i, y, yazi, yer_b, renkler[i], duz(self.z[s.start + i].geri));
                    }
                    Devir { an: soz_[k].bas, yer: yer_a.extend(0.0), aci, olcek }
                });
                for (i, y) in a.iter().enumerate() {
                    (soz_[i].merkez, soz_[i].boyut) = kutu(y);
                    tas_ekle(&mut taslar, i, y, yazi, Vec2::ZERO, renkler[i], duz(self.z[s.start + i].geri));
                }
                Tur::Blok(devir)
            }
            Secim::Dev => {
                let y = yerlesim::blok(&metin, yazi, self.alan, &mut r);
                for (i, y) in y.iter().enumerate() {
                    (soz_[i].merkez, soz_[i].boyut) = kutu(y);
                    soz_[i].giris = if soz_[i].etki.is_some() { soz_[i].giris } else { r.sec(&[Giris::Uzaklas, Giris::Dus, Giris::Dondur]) };
                    tas_ekle(&mut taslar, i, y, yazi, Vec2::ZERO, renkler[i], (false, 0.45, 0));
                    for k in 1..=3 {
                        tas_ekle(&mut taslar, i, y, yazi, Vec2::ZERO, renk(p.vurgu[k % 2]), (true, 0.05, k));
                    }
                }
                Tur::Dev
            }
            Secim::Carpisma | Secim::Tunel => {
                let oran = if secim == Secim::Tunel { 0.80 } else { 0.92 };
                for i in 0..s.len() {
                    let y = tek(i, self.alan * Vec2::new(oran, 0.62), &mut r).remove(0);
                    (soz_[i].merkez, soz_[i].boyut) = kutu(&y);
                    tas_ekle(&mut taslar, i, &y, yazi, Vec2::ZERO, renkler[i], duz(self.z[s.start + i].geri));
                }
                if secim == Secim::Tunel {
                    Tur::Tunel
                } else {
                    let izler = (0..s.len())
                        .map(|k| {
                            let Some(n) = soz_.get(k + 1) else { return Iz::default() };
                            let duran: Vec<Cisim> = taslar
                                .iter()
                                .filter(|t| t.kelime == k)
                                .map(|t| Cisim { yer: t.yer, don: Quat::IDENTITY, boyut: t.boyut })
                                .collect();
                            let carpan = n.boyut.extend(derin * n.boyut.y);
                            fizik::carp(&duran, carpan, n.yan, CARPMA_X, CARPMA_SURE, &mut r)
                        })
                        .collect();
                    Tur::Carpisma(izler)
                }
            }
            Secim::Pano(tur) => {
                let yatay = self.bicim == Bicim::Yatay;
                let yan = r.isaret();
                for w in &mut soz_ {
                    if w.etki.is_none() {
                        w.giris = if tur == PanoTuru::Tabela { Giris::Kapak } else { Giris::Daktilo };
                    }
                }
                let duvar = renk(p.duvar);
                let vurgu = renk(p.vurgu[0]);
                // Duvardan ayrılan açık ya da koyu ton.
                let ters = if isiklilik(duvar) > 0.35 { Vec3::splat(0.03) } else { Vec3::splat(0.8) };
                let mut panolar = Vec::new();
                let mut koy = |kelime: usize, harf: char, yer: Vec3, en: f32, boy: f32, derin: f32, renk: Vec3| {
                    let (a, b) = ((en * 10.0).round().clamp(1.0, 250.0), (boy * 10.0).round().clamp(1.0, 250.0));
                    taslar.push(Tas {
                        ag: Bicimli { harf, yazi: YaziTipi::Levha(a as u8, b as u8), cizgi: false },
                        kelime,
                        sira: (0, 1),
                        yer,
                        olcek: Vec3::new(1.0, 1.0, derin),
                        boyut: Vec3::new(a / 10.0, b / 10.0, derin),
                        renk,
                        yanki: 0,
                        levha: true,
                    });
                };
                let mut yazilar = Vec::new();
                if tur == PanoTuru::Balon {
                    let adet = s.len().div_ceil(3).min(3);
                    let ara = 0.75;
                    let boy = ((self.alan.y + 0.6 - ara * (adet - 1) as f32) / adet as f32).min(if yatay { 4.6 } else { 4.2 });
                    let en = self.alan.x * if adet == 1 { 0.85 } else if yatay { 0.62 } else { 0.84 };
                    let tam = boy * adet as f32 + ara * (adet - 1) as f32;
                    for i in 0..adet {
                        let k = s.len() * i / adet..s.len() * (i + 1) / adet;
                        let y = yerlesim::blok(&metin[k.clone()], yazi, Vec2::new(en - 1.1, boy - 1.0), &mut r);
                        let kutu = blok_kutusu(&y) + Vec2::new(1.1, 1.0);
                        let yan = if i % 2 == 0 { -yan } else { yan };
                        let x = if adet == 1 { 0.0 } else { yan * (self.alan.x - kutu.x) / 2.0 };
                        let m = Vec2::new(x, tam / 2.0 - boy / 2.0 - i as f32 * (boy + ara) + 0.2);
                        let c = if i % 2 == 0 { ters } else { vurgu };
                        koy(k.start, if yan < 0.0 { 's' } else { 'g' }, m.extend(-0.34), kutu.x, kutu.y, 0.36, c);
                        let mil = Vec3::new(m.x + yan * kutu.x / 2.0, m.y - kutu.y / 2.0 - 0.5, 0.0);
                        panolar.push(Pano { kelimeler: k.clone(), mil, yan });
                        yazilar.push((k, y, m, ustune(c)));
                    }
                } else {
                    let tabela = tur == PanoTuru::Tabela;
                    let dis = match (tabela, yatay) {
                        (true, true) => Vec2::new(12.6, 5.6),
                        (true, false) => Vec2::new(8.4, 6.6),
                        (false, true) => Vec2::new(12.8, 7.6),
                        (false, false) => Vec2::new(7.4, 13.0),
                    };
                    let m = Vec2::new(0.0, if tabela { -0.5 } else { 0.0 });
                    // Koyu vurgu siyah kasada seçilmez.
                    let parlak = if isiklilik(vurgu) > 0.06 { vurgu } else { renk(p.vurgu[1]) };
                    let (kasa, ekran) = if tabela { (ters, vurgu) } else { (Vec3::splat(0.02), parlak) };
                    let pay = if tabela { 0.36 } else { 0.55 };
                    koy(0, '0', m.extend(-0.55), dis.x, dis.y, 0.42, kasa);
                    koy(0, '0', m.extend(-0.30), dis.x - pay, dis.y - pay, 0.24, ekran);
                    let mut alan = dis - Vec2::new(1.7, 1.5);
                    if tabela {
                        // İpler görüntünün üstüne kadar çıkar.
                        let ust = self.bicim.yarim() + 3.0;
                        let boy = ust - (m.y + dis.y / 2.0) + 0.3;
                        for x in [-1.0, 1.0] {
                            koy(0, '0', Vec3::new(x * dis.x * 0.36, ust - boy / 2.0, -0.55), 0.14, boy, 0.14, kasa);
                        }
                    } else {
                        // Kamera deliği ve alttaki çizgi.
                        let koyu = Vec3::splat(0.02);
                        koy(0, '0', Vec3::new(0.0, dis.y / 2.0 - 0.62, -0.15), 1.5, 0.3, 0.06, koyu);
                        koy(0, '0', Vec3::new(0.0, -dis.y / 2.0 + 0.55, -0.15), 2.6, 0.12, 0.06, ustune(ekran));
                        alan.y -= 1.2;
                    }
                    let y = yerlesim::blok(&metin, yazi, alan, &mut r);
                    let mil = Vec3::new(0.0, if tabela { self.bicim.yarim() + 3.0 } else { 0.0 }, 0.0);
                    panolar.push(Pano { kelimeler: 0..s.len(), mil, yan });
                    yazilar.push((0..s.len(), y, m, ustune(ekran)));
                }
                for (k, y, m, c) in yazilar {
                    for (i, y) in k.zip(&y) {
                        let (o, boy) = kutu(y);
                        soz_[i].merkez = o + m.extend(0.0);
                        soz_[i].boyut = boy;
                        let c = if self.z[s.start + i].geri { c * 0.6 + vurgu * 0.2 } else { c };
                        // İnce harfler levhanın üstünde kabartma gibi durur.
                        tas_ekle(&mut taslar, i, y, yazi, m, c, (false, 0.10, 0));
                    }
                }
                Tur::Pano(tur, panolar)
            }
            Secim::Halka => {
                let yaricap = if self.bicim == Bicim::Yatay { 6.4 } else { 4.3 };
                let boy = if self.bicim == Bicim::Yatay { 2.7 } else { 2.0 };
                let mut acilar = Vec::new();
                let mut a = 0.0;
                for i in 0..s.len() {
                    // Kelime halkanın en çok 100 derecesini kaplar.
                    let y = tek(i, Vec2::new(yaricap * 1.75, boy), &mut r).remove(0);
                    let yarim = y.en / yaricap / 2.0;
                    if i > 0 {
                        a += yarim;
                    }
                    acilar.push(a);
                    a += yarim + 0.30;
                    (soz_[i].merkez, soz_[i].boyut) = kutu(&y);
                    tas_ekle(&mut taslar, i, &y, yazi, Vec2::ZERO, renkler[i], duz(self.z[s.start + i].geri));
                }
                Tur::Halka(yaricap, acilar)
            }
        };
        Sahne {
            bas: 0.0,
            son: 0.0,
            tur,
            sozcukler: soz_,
            taslar,
            palet,
            nesne: None,
            kay: Vec3::ZERO,
            akar: false,
            zemin: None,
            cikis: Cikis::Yigil,
            dagilma: Default::default(),
            guc: 1.0,
            tohum,
        }
    }

    /// Sözsüz sahne. Başlık verilirse adı ve sanatçısı belirir.
    fn ara(&self, (bas, son): (f32, f32), hava: Hava, baslik: Baslik, nesneler: &[(Kaynak, [f32; 2])], palet: usize, tohum: u64) -> Sahne {
        let mut r = Rast::yeni(tohum);
        let p = &PALETLER[palet];
        let mozaik = hava == Hava::Mozaik;
        let mut sozcukler = Vec::new();
        let mut taslar = Vec::new();
        let mut ad_yeri = (Vec::new(), Vec2::ZERO);
        let tek = baslik.ad.is_empty() || baslik.sanatci.is_empty();
        let kisimlar = [
            (&baslik.ad, if mozaik { 0.72 } else { 0.42 }, if mozaik { 0.09 } else if tek { 0.0 } else { 0.13 }, 0),
            (&baslik.sanatci, if tek { 0.24 } else if mozaik { 0.11 } else { 0.13 }, if tek { 0.0 } else if mozaik { -0.42 } else { -0.17 }, 1),
        ];
        let mut an = bas + 0.45;
        let mut yazili = false;
        for (metin, yuk, y, kac) in kisimlar {
            let kel: Vec<String> = metin.split_whitespace().map(soz::ekran).filter(|k| !k.is_empty()).collect();
            let alan = Vec2::new(self.alan.x * if kac == 0 { 0.94 } else { 0.7 }, self.alan.y * yuk);
            let kay = Vec2::new(0.0, self.alan.y * y);
            let dizili = yerlesim::blok(&kel, YaziTipi::Bebas, alan, &mut r);
            yazili |= !dizili.is_empty();
            if mozaik && kac == 0 {
                // Adı sözlerin kendisi yazar.
                ad_yeri = (dizili, kay);
                an = bas + ((son - bas) * 0.42).min(5.2) + 1.8;
                continue;
            }
            for d in dizili {
                let (merkez, boyut) = kutu(&d);
                sozcukler.push(Sozcuk {
                    no: None,
                    bas: an,
                    son: an + 0.3,
                    giris: if kac == 0 { r.sec(&[Giris::Uzaklas, Giris::Uzaklas, Giris::Dus, Giris::Topla]) } else { Giris::Daktilo },
                    yan: r.isaret(),
                    etki: None,
                    merkez: merkez + kay.extend(0.0),
                    boyut,
                    ikinci: kac == 1,
                });
                an += 0.28;
                let c = renk(if kac == 0 { p.ana } else { p.vurgu[0] });
                tas_ekle(&mut taslar, sozcukler.len() - 1, &d, YaziTipi::Bebas, kay, c, (false, 0.45, 0));
            }
        }
        let sozler: Vec<String> = self.metin(0..self.z.len());
        let galeri = if hava == Hava::Galeri { nesneler } else { &[] };
        let galeri = galeri
            .iter()
            .map(|&k| {
                let g = Gorsel { kelime: 0, kaynak: Some(k), hareket: Hareket::Otur, siren: false };
                Nesne::yeni(&g, k, self.bicim, Vec3::ZERO, (bas, son), p, r.sayi())
            })
            .collect();
        let ara = Ara::yeni(hava, &sozler, &ad_yeri.0, ad_yeri.1, galeri, (son - bas, yazili), p, &mut r);
        Sahne {
            bas,
            son,
            tur: Tur::Ara(ara),
            sozcukler,
            taslar,
            palet,
            nesne: None,
            kay: Vec3::ZERO,
            akar: true,
            zemin: None,
            cikis: Cikis::Patla,
            dagilma: Default::default(),
            guc: 1.0,
            tohum,
        }
    }
}

/// Uzun sözsüz bölümü birkaç sahneye ayırır; kesimler yakındaki en güçlü vuruşa oturur.
fn bolumle(bas: f32, son: f32, vuruslar: &[(f32, f32)]) -> Vec<(f32, f32)> {
    const BOY: f32 = 5.5;
    let adet = ((son - bas) / BOY).round().max(1.0);
    let adim = (son - bas) / adet;
    let mut sinir: Vec<f32> = (0..=adet as usize).map(|i| bas + adim * i as f32).collect();
    for i in 1..adet as usize {
        let x = sinir[i];
        let yakin = vuruslar.iter().filter(|v| (v.0 - x).abs() < 1.0);
        if let Some(v) = yakin.max_by(|a, b| (a.1 - (a.0 - x).abs() * 0.4).total_cmp(&(b.1 - (b.0 - x).abs() * 0.4))) {
            sinir[i] = v.0;
        }
    }
    sinir.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Sözsüz havaları karıştırılmış sırayla verir; hepsi görülmeden biri yinelenmez.
struct Havalar(Vec<Hava>, usize);

impl Havalar {
    fn yeni(galeri: bool, r: &mut Rast) -> Self {
        let mut h = vec![Hava::Girdap, Hava::Kapilar, Hava::Dalga, Hava::Plak];
        if galeri {
            h.push(Hava::Galeri);
        }
        for i in (1..h.len()).rev() {
            h.swap(i, r.sayi() as usize % (i + 1));
        }
        Self(h, 0)
    }
    /// Yazılı sahnede görseller yazının önünden geçmesin.
    fn al(&mut self, yazili: bool) -> Hava {
        let n = self.0.len();
        let i = self.1 % n;
        if yazili && self.0[i] == Hava::Galeri {
            self.0.swap(i, (i + 1) % n);
        }
        self.1 += 1;
        self.0[i]
    }
}

/// Kurguyu kurar. Aynı girdi ve tohum hep aynı videoyu verir.
pub fn kur(
    z: &[Zamanli],
    vuruslar: &[(f32, f32)],
    sure: f32,
    bicim: Bicim,
    tohum: u64,
    baslik: &Baslik,
    Sus { gorseller, zeminler, ses, hiz }: Sus,
) -> Kurgu {
    let mut k = Kurucu { z, bicim, alan: bicim.alan() };
    let mut r = Rast::yeni(tohum);
    let gruplar = grupla(z);
    let anahtar = |g: &Range<usize>| -> String {
        z[g.clone()].iter().map(|k| soz::sade(&k.metin)).collect::<Vec<_>>().join(" ")
    };
    let mut sayi: HashMap<String, usize> = HashMap::new();
    for g in &gruplar {
        *sayi.entry(anahtar(g)).or_default() += 1;
    }
    let nakarat_paleti = r.sayi() as usize % PALETLER.len();
    let mut palet = (nakarat_paleti + 1 + r.sayi() as usize % (PALETLER.len() - 1)) % PALETLER.len();
    let mut kalan = 2 + r.sayi() % 3;
    let mut secimler: HashMap<String, Secim> = HashMap::new();
    let mut gorulen: HashMap<String, usize> = HashMap::new();
    let mut onceki = Secim::Blok;
    let mut sahneler: Vec<Sahne> = Vec::new();
    // Sahneye geçerken cam kırılsın mı?
    let mut camli = Vec::new();
    let mut nakaratta = false;
    let mut son_nesne = -99.0;
    let mut nesneler: Vec<(Kaynak, [f32; 2])> = Vec::new();
    for k in gorseller.iter().filter_map(|g| g.kaynak) {
        if nesneler.len() < 9 && nesneler.iter().all(|n| n.0 != k.0) {
            nesneler.push(k);
        }
    }
    let mut havalar = Havalar::yeni(nesneler.len() >= 5, &mut Rast::yeni(tohum ^ 0x4a));
    let mut sirenler = Vec::new();

    for (n, g) in gruplar.iter().enumerate() {
        let a = anahtar(g);
        let nakarat = sayi[&a] > 1;
        let mut gr = Rast::yeni(if nakarat { tohum ^ karma(&a) } else { tohum ^ (n as u64 + 1) << 24 });
        let sec = |gr: &mut Rast| {
            let mut aday = vec![Secim::Blok, Secim::Blok];
            let pano = Secim::Pano(gr.sec(&[PanoTuru::Balon, PanoTuru::Balon, PanoTuru::Telefon, PanoTuru::Tabela]));
            for (t, agirlik) in [(Secim::Dev, 4), (Secim::Carpisma, 3), (Secim::Tunel, 2), (Secim::Halka, 2), (pano, 1)] {
                if k.uygun(g, t) && (nakarat || t != onceki) {
                    aday.extend(vec![t; agirlik]);
                }
            }
            gr.sec(&aday)
        };
        let mut secim = if nakarat {
            *secimler.entry(a.clone()).or_insert_with(|| sec(&mut gr))
        } else {
            sec(&mut gr)
        };
        let siren = gorseller.iter().find(|x| x.siren && g.contains(&x.kelime));
        let gorsel = siren
            .or_else(|| gorseller.iter().find(|x| g.contains(&x.kelime)))
            .filter(|x| x.kaynak.is_some() && (x.siren || z[x.kelime].bas - son_nesne > NESNE_ARASI))
            .copied();
        let kacinci = gorulen.entry(a.clone()).or_default();
        *kacinci += 1;
        // Nakaratın gösterisi aynı kalır ama yerleşimi her gelişinde değişir.
        gr = Rast::yeni(gr.sayi() ^ (*kacinci as u64) << 40);
        // Sözün kendisi balon, telefon ya da tabela istiyorsa çoğu kez o kurulur, nesne gelmez.
        let istenen = g.clone().find_map(|i| pano_sozu(&soz::sade(&z[i].metin))).map(Secim::Pano);
        let mut gorsel = gorsel;
        if let Some(p) = istenen.filter(|p| siren.is_none() && (nakarat || *p != onceki) && k.uygun(g, *p)) {
            let mut pr = Rast::yeni(if nakarat { tohum ^ karma(&a) ^ 0x9a } else { tohum ^ 0x9a ^ (n as u64) << 20 });
            if pr.oran() < if gorsel.is_some() { 0.3 } else { 0.65 } {
                secim = p;
                gorsel = None;
            }
        }
        if !k.uygun(g, secim) || gorsel.is_some() && matches!(secim, Secim::Pano(_)) {
            secim = Secim::Blok;
        }
        // Yana yer açılamayan gösterilerde nesne sözlerin arkasında durur.
        let arka = gorsel.is_some_and(|x| !x.siren) && (matches!(secim, Secim::Tunel | Secim::Halka) || gr.oran() < 0.35);
        if gorsel.is_some() && !arka && matches!(secim, Secim::Tunel | Secim::Halka) {
            secim = Secim::Blok;
        }
        onceki = secim;

        // Sözsüz bölüm.
        let once = if g.start > 0 { z[g.start - 1].son } else { 0.0 };
        let bosluk = z[g.start].bas - once;
        if bosluk > UZUN || (n == 0 && bosluk > 1.6) {
            let bas = if n == 0 { 0.0 } else { once + (bosluk * 0.3).min(1.2) };
            let parca = bolumle(bas, z[g.start].bas - ONCE, vuruslar);
            for (i, &p) in parca.iter().enumerate() {
                // Uzun girişte önce sanatçı, sonra şarkının adı gelir.
                let yazi = match (n, parca.len(), i) {
                    (0, 1, _) => baslik.clone(),
                    (0, _, 0) => Baslik { sanatci: baslik.sanatci.clone(), ..Default::default() },
                    (0, _, 1) => Baslik { ad: baslik.ad.clone(), ..Default::default() },
                    _ => Baslik::default(),
                };
                let renk = if i + 1 == parca.len() { palet } else { (palet + 1 + (tohum as usize + i * 2) % (PALETLER.len() - 1)) % PALETLER.len() };
                let hava = havalar.al(yazi != Baslik::default());
                sahneler.push(k.ara(p, hava, yazi, &nesneler, renk, tohum ^ 0xa0 ^ (n as u64) << 8 ^ i as u64));
                camli.push(false);
            }
        }
        if nakarat {
            palet = nakarat_paleti;
        } else {
            kalan = kalan.saturating_sub(1);
            if nakaratta || kalan == 0 {
                kalan = 2 + r.sayi() % 3;
                loop {
                    let y = r.sayi() as usize % PALETLER.len();
                    if y != palet && y != nakarat_paleti {
                        palet = y;
                        break;
                    }
                }
            }
        }
        let yerler = gorsel.filter(|_| !arka).map(|_| bol(bicim, bicim.alan(), gr.isaret()));
        k.alan = yerler.map_or(bicim.alan(), |y| y.0);
        let mut s = k.kur(g.clone(), secim, palet, gr.sayi());
        k.alan = bicim.alan();
        s.akar = Rast::yeni(tohum ^ 0xa4 ^ palet as u64).oran() < 0.55;
        if let Some(x) = gorsel {
            let (_, kay, yer) = yerler.unwrap_or_default();
            son_nesne = z[x.kelime].bas;
            s.kay = kay;
            let p = &PALETLER[palet];
            // Bitişi sahnelerin süresi belli olunca konur.
            s.nesne = x.kaynak.map(|k| {
                let n = Nesne::yeni(&x, k, bicim, yer, (son_nesne, 0.0), p, s.tohum);
                if arka { n.arkaya(bicim) } else { n }
            });
        }
        if let Some(x) = siren {
            sirenler.push(z[x.kelime].bas - 0.1);
        }
        s.guc = 1.0 + 0.35 * (*kacinci as f32 - 1.0).min(3.0) * f32::from(u8::from(nakarat));
        // Sahne ilk kelimenin hareketiyle açılır, ama önceki kelimeye okunacak süre bırakır.
        let pay = if matches!(s.tur, Tur::Tunel) { 0.30 } else { ONCE + 0.03 };
        let ilk = z[g.start].bas;
        let en_erken = if g.start > 0 { (z[g.start - 1].bas + 0.2).min(ilk) } else { 0.0 };
        s.bas = if sahneler.is_empty() { 0.0 } else { (ilk - pay).max(en_erken) };
        if let Some(o) = sahneler.last() {
            s.bas = s.bas.max(o.bas + 0.05);
        }
        sahneler.push(s);
        camli.push(nakarat && !nakaratta && n > 0);
        nakaratta = nakarat;
    }
    let son_soz = z.last().map_or(0.0, |k| k.son);
    if sahneler.is_empty() || sure - son_soz > UZUN {
        let bas = if sahneler.is_empty() { 0.0 } else { son_soz + 1.0 };
        let son = sure.max(bas + 0.1);
        let ada_var = !z.is_empty() && son - bas >= MOZAIK && !yazi::diz(&soz::ekran(&baslik.ad), YaziTipi::Bebas).0.is_empty();
        // Son sahne ada kalır; önünde yer varsa müzik kendi sahnelerini alır.
        let ayrim = if son - bas > 15.0 { son - 11.0 } else { bas };
        let mut parca = if ayrim > bas { bolumle(bas, ayrim, vuruslar) } else { Vec::new() };
        parca.push((ayrim, son));
        for (i, &p) in parca.iter().enumerate() {
            let sonuncu = i + 1 == parca.len();
            let hava = if sonuncu && ada_var { Hava::Mozaik } else { havalar.al(sonuncu) };
            let yazi = if sonuncu { baslik.clone() } else { Baslik::default() };
            let renk = if sonuncu { nakarat_paleti } else { (palet + 1 + (tohum as usize + i * 2) % (PALETLER.len() - 1)) % PALETLER.len() };
            sahneler.push(k.ara(p, hava, yazi, &nesneler, renk, tohum ^ 0xb0 ^ (i as u64) << 8));
            camli.push(i == 0 || sonuncu);
        }
    }

    let n = sahneler.len();
    for i in 0..n {
        sahneler[i].son = if i + 1 < n { sahneler[i + 1].bas } else { sure.max(sahneler[i].bas + 0.1) };
    }
    for &(kelime, film) in zeminler {
        let Some(i) = sahneler.iter().position(|s| s.sozcukler.iter().any(|w| w.no == Some(kelime))) else { continue };
        // Film, rengin değiştiği yere kadar ama en çok on saniye sürer.
        let (bas, palet) = (sahneler[i].bas, sahneler[i].palet);
        for s in sahneler[i..].iter_mut().take_while(|s| s.palet == palet && s.bas - bas < 10.0) {
            s.zemin = Some(film);
        }
    }
    for s in &mut sahneler {
        if let Some(n) = &mut s.nesne {
            // Sahnenin sonuna sıkışan nesne görünecek kadar öne alınır.
            n.bas = n.bas.min(s.son - 0.9).max(s.bas);
            n.son = s.son;
        }
    }
    let sirenler = sirenler
        .into_iter()
        .map(|bas: f32| {
            let s = sahneler.iter().find(|s| s.bas <= bas + 0.1 && bas + 0.1 < s.son);
            (bas, s.map_or(bas, |s| s.son).max(bas + 2.5))
        })
        .collect();
    // Süresi baştan bilinmediği için başlık burada denetlenir.
    for s in &mut sahneler {
        if matches!(s.tur, Tur::Ara(_)) && s.sozcukler.last().is_some_and(|k| k.bas > s.son - 0.6) {
            s.sozcukler.clear();
            s.taslar.clear();
        }
    }
    for i in 0..n.saturating_sub(1) {
        // Sözden hemen önceki sözsüz sahne gerilerek biter.
        let sozlu = !matches!(sahneler[i + 1].tur, Tur::Ara(_));
        let s = &mut sahneler[i];
        if let (Tur::Ara(a), true) = (&mut s.tur, sozlu) {
            a.gerilim = s.son - ((s.son - s.bas) * 0.55).min(2.6);
        }
    }
    let mut son_cam = -99.0;
    for i in 0..n {
        let kirilan = sahneler[i].sozcukler.iter().any(|k| k.etki == Some(Etki::Kirilma));
        let cam = i + 1 < n && (camli[i + 1] || kirilan) && sahneler[i].son - son_cam > 9.0;
        let s = &mut sahneler[i];
        s.cikis = if cam {
            son_cam = s.son;
            Cikis::Cam
        } else {
            let patlar = s.sozcukler.iter().any(|k| k.etki == Some(Etki::Patlama));
            let mut r = Rast::yeni(s.tohum ^ 0xc1);
            if patlar { Cikis::Patla } else { r.sec(&[Cikis::Yigil, Cikis::Yigil, Cikis::Patla, Cikis::Supur]) }
        };
        s.dagilmayi_kur(-bicim.yarim() + 0.3);
    }

    let mut kurgu = Kurgu {
        donmus: vec![None; n],
        bicim,
        sure,
        vuruslar: vuruslar.to_vec(),
        sacilmalar: Vec::new(),
        parlamalar: Vec::new(),
        kararmalar: Vec::new(),
        donusler: Vec::new(),
        sarsintilar: Vec::new(),
        sirenler,
        sahneler,
        ses: ses.cloned().unwrap_or_default(),
        hiz: if hiz { Hiz::yeni(z, sure) } else { None },
        tohum,
    };
    olaylar(&mut kurgu);
    for i in 0..n {
        if kurgu.sahneler[i].cikis == Cikis::Cam {
            let t = (kurgu.sahneler[i].son - 0.001).max(kurgu.sahneler[i].bas);
            kurgu.donmus[i] = Some(kurgu.duz_kare(t, false).into());
        }
    }
    kurgu
}

/// Kelimelerin çarpma, parlama ve kıvılcım olayları.
fn olaylar(k: &mut Kurgu) {
    let mut r = Rast::yeni(k.tohum ^ 0xe7);
    for s in &k.sahneler {
        let p = &PALETLER[s.palet];
        let vurgu = renk(p.vurgu[0]);
        if let Some(n) = s.nesne.as_ref().filter(|n| n.hareket == Hareket::Duser) {
            k.sarsintilar.push((n.bas, 0.9));
        }
        for (i, w) in s.sozcukler.iter().enumerate() {
            let carpan = matches!(s.tur, Tur::Carpisma(_)) && i > 0;
            let sert = carpan || matches!(w.giris, Giris::Dus | Giris::Uzaklas) && !matches!(s.tur, Tur::Tunel | Tur::Halka(..));
            let mut sac = |adet, hiz, dogum, cekim, renk| {
                k.sacilmalar.push(Sacilma {
                    an: w.bas,
                    yer: w.merkez + s.kay,
                    yayilma: w.boyut / 2.0,
                    renk,
                    adet,
                    hiz,
                    dogum,
                    cekim,
                    tohum: r.sayi(),
                });
            };
            if sert {
                k.sarsintilar.push((w.bas, if carpan { 0.9 } else { 0.32 }));
                sac(if carpan { 34 } else { 12 }, 9.0, 0.0, 9.0, vurgu);
            }
            match w.etki {
                Some(Etki::Patlama) => {
                    k.parlamalar.push((w.bas, 0.55));
                    k.sarsintilar.push((w.bas, 1.0));
                    sac(90, 22.0, 0.0, 5.0, Vec3::new(1.0, 0.45, 0.1));
                }
                Some(Etki::Ates) => sac(110, 2.2, 1.3, -5.0, Vec3::new(1.0, 0.32, 0.04)),
                Some(Etki::Donus) => k.donusler.push((w.bas, 1.0)),
                Some(Etki::Karanlik) => k.kararmalar.push((w.bas, w.son + 0.7)),
                Some(Etki::Kirilma) => k.sarsintilar.push((w.bas + 0.22, 0.6)),
                Some(Etki::Kalp) => sac(24, 3.0, 0.4, -1.5, Vec3::new(1.0, 0.1, 0.25)),
                _ => {}
            }
        }
        if let Tur::Ara(a) = &s.tur {
            if s.bas > 0.0 {
                k.parlamalar.push((s.bas, 0.22));
                k.sarsintilar.push((s.bas, 0.5));
            }
            if a.gerilim.is_finite() {
                // Bir an kararır, söz ışıkla girer.
                k.kararmalar.push((s.son - 0.26, s.son + 0.02));
                k.parlamalar.push((s.son, 0.45));
                k.sarsintilar.push((s.son, 1.1));
            }
        }
        if s.cikis == Cikis::Cam {
            k.parlamalar.push((s.son, 0.35));
            k.sarsintilar.push((s.son, 1.0));
        }
    }
    for o in [&mut k.sarsintilar, &mut k.parlamalar, &mut k.donusler] {
        o.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::sahne::gorsel::Kaynak;
    use crate::sahne::{UZAKLIK, oyun::Tur};
    use glam::camera::rh::{proj::directx as izdusum, view as gorus};

    fn sozler(aralik: f32) -> Vec<Zamanli> {
        let metin = "Her yolun sonu görünmez\nHer bomba duvar yıkmaz\nBu sokaklar hep bizim evimiz gece sabaha \
            kadar şarkı söyler\nDüştü\nAteş yanıyor\nÇekoslovakyalılaştıramadıklarımızdan\nParçala kır dön\n\
            Her yolun sonu görünmez\nHer bomba duvar yıkmaz\nİstanbul'un sesine kulak ver (kulak ver)";
        soz::coz(metin)
            .into_iter()
            .enumerate()
            .map(|(i, k)| {
                // Yirminci kelimeden sonra 6 sn'lik solo.
                let bas = 5.0 + i as f32 * aralik + if i > 20 { 6.0 } else { 0.0 };
                Zamanli { metin: k.metin, satir: k.satir, geri: k.geri, bas, son: bas + aralik * 0.9, guven: 1.0, kuskulu: false }
            })
            .collect()
    }

    fn vuruslar() -> Vec<(f32, f32)> {
        (0..100).map(|i| (i as f32 * 0.5, 0.8)).collect()
    }

    /// Her dört kelimede bir nesne ister; hareketler sırayla denenir.
    fn gorseller(adet: usize) -> Vec<Gorsel> {
        use Hareket::*;
        let h = [Otur, Gecer, Titrer, Ucar, Atar, Yagar, Doner, Duser];
        (0..adet / 4)
            .map(|i| Gorsel {
                kelime: i * 4 + 1,
                kaynak: Some((Kaynak::Siluet(i as u16), [1.0, [0.4, 1.0][i % 2]])),
                hareket: h[i % h.len()],
                siren: i % 5 == 0,
            })
            .collect()
    }

    fn kurgu(aralik: f32, b: Bicim, tohum: u64) -> (Vec<Zamanli>, Kurgu) {
        kurgu_g(aralik, b, tohum, true)
    }

    fn kurgu_g(aralik: f32, b: Bicim, tohum: u64, nesneli: bool) -> (Vec<Zamanli>, Kurgu) {
        let z = sozler(aralik);
        let sure = z.last().unwrap().son + 5.0;
        let k = kur(&z, &vuruslar(), sure, b, tohum, &Baslik { ad: "Zeytin Dalı".into(), sanatci: "Musab".into() }, Sus {
            gorseller: &if nesneli { gorseller(z.len()) } else { Vec::new() },
            zeminler: &[(1, 0), (12, 1)],
            ses: None,
            hiz: tohum % 3 == 0,
        });
        (z, k)
    }

    #[test]
    fn giriste_ad_gerilirken_de_ekranda() {
        for b in [Bicim::Yatay, Bicim::Dikey] {
            let en = if b == Bicim::Yatay { 16.0 / 9.0 } else { 9.0 / 16.0 };
            for (tohum, hiz) in (0..6).flat_map(|t| [(t, false), (t, true)]) {
                let mut z = sozler(0.45);
                z.iter_mut().for_each(|k| (k.bas, k.son) = (k.bas + 7.0, k.son + 7.0));
                let ad = Baslik { ad: "Zeytin Dalı".into(), sanatci: "Musab".into() };
                let sus = Sus { hiz, ..Default::default() };
                let k = kur(&z, &[], z.last().unwrap().son + 30.0, b, tohum, &ad, sus);
                let i = k.sahneler.iter().position(|s| !matches!(s.tur, Tur::Ara(_))).unwrap() - 1;
                let s = &k.sahneler[i];
                assert!(!s.sozcukler.is_empty());
                for t in [s.son - 1.2, s.son - 0.7, s.son - 0.3] {
                    let c = k.kare(t).kamera;
                    let m = izdusum::perspective(c.aci, en, 0.1, 200.0) * glam::camera::rh::view::look_at_mat4(c.goz, c.hedef, Vec3::Y);
                    for tas in &s.taslar {
                        let Some(d) = s.durus(tas, t) else { continue };
                        let p = m.project_point3(d.yer);
                        assert!(p.x.abs() < 1.0 && p.y.abs() < 1.0, "{b:?} {tohum} {hiz} {t} {p}");
                    }
                }
            }
        }
    }

    #[test]
    fn nesneler_ekranda_ve_seyrek() {
        for b in [Bicim::Yatay, Bicim::Dikey] {
            let en = if b == Bicim::Yatay { 16.0 / 9.0 } else { 9.0 / 16.0 };
            for tohum in 0..8 {
                let (_, k) = kurgu(0.45, b, tohum);
                let nesneli: Vec<_> = k.sahneler.iter().filter_map(|s| Some((s, s.nesne.as_ref()?))).collect();
                assert!(nesneli.len() >= 3);
                for (s, n) in nesneli {
                    assert!(n.bas >= s.bas && n.son == s.son);
                    let t = n.bas + 0.75;
                    let Some(d) = n.durus(t, 0.0).filter(|_| t < s.son - 0.5) else { continue };
                    let c = k.kare(t).kamera;
                    let m = izdusum::perspective(c.aci, en, 0.1, 200.0)
                        * gorus::look_at_mat4(c.goz, c.hedef, Vec3::new(c.donus.sin(), c.donus.cos(), 0.0));
                    let e = m.project_point3(d.yer);
                    assert!(e.x.abs() < 0.85 && e.y.abs() < 0.85, "{:?} {e}", n.hareket);
                }
                // Siren yumuşak yanar: art arda karelerde sıçramaz.
                let g: Vec<_> = (0..(k.sure * 60.0) as usize).map(|i| k.siren(i as f32 / 60.0)).collect();
                assert!(g.iter().any(|g| g[0] > 0.9) && g.iter().any(|g| g[1] > 0.9));
                assert!(g.windows(2).all(|w| (w[0][0] - w[1][0]).abs() < 0.2));
            }
        }
    }

    #[test]
    fn her_kelime_bir_kez_ve_zamaninda() {
        for (aralik, b) in [(0.45, Bicim::Yatay), (0.45, Bicim::Dikey), (0.32, Bicim::Yatay), (0.32, Bicim::Dikey)] {
            for tohum in 0..12 {
                let (z, k) = kurgu_g(aralik, b, tohum, tohum % 2 == 0);
                let mut nolar: Vec<_> =
                    k.sahneler.iter().flat_map(|s| s.sozcukler.iter().filter_map(|w| w.no)).collect();
                nolar.sort();
                assert_eq!(nolar, (0..z.len()).collect::<Vec<_>>());
                let en = if b == Bicim::Yatay { 16.0 / 9.0 } else { 9.0 / 16.0 };
                for s in &k.sahneler {
                    for (i, w) in s.sozcukler.iter().enumerate() {
                        let harfler: Vec<&Tas> =
                            s.taslar.iter().filter(|t| t.kelime == i && t.yanki == 0).collect();
                        assert!(!harfler.is_empty());
                        assert!(harfler.iter().all(|h| s.durus(h, w.bas - 0.31).is_none()), "erken: {:?}", s.tur);
                        let t = w.bas + 0.2;
                        if t >= s.son || (i + 1 < s.sozcukler.len() && t > s.sozcukler[i + 1].bas - 0.12) {
                            continue;
                        }
                        let c = k.kare(t).kamera;
                        let m = izdusum::perspective(c.aci, en, 0.1, 200.0)
                            * gorus::look_at_mat4(c.goz, c.hedef, Vec3::new(c.donus.sin(), c.donus.cos(), 0.0));
                        // İpler bilerek görüntünün dışından gelir.
                        for h in harfler.into_iter().filter(|h| !h.levha) {
                            let d = s.durus(h, t).expect("kelime görünmüyor");
                            let e = m.project_point3(d.yer);
                            assert!(
                                e.x.abs() < 1.0 && e.y.abs() < 1.0,
                                "taşma {e} {:?} {:?} tohum {tohum} {b:?}", s.tur, w.giris
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bosluk_bos_kalmaz_ve_sureklilik() {
        let (_, k) = kurgu(0.4, Bicim::Yatay, 3);
        assert_eq!(k.sahneler[0].bas, 0.0);
        assert_eq!(k.sahneler[0].sozcukler.len(), 3, "açılış başlığı");
        assert!(k.sahneler.windows(2).all(|w| w[0].son == w[1].bas && w[0].bas < w[0].son));
        assert!(k.sahneler.iter().filter(|s| matches!(s.tur, Tur::Ara(_))).count() >= 3);
        // Sahne değişirken bir an boş kalabilir, 0,3 sn'den uzun kalamaz.
        let mut bos = 0;
        for i in 5..(k.sure * 10.0) as usize - 5 {
            let c = k.kare(i as f32 / 10.0);
            bos = if c.harfler.is_empty() { bos + 1 } else { 0 };
            assert!(bos < 3, "{} sn boş", i as f32 / 10.0);
            assert!(c.harfler.iter().all(|h| h.yer.is_finite()));
            assert!(c.kamera.goz.length() < UZAKLIK * 1.3);
        }
    }

    #[test]
    fn tohum_ve_nakarat() {
        let ozet = |k: &Kurgu| -> Vec<_> {
            k.sahneler.iter().map(|s| (std::mem::discriminant(&s.tur), s.palet, s.cikis, s.tohum)).collect()
        };
        let (_, a) = kurgu(0.45, Bicim::Yatay, 5);
        let (_, b) = kurgu(0.45, Bicim::Yatay, 5);
        assert_eq!(a.kare(12.3), b.kare(12.3));
        assert_eq!(ozet(&a), ozet(&b));
        assert_ne!(ozet(&a), ozet(&kurgu(0.45, Bicim::Yatay, 6).1));
        // "Her yolun sonu görünmez" iki kez geçer: aynı gösteri, aynı renk, artan güç.
        // Görsel gelirse gösteri ona göre değişebilir; burada görsel yoktur.
        let (_, a) = kurgu_g(0.45, Bicim::Yatay, 5, false);
        let n: Vec<_> = a.sahneler.iter().filter(|s| s.sozcukler.iter().any(|w| w.no == Some(1) || w.no == Some(26))).collect();
        assert_eq!(n.len(), 2);
        assert_eq!(std::mem::discriminant(&n[0].tur), std::mem::discriminant(&n[1].tur));
        assert!(n[0].palet == n[1].palet && n[1].guc > n[0].guc);
    }

    #[test]
    fn zemin_filmi_kelimesiyle_gelir() {
        let (_, k) = kurgu(0.45, Bicim::Yatay, 4);
        for (kelime, film) in [(1, 0), (12, 1)] {
            let s = k.sahneler.iter().find(|s| s.sozcukler.iter().any(|w| w.no == Some(kelime))).unwrap();
            assert_eq!(k.kare((s.bas + s.son) / 2.0).duvar.film, Some(film));
        }
        assert!(k.sahneler.iter().any(|s| s.zemin.is_none()));
    }

    #[test]
    fn panolar_yaziyi_sarar() {
        let mut turler = std::collections::HashSet::new();
        for b in [Bicim::Yatay, Bicim::Dikey] {
            for tohum in 0..24 {
                let (_, k) = kurgu_g(0.45, b, tohum, false);
                for s in &k.sahneler {
                    let Tur::Pano(tur, panolar) = &s.tur else { continue };
                    turler.insert(format!("{tur:?}"));
                    assert!((0..s.sozcukler.len()).all(|i| panolar.iter().filter(|p| p.kelimeler.contains(&i)).count() == 1));
                    for p in panolar {
                        let en = |t: &&Tas| (t.boyut.x * t.boyut.y * 1000.0) as i64;
                        let l = s.taslar.iter().filter(|t| t.levha && t.kelime == p.kelimeler.start).max_by_key(en).unwrap();
                        for t in s.taslar.iter().filter(|t| !t.levha && p.kelimeler.contains(&t.kelime)) {
                            let u = (t.yer - l.yer).abs() + t.boyut / 2.0;
                            assert!(u.x < l.boyut.x / 2.0 && u.y < l.boyut.y / 2.0, "{tur:?} {b:?} {tohum}: {u} {}", l.boyut);
                        }
                    }
                }
            }
        }
        assert_eq!(turler.len(), 3);
    }

    #[test]
    fn sozsuz_ve_bos() {
        let k = kur(&[], &[], 10.0, Bicim::Dikey, 1, &Baslik::default(), Sus::default());
        assert!(!k.kare(5.0).harfler.is_empty());
    }
}
