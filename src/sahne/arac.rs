//! Sahnelerin ortak araçları: rastgelelik, yumuşatma, paletler, söz anlamları.

use glam::Vec3;

/// Aynı tohumdan hep aynı diziyi verir.
#[derive(Debug, Clone)]
pub struct Rast(u64);

impl Rast {
    pub fn yeni(tohum: u64) -> Self {
        Self(tohum ^ 0x5851_f42d_4c95_7f2d)
    }
    pub fn sayi(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 ile 1 arası.
    pub fn oran(&mut self) -> f32 {
        (self.sayi() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn ara(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.oran()
    }
    pub fn isaret(&mut self) -> f32 {
        if self.sayi() & 1 == 0 { 1.0 } else { -1.0 }
    }
    pub fn sec<T: Copy>(&mut self, d: &[T]) -> T {
        d[(self.sayi() % d.len() as u64) as usize]
    }
    pub fn yon(&mut self) -> Vec3 {
        Vec3::new(self.ara(-1.0, 1.0), self.ara(-1.0, 1.0), self.ara(-1.0, 1.0)).normalize_or(Vec3::X)
    }
}

pub fn karma(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

pub fn ic(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
/// Hızlı başlar, yavaş biter.
pub fn cik(x: f32) -> f32 {
    1.0 - (1.0 - ic(x)).powi(4)
}
/// Yavaş başlar, hızlı biter.
pub fn gir(x: f32) -> f32 {
    ic(x).powi(3)
}
pub fn yumusak(x: f32) -> f32 {
    let x = ic(x);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}
/// Hedefi biraz aşıp geri gelir.
pub fn as_(x: f32) -> f32 {
    let x = ic(x) - 1.0;
    1.0 + 2.9 * x * x * x + 1.9 * x * x
}

pub fn renk(onalti: u32) -> Vec3 {
    let k = |n: u32| (((onalti >> n) & 255) as f32 / 255.0).powf(2.2);
    Vec3::new(k(16), k(8), k(0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palet {
    pub duvar: u32,
    pub ana: u32,
    pub vurgu: [u32; 2],
    pub desen: u32,
    /// Akan zeminde duvara karışan renkler.
    pub akis: [u32; 2],
}

/// Rastgele seçilen renkli paletlerin sayısı; ardından özel zeminler gelir.
pub const RENKLI: usize = 9;
/// Söz duvarının iki koyu zemini.
pub const KOYU: usize = 9;
pub const NEON: usize = 11;

/// Son kartın zemini: hesabın logosundaki renkler.
pub const MARKA: usize = 12;
pub const MARKA_KIRMIZI: u32 = 0xff3d14;

pub const PALETLER: [Palet; 13] = [
    Palet { duvar: 0x15171c, ana: 0xf4f1ea, vurgu: [0xf5c518, 0x18c08f], desen: 0, akis: [0x2a1a5e, 0x0e4a4a] },
    Palet { duvar: 0xf2eee3, ana: 0x23242a, vurgu: [0xd4122a, 0x23242a], desen: 0, akis: [0xffd9c2, 0xc9e6ea] },
    Palet { duvar: 0x2fae6b, ana: 0xfdfcf5, vurgu: [0x11301f, 0xffe45c], desen: 1, akis: [0x1f8f8a, 0x7cc04a] },
    Palet { duvar: 0xe0b628, ana: 0x1d1b16, vurgu: [0xffffff, 0xb3121d], desen: 0, akis: [0xf08a24, 0xe8d25a] },
    Palet { duvar: 0x3d9cb8, ana: 0x15222a, vurgu: [0xffffff, 0xffd93b], desen: 2, akis: [0x3f6fd0, 0x4fd0b0] },
    Palet { duvar: 0x1c1030, ana: 0xffffff, vurgu: [0xff3d7f, 0x45d7ff], desen: 3, akis: [0x5a1590, 0x10309a] },
    Palet { duvar: 0xc4202f, ana: 0xfff6e8, vurgu: [0x1a0c0e, 0xffd23e], desen: 1, akis: [0x8a1060, 0xe0551f] },
    Palet { duvar: 0x0f2436, ana: 0xf0f6fa, vurgu: [0x3fb2ff, 0xff5a4f], desen: 2, akis: [0x123f8c, 0x0a5a5c] },
    Palet { duvar: 0xa3b84a, ana: 0xffffff, vurgu: [0xb00f28, 0x1f2410], desen: 0, akis: [0x5fa06a, 0xd0b03a] },
    Palet { duvar: 0x17181a, ana: 0xf6f4ee, vurgu: [0xffffff, 0xe0483a], desen: 0, akis: [0x17181a, 0x17181a] },
    Palet { duvar: 0x1d1613, ana: 0xf7efdd, vurgu: [0xffffff, 0xe8b04a], desen: 0, akis: [0x1d1613, 0x1d1613] },
    Palet { duvar: 0x0d0a18, ana: 0xff4fa3, vurgu: [0x3fe0ff, 0xffd23e], desen: 0, akis: [0x1a0d30, 0x0a1a33] },
    Palet { duvar: 0xc8ff2e, ana: 0x111111, vurgu: [MARKA_KIRMIZI, 0x111111], desen: 0, akis: [0xc8ff2e, 0xa8f020] },
];

/// Sözün anlamından gelen etki.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etki {
    Ates,
    Patlama,
    Dusus,
    Donus,
    Kirilma,
    Karanlik,
    Kalp,
}

const DURAK: [&str; 26] = [
    "ve", "bu", "bir", "de", "da", "ile", "ki", "ne", "o", "şu", "mi", "mı", "mu", "mü", "ise",
    "için", "gibi", "ama", "her", "en", "çok", "var", "yok", "ben", "sen", "biz",
];

pub fn durak_mi(sade: &str) -> bool {
    DURAK.contains(&sade)
}

/// Kökün başına bakar; başka anlama gelen benzer sözler dışarıda tutulur.
pub fn etki(sade: &str) -> Option<Etki> {
    const KOKLER: [(Etki, &[&str]); 7] = [
        (Etki::Ates, &["ateş", "alev", "yangın", "yaktı", "yakar", "yanar", "yanıyo", "kıvılcım", "cehennem", "güneş"]),
        (Etki::Patlama, &["patla", "bomba", "mermi", "kurşun", "yumruk", "silah", "şimşek", "gümbür"]),
        (Etki::Dusus, &["düştü", "düşer", "düşü", "yağmur", "yıkı", "yıksı", "yıktı", "yere", "uçurum", "çök"]),
        (Etki::Donus, &["dön", "dünya", "çevir", "rüzgar", "fırtına"]),
        (Etki::Kirilma, &["kır", "parça", "bölün", "böler", "kes", "çatla", "cam"]),
        (Etki::Karanlik, &["karanlık", "gece", "ölüm", "ölmek", "öldü", "ecel", "mezar", "gölge", "kara"]),
        (Etki::Kalp, &["kalp", "kalbi", "aşk", "sevgi", "sevda", "yürek", "yüreği", "canım"]),
    ];
    const HARIC: &[&str] = &[
        "düşün", "düşman", "kırk", "kırmızı", "cami", "alevi", "karak", "keski", "camg", "kesin", "kısa", "karar", "karad",
        "karış", "dönem",
    ];
    if HARIC.iter().any(|h| sade.starts_with(h)) {
        return None;
    }
    KOKLER.iter().find(|(_, k)| k.iter().any(|k| sade.starts_with(k))).map(|(e, _)| *e)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn anlamlar() {
        assert_eq!(etki("ateşiniz"), Some(Etki::Ates));
        assert_eq!(etki("dönmek"), Some(Etki::Donus));
        assert_eq!(etki("düşmanım"), None);
        assert_eq!(etki("kırmızı"), None);
        for s in ["vatan", "alevi", "alevilik", "cami", "karakter"] {
            assert_eq!(etki(s), None, "{s}");
        }
    }

    #[test]
    fn rastgelelik_yinelenir() {
        let (mut a, mut b) = (Rast::yeni(4), Rast::yeni(4));
        assert!((0..50).all(|_| a.oran() == b.oran()));
        assert_eq!((as_(0.0).abs() < 1e-5, as_(1.0)), (true, 1.0));
        assert_eq!((cik(1.0), yumusak(1.0), gir(1.0)), (1.0, 1.0, 1.0));
    }
}
