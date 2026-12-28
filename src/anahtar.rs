//! Hizmet anahtarları masaüstünün anahtarlığında durur.

use oo7::Keyring;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hizmet {
    Pixabay,
    Claude,
}

impl Hizmet {
    fn ozellik(self) -> [(&'static str, &'static str); 2] {
        let tur = match self {
            Self::Pixabay => "pixabay-anahtari",
            Self::Claude => "claude-anahtari",
        };
        [("uygulama", "io.tellal.Tellal"), ("tur", tur)]
    }
}

/// Çalışan sürece girdiden verilir; komut satırına ve günlüğe yazılmaz.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Anahtarlar {
    pub pixabay: Option<String>,
    pub claude: Option<String>,
}

impl Anahtarlar {
    /// Anahtarlık yanıt vermezse iş anahtarsız yürür.
    pub async fn oku() -> Self {
        let okunan = async { Self { pixabay: oku(Hizmet::Pixabay).await, claude: oku(Hizmet::Claude).await } };
        gtk::glib::future_with_timeout(std::time::Duration::from_secs(20), okunan).await.unwrap_or_default()
    }
}

impl std::fmt::Debug for Anahtarlar {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Anahtarlar {{ pixabay: {}, claude: {} }}", self.pixabay.is_some(), self.claude.is_some())
    }
}

async fn anahtarlik() -> oo7::Result<Keyring> {
    let a = Keyring::new().await?;
    a.unlock().await?;
    Ok(a)
}

pub async fn oku(h: Hizmet) -> Option<String> {
    let ogeler = anahtarlik().await.ok()?.search_items(&h.ozellik()).await.ok()?;
    let gizli = ogeler.first()?.secret().await.ok()?;
    String::from_utf8(gizli.to_vec()).ok().filter(|a| !a.is_empty())
}

pub async fn yaz(h: Hizmet, anahtar: &str) -> oo7::Result<()> {
    let ad = match h {
        Hizmet::Pixabay => "Tellal: Pixabay API anahtarı",
        Hizmet::Claude => "Tellal: Claude API anahtarı",
    };
    anahtarlik().await?.create_item(ad, &h.ozellik(), anahtar, true).await
}

pub async fn sil(h: Hizmet) -> oo7::Result<()> {
    anahtarlik().await?.delete(&h.ozellik()).await
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn anahtar_dokumde_gorunmez() {
        let a = Anahtarlar { pixabay: Some("gizli-1".into()), claude: Some("gizli-2".into()) };
        assert!(!format!("{a:?}").contains("gizli"));
    }
}
