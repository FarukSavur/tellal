//! Pixabay'de görsel arama ve indirme.

use anyhow::{Result, anyhow, bail};
use reqwest::StatusCode;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Bütün aramalar ve indirmeler bu sürede bitmezse video eldekilerle yapılır.
const TOPLAM: Duration = Duration::from_secs(210);
/// Pixabay dakikada 100 aramaya izin verir.
const DAKIKADA: usize = 90;
const DAKIKA: Duration = Duration::from_secs(60);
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
    /// Son aramaların anları.
    aramalar: Mutex<VecDeque<Instant>>,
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
            aramalar: Mutex::default(),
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
        for kalan in (0..3).rev() {
            self.sira_bekle()?;
            match self.bir_kez(yol, sorgu, secenek)? {
                Ok(y) => return Ok(y),
                Err(sure) if kalan > 0 => self.uyu(sure)?,
                Err(_) => {}
            }
        }
        bail!("Pixabay istek sınırı doldu.")
    }

    /// Dakikadaki arama sınırı dolduysa yer açılana dek bekler.
    fn sira_bekle(&self) -> Result<()> {
        loop {
            let bekle = {
                let mut a = self.aramalar.lock().unwrap();
                while a.front().is_some_and(|t| t.elapsed() >= DAKIKA) {
                    a.pop_front();
                }
                if a.len() < DAKIKADA {
                    a.push_back(Instant::now());
                    return Ok(());
                }
                DAKIKA.saturating_sub(a[0].elapsed())
            };
            self.uyu(bekle)?;
        }
    }

    /// Süre yetmeyecekse beklemeden hata verir.
    fn uyu(&self, sure: Duration) -> Result<()> {
        if self.bitis.saturating_duration_since(Instant::now()) <= sure {
            bail!("Pixabay istek sınırı doldu.");
        }
        std::thread::sleep(sure + Duration::from_millis(50));
        Ok(())
    }

    /// İstek sınırına takılırsa sunucunun beklenmesini istediği süreyi döner.
    fn bir_kez<T: serde::de::DeserializeOwned>(&self, yol: &str, sorgu: &str, secenek: &[(&str, &str)]) -> Result<Result<Vec<T>, Duration>> {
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
            StatusCode::TOO_MANY_REQUESTS => {
                let sn = y.headers().get("X-RateLimit-Reset").and_then(|s| s.to_str().ok()?.parse().ok()).unwrap_or(20);
                return Ok(Err(Duration::from_secs(sn).min(DAKIKA)));
            }
            d => bail!("Pixabay {d} yanıtını verdi."),
        }
        Ok(Ok(y.json::<Yanit<T>>().map_err(|h| anyhow!("Pixabay yanıtı okunamadı: {}", h.without_url()))?.hits))
    }

    pub fn sina(&self) -> Result<()> {
        // Düğmeye basan bekletilmez: sınır dolduysa hemen söylenir.
        match self.bir_kez::<Gorsel>("", "music", &[("per_page", "3")])? {
            Ok(_) => Ok(()),
            Err(_) => bail!("Pixabay istek sınırı doldu."),
        }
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
        let y = self.film_indir(adres);
        if y.is_err() {
            self.hatalar.fetch_add(1, Ordering::Relaxed);
        }
        y
    }

    /// Filmler büyüktür, yavaş hatta inmeyebilir; bu, fotoğraflardan vazgeçirmez.
    pub fn film_indir(&self, adres: &str) -> Result<Vec<u8>> {
        let sure = self.kalan()?;
        let y = self.istemci.get(adres).timeout(sure).send().and_then(|y| y.error_for_status()).and_then(|y| y.bytes());
        Ok(y.map_err(|h| anyhow!("Görsel indirilemedi: {}", h.without_url()))?.to_vec())
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn sinama_sinirda_bekletmez() {
        let d = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = Pixabay::sinama(&format!("http://{}/", d.local_addr().unwrap()));
        std::thread::spawn(move || {
            let (mut b, _) = d.accept().unwrap();
            let _ = b.read(&mut [0; 4096]);
            let _ = b.write_all(b"HTTP/1.1 429 Too Many\r\nX-RateLimit-Reset: 50\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        });
        let an = Instant::now();
        assert!(p.sina().unwrap_err().to_string().contains("sınırı"));
        assert!(an.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn inmeyen_filmler_fotograflari_durdurmaz() {
        let p = Pixabay::sinama("http://127.0.0.1:9/");
        for _ in 0..EN_COK_HATA {
            assert!(p.film_indir("http://127.0.0.1:9/a").is_err());
        }
        assert!(!p.tukendi());
        for _ in 0..EN_COK_HATA {
            assert!(p.indir("http://127.0.0.1:9/a").is_err());
        }
        assert!(p.tukendi());
    }
}
