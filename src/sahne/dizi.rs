//! Sözleri sahnelere bölme ve her sahneyi kurma.

use super::ara::{Ara, Hava};
use super::gorsel::{Gorsel, Kaynak, Nesne, Sus, bol};
use super::gezi::Gezi;
use super::perde::{self, Acilis, Kapanis, Oyun, Perde};
use super::hiz::Hiz;
use super::fizik::{self, Cikis, Cisim, Iz};
use super::oyun::{CARPMA_SURE, CARPMA_X, Devir, Giris, ONCE, Pano, PanoTuru, Sahne, Sozcuk, Tas, Tur, Yuzey};
use super::{Baslik, Bicim, Kilit, Kilitler, Kurgu, Marka, siir, Sacilma, Tarz, arac::*, yerlesim};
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
const MOZAIK: f32 = 6.5;

/// Birlikte gösterilecek kelimeler.
fn grupla(z: &[Zamanli]) -> Vec<Range<usize>> {
    let bosluk = |i: usize| z[i].bas - z[i - 1].son;
    let mut g: Vec<Range<usize>> = Vec::new();
    for i in 0..z.len() {
        let yeni = i == 0 || z[i].satir != z[i - 1].satir || z[i].kisi != z[i - 1].kisi || bosluk(i) > 1.2;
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
                    && z[s.start].kisi == z[o.start].kisi
                    && z[s.end - 1].son - z[o.start].bas < 2.6 =>
            {
                o.end = s.end;
            }
            _ => son.push(s),
        }
    }
    son
}

/// Komşu grupları söz duvarı olacak uzun gruplara toplar; `true` olan grup duvardır.
fn duvarla(z: &[Zamanli], gruplar: Vec<Range<usize>>, tarz: Tarz, tohum: u64) -> Vec<(Range<usize>, bool)> {
    let bosluk = |i: usize| if i == 0 { 99.0 } else { z[i].bas - z[i - 1].son };
    let mut l: Vec<(Range<usize>, bool)> = Vec::new();
    if tarz == Tarz::Duvar {
        for g in gruplar {
            let ara = bosluk(g.start);
            match l.last_mut() {
                // Kısa duvar bir şey anlatmaz, uzunu ekrana sığmaz; aradaki duraklar bölünme yeridir.
                Some((o, _)) if ara < UZUN && z[g.start].kisi == z[o.start].kisi && o.len() + g.len() <= 30 && (o.len() < 12 || o.len() < 20 && ara < 0.5) => o.end = g.end,
                _ => l.push((g, true)),
            }
        }
        return l;
    }
    // Karışık tarzda arada bir, yinelenmeyen iki üç satırdan kısa bir duvar kurulur.
    let anahtar = |g: &Range<usize>| z[g.clone()].iter().map(|k| soz::sade(&k.metin)).collect::<Vec<_>>();
    let tek: Vec<bool> = {
        let a: Vec<_> = gruplar.iter().map(anahtar).collect();
        a.iter().map(|x| a.iter().filter(|y| *y == x).count() == 1).collect()
    };
    let mut r = Rast::yeni(tohum ^ 0xd0);
    let (mut i, mut son) = (0, 0);
    while i < gruplar.len() {
        let mut j = i + 1;
        while j < gruplar.len() && j < i + 3 && tek[i] && tek[j] && bosluk(gruplar[j].start) < 0.8 && z[gruplar[j].start].kisi == z[gruplar[i].start].kisi {
            j += 1;
        }
        let g = gruplar[i].start..gruplar[j - 1].end;
        if j > i + 1 && (8..=26).contains(&g.len()) && i >= son + 4 && r.oran() < 0.30 {
            l.push((g, true));
            (i, son) = (j, j);
        } else {
            l.push((gruplar[i].clone(), false));
            i += 1;
        }
    }
    l
}

/// Aralığı tek grup yapar, ona değen gruplardan yalnız dışarıda kalanı bırakır.
fn ayir(l: Vec<(Range<usize>, bool)>, r: &Range<usize>, duvar: bool) -> Vec<(Range<usize>, bool)> {
    let mut y: Vec<(Range<usize>, bool)> = Vec::new();
    for (g, d) in l {
        y.extend([g.start..g.end.min(r.start), g.start.max(r.end)..g.end].into_iter().filter(|k| k.start < k.end).map(|k| (k, d)));
    }
    y.push((r.clone(), duvar));
    y.sort_by_key(|k| k.0.start);
    y
}

/// Kafiye kümesinin rengi: duvarda okunan, yazının öteki renklerine benzemeyen bir renk.
fn kafiye_rengi(kume: usize, p: &Palet) -> Vec3 {
    const RENKLER: [u32; 8] = [0xffc21a, 0x19d3ff, 0xff4d9d, 0xa8ff2a, 0x6a11cb, 0xc4001d, 0x0b3fd1, 0x00623a];
    let (duvar, ana) = (renk(p.duvar), renk(p.ana));
    let zitlik = |c: Vec3| {
        let (a, b) = (isiklilik(c) + 0.05, isiklilik(duvar) + 0.05);
        (a / b).max(b / a)
    };
    let uygun: Vec<Vec3> = RENKLER.iter().map(|c| renk(*c)).filter(|c| zitlik(*c) > 2.6 && c.distance(ana) > 0.35).collect();
    uygun.get(kume % uygun.len().max(1)).copied().unwrap_or(renk(p.vurgu[0]))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Secim {
    Blok,
    /// Vurucu satır: bölünmeyen tek blok.
    Vurucu,
    Carpisma,
    Tunel,
    Halka,
    Dev,
    Pano(PanoTuru),
    Gezi,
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
    } else if soz_kokten(sade, &["gazete", "haber", "manşet", "duyur", "ilan"]) {
        Some(PanoTuru::Gazete)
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
            parilti: 0.0,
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
            Secim::Blok | Secim::Gezi | Secim::Vurucu => true,
            Secim::Dev => n <= 2 && sure > 0.55,
            Secim::Carpisma => (2..=6).contains(&n) && a >= 0.30,
            Secim::Tunel => (3..=8).contains(&n) && a >= 0.30,
            Secim::Halka => (3..=8).contains(&n) && a >= 0.24,
            Secim::Pano(_) => (2..=9).contains(&n) && sure > 1.2,
        }
    }

    fn kur(&self, s: Range<usize>, secim: Secim, (palet, yuzey): (usize, Yuzey), tohum: u64) -> Sahne {
        let mut r = Rast::yeni(tohum);
        let p = &PALETLER[palet];
        let yazi = if r.oran() < 0.72 && secim != Secim::Vurucu { YaziTipi::Bebas } else { YaziTipi::Anton };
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
        // Neon harfin yalnız çizgisi vardır.
        let duz = |g: bool| (g || yuzey == Yuzey::Neon, derin, 0);
        let tek = |k: usize, alan: Vec2, r: &mut Rast| yerlesim::blok(&metin[k..=k], yazi, alan, r);

        let tur = match secim {
            Secim::Blok | Secim::Vurucu => {
                // Uzun gruplar ikiye bölünür: ilk yarı yana devrilir.
                let bol = (s.len() >= 5 && secim == Secim::Blok).then(|| {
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
                    tas_ekle(&mut taslar, i, y, yazi, Vec2::ZERO, renkler[i], (yuzey == Yuzey::Neon, 0.45, 0));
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
                        parilti: 0.0,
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
                } else if tur == PanoTuru::Gazete {
                    let dis = if yatay { Vec2::new(12.4, 8.2) } else { Vec2::new(8.6, 12.0) };
                    let (kagit, murekkep) = (renk(0xe6dcc4), renk(0x1b1916));
                    koy(0, '0', Vec3::Z * -0.4, dis.x, dis.y, 0.10, kagit);
                    let cizgi = |x: f32, y: f32, en: f32, kalin: f32| (Vec3::new(x, y, -0.33), en, kalin);
                    let mut cizgiler = vec![
                        cizgi(0.0, dis.y / 2.0 - 0.55, dis.x - 1.0, 0.22),
                        cizgi(0.0, dis.y / 2.0 - 0.85, dis.x - 1.0, 0.1),
                    ];
                    let (sutun, en_az) = if yatay { (4, 4) } else { (3, 6) };
                    let ust = dis.y / 2.0 - 1.15;
                    let alan = Vec2::new(dis.x - 1.2, dis.y - 1.15 - 0.95 - en_az as f32 * 0.32);
                    let y = yerlesim::blok(&metin, YaziTipi::Abril, alan, &mut r);
                    let (tepe, taban) = y.iter().fold((f32::MIN, f32::MAX), |(t, a), k| (t.max(k.sol.y + k.boy), a.min(k.sol.y)));
                    let yuk = tepe - taban;
                    let m = Vec2::new(0.0, ust - 0.15 - tepe);
                    // Başlıktan kalan yeri okunmayan sütunlar doldurur.
                    let satir = (((ust - 0.6 - yuk) - (0.5 - dis.y / 2.0)) / 0.32).max(en_az as f32) as usize;
                    let en = (dis.x - 1.0 - 0.4 * (sutun - 1) as f32) / sutun as f32;
                    for i in 0..sutun {
                        for j in 0..satir {
                            let boy = if j + 1 == satir { en * r.ara(0.4, 0.8) } else { en };
                            let x = -dis.x / 2.0 + 0.5 + i as f32 * (en + 0.4) + boy / 2.0;
                            cizgiler.push(cizgi(x, -dis.y / 2.0 + 0.5 + (satir - 1 - j) as f32 * 0.32, boy, 0.1));
                        }
                    }
                    for (yer, en, kalin) in cizgiler {
                        koy(0, '0', yer, en, kalin, 0.04, murekkep.lerp(kagit, if kalin > 0.15 { 0.0 } else { 0.45 }));
                    }
                    panolar.push(Pano { kelimeler: 0..s.len(), mil: Vec3::ZERO, yan });
                    yazilar.push((0..s.len(), y, m, murekkep));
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
                        let yazi = if tur == PanoTuru::Gazete { YaziTipi::Abril } else { yazi };
                        tas_ekle(&mut taslar, i, y, yazi, m, c, (false, 0.10, 0));
                    }
                }
                Tur::Pano(tur, panolar)
            }
            Secim::Gezi => {
                // Yakın söylenen bir ila üç kelime birlikte okunur.
                let mut obek: Vec<Range<usize>> = Vec::new();
                for i in 0..s.len() {
                    let (k, once) = (s.start + i, s.start + i.saturating_sub(1));
                    match obek.last_mut() {
                        Some(o)
                            if o.len() < 3
                                && self.z[k].satir == self.z[once].satir
                                && self.z[k].bas - self.z[s.start + o.start].bas < 0.55 =>
                        {
                            o.end = i + 1;
                        }
                        _ => obek.push(i..i + 1),
                    }
                }
                use YaziTipi::*;
                let mut onceki = Anton;
                let mut duzen = Vec::new();
                for o in obek {
                    let yazi = loop {
                        let y = r.sec(&[Anton, Anton, Bebas, Abril, Abril, Courier, Caveat, Lobster]);
                        if y != onceki || y == Anton {
                            break y;
                        }
                    };
                    onceki = yazi;
                    // Büyük harfle okunmayan yazılar küçük harfle dizilir.
                    let kucuk = matches!(yazi, Courier | Caveat | Lobster) || r.oran() < 0.35;
                    let m: Vec<String> = metin[o.clone()].iter().map(|k| if kucuk { soz::kucult(k) } else { k.clone() }).collect();
                    let alan = self.alan * Vec2::new(0.88, if o.len() == 1 { 0.42 } else { 0.72 });
                    let y = yerlesim::blok(&m, yazi, alan, &mut r);
                    for (i, y) in o.clone().zip(&y) {
                        (soz_[i].merkez, soz_[i].boyut) = kutu(y);
                        if soz_[i].etki.is_none() {
                            soz_[i].giris = r.sec(&[Giris::Uzaklas, Giris::Daktilo, Giris::Kapak, Giris::Topla]);
                        }
                        let ince = matches!(yazi, Courier | Caveat | Lobster);
                        let ek = (self.z[s.start + i].geri && !ince, if ince { 0.12 } else { 0.22 }, 0);
                        tas_ekle(&mut taslar, i, y, yazi, Vec2::ZERO, renkler[i], ek);
                    }
                    let anlar = (soz_[o.start].bas, soz_[o.end - 1].bas);
                    duzen.push((anlar, o, blok_kutusu(&y) + Vec2::Y * if kucuk { 0.5 } else { 0.0 }));
                }
                Tur::Gezi(Gezi::yeni(duzen, self.alan, &mut r))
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
            yuzey,
            ayna: 0.0,
            nesneler: Vec::new(),
            kay: Vec3::ZERO,
            akar: false,
            zemin: None,
            cikis: Cikis::Yigil,
            dagilma: Default::default(),
            guc: 1.0,
            tohum,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn perde(&self, oyun: Oyun, (bas, son): (f32, f32), b: &Baslik, m: &Marka, vuruslar: &[(f32, f32)], palet: usize, tohum: u64) -> Sahne {
        let mut r = Rast::yeni(tohum);
        let sozler: Vec<(String, bool)> = self.z.iter().map(|k| (k.metin.clone(), k.geri)).collect();
        let vurucu = if oyun == Oyun::Fragman { perde::vurucular(&sozler, &b.ad, 4) } else { Vec::new() };
        let ic: Vec<(f32, f32)> = vuruslar.iter().filter(|v| (bas..son).contains(&v.0)).map(|v| (v.0 - bas, v.1)).collect();
        let p = Perde::yeni(oyun, son - bas, self.bicim, b, m, &vurucu, &ic, &PALETLER[palet], &mut r);
        Sahne {
            bas,
            son,
            tur: Tur::Perde(p),
            sozcukler: Vec::new(),
            taslar: Vec::new(),
            palet,
            yuzey: Yuzey::Duz,
            ayna: 0.0,
            nesneler: Vec::new(),
            kay: Vec3::ZERO,
            akar: !matches!(oyun, Oyun::Sokak | Oyun::Imza),
            zemin: None,
            cikis: Cikis::Patla,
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
                an = bas + ((son - bas) * 0.42).min(3.0) + 1.5;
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
                let g = Gorsel { kelime: 0, kaynak: Some(k), hareket: Hareket::Otur, siren: false, elle: false };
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
            yuzey: Yuzey::Duz,
            ayna: 0.0,
            nesneler: Vec::new(),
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

/// Kilitli bir sahne, kelimeleriyle.
type Hazir = (Range<usize>, Sahne);

/// Kurguyu kurar. Aynı girdi ve tohum hep aynı videoyu verir.
pub fn kur(z: &[Zamanli], vuruslar: &[(f32, f32)], sure: f32, bicim: Bicim, tohum: u64, baslik: &Baslik, sus: Sus) -> Kurgu {
    let bos = Kilitler::default();
    let k = sus.kilit.unwrap_or(&bos);
    // Kilitli sahne, ilk göründüğü sürüm yeniden kurularak alınır.
    let mut surumler: Vec<Option<Kurgu>> = k.gecmis.iter().map(|_| None).collect();
    fn sahneler(l: &[Kilit], gecmis: &[Option<Kurgu>], z: &[Zamanli]) -> Vec<Hazir> {
        l.iter()
            .filter(|k| k.ilk <= k.son && k.son < z.len())
            .filter_map(|k| {
                let uyar = |s: &&Sahne| s.sozcukler.first().and_then(|w| w.no) == Some(k.ilk) && s.sozcukler.last().and_then(|w| w.no) == Some(k.son);
                Some((k.ilk..k.son + 1, gecmis.get(k.surum)?.as_ref()?.sahneler.iter().find(uyar)?.clone()))
            })
            .collect()
    }
    // Sürüm yalnız kendinden öncekilerin sahnelerini taşıyabilir.
    let son = k.simdi.iter().map(|k| k.surum + 1).max().unwrap_or(0).min(k.gecmis.len());
    for (i, s) in k.gecmis[..son].iter().enumerate() {
        let hazir = sahneler(&s.kilitler, &surumler[..i], z);
        surumler[i] = Some(kur_bir(z, vuruslar, sure, bicim, s.tohum, baslik, sus, &hazir));
    }
    kur_bir(z, vuruslar, sure, bicim, tohum, baslik, sus, &sahneler(&k.simdi, &surumler, z))
}

#[allow(clippy::too_many_arguments)]
fn kur_bir(
    z: &[Zamanli],
    vuruslar: &[(f32, f32)],
    sure: f32,
    bicim: Bicim,
    tohum: u64,
    baslik: &Baslik,
    Sus { gorseller, zeminler, ses, hiz, tarz, acilis, kapanis, marka, kafiye, punch, vurucu, paletler, kilit: _ }: Sus,
    hazir: &[Hazir],
) -> Kurgu {
    let marka = marka.cloned().unwrap_or_default();
    let son = Son::kur(z, vuruslar, sure, kapanis, baslik, &marka, &mut Rast::yeni(tohum ^ 0x50));
    let mut k = Kurucu { z, bicim, alan: bicim.alan() };
    let mut r = Rast::yeni(tohum);
    let mut gruplar = duvarla(z, grupla(z), tarz, tohum);
    let patlayan = if punch { vurucu.and_then(|v| siir::sigdir(z, v.0..v.1 + 1)).or_else(|| siir::sigdir(z, siir::vurucu_satir(z)?)) } else { None };
    if let Some(p) = &patlayan {
        gruplar = ayir(gruplar, p, false);
    }
    for (r, s) in hazir {
        gruplar = ayir(gruplar, r, matches!(s.tur, Tur::Gezi(_)));
    }
    let (gruplar, duvarlar): (Vec<_>, Vec<_>) = gruplar.into_iter().unzip();
    let kafiyeler = if kafiye { siir::kafiyeler(z) } else { vec![None; z.len()] };
    let hepsi: Vec<usize> = (0..RENKLI).collect();
    let havuz = if paletler.len() >= 3 { paletler } else { &hepsi[..] };
    let oteki = |palet: usize, k: usize| {
        let i = havuz.iter().position(|p| *p == palet).unwrap_or(0);
        havuz[(i + 1 + k % (havuz.len() - 1)) % havuz.len()]
    };
    // Söz duvarı tarzında bütün sahneler aynı koyu zemindedir.
    let boya = |p: usize| if tarz == Tarz::Duvar { KOYU + (tohum % 2) as usize } else { p };
    let anahtar = |g: &Range<usize>| -> String {
        z[g.clone()].iter().map(|k| soz::sade(&k.metin)).collect::<Vec<_>>().join(" ")
    };
    let mut sayi: HashMap<String, usize> = HashMap::new();
    for g in &gruplar {
        *sayi.entry(anahtar(g)).or_default() += 1;
    }
    let nakarat_paleti = havuz[r.sayi() as usize % havuz.len()];
    let mut palet = oteki(nakarat_paleti, r.sayi() as usize);
    // Düette herkesin kendi rengi vardır; ikincininki ilkininkinden en uzak olandır.
    let kisi_paletleri = {
        let duvar = |p: usize| renk(PALETLER[p].duvar).powf(0.45);
        let ilk = palet;
        let iki = *havuz.iter().filter(|p| **p != ilk).max_by(|a, b| duvar(**a).distance(duvar(ilk)).total_cmp(&duvar(**b).distance(duvar(ilk)))).unwrap();
        [ilk, iki, nakarat_paleti]
    };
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
            let pano = Secim::Pano(gr.sec(&[PanoTuru::Balon, PanoTuru::Balon, PanoTuru::Telefon, PanoTuru::Tabela, PanoTuru::Gazete]));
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
        let patlar = patlayan.as_ref() == Some(g);
        if duvarlar[n] {
            secim = Secim::Gezi;
        }
        let siren = gorseller.iter().find(|x| x.siren && g.contains(&x.kelime));
        // Kullanıcının seçtiği görsel hepsinden önce gelir.
        let gorsel = gorseller
            .iter()
            .find(|x| x.elle && g.contains(&x.kelime))
            .or(siren)
            .or_else(|| gorseller.iter().find(|x| g.contains(&x.kelime)))
            .filter(|x| x.kaynak.is_some() && !(patlar && !x.elle) && (x.siren || x.elle || z[x.kelime].bas - son_nesne > NESNE_ARASI))
            .copied();
        let kacinci = gorulen.entry(a.clone()).or_default();
        *kacinci += 1;
        // Nakaratın gösterisi aynı kalır ama yerleşimi her gelişinde değişir.
        gr = Rast::yeni(gr.sayi() ^ (*kacinci as u64) << 40);
        // Sözün kendisi balon, telefon ya da tabela istiyorsa çoğu kez o kurulur, nesne gelmez.
        let istenen = g.clone().find_map(|i| pano_sozu(&soz::sade(&z[i].metin))).map(Secim::Pano);
        let mut gorsel = gorsel;
        if let Some(p) = istenen.filter(|p| !duvarlar[n] && siren.is_none() && !gorsel.is_some_and(|x| x.elle) && (nakarat || *p != onceki) && k.uygun(g, *p)) {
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
        let arka = duvarlar[n] || gorsel.is_some_and(|x| !x.siren) && (matches!(secim, Secim::Tunel | Secim::Halka) || gr.oran() < 0.35);
        if gorsel.is_some() && !arka && matches!(secim, Secim::Tunel | Secim::Halka) {
            secim = Secim::Blok;
        }
        if patlar {
            secim = Secim::Vurucu;
        }
        onceki = secim;

        // Sözsüz bölüm.
        let once = if g.start > 0 { z[g.start - 1].son } else { 0.0 };
        let bosluk = z[g.start].bas - once;
        if bosluk > UZUN || (n == 0 && bosluk > 1.6) {
            let mut bas = if n == 0 { 0.0 } else { once + (bosluk * 0.3).min(1.2) };
            let bit = z[g.start].bas - ONCE;
            if n == 0 && *baslik != Baslik::default() && bit >= perde::EN_AZ {
                // Ad dört beş saniye durur; kalan giriş müziğindir.
                let mut ar = Rast::yeni(tohum ^ 0xac);
                let son = if bit < perde::BOY + 1.6 {
                    bit
                } else {
                    vuruslar.iter().filter(|v| (v.0 - perde::BOY).abs() < 0.45).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(perde::BOY, |v| v.0)
                };
                let oyun = acilis_sec(acilis, son, z, &mut ar);
                let renk = if oyun == Oyun::Sokak { KOYU + 1 } else { boya(palet) };
                sahneler.push(k.perde(oyun, (0.0, son), baslik, &marka, vuruslar, renk, ar.sayi()));
                camli.push(false);
                bas = son;
            }
            let parca = if bit - bas > 0.5 { bolumle(bas, bit, vuruslar) } else { Vec::new() };
            for (i, &p) in parca.iter().enumerate() {
                let renk = if i + 1 == parca.len() { palet } else { oteki(palet, (tohum % 997) as usize + i * 2) };
                let hava = havalar.al(false);
                sahneler.push(k.ara(p, hava, Baslik::default(), &nesneler, boya(renk), tohum ^ 0xa0 ^ (n as u64) << 8 ^ i as u64));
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
                    let y = havuz[r.sayi() as usize % havuz.len()];
                    if y != palet && y != nakarat_paleti {
                        palet = y;
                        break;
                    }
                }
            }
        }
        let kisi = z[g.start].kisi;
        if let Some(i) = kisi {
            palet = kisi_paletleri[usize::from(i).min(2)];
        }
        // Düette söz kendi yanında durur, görsel öteki yana geçer.
        let taraf = kisi.filter(|i| *i < 2).map(|i| if i == 0 { -1.0 } else { 1.0 });
        let yerler = gorsel.filter(|_| !arka).map(|_| {
            let yan = gr.isaret();
            bol(bicim, bicim.alan(), taraf.map_or(yan, |t: f32| -t))
        });
        k.alan = yerler.map_or(bicim.alan(), |y| y.0);
        let yana = taraf.filter(|_| yerler.is_none() && !patlar && matches!(secim, Secim::Blok | Secim::Dev | Secim::Carpisma));
        if yana.is_some() {
            k.alan *= if bicim == Bicim::Yatay { Vec2::new(0.64, 1.0) } else { Vec2::new(1.0, 0.58) };
        }
        let mut yr = Rast::yeni(tohum ^ 0xf1 ^ if nakarat { karma(&a) } else { (n as u64) << 16 });
        let karanlik = z[g.clone()].iter().any(|k| etki(&soz::sade(&k.metin)) == Some(Etki::Karanlik));
        let zar = yr.oran();
        let yuzey = match secim {
            _ if patlar => Yuzey::Duz,
            Secim::Blok | Secim::Dev if gorsel.is_none() && zar < if karanlik { 0.5 } else { 0.10 } => Yuzey::Neon,
            Secim::Blok | Secim::Dev if gorsel.is_none() && zar > 0.86 => Yuzey::Ayna,
            _ => Yuzey::Duz,
        };
        if yuzey == Yuzey::Ayna {
            // Altta yansımaya yer kalır.
            k.alan.y *= 0.62;
        }
        let renkler = if yuzey == Yuzey::Neon { NEON } else if patlar { KOYU } else { boya(palet) };
        let mut s = k.kur(g.clone(), secim, (renkler, yuzey), gr.sayi());
        if let Some(t) = yana {
            s.kay += if bicim == Bicim::Yatay { Vec3::X * t * 2.6 } else { Vec3::Y * -t * 2.6 };
        }
        if !matches!(secim, Secim::Pano(_)) {
            for tas in s.taslar.iter_mut().filter(|t| t.yanki == 0) {
                let Some((kume, boy)) = s.sozcukler[tas.kelime].no.and_then(|i| kafiyeler[i]) else { continue };
                if tas.sira.0 + boy >= tas.sira.1 {
                    (tas.renk, tas.parilti) = (kafiye_rengi(kume, &PALETLER[s.palet]), 0.55);
                }
            }
        }
        if yuzey == Yuzey::Ayna {
            s.kay.y = bicim.yarim() * 0.24;
            s.ayna = s.kay.y - k.alan.y / 2.0 - 0.12;
        }
        k.alan = bicim.alan();
        s.akar = tarz != Tarz::Duvar && !patlar && Rast::yeni(tohum ^ 0xa4 ^ palet as u64).oran() < 0.55;
        if duvarlar[n] {
            // Duvarın arkasında birkaç görsel sırayla belirip söner.
            for x in gorseller.iter().filter(|x| g.contains(&x.kelime)) {
                let an = z[x.kelime].bas;
                if an - son_nesne > NESNE_ARASI || x.elle {
                    let p = &PALETLER[s.palet];
                    s.nesneler.extend(x.kaynak.map(|k| Nesne::yeni(x, k, bicim, Vec3::ZERO, (an, 0.0), p, s.tohum ^ x.kelime as u64).arkaya(bicim, 0.80)));
                    son_nesne = an;
                }
            }
        } else if let Some(x) = gorsel {
            let (_, kay, yer) = yerler.unwrap_or_default();
            son_nesne = z[x.kelime].bas;
            s.kay += kay;
            let p = &PALETLER[s.palet];
            // Bitişi sahnelerin süresi belli olunca konur.
            s.nesneler = x.kaynak.into_iter().map(|k| {
                let n = Nesne::yeni(&x, k, bicim, yer, (son_nesne, 0.0), p, s.tohum);
                if arka { n.arkaya(bicim, 0.50) } else { n }
            }).collect();
            // Aynı sahnede elle seçilmiş başka görsel varsa sırası gelince öncekinin yerini alır.
            for x in gorseller.iter().filter(|y| y.elle && y.kelime != x.kelime && g.contains(&y.kelime)) {
                son_nesne = z[x.kelime].bas;
                s.nesneler.extend(x.kaynak.map(|k| {
                    let n = Nesne::yeni(x, k, bicim, yer, (son_nesne, 0.0), p, s.tohum ^ x.kelime as u64);
                    if arka { n.arkaya(bicim, 0.50) } else { n }
                }));
            }
            s.nesneler.sort_by(|a, b| a.bas.total_cmp(&b.bas));
        }
        if let Some(x) = siren {
            sirenler.push(z[x.kelime].bas - 0.1);
        }
        if let Some((_, h)) = hazir.iter().find(|h| h.0 == *g) {
            s = h.clone();
            son_nesne = s.nesneler.iter().map(|n| n.bas).fold(son_nesne, f32::max);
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
    let son_mozaik = son.mozaik;
    // Son kart sayılmadan sözlerden sonra kalan yer.
    let (sure, govde) = (son.sure, son.govde);
    let (kart, geri, donma) = (son.kart, son.geri, son.donma);
    if sahneler.is_empty() || govde - son_soz > UZUN {
        let bas = if sahneler.is_empty() { 0.0 } else { son_soz + 1.0 };
        let son = govde.max(bas + 0.1);
        let ada_var = son_mozaik && !z.is_empty() && son - bas >= MOZAIK && !yazi::diz(&soz::ekran(&baslik.ad), YaziTipi::Bebas).0.is_empty();
        // Son sahne ada kalır; önünde yer varsa müzik kendi sahnelerini alır.
        let ayrim = if son - bas > 13.0 { son - 9.0 } else { bas };
        let mut parca = if ayrim > bas { bolumle(bas, ayrim, vuruslar) } else { Vec::new() };
        parca.push((ayrim, son));
        for (i, &p) in parca.iter().enumerate() {
            let sonuncu = i + 1 == parca.len();
            let hava = if sonuncu && ada_var { Hava::Mozaik } else { havalar.al(sonuncu) };
            // Son kart varsa ad orada yazar.
            let yazi = if sonuncu && (kart.is_none() || ada_var) { baslik.clone() } else { Baslik::default() };
            let renk = if sonuncu { nakarat_paleti } else { oteki(palet, (tohum % 997) as usize + i * 2) };
            sahneler.push(k.ara(p, hava, yazi, &nesneler, boya(renk), tohum ^ 0xb0 ^ (i as u64) << 8));
            camli.push(i == 0 || sonuncu);
        }
    }
    if let Some(bas) = kart {
        let palet = if marka.hesap.is_empty() { boya(nakarat_paleti) } else { MARKA };
        sahneler.push(k.perde(Oyun::Imza, (bas, sure), baslik, &marka, vuruslar, palet, tohum ^ 0x1a));
        camli.push(true);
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
            // Az sözlü sahnede film kimi zaman harflerin içinde oynar.
            let az = matches!(s.tur, Tur::Blok(None) | Tur::Dev) && s.sozcukler.len() <= 4 && s.yuzey == Yuzey::Duz;
            if az && Rast::yeni(s.tohum ^ 0xf2).oran() < 0.6 {
                (s.yuzey, s.palet, s.akar) = (Yuzey::Film, KOYU, false);
            }
        }
    }
    for s in &mut sahneler {
        let mut sonraki = s.son;
        for n in s.nesneler.iter_mut().rev() {
            // Sahnenin sonuna sıkışan nesne görünecek kadar öne alınır.
            n.bas = n.bas.min(sonraki - 0.9).max(s.bas);
            n.son = sonraki;
            n.ardi = sonraki < s.son;
            sonraki = n.bas;
        }
        if let Tur::Gezi(g) = &mut s.tur {
            // Görsel duvarda uzun kalmaz.
            s.nesneler.iter_mut().for_each(|n| n.son = n.son.min(n.bas + 4.2));
            let son = s.sozcukler.last().map_or(s.son, |w| (w.bas + 0.35).max(w.son.min(w.bas + 1.0)));
            g.cekil = (s.son - son > 0.5).then_some((son, (s.son - son).min(0.9)));
            // Söz bitince yalnız duvar görünsün.
            if let Some((n, c)) = s.nesneler.last_mut().zip(g.cekil) {
                n.son = n.son.min(c.0.max(n.bas + 0.9));
            }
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
        let sozlu = !matches!(sahneler[i + 1].tur, Tur::Ara(_) | Tur::Perde(_));
        let s = &mut sahneler[i];
        if let (Tur::Ara(a), true) = (&mut s.tur, sozlu) {
            a.gerilim = s.son - ((s.son - s.bas) * 0.55).min(2.6);
        }
    }
    let vurucu_no = patlayan.as_ref().and_then(|p| sahneler.iter().position(|s| s.sozcukler.first().and_then(|w| w.no) == Some(p.start) && s.sozcukler.last().and_then(|w| w.no) == Some(p.end - 1)));
    // Önceki söz bitince görüntü ağırlaşıp kararır; satır karanlıkta patlar.
    let agir = vurucu_no.filter(|i| *i > 0).and_then(|i| {
        let bas = sahneler[i].bas;
        let once = z[..patlayan.as_ref()?.start].last().map_or(0.0, |k| k.son.min(k.bas + 0.5));
        let a = once.max(bas - 0.55).min(bas - 0.12);
        Some((a.max(sahneler[i - 1].bas), bas))
    });
    let mut son_cam = -99.0;
    for i in 0..n {
        let kirilan = sahneler[i].sozcukler.iter().any(|k| k.etki == Some(Etki::Kirilma));
        let vuran = vurucu_no == Some(i);
        // Son vuruşta donan görüntü hep kırılır.
        let darbe = donma.is_some() && i + 2 == n;
        let cam = i + 1 < n && (darbe || vuran || (camli[i + 1] || kirilan) && sahneler[i].son - son_cam > 9.0 && !(geri.is_some() && i + 2 == n));
        let s = &mut sahneler[i];
        s.cikis = if cam {
            son_cam = s.son;
            Cikis::Cam
        } else {
            let patlar = s.sozcukler.iter().any(|k| k.etki == Some(Etki::Patlama));
            let mut r = Rast::yeni(s.tohum ^ 0xc1);
            if patlar {
                Cikis::Patla
            } else if matches!(s.tur, Tur::Gezi(_)) {
                r.sec(&[Cikis::Kum, Cikis::Patla])
            } else {
                r.sec(&[Cikis::Yigil, Cikis::Yigil, Cikis::Patla, Cikis::Supur, Cikis::Kum])
            }
        };
        // Geri sarılınca ekranda sahnenin kendisi kalmaz, dağılacak şey de yoktur.
        if geri.is_none() || i + 2 != n {
            s.dagilmayi_kur(-bicim.yarim() + 0.3);
        }
    }

    // Açılış sahnesi yoksa ad kartı gelir.
    let adsiz = !matches!(sahneler[0].tur, Tur::Perde(_)) && sahneler[0].sozcukler.iter().all(|w| w.no.is_some());
    let kunye = (adsiz && *baslik != Baslik::default()).then(|| baslik.clone());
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
        bozulmalar: Vec::new(),
        kunye,
        marka,
        donma,
        geri,
        kartli: kart.is_some(),
        vurucu: vurucu_no,
        agir,
        hiz: if hiz { Hiz::yeni(z, sure) } else { None },
        tohum,
    };
    olaylar(&mut kurgu);
    for i in 0..n {
        if kurgu.sahneler[i].cikis == Cikis::Cam {
            let t = (kurgu.sahneler[i].son - 0.001).max(kurgu.sahneler[i].bas);
            kurgu.donmus[i] = Some(kurgu.duz_kare(kurgu.icerik(t), false, t).into());
        }
    }
    kurgu
}

/// Videonun nasıl biteceği.
struct Son {
    /// Kartla birlikte videonun süresi: söz sona dek sürüyorsa kart için uzar.
    sure: f32,
    /// Sözlerden sonraki sahnelerin bittiği an.
    govde: f32,
    kart: Option<f32>,
    geri: Option<(f32, f32)>,
    donma: Option<(f32, f32)>,
    mozaik: bool,
}

impl Son {
    fn kur(z: &[Zamanli], vuruslar: &[(f32, f32)], sure: f32, secim: Kapanis, b: &Baslik, m: &Marka, r: &mut Rast) -> Self {
        const SARMA: f32 = 2.0;
        let (adli, imzali) = (*b != Baslik::default(), !m.hesap.is_empty());
        let yalin = Self { sure, govde: sure, kart: None, geri: None, donma: None, mozaik: true };
        if !adli && !imzali || z.is_empty() && sure < 7.0 {
            return yalin;
        }
        let son_soz = z.last().map_or(0.0, |k| k.son).min(sure);
        let kalan = sure - son_soz;
        let imza = if imzali { perde::IMZA } else { 0.0 };
        let adli = adli && !yazi::diz(&soz::ekran(&b.ad), YaziTipi::Bebas).0.is_empty() && !z.is_empty();
        let secim = match secim {
            Kapanis::Otomatik if adli && kalan >= MOZAIK + 1.2 + imza => if r.oran() < 0.65 { Kapanis::Mozaik } else { Kapanis::GeriSar },
            Kapanis::Otomatik if kalan >= 5.0 && !z.is_empty() => r.sec(&[Kapanis::GeriSar, Kapanis::SonDarbe]),
            Kapanis::Mozaik if !adli => Kapanis::SonDarbe,
            Kapanis::Otomatik => Kapanis::SonDarbe,
            s => s,
        };
        match secim {
            Kapanis::Mozaik => {
                let sure = sure.max(son_soz + 1.0 + MOZAIK + 0.2 + imza);
                Self { sure, govde: sure - imza, kart: imzali.then_some(sure - imza), mozaik: true, ..yalin }
            }
            Kapanis::GeriSar => {
                let sure = sure.max(son_soz + 0.35 + SARMA + perde::IMZA);
                let kart = sure - perde::IMZA;
                Self { sure, govde: kart - SARMA, kart: Some(kart), geri: Some((kart - SARMA, kart)), mozaik: false, ..yalin }
            }
            _ => {
                // Kart son güçlü vuruşta gelir.
                let hedef = (sure - perde::IMZA).max(son_soz + 0.45);
                let kart = vuruslar
                    .iter()
                    .filter(|v| v.0 >= son_soz + 0.3 && (v.0 - hedef).abs() < 0.7)
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(hedef, |v| v.0);
                Self { sure: sure.max(kart + perde::IMZA), govde: kart, kart: Some(kart), donma: Some(((kart - 0.42).max(0.0), kart)), mozaik: false, ..yalin }
            }
        }
    }
}

/// Şarkının girişine uyan açılış.
fn acilis_sec(a: Acilis, sure: f32, z: &[Zamanli], r: &mut Rast) -> Oyun {
    let yeterli = z.iter().filter(|k| !durak_mi(&soz::sade(&k.metin))).count() >= 8;
    let fragman = yeterli && sure >= 3.2;
    match a {
        Acilis::Vurus => Oyun::Vurus,
        Acilis::Sokak => Oyun::Sokak,
        Acilis::Kaset => Oyun::Kaset,
        Acilis::Fragman if fragman => Oyun::Fragman,
        Acilis::Fragman => Oyun::Vurus,
        Acilis::Otomatik => {
            let sokak = z.iter().filter(|k| matches!(pano_sozu(&soz::sade(&k.metin)), Some(PanoTuru::Tabela)) || soz::sade(&k.metin).starts_with("gece")).count();
            let mut l = vec![Oyun::Vurus; 3];
            if fragman {
                l.extend([Oyun::Fragman; 3]);
            }
            if sure >= 3.4 {
                l.push(Oyun::Kaset);
                l.extend(vec![Oyun::Sokak; if sokak > 1 { 4 } else { 1 }]);
            }
            r.sec(&l)
        }
    }
}

/// Kelimelerin çarpma, parlama ve kıvılcım olayları.
fn olaylar(k: &mut Kurgu) {
    let mut r = Rast::yeni(k.tohum ^ 0xe7);
    let mut son_bozulma = 0.0;
    if let Some(w) = k.vurucu.and_then(|i| k.sahneler[i].sozcukler.first()) {
        k.parlamalar.push((w.bas, 0.5));
        k.sarsintilar.push((w.bas, 1.3));
    }
    for s in &k.sahneler {
        // Arada bir sahne bozulan yayın gibi açılır.
        let mut b = Rast::yeni(s.tohum ^ 0xb7);
        if s.bas - son_bozulma > 9.0 && !matches!(s.tur, Tur::Ara(_)) && b.oran() < if s.guc > 1.0 { 0.7 } else { 0.25 } {
            son_bozulma = s.bas;
            let an = s.sozcukler.first().map_or(s.bas, |w| w.bas);
            k.bozulmalar.push((an - 0.08, 0.9));
            // İkinci, kısa vuruş gerçek bir arıza gibi durur.
            k.bozulmalar.push((an + b.ara(0.35, 0.6), 0.5));
        }
        if s.cikis == Cikis::Kum {
            let t = s.tozlar();
            let adet = (700 / t.len().max(1)).clamp(3, 16);
            for (yer, boyut, renk, sira) in t {
                k.sacilmalar.push(Sacilma {
                    an: s.son + sira,
                    yer,
                    yayilma: boyut / 2.0,
                    renk: renk * 0.8 + 0.05,
                    adet,
                    hiz: 3.2,
                    dogum: 0.25,
                    cekim: -2.0,
                    tohum: b.sayi(),
                });
            }
        }
        let p = &PALETLER[s.palet];
        let vurgu = renk(p.vurgu[0]);
        for n in s.nesneler.iter().filter(|n| n.hareket == Hareket::Duser && !n.arka) {
            k.sarsintilar.push((n.bas, 0.9));
        }
        for (i, w) in s.sozcukler.iter().enumerate() {
            let carpan = matches!(s.tur, Tur::Carpisma(_)) && i > 0;
            let sert = carpan || matches!(w.giris, Giris::Dus | Giris::Uzaklas) && !matches!(s.tur, Tur::Tunel | Tur::Halka(..) | Tur::Gezi(_));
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
        if let Tur::Perde(p) = &s.tur {
            for d in p.darbeler(k.bicim) {
                let an = s.bas + d.an;
                if d.guc > 0.0 {
                    k.sarsintilar.push((an, d.guc));
                }
                if d.parlama > 0.0 {
                    k.parlamalar.push((an, d.parlama));
                }
                k.sacilmalar.push(Sacilma {
                    an,
                    yer: d.yer,
                    yayilma: d.yayilma,
                    renk: p.toz() * if d.sis { 0.5 } else { 1.0 },
                    adet: d.adet,
                    hiz: if d.sis { 1.2 } else { 12.0 },
                    dogum: if d.sis { 0.2 } else { 0.0 },
                    cekim: if d.sis { 0.6 } else { 7.0 },
                    tohum: r.sayi(),
                });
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
    use crate::sahne::kunye;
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
                Zamanli { metin: k.metin, satir: k.satir, geri: k.geri, bas, son: bas + aralik * 0.9, guven: 1.0, kuskulu: false, kisi: None }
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
                elle: false,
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
            tarz: if tohum % 4 == 3 { Tarz::Duvar } else { Tarz::Karisik },
            ..Default::default()
        });
        (z, k)
    }

    #[test]
    fn giriste_yazi_ekrana_sigar() {
        for b in [Bicim::Yatay, Bicim::Dikey] {
            let en = if b == Bicim::Yatay { 16.0 / 9.0 } else { 9.0 / 16.0 };
            for acilis in [Acilis::Vurus, Acilis::Sokak, Acilis::Fragman, Acilis::Kaset] {
                for tohum in 0..4 {
                    let (_, k) = dolu(b, tohum, acilis, Kapanis::Otomatik, None);
                    let s = &k.sahneler[0];
                    let kare = k.kare(s.son * 0.7);
                    let c = &kare.kamera;
                    let m = izdusum::perspective(c.aci, en, 0.1, 200.0) * gorus::look_at_mat4(c.goz, c.hedef, Vec3::new(c.donus.sin(), c.donus.cos(), 0.0));
                    let l: Vec<_> = kare.harfler.iter().filter(|h| !h.duz).map(|h| m.project_point3(h.yer.w_axis.truncate())).collect();
                    let icte = l.iter().filter(|p| p.x.abs() < 1.0 && p.y.abs() < 1.0).count();
                    // Sokağın tuğlaları bilerek ekranın dışına taşar.
                    let yeter = acilis == Acilis::Sokak || icte * 10 >= l.len() * 8;
                    assert!(icte >= 10 && yeter, "{b:?} {acilis:?} {tohum}: {icte}/{}", l.len());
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
                let nesneli: Vec<_> = k.sahneler.iter().filter_map(|s| Some((s, s.nesneler.first()?))).collect();
                assert!(k.sahneler.iter().map(|s| s.nesneler.len()).sum::<usize>() >= 3);
                for (s, n) in nesneli {
                    assert!(n.bas >= s.bas && n.son <= s.son && n.son - n.bas > 0.8);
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
        assert!(matches!(k.sahneler[0].tur, Tur::Perde(_)), "açılış başlığı");
        assert!(k.sahneler.windows(2).all(|w| w[0].son == w[1].bas && w[0].bas < w[0].son));
        assert!(k.sahneler.iter().filter(|s| matches!(s.tur, Tur::Ara(_) | Tur::Perde(_))).count() >= 3);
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
    fn elle_secilen_gorsel_hep_gorunur() {
        let z = sozler(0.45);
        // Ara kuralı, siren ya da pano bunların yerini alamaz; aynı satırdaki ikisi de görünür.
        for tarz in [Tarz::Karisik, Tarz::Duvar] {
            for tohum in 0..12 {
                for kelime in [2, 9, 17, 25] {
                    let mut l = gorseller(z.len());
                    let secilen = [kelime, kelime + 2];
                    l.retain(|g| !secilen.contains(&g.kelime));
                    l.extend(secilen.map(|kelime| Gorsel {
                        kelime,
                        kaynak: Some((Kaynak::Siluet(3), [1.0, 1.0])),
                        hareket: Hareket::Otur,
                        siren: false,
                        elle: true,
                    }));
                    let sus = Sus { gorseller: &l, tarz, ..Default::default() };
                    let k = kur(&z, &vuruslar(), z.last().unwrap().son + 1.0, Bicim::Yatay, tohum, &Baslik::default(), sus);
                    for x in secilen {
                        let n = k.sahneler.iter().flat_map(|s| &s.nesneler).find(|n| n.kelime == x);
                        let n = n.unwrap_or_else(|| panic!("{tarz:?} {tohum} {x}"));
                        assert!(n.son - n.bas > 0.4 && n.durus((n.bas + n.son) / 2.0, 0.0).is_some_and(|d| d.olcek > 0.3), "{x} {} {}", n.bas, n.son);
                    }
                }
            }
        }
    }

    #[test]
    fn duvar_tarzi_ve_kunye() {
        let z = sozler(0.4);
        let ad = Baslik { ad: "Zeytin Dalı".into(), sanatci: "Musab".into() };
        let sure = z.last().unwrap().son + 1.0;
        let k = kur(&z, &vuruslar(), sure, Bicim::Dikey, 2, &ad, Sus { tarz: Tarz::Duvar, ..Default::default() });
        assert!(k.sahneler.iter().all(|s| match s.tur {
            Tur::Perde(_) => true,
            Tur::Gezi(_) | Tur::Ara(_) => s.palet == KOYU,
            _ => false,
        }));
        assert!(k.kunye.is_none(), "ad girişte yazıyor");
        // Söz hemen başlarsa ad köşede belirir.
        let bas = z[0].bas - 0.5;
        let kisa: Vec<Zamanli> = z.iter().map(|k| Zamanli { bas: k.bas - bas, son: k.son - bas, ..k.clone() }).collect();
        let k = kur(&kisa, &[], sure - bas, Bicim::Dikey, 2, &ad, Sus::default());
        assert_eq!(k.kunye.as_ref(), Some(&ad));
        let duz = |t: f32| k.kare(t).harfler.iter().filter(|h| h.duz).count();
        assert!(duz(2.0) > 10 && duz(kunye::SON + 0.1) == 0);
    }

    #[test]
    fn zemin_filmi_kelimesiyle_gelir() {
        let (_, k) = kurgu(0.45, Bicim::Yatay, 4);
        for (kelime, film) in [(1, 0), (12, 1)] {
            let s = k.sahneler.iter().find(|s| s.sozcukler.iter().any(|w| w.no == Some(kelime))).unwrap();
            let d = k.kare((s.bas + s.son) / 2.0).duvar;
            assert_eq!(d.film.or(d.harf_filmi), Some(film));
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
        assert_eq!(turler.len(), 4);
    }

    /// Marka, kafiye ve vurucu satır açıkken kurulan video.
    fn dolu(b: Bicim, tohum: u64, acilis: Acilis, kapanis: Kapanis, kilit: Option<&Kilitler>) -> (Vec<Zamanli>, Kurgu) {
        let z = sozler(0.45);
        let marka = Marka { hesap: "ornek".into(), kisa: "ÖR".into(), ..Default::default() };
        let vurucu = z.iter().position(|k| k.satir == 4).zip(z.iter().rposition(|k| k.satir == 4));
        let ad = Baslik { ad: "Zeytin Dalı".into(), sanatci: "Musab".into() };
        let sus = Sus { acilis, kapanis, marka: Some(&marka), kafiye: true, punch: true, vurucu, kilit, ..Default::default() };
        let k = kur(&z, &vuruslar(), z.last().unwrap().son + 1.0, b, tohum, &ad, sus);
        (z, k)
    }

    #[test]
    fn acilis_ve_kapanis_secenekleri() {
        for b in [Bicim::Yatay, Bicim::Dikey] {
            for (a, c) in [
                (Acilis::Vurus, Kapanis::Mozaik),
                (Acilis::Sokak, Kapanis::GeriSar),
                (Acilis::Fragman, Kapanis::SonDarbe),
                (Acilis::Kaset, Kapanis::Otomatik),
            ] {
                let (z, k) = dolu(b, 4, a, c, None);
                assert!(matches!(k.sahneler[0].tur, Tur::Perde(_)), "{a:?}");
                assert!(!k.kare(0.0).harfler.is_empty(), "{a:?}: ilk kare boş");
                // Söz bitiminden sonra çıkışa yer açılır, son kare boş değildir.
                assert!(k.sure >= z.last().unwrap().son + 2.0, "{c:?} {}", k.sure);
                assert!(k.sahneler.windows(2).all(|w| (w[0].son - w[1].bas).abs() < 1e-3));
                assert!((k.sahneler.last().unwrap().son - k.sure).abs() < 0.05);
                assert!(k.kare(k.sure - 0.5).harfler.len() > 5);
                // Hesap adı sözlerin üstünde durur.
                for i in 0..20 {
                    let t = z[0].bas + i as f32;
                    assert!(k.kare(t).harfler.iter().filter(|h| h.duz).count() >= 6, "{t}");
                }
                assert!(k.kapak_ani() < k.sure);
            }
        }
    }

    #[test]
    fn vurucu_satir_tek_basina() {
        for tohum in 0..8 {
            let (z, k) = dolu(Bicim::Dikey, tohum, Acilis::Otomatik, Kapanis::Otomatik, None);
            let s = &k.sahneler[k.vurucu.expect("vurucu yok")];
            let satirlar: std::collections::HashSet<_> = s.sozcukler.iter().filter_map(|w| w.no).map(|n| z[n].satir).collect();
            assert_eq!(satirlar, [4].into());
        }
    }

    #[test]
    fn kilitli_sahne_karistirinca_kalir() {
        let kur = |t, k: Option<&Kilitler>| dolu(Bicim::Yatay, t, Acilis::Otomatik, Kapanis::Otomatik, k).1;
        let yer = |k: &Kurgu, ilk: usize| {
            let s = k.sahneler.iter().find(|s| s.sozcukler.iter().any(|w| w.no == Some(ilk))).unwrap();
            (std::mem::discriminant(&s.tur), s.palet, s.tohum, s.bas.to_bits(), s.taslar.iter().map(|t| t.yer.to_array().map(f32::to_bits)).collect::<Vec<_>>())
        };
        let mut ayni = 0;
        for sira in 0..6 {
            let a = kur(5, None);
            let s = a.sahne_yerleri()[sira];
            let mut l = Kilitler::default();
            l.cevir(s.ilk, s.bit, 5, &[]);
            assert!(l.kilitli(s.ilk, s.bit));
            for t in 6..12 {
                let b = kur(t, Some(&l));
                assert_eq!(yer(&a, s.ilk).0, yer(&b, s.ilk).0, "{sira} {t}");
                assert_eq!((yer(&a, s.ilk).1, yer(&a, s.ilk).4), (yer(&b, s.ilk).1, yer(&b, s.ilk).4), "{sira} {t}");
                let mut nolar: Vec<_> = b.sahneler.iter().flat_map(|s| s.sozcukler.iter().filter_map(|w| w.no)).collect();
                nolar.sort();
                assert!(nolar.windows(2).all(|w| w[1] == w[0] + 1), "kelime eksik ya da fazla");
                // İkinci karıştırmada da aynı kalır.
                let c = kur(t + 20, Some(&l));
                assert_eq!(yer(&a, s.ilk).4, yer(&c, s.ilk).4);
                let baska = a.sahne_yerleri()[(sira + 2) % 6].ilk;
                ayni += usize::from(yer(&a, baska).4 == yer(&b, baska).4);
            }
            l.cevir(s.ilk, s.bit, 5, &[]);
            assert!(!l.kilitli(s.ilk, s.bit));
        }
        assert!(ayni < 12, "karıştırma ötekileri değiştirmiyor: {ayni}");
    }

    #[test]
    fn duette_her_sesin_rengi_ayri() {
        let mut z = sozler(0.45);
        z.iter_mut().for_each(|k| k.kisi = Some((k.satir % 2) as u8));
        let k = kur(&z, &vuruslar(), z.last().unwrap().son + 1.0, Bicim::Yatay, 3, &Baslik::default(), Sus::default());
        let mut renk = [const { Vec::new() }; 2];
        for s in &k.sahneler {
            let kisiler: std::collections::HashSet<_> = s.sozcukler.iter().filter_map(|w| w.no).filter_map(|n| z[n].kisi).collect();
            assert!(kisiler.len() < 2, "iki ses aynı sahnede");
            if let Some(k) = kisiler.into_iter().next() {
                renk[k as usize].push(s.palet);
            }
        }
        assert!(renk.iter().all(|r| !r.is_empty()) && !renk[0].iter().any(|p| renk[1].contains(p)), "{renk:?}");
    }

    #[test]
    fn sozsuz_ve_bos() {
        let k = kur(&[], &[], 10.0, Bicim::Dikey, 1, &Baslik::default(), Sus::default());
        assert!(!k.kare(5.0).harfler.is_empty());
    }
}
