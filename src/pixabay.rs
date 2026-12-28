//! Pixabay'de görsel arama ve indirme.

use anyhow::{Result, anyhow, bail};
use reqwest::StatusCode;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gorsel {
    pub id: u64,
    #[serde(rename = "type")]
    pub tur: String,
    pub tags: String,
    #[serde(rename = "webformatURL")]
    pub adres: String,
    #[serde(rename = "largeImageURL")]
    pub buyuk: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dosya {
    #[serde(default)]
    pub url: String,
}

/// Bir videonun boyları; zemin için en küçüğü yeter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Boylar {
    pub tiny: Dosya,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Video {
    pub id: u64,
    pub tags: String,
    pub videos: Boylar,
}

#[derive(Deserialize)]
struct Yanit<T> {
    hits: Vec<T>,
}

pub struct Pixabay {
    anahtar: String,
    istemci: Client,
    kok: String,
}

impl Pixabay {
    pub fn yeni(anahtar: &str) -> Result<Self> {
        Ok(Self {
            anahtar: anahtar.trim().into(),
            istemci: Client::builder()
                .user_agent("tellal")
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(30))
                .build()?,
            // Değişken, sınama sunucusu içindir.
            kok: std::env::var("TELLAL_PIXABAY").unwrap_or_else(|_| "https://pixabay.com/api/".into()),
        })
    }

    /// `secenek` Pixabay'in kendi arama seçenekleridir.
    pub fn ara(&self, sorgu: &str, secenek: &[(&str, &str)]) -> Result<Vec<Gorsel>> {
        self.sor("", sorgu, secenek)
    }

    pub fn video_ara(&self, sorgu: &str) -> Result<Vec<Video>> {
        self.sor("videos/", sorgu, &[("video_type", "film"), ("per_page", "30")])
    }

    fn sor<T: serde::de::DeserializeOwned>(&self, yol: &str, sorgu: &str, secenek: &[(&str, &str)]) -> Result<Vec<T>> {
        let y = self
            .istemci
            .get(format!("{}{yol}", self.kok))
            .query(&[("key", self.anahtar.as_str()), ("q", sorgu), ("safesearch", "true")])
            .query(secenek)
            .send()
            // Adres anahtarı taşır; iletiye girmesin.
            .map_err(|h| anyhow!("Pixabay'e ulaşılamadı: {}", h.without_url()))?;
        match y.status() {
            StatusCode::OK => {}
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => bail!("Pixabay anahtarı kabul etmedi."),
            StatusCode::TOO_MANY_REQUESTS => bail!("Pixabay istek sınırı doldu."),
            d => bail!("Pixabay {d} yanıtını verdi."),
        }
        Ok(y.json::<Yanit<T>>().map_err(|h| anyhow!("Pixabay yanıtı okunamadı: {}", h.without_url()))?.hits)
    }

    pub fn sina(&self) -> Result<()> {
        self.ara("music", &[("per_page", "3")]).map(drop)
    }

    pub fn indir(&self, adres: &str) -> Result<Vec<u8>> {
        let y = self.istemci.get(adres).send().and_then(|y| y.error_for_status()).and_then(|y| y.bytes());
        Ok(y.map_err(|h| anyhow!("Görsel indirilemedi: {}", h.without_url()))?.to_vec())
    }
}
