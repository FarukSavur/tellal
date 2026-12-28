//! Pixabay'de görsel arama ve indirme.

use anyhow::{Result, anyhow, bail};
use reqwest::StatusCode;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Bütün aramalar ve indirmeler bu sürede bitmezse video eldekilerle yapılır.
const TOPLAM: Duration = Duration::from_secs(150);
/// Bu kadar başarısız indirmeden sonra yenisi denenmez.
const EN_COK_HATA: usize = 4;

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
    bitis: Instant,
    hatalar: AtomicUsize,
}

impl Pixabay {
    pub fn yeni(anahtar: &str) -> Result<Self> {
        Ok(Self {
            anahtar: anahtar.trim().into(),
            istemci: Client::builder()
                .user_agent("tellal")
                // Arama adresi anahtarı taşır; yönlendirmede başka sunucuya bildirilmesin.
                .referer(false)
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(30))
                .build()?,
            bitis: Instant::now() + TOPLAM,
            hatalar: AtomicUsize::new(0),
            // Değişken, sınama sunucusu içindir.
            kok: std::env::var("TELLAL_PIXABAY").unwrap_or_else(|_| "https://pixabay.com/api/".into()),
        })
    }

    #[cfg(test)]
    pub fn sinama(kok: &str) -> Self {
        Self { kok: kok.into(), ..Self::yeni("sahte").unwrap() }
    }

    /// `secenek` Pixabay'in kendi arama seçenekleridir.
    pub fn ara(&self, sorgu: &str, secenek: &[(&str, &str)]) -> Result<Vec<Gorsel>> {
        self.sor("", sorgu, secenek)
    }

    pub fn video_ara(&self, sorgu: &str) -> Result<Vec<Video>> {
        self.sor("videos/", sorgu, &[("video_type", "film"), ("per_page", "30")])
    }

    fn sor<T: serde::de::DeserializeOwned>(&self, yol: &str, sorgu: &str, secenek: &[(&str, &str)]) -> Result<Vec<T>> {
        let sure = self.kalan()?;
        let y = self
            .istemci
            .get(format!("{}{yol}", self.kok))
            .query(&[("key", self.anahtar.as_str()), ("q", sorgu), ("safesearch", "true")])
            .query(secenek)
            .timeout(sure)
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

    /// Bir isteğe ayrılabilecek süre; hak bittiyse hata.
    fn kalan(&self) -> Result<Duration> {
        let kalan = self.bitis.saturating_duration_since(Instant::now());
        if kalan.is_zero() || self.tukendi() {
            bail!("Pixabay'den görseller indirilemedi, bağlantı yavaş ya da kesik.");
        }
        Ok(kalan.min(Duration::from_secs(20)))
    }

    /// Yeni indirme denemenin yararı kalmadı.
    pub fn tukendi(&self) -> bool {
        self.hatalar.load(Ordering::Relaxed) >= EN_COK_HATA || Instant::now() >= self.bitis
    }

    pub fn indir(&self, adres: &str) -> Result<Vec<u8>> {
        let sure = self.kalan()?;
        let y = self.istemci.get(adres).timeout(sure).send().and_then(|y| y.error_for_status()).and_then(|y| y.bytes());
        if y.is_err() {
            self.hatalar.fetch_add(1, Ordering::Relaxed);
        }
        Ok(y.map_err(|h| anyhow!("Görsel indirilemedi: {}", h.without_url()))?.to_vec())
    }
}
