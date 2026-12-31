//! Kullanıcının bir kez girdiği hesap bilgisi; her videoya ve paylaşım metnine konur.

use crate::sahne::Marka;
use gtk::glib;
use std::path::{Path, PathBuf};

fn yol() -> PathBuf {
    glib::user_config_dir().join("tellal/marka.json")
}

pub fn oku() -> Marka {
    dosyadan(&yol())
}

pub fn yaz(m: &Marka) {
    if let Err(h) = dosyaya(m, &yol()) {
        eprintln!("marka yazılamadı: {h}");
    }
}

fn dosyadan(y: &Path) -> Marka {
    std::fs::read(y).ok().and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default()
}

fn dosyaya(m: &Marka, y: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(y.parent().unwrap())?;
    std::fs::write(y, serde_json::to_vec_pretty(m)?)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yazilan_okunur() {
        let g = tempfile::tempdir().unwrap();
        let y = g.path().join("a/marka.json");
        assert_eq!(dosyadan(&y), Marka::default());
        let m = Marka { hesap: "ornek".into(), kisa: "ÖR".into(), etiketler: "#a #b".into() };
        dosyaya(&m, &y).unwrap();
        assert_eq!(dosyadan(&y), m);
        assert_eq!((m.yazi(), Marka { hesap: " @ornek ".into(), ..m.clone() }.yazi()), ("@ornek".into(), "@ornek".into()));
    }
}
