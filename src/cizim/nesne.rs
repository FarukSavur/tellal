//! Sözle birlikte ekrana gelen nesnelerin siluetleri ve gövdeli ağları.

use super::yazi::{Ag, govde};
use lyon_tessellation::math::point;
use lyon_tessellation::path::{Path, PathEvent, iterator::PathIterator};
use std::sync::OnceLock;
use svgtypes::{SimplePathSegment as Parca, SimplifyingPathParser};

/// Siluetin hangi kısmı.
pub const ON: char = '1';
/// Boşlukları dolduran, arkada kalan koyu taban.
pub const TABAN: char = '0';

/// Her satır bir nesne: adı ve 512 birimlik SVG yolu.
fn yollar() -> &'static [(&'static str, &'static str)] {
    static Y: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    Y.get_or_init(|| include_str!("../../nesne/yollar.txt").lines().filter_map(|s| s.split_once(' ')).collect())
}

pub fn no(ad: &str) -> Option<u16> {
    yollar().iter().position(|y| y.0 == ad).map(|i| i as u16)
}

pub fn adlar() -> impl Iterator<Item = &'static str> {
    yollar().iter().map(|y| y.0)
}

/// Yolu çözer; merkezi sıfıra, uzun kenarı 1'e getirir.
fn yol(d: &str) -> Path {
    let parcalar: Vec<Parca> = SimplifyingPathParser::from(d).map_while(Result::ok).collect();
    let kur = |o: f32, kx: f32, ky: f32| {
        let n = |x: f64, y: f64| point((x as f32 - kx) * o, (ky - y as f32) * o);
        let (mut b, mut acik) = (Path::builder(), false);
        for p in &parcalar {
            match *p {
                Parca::MoveTo { x, y } => {
                    if acik {
                        b.end(true);
                    }
                    b.begin(n(x, y));
                    acik = true;
                }
                Parca::LineTo { x, y } => drop(b.line_to(n(x, y))),
                Parca::Quadratic { x1, y1, x, y } => drop(b.quadratic_bezier_to(n(x1, y1), n(x, y))),
                Parca::CurveTo { x1, y1, x2, y2, x, y } => drop(b.cubic_bezier_to(n(x1, y1), n(x2, y2), n(x, y))),
                Parca::ClosePath => {
                    if std::mem::take(&mut acik) {
                        b.end(true);
                    }
                }
            }
        }
        if acik {
            b.end(true);
        }
        b.build()
    };
    let (mut a, mut z) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for o in kur(1.0, 0.0, 0.0).iter().flattened(1.0) {
        if let PathEvent::Line { to: p, .. } | PathEvent::Begin { at: p } = o {
            a = (a.0.min(p.x), a.1.min(p.y));
            z = (z.0.max(p.x), z.1.max(p.y));
        }
    }
    let boy = (z.0 - a.0).max(z.1 - a.1).max(1.0);
    kur(1.0 / boy, (a.0 + z.0) / 2.0, -(a.1 + z.1) / 2.0)
}

/// Yalnız dış çizgiler: başka bir parçanın içinde kalan delikler atılır.
fn dolu(y: &Path) -> Path {
    let mut halkalar: Vec<Vec<lyon_tessellation::math::Point>> = Vec::new();
    for o in y.iter().flattened(0.002) {
        match o {
            PathEvent::Begin { at } => halkalar.push(vec![at]),
            PathEvent::Line { to, .. } => halkalar.last_mut().unwrap().push(to),
            _ => {}
        }
    }
    let icinde = |p: lyon_tessellation::math::Point, h: &[lyon_tessellation::math::Point]| {
        let mut ic = false;
        for (i, a) in h.iter().enumerate() {
            let b = h[(i + 1) % h.len()];
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                ic = !ic;
            }
        }
        ic
    };
    let mut b = Path::builder();
    for (i, h) in halkalar.iter().enumerate() {
        if h.len() < 3 || halkalar.iter().enumerate().any(|(k, d)| k != i && icinde(h[0], d)) {
            continue;
        }
        b.begin(h[0]);
        for p in &h[1..] {
            b.line_to(*p);
        }
        b.end(true);
    }
    b.build()
}

/// Siluetin kapladığı en ve boy, 0-1.
pub fn boyut(no: u16) -> [f32; 2] {
    let mut b = [0.1f32; 2];
    for k in ag(no, ON).koseler {
        b = [b[0].max(k.yer[0].abs() * 2.0), b[1].max(k.yer[1].abs() * 2.0)];
    }
    b
}

pub fn ag(no: u16, kisim: char) -> Ag {
    let Some((_, d)) = yollar().get(no as usize) else { return Ag::default() };
    let y = yol(d);
    if kisim == TABAN { govde(&dolu(&y), false) } else { govde(&y, false) }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn butun_nesneler_cizilir() {
        assert!(yollar().len() > 100);
        for (i, ad) in adlar().enumerate() {
            for k in [ON, TABAN] {
                let a = ag(i as u16, k);
                assert!(a.sira.len() > 30, "{ad} {k} boş");
                let en = a.koseler.iter().flat_map(|k| [k.yer[0].abs(), k.yer[1].abs()]).fold(0.0, f32::max);
                assert!((0.45..0.52).contains(&en) || k == TABAN, "{ad} ölçüsü {en}");
            }
        }
        assert_eq!(no("yok"), None);
    }
}
