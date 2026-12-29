//! Yazı tiplerinden gövdeli 3B harf ağları.

use super::kare::{Bicimli, YaziTipi, sekil as tur};
use bytemuck::{Pod, Zeroable};
use lyon_tessellation::geometry_builder::{BuffersBuilder, VertexBuffers};
use lyon_tessellation::math::{Point, point};
use lyon_tessellation::path::{Path, PathEvent, iterator::PathIterator};
use lyon_tessellation::{
    FillOptions, FillTessellator, FillVertex, LineJoin, StrokeOptions, StrokeTessellator,
    StrokeVertex,
};
use rustybuzz::{Face, UnicodeBuffer, ttf_parser};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable, PartialEq)]
pub struct Kose {
    pub yer: [f32; 3],
    pub yon: [f32; 3],
}

#[derive(Debug, Clone, Default)]
pub struct Ag {
    pub koseler: Vec<Kose>,
    pub sira: Vec<u32>,
}

/// Dizilmiş bir harf. Ölçüler büyük harf boyuna göredir (boy = 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dizili {
    pub harf: char,
    /// Harf kutusunun orta noktası; satır tabanı y = 0.
    pub x: f32,
    pub y: f32,
    pub en: f32,
    pub boy: f32,
}

struct Tip {
    yuz: Face<'static>,
    /// Yazı birimini büyük harf boyuna çevirir.
    olcek: f32,
}

fn tip(y: YaziTipi) -> &'static Tip {
    static TIPLER: [OnceLock<Tip>; 6] = [const { OnceLock::new() }; 6];
    let kur = |veri: &'static [u8]| {
        let yuz = Face::from_slice(veri, 0).expect("gömülü yazı tipi bozuk");
        let boy = yuz
            .glyph_index('H')
            .and_then(|h| yuz.glyph_bounding_box(h))
            .map_or(700, |k| k.y_max);
        Tip { olcek: 1.0 / boy as f32, yuz }
    };
    let (no, veri): (usize, &'static [u8]) = match y {
        YaziTipi::Bebas => (0, include_bytes!("../../yazi/BebasNeue-Regular.ttf")),
        YaziTipi::Anton => (1, include_bytes!("../../yazi/Anton-Regular.ttf")),
        YaziTipi::Abril => (2, include_bytes!("../../yazi/AbrilFatface-Regular.ttf")),
        YaziTipi::Courier => (3, include_bytes!("../../yazi/CourierPrime-Bold.ttf")),
        YaziTipi::Caveat => (4, include_bytes!("../../yazi/CaveatBrush-Regular.ttf")),
        YaziTipi::Lobster => (5, include_bytes!("../../yazi/Lobster-Regular.ttf")),
        YaziTipi::Nesne(_) | YaziTipi::Foto(_) | YaziTipi::Levha(..) | YaziTipi::Sekil => unreachable!("görsel yazı tipi değildir"),
    };
    TIPLER[no].get_or_init(|| kur(veri))
}

/// Yazıyı dizer; toplam eni de döner. Yazı tipinde olmayan harf atlanır.
pub fn diz(metin: &str, y: YaziTipi) -> (Vec<Dizili>, f32) {
    let t = tip(y);
    let mut tampon = UnicodeBuffer::new();
    tampon.push_str(metin);
    // Harfler tek tek çizilir: birleşen ya da yanındakine göre değişen biçimler kapalıdır.
    let ozellik = [b"liga", b"clig", b"calt"].map(|e| rustybuzz::Feature::new(ttf_parser::Tag::from_bytes(e), 0, ..));
    let c = rustybuzz::shape(&t.yuz, &ozellik, tampon);
    let mut x = 0.0;
    let mut harfler = Vec::new();
    for (b, p) in c.glyph_infos().iter().zip(c.glyph_positions()) {
        let harf = metin[b.cluster as usize..].chars().next().unwrap_or(' ');
        let kutu = t.yuz.glyph_bounding_box(ttf_parser::GlyphId(b.glyph_id as u16));
        if let (Some(k), true) = (kutu, b.glyph_id != 0) {
            harfler.push(Dizili {
                harf,
                x: x + (k.x_min + k.x_max) as f32 / 2.0 * t.olcek,
                y: (k.y_min + k.y_max) as f32 / 2.0 * t.olcek,
                en: (k.x_max - k.x_min) as f32 * t.olcek,
                boy: (k.y_max - k.y_min) as f32 * t.olcek,
            });
        }
        if b.glyph_id != 0 {
            x += p.x_advance as f32 * t.olcek;
        }
    }
    (harfler, x)
}

struct Cizici {
    yol: lyon_tessellation::path::path::Builder,
    olcek: f32,
    kay: (f32, f32),
    acik: bool,
}

impl Cizici {
    fn n(&self, x: f32, y: f32) -> Point {
        point(x * self.olcek - self.kay.0, y * self.olcek - self.kay.1)
    }
}

impl ttf_parser::OutlineBuilder for Cizici {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.yol.begin(self.n(x, y));
        self.acik = true;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.yol.line_to(self.n(x, y));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.yol.quadratic_bezier_to(self.n(a, b), self.n(x, y));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.yol.cubic_bezier_to(self.n(a, b), self.n(c, d), self.n(x, y));
    }
    fn close(&mut self) {
        if std::mem::take(&mut self.acik) {
            self.yol.end(true);
        }
    }
}

const DUZLUK: f32 = 0.002;

/// Harfin orta noktası sıfırda, derinliği -0,5 ile 0,5 arasında.
pub fn ag(b: Bicimli) -> Ag {
    if let YaziTipi::Nesne(no) = b.yazi {
        return super::nesne::ag(no, b.harf);
    }
    if let YaziTipi::Levha(en, boy) = b.yazi {
        return levha(en as f32 / 10.0, boy as f32 / 10.0, b.harf);
    }
    if b.yazi == YaziTipi::Sekil {
        return sekil(b.harf);
    }
    // Fotoğrafların ağı motora önceden verilir.
    if let YaziTipi::Foto(_) = b.yazi {
        return Ag::default();
    }
    let t = tip(b.yazi);
    let Some(no) = t.yuz.glyph_index(b.harf) else { return Ag::default() };
    let Some(k) = t.yuz.glyph_bounding_box(no) else { return Ag::default() };
    let mut c = Cizici {
        yol: Path::builder(),
        olcek: t.olcek,
        kay: (
            (k.x_min + k.x_max) as f32 / 2.0 * t.olcek,
            (k.y_min + k.y_max) as f32 / 2.0 * t.olcek,
        ),
        acik: false,
    };
    t.yuz.outline_glyph(no, &mut c);
    ttf_parser::OutlineBuilder::close(&mut c);
    govde(&c.yol.build(), b.cizgi)
}

fn sekil(t: char) -> Ag {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let yay = |r: f32, bas: f32, aci: f32, n: usize| {
        (0..=n).map(move |i| (bas + aci * i as f32 / n as f32).sin_cos()).map(move |(s, c)| point(c * r, s * r))
    };
    let halkalar: Vec<Vec<Point>> = match t {
        tur::DAIRE => vec![yay(1.0, 0.0, TAU, 72).skip(1).collect()],
        tur::HALKA => vec![yay(1.0, 0.0, TAU, 96).skip(1).collect(), yay(0.94, 0.0, -TAU, 96).skip(1).collect()],
        tur::UCGEN => vec![vec![point(0.0, -0.5), point(0.5, 0.5), point(-0.5, 0.5)]],
        tur::DILIM => {
            // Komşu dilimler arasında çizgi kalmasın diye biraz taşar.
            let a = FRAC_PI_2 / tur::DILIMLER as f32 * 1.06;
            vec![yay(1.0, 0.0, a, 2).chain(yay(0.92, a, -a, 2)).collect()]
        }
        _ => vec![vec![point(-0.5, -0.5), point(0.5, -0.5), point(0.5, 0.5), point(-0.5, 0.5)]],
    };
    let mut p = Path::builder();
    for h in halkalar {
        p.add_polygon(lyon_tessellation::path::Polygon { points: &h, closed: true });
    }
    govde(&p.build(), false)
}

fn levha(en: f32, boy: f32, kuyruk: char) -> Ag {
    let (x, y) = (en / 2.0, boy / 2.0);
    let r = 0.45f32.min(x * 0.98).min(y * 0.98);
    let mut p = Path::builder();
    p.begin(point(-x + r, -y));
    for (kose, son, sonraki) in [
        ((x, -y), (x, -y + r), (x, y - r)),
        ((x, y), (x - r, y), (-x + r, y)),
        ((-x, y), (-x, y - r), (-x, -y + r)),
        ((-x, -y), (-x + r, -y), (-x + r, -y)),
    ] {
        let once = match kose {
            (a, b) if a > 0.0 && b < 0.0 => (x - r, -y),
            _ => (f32::NAN, 0.0),
        };
        if once.0.is_finite() {
            p.line_to(point(once.0, once.1));
        }
        p.quadratic_bezier_to(point(kose.0, kose.1), point(son.0, son.1));
        p.line_to(point(sonraki.0, sonraki.1));
    }
    p.end(true);
    let yan = match kuyruk {
        's' => -1.0,
        'g' => 1.0,
        _ => return govde(&p.build(), false),
    };
    // Kuyruk, levhayla aynı yönde dolanır ki birleşik dolsun.
    let mut k = [(yan * (x - 0.35), -y + 0.3), (yan * (x + 0.1), -y - 0.55), (yan * (x - 1.15).max(0.0), -y + 0.3)];
    if yan > 0.0 {
        k.reverse();
    }
    p.begin(point(k[0].0, k[0].1));
    p.line_to(point(k[1].0, k[1].1));
    p.line_to(point(k[2].0, k[2].1));
    p.end(true);
    govde(&p.build(), false)
}

/// Düz bir yolu kalınlaştırır: ön yüz, arka yüz ve yanlar.
pub(super) fn govde(yol: &Path, cizgi: bool) -> Ag {
    let mut yuzey: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    if cizgi {
        let _ = StrokeTessellator::new().tessellate_path(
            yol,
            &StrokeOptions::tolerance(DUZLUK).with_line_width(0.035).with_line_join(LineJoin::Round),
            &mut BuffersBuilder::new(&mut yuzey, |v: StrokeVertex| v.position().to_array()),
        );
    } else {
        let _ = FillTessellator::new().tessellate_path(
            yol,
            &FillOptions::non_zero().with_tolerance(DUZLUK),
            &mut BuffersBuilder::new(&mut yuzey, |v: FillVertex| v.position().to_array()),
        );
    }
    let mut a = Ag::default();
    for (z, yon) in [(0.5, 1.0), (-0.5, -1.0)] {
        let ilk = a.koseler.len() as u32;
        a.koseler.extend(
            yuzey.vertices.iter().map(|p| Kose { yer: [p[0], p[1], z], yon: [0.0, 0.0, yon] }),
        );
        a.sira.extend(yuzey.indices.iter().map(|i| i + ilk));
    }
    if !cizgi {
        for olay in yol.iter().flattened(DUZLUK) {
            let (p, q) = match olay {
                PathEvent::Line { from, to } => (from, to),
                PathEvent::End { last, first, .. } => (last, first),
                _ => continue,
            };
            let d = q - p;
            if d.length() < 1e-6 {
                continue;
            }
            // Yön iki yüzlü ışıklandırılır; işareti gölgelendirici seçer.
            let yon = [d.y / d.length(), -d.x / d.length(), 0.0];
            let ilk = a.koseler.len() as u32;
            for (n, z) in [(p, 0.5), (q, 0.5), (q, -0.5), (p, -0.5)] {
                a.koseler.push(Kose { yer: [n.x, n.y, z], yon });
            }
            a.sira.extend([0, 1, 2, 0, 2, 3].map(|i| i + ilk));
        }
    }
    a
}

/// Birden çok harfin tek tamponda toplanmış ağları.
#[derive(Default)]
pub struct Agac {
    pub ag: Ag,
    pub yerler: BTreeMap<Bicimli, std::ops::Range<u32>>,
}

impl Agac {
    /// Yeni harf eklenirse `true`.
    pub fn ekle(&mut self, b: Bicimli) -> bool {
        if self.yerler.contains_key(&b) {
            return false;
        }
        self.koy(b, ag(b));
        true
    }

    pub fn koy(&mut self, b: Bicimli, y: Ag) {
        let (kose, sira) = (self.ag.koseler.len() as u32, self.ag.sira.len() as u32);
        self.ag.koseler.extend(y.koseler);
        self.ag.sira.extend(y.sira.iter().map(|i| i + kose));
        self.yerler.insert(b, sira..self.ag.sira.len() as u32);
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn turkce_harfler_dizilir() {
        for y in [YaziTipi::Bebas, YaziTipi::Anton, YaziTipi::Abril, YaziTipi::Courier, YaziTipi::Caveat, YaziTipi::Lobster] {
            let (h, en) = diz("İĞŞÇÖÜI'?!", y);
            assert_eq!(h.iter().map(|h| h.harf).collect::<String>(), "İĞŞÇÖÜI'?!");
            assert!(en > 2.0 && h.windows(2).all(|w| w[0].x < w[1].x));
            // Fırça yazıların harfi tam çizgide bitmez.
            let pay = if matches!(y, YaziTipi::Bebas | YaziTipi::Anton) { 0.01 } else { 0.2 };
            let boy = diz("H", y).0[0].boy;
            assert!((boy - 1.0).abs() < pay, "{y:?} {boy}");
            assert!(diz("漢", y).0.is_empty());
        }
    }

    #[test]
    fn govde_kapali() {
        for harf in "OİĞ".chars() {
            let b = Bicimli { harf, yazi: YaziTipi::Bebas, cizgi: false };
            let a = ag(b);
            // Ön yüz alanı arka yüz alanına eşit, yan yüzler ikisini birleştirir.
            assert!(a.sira.len() > 30 && a.sira.iter().all(|i| (*i as usize) < a.koseler.len()));
            let yan = a.koseler.iter().filter(|k| k.yon[2] == 0.0).count();
            assert!(yan > 0 && yan % 4 == 0);
            assert!(!ag(Bicimli { cizgi: true, ..b }).sira.is_empty());
        }
    }
}
