//! Bir anın çizim tarifi. Sahneler üretir, motor çizer.

use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bicimli {
    pub harf: char,
    pub yazi: YaziTipi,
    /// İçi boş, yalnız çizgi.
    pub cizgi: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum YaziTipi {
    Bebas,
    Anton,
    /// `cizim::nesne` listesindeki siluet; `harf` kısmını seçer.
    Nesne(u16),
    /// Motora verilen fotoğrafların sırası.
    Foto(u16),
    /// Köşeleri yuvarlak levha; eni ve boyu onda bir birimle. `harf` konuşma balonunun
    /// kuyruğunu seçer: 's' solda, 'g' sağda.
    Levha(u8, u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarfCiz {
    pub ag: Bicimli,
    pub yer: Mat4,
    pub renk: Vec3,
    /// Kendi ışığı; 1'in üstü parıldar.
    pub isik: f32,
    /// Odak dışı bulanıklık, 0-1.
    pub bulanik: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parcacik {
    pub yer: Vec3,
    pub boy: f32,
    pub renk: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kamera {
    pub goz: Vec3,
    pub hedef: Vec3,
    pub donus: f32,
    /// Dikey görüş açısı (radyan).
    pub aci: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Duvar {
    pub renk: Vec3,
    pub onceki: Vec3,
    /// Yeni rengin yayılma oranı, 0-1.
    pub gecis: f32,
    /// Zeminde ağır ağır karışan iki renk; duvarla aynıysa zemin düzdür.
    pub akis: [Vec3; 2],
    pub onceki_akis: [Vec3; 2],
    /// Zeminde oynayan filmin motora verilen sırası.
    pub film: Option<u16>,
    pub onceki_film: Option<u16>,
    /// 0 düz, 1 şerit, 2 ızgara, 3 halka.
    pub desen: u32,
    pub faz: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Efekt {
    pub parlama: f32,
    pub renk_kayma: f32,
    pub karartma: f32,
    /// Soldaki kırmızı ve sağdaki mavi siren ışığının gücü.
    pub siren: [f32; 2],
}

/// Donmuş eski kare cam gibi kırılıp dökülür, arkasından bu kare görünür.
#[derive(Debug, Clone, PartialEq)]
pub struct Kirik {
    pub eski: Arc<Kare>,
    pub t: f32,
    /// Darbe noktası, ekran -1..1.
    pub merkez: Vec2,
    pub tohum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Kare {
    pub kamera: Kamera,
    pub isik_yonu: Vec3,
    pub duvar: Duvar,
    pub harfler: Vec<HarfCiz>,
    pub parcaciklar: Vec<Parcacik>,
    pub efekt: Efekt,
    pub kirik: Option<Kirik>,
    /// Gren deseni için.
    pub an: f32,
}
