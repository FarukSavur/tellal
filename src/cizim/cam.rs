//! Ekranın cam gibi kırılması: parçaların biçimi ve hareketi.

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable, PartialEq)]
pub struct Kose {
    pub konum: [f32; 4],
    pub uv: [f32; 2],
    pub isik: f32,
    /// Kenarda 1, içeride 0.
    pub kenar: f32,
}

/// Kırılma sürer (sn); sonunda ekranda parça kalmaz.
pub const SURE: f32 = 1.3;
/// Çatlakların göründüğü, parçaların henüz durduğu süre.
const CATLAK: f32 = 0.10;

fn rast(n: u64) -> f32 {
    let mut z = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Darbe noktasından yayılan halka ve ışınların böldüğü çokgenler; ekran -1..1.
fn parcalar(merkez: Vec2, oran: f32, tohum: u64) -> Vec<Vec<Vec2>> {
    const ISIN: usize = 15;
    const HALKA: [f32; 7] = [0.0, 0.16, 0.38, 0.72, 1.2, 1.9, 5.0];
    let r = |i: usize, j: usize, k: u64| rast(tohum ^ ((i as u64) << 32 | (j as u64) << 8 | k));
    let nokta = |i: usize, j: usize| {
        let i = i % ISIN;
        let a = (i as f32 + (r(i, 0, 1) - 0.5) * 0.7 + (r(i, j, 2) - 0.5) * 0.3)
            / ISIN as f32
            * std::f32::consts::TAU;
        let u = HALKA[j] * if j < 6 { 0.8 + 0.4 * r(i, j, 3) } else { 1.0 };
        merkez + Vec2::new(a.cos() * u / oran.max(1.0), a.sin() * u * oran.min(1.0)) * 1.4
    };
    let mut hepsi = Vec::new();
    for i in 0..ISIN {
        for j in 0..HALKA.len() - 1 {
            let dort = if j == 0 {
                vec![merkez, nokta(i, 1), nokta(i + 1, 1)]
            } else {
                vec![nokta(i, j), nokta(i, j + 1), nokta(i + 1, j + 1), nokta(i + 1, j)]
            };
            let k = kirp(dort);
            if k.len() >= 3 {
                hepsi.push(k);
            }
        }
    }
    hepsi
}

/// Çokgeni ekran karesine kırpar (Sutherland-Hodgman).
fn kirp(mut c: Vec<Vec2>) -> Vec<Vec2> {
    for (eksen, isaret) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
        let ic = |p: Vec2| 1.0 - p[eksen] * isaret;
        let mut y = Vec::with_capacity(c.len() + 2);
        for i in 0..c.len() {
            let (p, q) = (c[i], c[(i + 1) % c.len()]);
            let (a, b) = (ic(p), ic(q));
            if a >= 0.0 {
                y.push(p);
            }
            if (a >= 0.0) != (b >= 0.0) {
                y.push(p + (q - p) * (a / (a - b)));
            }
        }
        c = y;
    }
    c
}

/// Kırılmanın `t`. saniyesindeki üçgenler. Yakındaki parça sonra çizilir.
pub fn uret(t: f32, merkez: Vec2, oran: f32, tohum: u64) -> Vec<Kose> {
    if !(0.0..SURE).contains(&t) {
        return Vec::new();
    }
    // Kamera uzayında, ekranı tam dolduran düzlem; uzaklık 1,6 yarım yükseklik.
    const UZAK: f32 = 1.6;
    let u = (t - CATLAK).max(0.0);
    let acik = (t / CATLAK).min(1.0);
    let mut hepsi: Vec<(f32, Vec<Kose>)> = parcalar(merkez, oran, tohum)
        .into_iter()
        .enumerate()
        .map(|(n, c)| {
            let r = |k: u64| rast(tohum.wrapping_mul(31) ^ ((n as u64) << 16 | k));
            let orta = c.iter().sum::<Vec2>() / c.len() as f32;
            let yon = orta - merkez;
            let uzaklik = yon.length();
            // Darbeye yakın parça önce ve hızlı kopar.
            let g = (u - uzaklik * 0.07).max(0.0);
            let hiz = Vec3::new(
                yon.x * oran * (1.1 + r(1)),
                yon.y * (1.1 + r(2)) + 0.25 * r(3),
                0.5 + 1.5 * r(4) * (1.4 - uzaklik).max(0.25),
            );
            let kay = hiz * g + Vec3::new(0.0, -3.4 * g * g, 0.0);
            let eksen = Vec3::new(r(5) - 0.5, r(6) - 0.5, (r(7) - 0.5) * 0.6).normalize_or_zero();
            let don = Quat::from_axis_angle(eksen, g * (2.0 + 6.0 * r(8)) + acik * 0.012);
            let normal = don * Vec3::Z;
            let isik = (1.0 - normal.z.abs()) * 0.5
                + normal.dot(Vec3::new(0.4, 0.7, 0.6).normalize()).max(0.0).powi(24) * 1.2;
            let merkez3 = Vec3::new(orta.x * oran, orta.y, -UZAK) + kay;
            let kose = |p: Vec2, kenar: f32| {
                let ic = orta + (p - orta) * (1.0 - 0.006 * acik);
                let y = don * Vec3::new((ic.x - orta.x) * oran, ic.y - orta.y, 0.0) + merkez3;
                let w = (-y.z).max(0.02);
                Kose {
                    konum: [y.x * UZAK / oran, y.y * UZAK, 0.0, w],
                    uv: [p.x * 0.5 + 0.5, 0.5 - p.y * 0.5],
                    isik: if g > 0.0 { isik } else { 0.0 },
                    kenar: kenar * acik,
                }
            };
            let mut u = Vec::new();
            for i in 0..c.len() {
                u.extend([kose(orta, 0.0), kose(c[i], 1.0), kose(c[(i + 1) % c.len()], 1.0)]);
            }
            (merkez3.z, u)
        })
        .collect();
    hepsi.sort_by(|a, b| a.0.total_cmp(&b.0));
    hepsi.into_iter().filter(|(z, _)| *z < -0.05).flat_map(|(_, u)| u).collect()
}

#[cfg(test)]
mod testler {
    use super::*;

    fn alan(k: &[Kose]) -> f32 {
        let p = |k: &Kose| Vec2::new(k.konum[0] / k.konum[3], k.konum[1] / k.konum[3]);
        k.chunks(3).map(|u| (p(&u[1]) - p(&u[0])).perp_dot(p(&u[2]) - p(&u[0])).abs() / 2.0).sum()
    }

    #[test]
    fn basta_ekrani_kaplar_sonda_bosaltir() {
        for (oran, merkez) in [(16.0 / 9.0, Vec2::ZERO), (9.0 / 16.0, Vec2::new(0.3, -0.4))] {
            let a = alan(&uret(0.0, merkez, oran, 7));
            assert!((a - 4.0).abs() < 0.05, "{a}");
            let son = uret(SURE - 0.01, merkez, oran, 7);
            let icte = son
                .chunks(3)
                .filter(|u| u.iter().all(|k| k.konum[1] / k.konum[3] > -1.0))
                .count();
            assert!(icte * 20 < son.len().max(1) / 3 + 20, "{icte} / {}", son.len() / 3);
            assert!(uret(SURE, merkez, oran, 7).is_empty());
        }
    }
}
