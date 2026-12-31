//! Videonun açılışı ve son kartı: şarkının adı, sanatçısı ve hesabın imzası.

use super::ses::{BANT, Ses};
use super::{Baslik, Bicim, Marka, UZAKLIK, arac::*, matris, yerlesim};
use crate::cizim::kare::{Bicimli, HarfCiz, YaziTipi, sekil};
use crate::soz;
use glam::{Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Kullanıcının seçebildiği açılışlar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Acilis {
    #[default]
    Otomatik,
    /// Dev harfler ilk karede kameraya çarpar, ad ilk güçlü vuruşta kilitlenir.
    Vurus,
    /// Ad gece duvarına spreyle yazılır, sanatçının neonu yanar.
    Sokak,
    /// Şarkının vurucu kelimeleri art arda patlar, ardından ad gelir.
    Fragman,
    /// Etiketinde ad ve sanatçı yazan dönen kaset.
    Kaset,
}

/// Kullanıcının seçebildiği kapanışlar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Kapanis {
    #[default]
    Otomatik,
    /// Sözler şarkının adını örer, kamera harflerin arasına dalar.
    Mozaik,
    /// Video hızla geri sarılır.
    GeriSar,
    /// Son vuruşta görüntü donar, cam gibi kırılır.
    SonDarbe,
}

/// Açılışın sığması gereken en kısa süre (sn) ve adın ekranda kaldığı süre.
pub const EN_AZ: f32 = 2.6;
pub const BOY: f32 = 4.6;
/// Son kartın süresi (sn).
pub const IMZA: f32 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oyun {
    Vurus,
    Sokak,
    Fragman,
    Kaset,
    Imza,
}

#[derive(Debug, Clone, Copy)]
struct Harf {
    ag: Bicimli,
    yer: Vec2,
    boy: f32,
    /// Yazı içindeki yeri, 0-1.
    oran: f32,
}

/// Bir anda olan sarsıntı, parlama ve saçılma (sahne başından sn).
#[derive(Debug, Clone, Copy)]
pub struct Darbe {
    pub an: f32,
    pub guc: f32,
    pub parlama: f32,
    pub yer: Vec3,
    pub yayilma: Vec2,
    pub adet: usize,
    /// Sprey gibi yavaşça süzülür.
    pub sis: bool,
}

#[derive(Debug, Clone)]
pub struct Perde {
    pub oyun: Oyun,
    /// Adın yerine oturduğu an (sahne başından sn).
    kilit: f32,
    ad: Vec<Harf>,
    /// Sanatçının açılıştaki dev hâli ve sonraki küçük hâli.
    dev: Vec<Harf>,
    sanatci: Vec<Harf>,
    hesap: Vec<Harf>,
    kelimeler: Vec<Vec<Harf>>,
    /// Logonun çubukları: her sütunda alt ve üst uçlar (0-1), vurgulu mu.
    cubuklar: Vec<Vec<(f32, f32, bool)>>,
    ana: Vec3,
    vurgu: [Vec3; 2],
}

fn diz(metin: &str, yazi: YaziTipi, cizgi: bool, alan: Vec2, kay: Vec2, r: &mut Rast) -> Vec<Harf> {
    let k: Vec<String> = metin.split_whitespace().map(String::from).collect();
    let y = yerlesim::blok(&k, yazi, alan, r);
    let n = y.iter().map(|y| y.harfler.len()).sum::<usize>().max(1) as f32;
    y.iter()
        .flat_map(|y| y.harfler.iter().map(move |h| (Bicimli { harf: h.harf, yazi, cizgi }, y.harf_yeri(h) + kay, y.boy)))
        .enumerate()
        .map(|(i, (ag, yer, boy))| Harf { ag, yer, boy, oran: i as f32 / n })
        .collect()
}

fn ekran(s: &str) -> String {
    s.split_whitespace().map(soz::ekran).collect::<Vec<_>>().join(" ")
}

/// Baş harflerin ses çubuklarından çizimi.
fn cubukla(kisa: &str) -> Vec<Vec<(f32, f32, bool)>> {
    let b = |l: &[(f32, f32)], kirmizi| l.iter().map(|&(ust, alt)| (1.0 - alt / 700.0, 1.0 - ust / 700.0, kirmizi)).collect();
    if soz::kucult(kisa) == "hp" {
        // H ile P ortadaki bacağı paylaşır.
        return vec![
            b(&[(60.0, 640.0)], false),
            b(&[(275.0, 425.0)], false),
            b(&[(290.0, 410.0)], false),
            b(&[(0.0, 700.0)], true),
            b(&[(0.0, 135.0), (290.0, 425.0)], false),
            b(&[(20.0, 135.0), (290.0, 405.0)], false),
            b(&[(60.0, 365.0)], false),
        ];
    }
    let harfler: Vec<char> = soz::buyut(kisa).chars().filter(|h| h.is_alphanumeric()).take(3).collect();
    let mut l: Vec<Vec<(f32, f32, bool)>> = Vec::new();
    for (i, h) in harfler.iter().enumerate() {
        const SUTUN: usize = 5;
        if i > 0 {
            l.push(Vec::new());
        }
        l.extend(super::ara::dilimle(*h, SUTUN).into_iter().map(|s| s.into_iter().map(|(a, b)| (a, b, i == 1)).collect()));
    }
    if l.iter().all(Vec::is_empty) {
        // Baş harf verilmediyse yalnız ses çubukları.
        return [0.35, 0.7, 0.5, 1.0, 0.6, 0.85, 0.4]
            .iter()
            .enumerate()
            .map(|(i, b)| vec![(0.5 - b / 2.0, 0.5 + b / 2.0, i == 3)])
            .collect();
    }
    l
}

impl Perde {
    pub fn yeni(
        oyun: Oyun,
        sure: f32,
        b: Bicim,
        baslik: &Baslik,
        marka: &Marka,
        vurucu: &[String],
        vuruslar: &[(f32, f32)],
        p: &Palet,
        r: &mut Rast,
    ) -> Self {
        let alan = b.alan();
        let (ad, sanatci) = (ekran(&baslik.ad), ekran(&baslik.sanatci));
        // Yalnız biri yazıldıysa o büyük durur.
        let (ad, sanatci) = if ad.is_empty() { (sanatci, String::new()) } else { (ad, sanatci) };
        let mut s = Self {
            oyun,
            kilit: 0.0,
            ad: Vec::new(),
            dev: Vec::new(),
            sanatci: Vec::new(),
            hesap: Vec::new(),
            kelimeler: Vec::new(),
            cubuklar: Vec::new(),
            ana: renk(p.ana),
            vurgu: p.vurgu.map(renk),
        };
        // İstenen ana en yakın güçlü vuruş.
        let vur = |a: f32, b: f32, yoksa: f32| {
            vuruslar.iter().filter(|v| (a..b).contains(&v.0)).max_by(|x, y| x.1.total_cmp(&y.1)).map_or(yoksa, |v| v.0)
        };
        let yalin = sanatci.is_empty();
        let kapi = |oran: f32, y: f32| (Vec2::new(alan.x * 0.96, alan.y * oran), Vec2::new(0.0, alan.y * y));
        let (ana_alan, ana_kay) = if yalin { kapi(0.66, 0.0) } else { kapi(if b == Bicim::Yatay { 0.62 } else { 0.46 }, -0.10) };
        let (ust_alan, ust_kay) = (Vec2::new(alan.x * 0.7, alan.y * 0.15), Vec2::new(0.0, alan.y * if b == Bicim::Yatay { 0.36 } else { 0.24 }));
        match oyun {
            Oyun::Vurus => {
                s.kilit = if yalin { 0.3 } else { vur(0.8, (sure * 0.45).min(2.0), 1.2) };
                s.ad = diz(&ad, YaziTipi::Anton, false, ana_alan, ana_kay, r);
                let tohum = r.clone();
                s.sanatci = diz(&sanatci, YaziTipi::Bebas, false, ust_alan, ust_kay, &mut tohum.clone());
                s.dev = diz(&sanatci, YaziTipi::Bebas, false, alan, Vec2::ZERO, r);
            }
            Oyun::Fragman => {
                let n = vurucu.len().min(if sure < 3.6 { 3 } else { 4 });
                s.kelimeler = vurucu[..n].iter().map(|k| diz(k, YaziTipi::Anton, false, alan, Vec2::ZERO, r)).collect();
                s.kilit = n as f32 * SERI;
                s.ad = diz(&ad, YaziTipi::Anton, false, ana_alan, ana_kay, r);
                s.sanatci = diz(&sanatci, YaziTipi::Bebas, false, ust_alan, ust_kay, r);
            }
            Oyun::Sokak => {
                s.kilit = 1.4f32.min(sure * 0.42);
                // Koyu zeminin beyazı yerine boya rengi.
                s.vurgu = [renk(r.sec(&[0xff3d14, 0xffd21f, 0xb8f51f, 0xff4f9a])), renk(r.sec(&[0x3fe0ff, 0xff3fa0, 0x8f6bff]))];
                let buyuk = if b == Bicim::Yatay { 0.60 } else { 0.42 };
                s.ad = diz(&baslikca(if baslik.ad.is_empty() { &baslik.sanatci } else { &baslik.ad }), YaziTipi::Caveat, false, Vec2::new(alan.x, alan.y * buyuk), ana_kay, r);
                s.sanatci = diz(&sanatci, YaziTipi::Bebas, true, ust_alan * Vec2::new(1.0, 1.25), ust_kay, r);
            }
            Oyun::Kaset => {
                s.kilit = 0.8;
                s.ad = diz(&baslikca(if baslik.ad.is_empty() { &baslik.sanatci } else { &baslik.ad }), YaziTipi::Caveat, false, Vec2::new(7.6, 1.55), Vec2::new(0.0, 0.75), r);
                s.sanatci = diz(&sanatci, YaziTipi::Bebas, false, Vec2::new(5.0, 0.55), Vec2::new(0.0, 2.05), r);
            }
            Oyun::Imza => {
                let marka_var = !marka.hesap.is_empty();
                let dikey = b == Bicim::Dikey;
                if marka_var {
                    s.cubuklar = cubukla(&marka.kisa);
                    s.hesap = diz(&marka.yazi(), YaziTipi::Anton, false, Vec2::new(if dikey { 7.4 } else { 7.0 }, 0.95), Vec2::new(0.0, if dikey { -2.9 } else { -2.35 }), r);
                    let (y, boy) = if dikey { (5.0, 1.25) } else { (3.75, 0.85) };
                    let tam = [&ad, &sanatci].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" / ");
                    s.ad = diz(&tam, YaziTipi::Bebas, false, Vec2::new(alan.x * 0.8, boy), Vec2::new(0.0, y), r);
                } else {
                    s.ad = diz(&ad, YaziTipi::Anton, false, ana_alan, ana_kay, r);
                    s.sanatci = diz(&sanatci, YaziTipi::Bebas, false, ust_alan, ust_kay, r);
                }
            }
        }
        s
    }

    /// Kameranın sarsıldığı, ekranın parladığı ve parçacık saçılan anlar.
    pub fn darbeler(&self, b: Bicim) -> Vec<Darbe> {
        let d = |an, guc, parlama, adet| Darbe { an, guc, parlama, yer: Vec3::ZERO, yayilma: b.alan() * Vec2::new(0.45, 0.2), adet, sis: false };
        match self.oyun {
            Oyun::Vurus if self.dev.is_empty() => vec![d(0.24, 1.0, 0.28, 70)],
            Oyun::Vurus => vec![d(0.24, 0.8, 0.25, 40), d(self.kilit, 1.1, 0.30, 80)],
            Oyun::Fragman => (0..self.kelimeler.len())
                .map(|i| d(i as f32 * SERI, 0.6, 0.12, 14))
                .chain([d(self.kilit, 1.1, 0.32, 80)])
                .collect(),
            Oyun::Sokak => self
                .ad
                .iter()
                .map(|h| Darbe { an: self.puskurme(h), guc: 0.0, parlama: 0.0, yer: h.yer.extend(-0.4), yayilma: Vec2::splat(h.boy * 0.35), adet: 9, sis: true })
                .chain([d(self.kilit + 0.35, 0.25, 0.10, 0)])
                .collect(),
            Oyun::Kaset => vec![d(self.kilit, 0.7, 0.2, 30)],
            Oyun::Imza => vec![d(0.62, 0.5, 0.15, 40)],
        }
    }

    /// Harfin duvara püskürtüldüğü an.
    fn puskurme(&self, h: &Harf) -> f32 {
        -0.16 + (self.kilit + 0.16) * h.oran
    }

    pub fn ciz(&self, g: f32, sure: f32, vurus: f32, ses: &Ses, t: f32, b: Bicim, c: &mut Vec<HarfCiz>) {
        let e = if self.oyun == Oyun::Imza { 0.0 } else { gir((g - sure + 0.42) / 0.42) };
        match self.oyun {
            Oyun::Vurus => self.vurus(g, e, vurus, c),
            Oyun::Fragman => self.fragman(g, e, vurus, b, c),
            Oyun::Sokak => self.sokak(g, e, vurus, b, c),
            Oyun::Kaset => self.kaset(g, e, vurus, ses, t, b, c),
            Oyun::Imza => self.imza(g, vurus, ses, t, b, c),
        }
    }

    /// `olcek` ekranın ortasına göredir; `e` çıkışta 0'dan 1'e gider, harfler kameranın içinden geçer.
    fn yaz(&self, l: &[Harf], olcek: f32, e: f32, renk: Vec3, isik: f32, c: &mut Vec<HarfCiz>) {
        for h in l {
            let z = (olcek - 1.0).max(0.0) * 1.2 + 11.0 * e;
            if z > UZAKLIK - 2.5 {
                continue;
            }
            let o = olcek * (1.0 + 0.8 * e);
            let don = Quat::from_rotation_y((h.oran - 0.5) * e * 2.2);
            let m = matris((h.yer * o).extend(z), don, Vec3::new(h.boy * o, h.boy * o, 0.42 * h.boy));
            c.push(HarfCiz { bulanik: (e * 0.9).max(ic((olcek - 1.3) * 0.4)), ..HarfCiz::yeni(h.ag, m, renk, isik) });
        }
    }

    /// Vuruşta büyükten küçüğe inip yerine çakılan yazının ölçeği; `None` ise daha gelmedi.
    fn cakil(g: f32, an: f32) -> Option<f32> {
        const YOL: f32 = 0.20;
        let x = (g - an + YOL) / YOL;
        (x >= 0.0).then(|| if x < 1.0 { 1.0 + 3.2 * (1.0 - x * x) } else { 1.0 - 0.05 * (-(g - an) * 14.0).exp() * ((g - an) * 40.0).cos() })
    }

    fn vurus(&self, g: f32, e: f32, vurus: f32, c: &mut Vec<HarfCiz>) {
        let nabiz = 1.0 + 0.035 * vurus + 0.012 * g;
        let isik = |an: f32| 0.6 * (-(g - an).max(0.0) * 6.0).exp();
        if self.dev.is_empty() {
            // İlk karede harfler ekranı doldurmuştur.
            let o = Self::cakil(g + 0.06, 0.24).unwrap_or(1.0);
            self.yaz(&self.ad, o * nabiz, e, self.ana, isik(0.24), c);
            return;
        }
        // Sanatçının dev adı, şarkının adı çakılınca yukarı küçülür.
        let u = cik((g - self.kilit + 0.10) / 0.3);
        let o = Self::cakil(g + 0.06, 0.24).unwrap_or(1.0) * (1.0 + (nabiz - 1.0) * (1.0 - u));
        let l: Vec<Harf> = self
            .dev
            .iter()
            .zip(&self.sanatci)
            .map(|(d, k)| Harf { yer: d.yer.lerp(k.yer, u), boy: d.boy + (k.boy - d.boy) * u, ..*d })
            .collect();
        self.yaz(&l, o, e, self.ana.lerp(self.vurgu[0], u), isik(0.24), c);
        if let Some(o) = Self::cakil(g, self.kilit) {
            self.yaz(&self.ad, o * (1.0 + 0.03 * vurus), e, self.ana, isik(self.kilit), c);
        }
    }

    fn fragman(&self, g: f32, e: f32, vurus: f32, b: Bicim, c: &mut Vec<HarfCiz>) {
        if g < self.kilit - 0.03 {
            let i = ((g / SERI) as usize).min(self.kelimeler.len() - 1);
            let x = g - i as f32 * SERI;
            let ters = i % 2 == 1;
            if ters {
                let y = b.yarim() * 2.6;
                c.push(HarfCiz { duz: true, ..HarfCiz::sekil(sekil::KUTU, matris(Vec3::Z * -1.4, Quat::IDENTITY, Vec3::new(y * 1.8, y, 0.1)), self.vurgu[0], 0.0) });
            }
            let renk = if ters { zit(self.vurgu[0]) } else { self.ana };
            self.yaz(&self.kelimeler[i], 1.0 + 0.45 * (1.0 - cik(x / 0.14)) + 0.10 * x, 0.0, renk, 0.4 * (-x * 9.0).exp(), c);
            return;
        }
        if let Some(o) = Self::cakil(g + 0.17, self.kilit + 0.17) {
            self.yaz(&self.ad, o * (1.0 + 0.03 * vurus + 0.012 * (g - self.kilit)), e, self.ana, 0.7 * (-(g - self.kilit).max(0.0) * 5.0).exp(), c);
        }
        let x = g - self.kilit - 0.25;
        for h in &self.sanatci {
            let u = (x - 0.5 * h.oran) / 0.16;
            if u > 0.0 {
                self.yaz(&[*h], 1.0 + 0.5 * (1.0 - as_(u)), e, self.vurgu[0], 0.1, c);
            }
        }
    }

    fn sokak(&self, g: f32, e: f32, vurus: f32, b: Bicim, c: &mut Vec<HarfCiz>) {
        // Tuğla duvar.
        let (en, boy) = (1.55, 0.62);
        let (x, y) = if b == Bicim::Yatay { (11, 13) } else { (7, 20) };
        let mut r = Rast::yeni(7);
        for j in -y..=y {
            for i in -x..=x {
                let kay = if j & 1 == 0 { 0.0 } else { en / 2.0 };
                let yer = Vec3::new(i as f32 * en + kay, j as f32 * boy, -2.45 + r.ara(-0.03, 0.05));
                let m = matris(yer, Quat::IDENTITY, Vec3::new(en - 0.07, boy - 0.07, 0.3));
                c.push(HarfCiz::sekil(sekil::KUTU, m, Vec3::new(0.050, 0.030, 0.026) * r.ara(0.6, 1.25), 0.0));
            }
        }
        // Sprey: harf önce sis gibi yayılır, sonra keskinleşir; altından boya akar.
        let sprey = acik(self.vurgu[0]);
        for (i, h) in self.ad.iter().enumerate() {
            let x = (g - self.puskurme(h)) / 0.28;
            if x <= 0.0 {
                continue;
            }
            let u = cik(x);
            let sol = (1.0 - u).max(e);
            let m = matris(h.yer.extend(-1.9), Quat::IDENTITY, Vec3::new(h.boy * (1.12 - 0.12 * u), h.boy * (1.12 - 0.12 * u), 0.05));
            c.push(HarfCiz { sol, bulanik: ic(1.0 - u + e) * 0.9, ..HarfCiz::yeni(h.ag, m, sprey, 0.30 + 0.5 * (1.0 - u)) });
            if i % 3 == 1 {
                let uz = h.boy * 0.45 * (1.0 - (-(x * 0.28 - 0.2).max(0.0) * 0.8).exp());
                let yer = h.yer + Vec2::new(h.boy * 0.05, -h.boy * 0.28 - uz / 2.0);
                let m = matris(yer.extend(-1.92), Quat::IDENTITY, Vec3::new(h.boy * 0.030, uz, 0.04));
                c.push(HarfCiz { sol, ..HarfCiz::sekil(sekil::KUTU, m, sprey, 0.25) });
            }
        }
        // Neon tabela titreyerek yanar.
        let n = g - self.kilit - 0.05;
        let zar = Rast::yeni(((g * 26.0) as u64) ^ 0x4e).oran();
        let yanik = if n < 0.0 { 0.0 } else if n < 0.45 { f32::from(u8::from(zar < 0.35 + n)) } else { 1.0 };
        let neon = parlak(self.vurgu[1]);
        for h in &self.sanatci {
            let m = matris(h.yer.extend(-0.9) + Vec3::Z * 8.0 * e, Quat::IDENTITY, Vec3::new(h.boy, h.boy, 0.07));
            c.push(HarfCiz { bulanik: e, ..HarfCiz::yeni(h.ag, m, neon * (0.10 + 0.9 * yanik), yanik * (1.7 + 0.5 * vurus) * (1.0 - e)) });
        }
        let (sol, sag) = self.sanatci.iter().fold((0.0f32, 0.0f32), |(a, z), h| (a.min(h.yer.x - h.boy * 0.4), z.max(h.yer.x + h.boy * 0.4)));
        if let Some(h) = self.sanatci.first() {
            let m = matris(Vec3::new((sol + sag) / 2.0, h.yer.y - h.boy * 0.78, -0.9 + 8.0 * e), Quat::IDENTITY, Vec3::new(sag - sol, 0.07, 0.07));
            c.push(HarfCiz { bulanik: e, ..HarfCiz::sekil(sekil::KUTU, m, self.vurgu[0] * (0.10 + 0.9 * yanik), yanik * 1.6 * (1.0 - e)) });
        }
    }

    fn kaset(&self, g: f32, e: f32, vurus: f32, ses: &Ses, t: f32, b: Bicim, c: &mut Vec<HarfCiz>) {
        // Dönerek gelir, yerine çarpar; giderken yuvasına iner.
        let u = 1.0 - yumusak((g + 0.10) / (self.kilit + 0.10));
        let boy = if b == Bicim::Yatay { 1.16 } else { 0.84 } * (1.0 + 0.02 * vurus);
        let don = Quat::from_rotation_y(-0.34 + 0.28 * (g * 0.8).sin() + u * 1.25) * Quat::from_rotation_x(-0.10 + 0.05 * (g * 0.9).cos()) * Quat::from_rotation_z(0.05 + u * 0.5);
        let taban = matris(Vec3::new(1.2 * u, 0.6 * u - 15.0 * e, 6.0 * u), don, Vec3::splat(boy));
        let mut koy = |ag: Bicimli, yer: Vec3, z: f32, olcek: Vec3, renk: Vec3, isik: f32| {
            c.push(HarfCiz { bulanik: ic(u * 0.8 + e * 0.6), ..HarfCiz::yeni(ag, taban * matris(yer, Quat::from_rotation_z(z), olcek), renk, isik) });
        };
        let levha = |en: u8, boy: u8| Bicimli { harf: '0', yazi: YaziTipi::Levha(en, boy), cizgi: false };
        let sek = |harf| Bicimli { harf, yazi: YaziTipi::Sekil, cizgi: false };
        let (kutu, daire, halka) = (sek(sekil::KUTU), sek(sekil::DAIRE), sek(sekil::HALKA));
        let kagit = renk(0xe9e0cb);
        koy(levha(104, 66), Vec3::ZERO, 0.0, Vec3::new(1.0, 1.0, 0.9), Vec3::splat(0.018), 0.0);
        koy(levha(64, 13), Vec3::new(0.0, -2.62, 0.12), 0.0, Vec3::new(1.0, 1.0, 1.0), Vec3::splat(0.028), 0.0);
        koy(levha(92, 47), Vec3::new(0.0, 0.62, 0.44), 0.0, Vec3::new(1.0, 1.0, 0.06), kagit, 0.0);
        for (i, r) in [self.vurgu[0], self.vurgu[1], self.vurgu[0]].into_iter().enumerate() {
            koy(kutu, Vec3::new(0.0, -0.98 - 0.22 * i as f32, 0.48), 0.0, Vec3::new(9.2, 0.13, 0.03), r, 0.0);
        }
        koy(levha(56, 15), Vec3::new(0.0, -0.75, 0.50), 0.0, Vec3::new(1.0, 1.0, 0.06), Vec3::splat(0.012), 0.0);
        let aci = -(g * 3.2 + 2.0 * ses.pes(t));
        for x in [-1.75, 1.75] {
            // Sarılı bant ve dönen göbek.
            koy(daire, Vec3::new(x, -0.75, 0.52), 0.0, Vec3::new(0.70, 0.70, 0.03), Vec3::new(0.030, 0.016, 0.010), 0.0);
            koy(daire, Vec3::new(x, -0.75, 0.55), 0.0, Vec3::new(0.44, 0.44, 0.05), Vec3::splat(0.75), 0.0);
            koy(daire, Vec3::new(x, -0.75, 0.58), 0.0, Vec3::new(0.31, 0.31, 0.04), Vec3::splat(0.012), 0.0);
            for k in 0..6 {
                let a = aci + k as f32 / 6.0 * TAU;
                koy(kutu, Vec3::new(x + a.cos() * 0.29, -0.75 + a.sin() * 0.29, 0.60), a, Vec3::new(0.15, 0.08, 0.05), Vec3::splat(0.75), 0.0);
            }
            koy(halka, Vec3::new(x, -0.75, 0.56), 0.0, Vec3::new(0.72, 0.72, 0.02), Vec3::splat(0.10), 0.3 * vurus);
        }
        for (x, y) in [(-4.9, 3.0), (4.9, 3.0), (-4.9, -3.0), (4.9, -3.0)] {
            koy(daire, Vec3::new(x, y, 0.46), 0.0, Vec3::new(0.13, 0.13, 0.04), Vec3::splat(0.20), 0.0);
        }
        let murekkep = renk(0x1b2a6b);
        for h in &self.ad {
            koy(h.ag, h.yer.extend(0.50), 0.0, Vec3::new(h.boy, h.boy, 0.03), murekkep, 0.0);
        }
        for h in &self.sanatci {
            koy(h.ag, h.yer.extend(0.50), 0.0, Vec3::new(h.boy, h.boy, 0.03), Vec3::splat(0.02), 0.0);
        }
    }

    fn imza(&self, g: f32, vurus: f32, ses: &Ses, t: f32, b: Bicim, c: &mut Vec<HarfCiz>) {
        if self.cubuklar.is_empty() {
            let o = Self::cakil(g + 0.1, 0.24).unwrap_or(1.0);
            self.yaz(&self.ad, o * (1.0 + 0.02 * vurus), 0.0, self.ana, 0.0, c);
            self.yaz(&self.sanatci, 1.0, 0.0, self.vurgu[0], 0.0, c);
            return;
        }
        let n = self.cubuklar.len() as f32;
        let (yuk, y0): (f32, f32) = if b == Bicim::Yatay { (4.1, 0.75) } else { (4.7, 1.0) };
        let adim = (yuk * 0.18f32).min(8.0 / n);
        let en = adim * 0.76;
        let don = Quat::from_rotation_y(-0.20 + 0.10 * (g * 1.1).sin()) * Quat::from_rotation_x(0.05);
        for (i, sutun) in self.cubuklar.iter().enumerate() {
            // Önce sesle oynayan çubuk, sonra harfin parçası.
            let u = as_((g - 0.18 - 0.05 * i as f32) / 0.38);
            let guc = ses.bant(t, i * (BANT - 1) / self.cubuklar.len().max(1));
            let x = (i as f32 - (n - 1.0) / 2.0) * adim;
            for (k, &(alt, ust, kirmizi)) in sutun.iter().enumerate() {
                let yari = 0.10 + 0.42 * guc;
                let (a, z) = if k == 0 { (0.5 - yari, 0.5 + yari) } else { (0.5, 0.5) };
                let nefes = 0.018 * vurus;
                let (a, z) = (a + (alt - nefes - a) * u, z + (ust + nefes - z) * u);
                if z - a < 0.01 {
                    continue;
                }
                let yer = Vec3::new(x, y0 + ((a + z) / 2.0 - 0.5) * yuk, 0.0);
                let boy = (z - a) * yuk;
                let r = if kirmizi { self.vurgu[0] } else { Vec3::splat(0.94) };
                // Arkadaki koyu gövde logodaki kabartmayı verir.
                for d in 1..=5 {
                    let k = Vec3::new(0.045, -0.045, -0.07) * d as f32;
                    c.push(HarfCiz::sekil(sekil::KUTU, matris(don * (yer + k), don, Vec3::new(en, boy, 0.08)), Vec3::splat(0.006), 0.0));
                }
                c.push(HarfCiz::sekil(sekil::KUTU, matris(don * yer, don, Vec3::new(en, boy, 0.10)), r, 0.30 + 0.12 * vurus));
            }
        }
        for h in &self.hesap {
            let x = (g - 0.55 - 0.35 * h.oran) / 0.2;
            if x > 0.0 {
                let u = as_(x);
                let m = matris((h.yer - Vec2::Y * 0.8 * (1.0 - u)).extend(0.0), Quat::from_rotation_x((1.0 - u) * 1.4), Vec3::new(h.boy, h.boy, 0.18 * h.boy));
                c.push(HarfCiz::yeni(h.ag, m, self.ana, 0.0));
            }
        }
        let gor = cik((g - 0.05) / 0.4);
        for h in &self.ad {
            let m = Mat4::from_translation(Vec3::Y * 0.5 * (1.0 - gor)) * matris(h.yer.extend(0.0), Quat::IDENTITY, Vec3::new(h.boy, h.boy, 0.10 * h.boy));
            c.push(HarfCiz { sol: 1.0 - gor, ..HarfCiz::yeni(h.ag, m, self.ana, 0.0) });
        }
    }

    /// Saçılan parçacıkların rengi.
    pub fn toz(&self) -> Vec3 {
        self.vurgu[0]
    }
}

/// Fragmandaki bir kelimenin süresi (sn).
const SERI: f32 = 0.40;

/// Kelimelerin yalnız ilk harfi büyük.
fn baslikca(s: &str) -> String {
    s.split_whitespace()
        .map(|k| {
            let k = soz::kucult(k);
            let ilk = k.chars().next().map(|h| soz::buyut(&h.to_string())).unwrap_or_default();
            ilk + &k.chars().skip(1).collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn aydin(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.21, 0.72, 0.07))
}

/// Üstünde okunan siyah ya da beyaz.
pub(super) fn zit(c: Vec3) -> Vec3 {
    if aydin(c) > 0.22 { Vec3::splat(0.012) } else { Vec3::splat(0.92) }
}

/// Koyu duvarda seçilsin diye açılmış renk.
fn acik(c: Vec3) -> Vec3 {
    if aydin(c) < 0.10 { c.lerp(Vec3::ONE, 0.55) } else { c }
}

/// Neon için doygun renk; griyse camgöbeği.
fn parlak(c: Vec3) -> Vec3 {
    if c.max_element() - c.min_element() < 0.15 { Vec3::new(0.05, 0.75, 1.0) } else { c / c.max_element() }
}

/// Aynı kökten görünen kelimeler art arda gelmesin.
fn akraba(a: &str, b: &str) -> bool {
    a.chars().take(3).eq(b.chars().take(3)) || soz::benzerlik(a, b) > 0.6
}

/// Vurucu kelimeler: anlamı güçlü, uzun, yinelenen; söyleniş sırasıyla.
pub fn vurucular(sozler: &[(String, bool)], ad: &str, adet: usize) -> Vec<String> {
    let mut l: Vec<(f32, usize, String)> = Vec::new();
    for (i, (m, geri)) in sozler.iter().enumerate() {
        let s = soz::sade(m);
        let n = s.chars().count();
        if *geri || durak_mi(&s) || ad.split_whitespace().any(|a| akraba(&soz::sade(a), &s)) || !(3..=11).contains(&n) || l.iter().any(|k| akraba(&soz::sade(&k.2), &s)) {
            continue;
        }
        let kac = sozler.iter().filter(|x| soz::sade(&x.0) == s).count() as f32;
        l.push((f32::from(u8::from(etki(&s).is_some())) * 6.0 + n.min(8) as f32 + kac.min(4.0) * 0.7, i, soz::ekran(m)));
    }
    l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    l.truncate(adet);
    l.sort_by_key(|k| k.1);
    l.into_iter().map(|k| k.2).collect()
}
