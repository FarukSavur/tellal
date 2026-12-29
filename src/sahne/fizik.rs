//! Harflerin çarpışması ve dağılması. Önceden hesaplanır, kareler kayıttan okunur.

use super::arac::Rast;
use glam::{Quat, Vec3};
use rapier3d::prelude as rp;

/// Harfin fizikteki kutusu ve başlangıcı.
#[derive(Debug, Clone, Copy)]
pub struct Cisim {
    pub yer: Vec3,
    pub don: Quat,
    /// Kutunun tam boyutları.
    pub boyut: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cikis {
    /// Yere yığılır, sonra zemin açılır.
    Yigil,
    /// Ortadan dışarı saçılır.
    Patla,
    /// Yandan gelen bir duvar süpürür.
    Supur,
    /// Bütün ekran cam gibi kırılır (fizik gerekmez).
    Cam,
    /// Harfler yandan başlayarak toza döner (fizik gerekmez).
    Kum,
}

pub const HZ: f32 = 60.0;
/// Çıkışın süresi (sn).
pub const SURE: f32 = 1.5;

/// Her cisim için saniyede 60 duruş.
#[derive(Debug, Clone, Default)]
pub struct Iz(pub Vec<Vec<(Vec3, Quat)>>);

impl Iz {
    pub fn an(&self, cisim: usize, t: f32) -> Option<(Vec3, Quat)> {
        let k = self.0.get(cisim)?;
        let x = (t * HZ).max(0.0);
        let i = x as usize;
        let a = k.get(i)?;
        let Some(b) = k.get(i + 1) else { return Some(*a) };
        let o = x.fract();
        Some((a.0.lerp(b.0, o), a.1.slerp(b.1, o)))
    }
}

fn v(a: Vec3) -> rp::Vector {
    rp::Vector::new(a.x, a.y, a.z)
}

fn durus(y: Vec3, d: Quat) -> rp::Pose {
    rp::Pose::from_parts(v(y), rp::Rotation::from_xyzw(d.x, d.y, d.z, d.w))
}

fn oku(b: &rp::RigidBody) -> (Vec3, Quat) {
    let (t, d) = (b.translation(), b.rotation());
    (Vec3::new(t.x, t.y, t.z), Quat::from_xyzw(d.x, d.y, d.z, d.w))
}

struct Dunya {
    d: rp::PhysicsWorld,
}

impl Dunya {
    fn yeni(yercekimi: f32) -> Self {
        let mut d = rp::PhysicsWorld::default();
        d.gravity = rp::Vector::new(0.0, -yercekimi, 0.0);
        d.integration_parameters.dt = 1.0 / (HZ * 2.0);
        Self { d }
    }
    fn harf(&mut self, c: &Cisim, hiz: Vec3, donme: Vec3) -> rp::RigidBodyHandle {
        let y = c.boyut / 2.0;
        self.d
            .insert(
                rp::RigidBodyBuilder::dynamic()
                    .pose(durus(c.yer, c.don))
                    .linvel(v(hiz))
                    .angvel(v(donme))
                    .ccd_enabled(true),
                rp::ColliderBuilder::cuboid(y.x.max(0.03), y.y.max(0.03), y.z.max(0.03))
                    .restitution(0.35)
                    .friction(0.6),
            )
            .0
    }
    fn sabit(&mut self, yer: Vec3, yarim: Vec3) -> rp::RigidBodyHandle {
        self.d
            .insert(
                rp::RigidBodyBuilder::fixed().translation(v(yer)),
                rp::ColliderBuilder::cuboid(yarim.x, yarim.y, yarim.z).friction(0.7),
            )
            .0
    }
}

/// Sahne biterken harflerin dağılması.
pub fn dagit(c: &[Cisim], tur: Cikis, alt: f32, duvar: f32, r: &mut Rast) -> Iz {
    if matches!(tur, Cikis::Cam | Cikis::Kum) || c.is_empty() {
        return Iz::default();
    }
    let mut d = Dunya::yeni(if tur == Cikis::Patla { 14.0 } else { 42.0 });
    d.sabit(Vec3::new(0.0, 0.0, duvar - 1.0), Vec3::new(80.0, 80.0, 1.0));
    let zemin = (tur == Cikis::Yigil)
        .then(|| d.sabit(Vec3::new(0.0, alt - 1.0, 0.0), Vec3::new(60.0, 1.0, 20.0)));
    let yan = r.isaret();
    let itici = (tur == Cikis::Supur).then(|| {
        d.d.insert(
            rp::RigidBodyBuilder::kinematic_position_based().translation(v(Vec3::new(yan * 14.0, 0.0, -1.0))),
            rp::ColliderBuilder::cuboid(0.5, 20.0, 3.0),
        )
        .0
    });
    let kollar: Vec<_> = c
        .iter()
        .map(|c| {
            let (hiz, don) = match tur {
                Cikis::Yigil => (
                    Vec3::new(r.ara(-1.5, 1.5), r.ara(-2.0, 3.0), r.ara(-5.0, -2.0)),
                    r.yon() * r.ara(0.5, 4.0),
                ),
                Cikis::Patla => (
                    (c.yer.truncate().extend(0.0).normalize_or(Vec3::Y) + r.yon() * 0.5)
                        * r.ara(14.0, 30.0)
                        + Vec3::new(0.0, 5.0, r.ara(-6.0, 14.0)),
                    r.yon() * r.ara(5.0, 16.0),
                ),
                _ => (Vec3::new(0.0, 0.0, -2.0), r.yon() * 0.5),
            };
            d.harf(c, hiz, don)
        })
        .collect();
    let mut iz = vec![Vec::new(); c.len()];
    for k in 0..(SURE * HZ) as usize {
        for (i, h) in iz.iter_mut().zip(&kollar) {
            i.push(oku(&d.d.bodies[*h]));
        }
        let t = k as f32 / HZ;
        if let (Some(z), true) = (zemin, (t - 0.7).abs() < 0.5 / HZ) {
            d.d.bodies[z].set_translation(rp::Vector::new(0.0, -90.0, 0.0), true);
        }
        for a in 1..=2 {
            if let Some(h) = itici {
                let x = yan * (14.0 - 46.0 * (t + a as f32 / (HZ * 2.0)));
                d.d.bodies[h].set_next_kinematic_position(durus(Vec3::new(x, 0.0, -1.0), Quat::IDENTITY));
            }
            d.d.step();
        }
    }
    Iz(iz)
}

/// Duran harflere `yan` yönünden (±1) bir kelime çarpar. Çarpan, sıfırıncı anda
/// `ilk_x` uzaklıktan yola çıkar ve `varis` saniyede yerine oturur.
pub fn carp(duran: &[Cisim], carpan: Vec3, yan: f32, ilk_x: f32, varis: f32, r: &mut Rast) -> Iz {
    let mut d = Dunya::yeni(26.0);
    d.sabit(Vec3::new(0.0, 0.0, -5.0), Vec3::new(80.0, 80.0, 1.0));
    let yarim = carpan / 2.0;
    let koc = d
        .d
        .insert(
            rp::RigidBodyBuilder::kinematic_position_based()
                .translation(v(Vec3::new(yan * ilk_x, 0.0, 0.0))),
            rp::ColliderBuilder::cuboid(yarim.x, yarim.y.max(0.8), yarim.z.max(0.4)).restitution(0.6),
        )
        .0;
    // Darbeden önce duranlar havada asılıdır: yerçekimi çarpışmayla açılır.
    let kollar: Vec<_> = duran
        .iter()
        .map(|c| {
            let h = d.harf(c, Vec3::ZERO, Vec3::ZERO);
            d.d.bodies[h].set_gravity_scale(0.0, true);
            h
        })
        .collect();
    let mut iz = vec![Vec::new(); duran.len()];
    let mut vuruldu = vec![false; duran.len()];
    for k in 0..(SURE * HZ) as usize {
        for (i, h) in iz.iter_mut().zip(&kollar) {
            i.push(oku(&d.d.bodies[*h]));
        }
        for a in 1..=2 {
            let t = k as f32 / HZ + a as f32 / (HZ * 2.0);
            let x = yan * ilk_x * (1.0 - super::arac::ic(t / varis).powi(2));
            d.d.bodies[koc].set_next_kinematic_position(durus(Vec3::new(x, 0.0, 0.0), Quat::IDENTITY));
            d.d.step();
        }
        for (h, vur) in kollar.iter().zip(&mut vuruldu) {
            let b = &mut d.d.bodies[*h];
            let gec = k as f32 / HZ > varis;
            if !*vur && (b.linvel().length() > 0.5 || gec) {
                *vur = true;
                b.set_gravity_scale(1.0, true);
                // Savrulma her harfte ayrı: yukarı, öne ve dönerek.
                let hiz = Vec3::new(-yan * r.ara(12.0, 26.0), r.ara(1.0, 12.0), r.ara(-3.0, 7.0));
                b.set_linvel(v(hiz), true);
                b.set_angvel(v(r.yon() * r.ara(4.0, 14.0)), true);
            }
        }
    }
    Iz(iz)
}

#[cfg(test)]
mod testler {
    use super::*;

    fn dizi() -> Vec<Cisim> {
        (0..6)
            .map(|i| Cisim {
                yer: Vec3::new(i as f32 * 1.1 - 2.75, 0.0, 0.0),
                don: Quat::IDENTITY,
                boyut: Vec3::new(1.0, 2.0, 0.6),
            })
            .collect()
    }

    #[test]
    fn cikislar_ekrani_bosaltir_ve_yinelenir() {
        for tur in [Cikis::Yigil, Cikis::Patla, Cikis::Supur] {
            let a = dagit(&dizi(), tur, -4.5, -2.5, &mut Rast::yeni(9));
            let b = dagit(&dizi(), tur, -4.5, -2.5, &mut Rast::yeni(9));
            for i in 0..6 {
                assert!(a.an(i, 0.0).unwrap().0.distance(dizi()[i].yer) < 0.01);
                let son = a.an(i, SURE - 0.05).unwrap().0;
                assert_eq!(son, b.an(i, SURE - 0.05).unwrap().0);
                assert!(son.is_finite());
                assert!(son.y < -4.5 || son.x.abs() > 8.0 || son.y > 5.0, "{tur:?} {son}");
            }
            assert!(a.an(0, SURE + 1.0).is_none());
        }
        assert!(dagit(&[], Cikis::Yigil, -4.0, -2.5, &mut Rast::yeni(1)).0.is_empty());
    }

    #[test]
    fn carpan_kelime_duranlari_savurur() {
        let iz = carp(&dizi(), Vec3::new(6.0, 2.0, 0.6), 1.0, 20.0, 0.2, &mut Rast::yeni(2));
        for i in 0..6 {
            // Darbeden önce kıpırdamaz, sonra çarpanın gittiği yöne savrulur.
            assert!(iz.an(i, 0.03).unwrap().0.distance(dizi()[i].yer) < 0.02);
            assert!(iz.an(i, 0.9).unwrap().0.x < dizi()[i].yer.x - 4.0);
        }
    }
}
