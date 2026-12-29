//! Son seçilen biçim, kalite ve gösterge.

use crate::kayit::Kalite;
use crate::sahne::{Bicim, Tarz};
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ayar {
    pub bicim: Bicim,
    /// İki biçim birden yapılır.
    pub ikisi: bool,
    pub kalite: Kalite,
    pub tarz: Tarz,
    /// Okuma hızı göstergesi.
    pub hiz: bool,
}

impl Default for Ayar {
    fn default() -> Self {
        Self { bicim: Bicim::Yatay, ikisi: false, kalite: Kalite::K4, tarz: Tarz::Karisik, hiz: false }
    }
}

fn yol() -> PathBuf {
    glib::user_config_dir().join("tellal/ayar.json")
}

impl Ayar {
    pub fn oku() -> Self {
        Self::dosyadan(&yol())
    }
    pub fn yaz(&self) {
        if let Err(h) = self.dosyaya(&yol()) {
            eprintln!("ayar yazılamadı: {h}");
        }
    }
    fn dosyadan(y: &Path) -> Self {
        std::fs::read(y).ok().and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default()
    }
    fn dosyaya(&self, y: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(y.parent().unwrap())?;
        std::fs::write(y, serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yazilan_okunur_bozuk_varsayilandir() {
        let g = tempfile::tempdir().unwrap();
        let y = g.path().join("a/ayar.json");
        assert_eq!(Ayar::dosyadan(&y), Ayar::default());
        let a = Ayar { bicim: Bicim::Dikey, ikisi: true, kalite: Kalite::K1080, tarz: Tarz::Duvar, hiz: true };
        a.dosyaya(&y).unwrap();
        assert_eq!(Ayar::dosyadan(&y), a);
        std::fs::write(&y, "{bozuk").unwrap();
        assert_eq!(Ayar::dosyadan(&y), Ayar::default());
    }
}
