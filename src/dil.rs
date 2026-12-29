//! Arayüz metinleri. Dil sistemden gelir.

use gtk::glib;
use std::sync::OnceLock;

fn turkce_mi(diller: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    let ilk = diller.into_iter().next();
    let kod = ilk.as_ref().map_or("", |d| d.as_ref());
    kod.split(['_', '.', '@', '-']).next() == Some("tr")
}

pub fn metin() -> &'static Metinler {
    static SECILI: OnceLock<bool> = OnceLock::new();
    if *SECILI.get_or_init(|| turkce_mi(glib::language_names())) { &TURKCE } else { &INGILIZCE }
}

macro_rules! metinler {
    ($($ad:ident: $tr:expr, $en:expr;)*
     @islev $($fad:ident($($tip:ty),*): $ftr:expr, $fen:expr;)*) => {
        /// Bir dilin bütün metinleri. Her satırda önce Türkçe, sonra İngilizce.
        pub struct Metinler {
            $(pub $ad: &'static str,)*
            $(pub $fad: fn($($tip),*) -> String,)*
        }
        static TURKCE: Metinler = Metinler { $($ad: $tr,)* $($fad: $ftr,)* };
        static INGILIZCE: Metinler = Metinler { $($ad: $en,)* $($fad: $fen,)* };
        #[cfg(test)]
        const CIFTLER: &[(&str, &str)] = &[$(($tr, $en),)*];
    };
}

metinler! {
    sarki_sec: "Şarkı seç", "Choose a song";
    sarki_ipucu: "Ya da dosyayı buraya bırak", "Or drop the file here";
    sarki_degistir: "Başka şarkı seçmek için tıkla", "Click to choose another song";
    ses_dosyalari: "Ses dosyaları", "Audio files";
    metin_dosyalari: "Metin dosyaları", "Text files";
    sarki_adi: "Şarkının adı", "Song title";
    sanatci: "Sanatçı", "Artist";
    sozler: "Şarkı sözleri", "Lyrics";
    sozler_ipucu: "Sözleri buraya yapıştır.\n\nSatırları şarkıdaki gibi böl. Nakaratı her söylenişinde yeniden yaz.\nGeri vokalleri (parantez içine) al.",
        "Paste the lyrics here.\n\nBreak lines the way they are sung. Repeat the chorus each time it is sung.\nPut backing vocals (in parentheses).";
    ayiklandi: "Bölüm adları temizlendi, tekrarlar açıldı", "Section names removed, repeats written out";
    geri_al: "Geri al", "Undo";
    dosyadan: "Dosyadan aç", "Open from file";
    bicim: "Biçim", "Format";
    yatay: "Yatay", "Landscape";
    dikey: "Dikey", "Portrait";
    kalite: "Kalite", "Quality";
    k4: "4K, 60 kare", "4K, 60 fps";
    k1080: "1080p, 60 kare", "1080p, 60 fps";
    hiz: "Okuma hızı göstergesi", "Speed gauge";
    hiz_acik: "Saniyede kaç hece söylendiğini köşede gösterir", "Shows syllables sung per second in the corner";
    yap: "Videoyu yap", "Make the video";
    vazgec: "Vazgeç", "Cancel";
    adim_model: "Dinleme modeli indiriliyor", "Downloading the listening model";
    adim_ayirma: "Ses müzikten ayrılıyor", "Separating the voice from the music";
    adim_hizalama: "Sözlerin yeri bulunuyor", "Finding where each word is sung";
    adim_saglama: "Bulunan yerler sınanıyor", "Double-checking the timing";
    adim_gorsel: "Görseller seçiliyor", "Choosing the images";
    adim_kayit: "Video çiziliyor", "Drawing the video";
    hazir: "Videon hazır", "Your video is ready";
    karistir: "Karıştır", "Shuffle";
    karistir_ipucu: "Aynı şarkıyı başka sahneler ve renklerle yeniden yapar", "Remakes the same song with other scenes and colors";
    klasoru_ac: "Klasörü aç", "Open folder";
    videolar: "Videolar klasörünü aç", "Open the videos folder";
    yeni: "Yeni video", "New video";
    olmadi: "Video yapılamadı", "The video could not be made";
    geri: "Geri dön", "Go back";
    kapansin_mi: "Video yarım kalacak", "The video is not finished";
    kapansin_acik: "Tellal kapanırsa yapılan video silinir.", "If Tellal closes, the unfinished video is deleted.";
    surdur: "Sürdür", "Keep going";
    kapat: "Kapat", "Close";
    okunamadi: "Bu dosya okunamadı", "This file could not be read";
    ayarlar: "Ayarlar", "Settings";
    pixabay_anahtar: "Pixabay API anahtarı", "Pixabay API key";
    pixabay_acik: "Sözlerde geçen nesnelerin görselleri Pixabay'den alınır. Pixabay'e yalnız aranan kelimeler gönderilir.",
        "Images of things mentioned in the lyrics come from Pixabay. Only the searched words are sent to Pixabay.";
    claude_anahtar: "Claude API anahtarı", "Claude API key";
    claude_acik: "Claude sözleri okur, hangi kelimede hangi görselin geleceğini anlama göre seçer. Sözlerin tamamı Anthropic'e gönderilir ve 30 gün saklanabilir. Kullanım, anahtarın hesabından ücretlendirilir.",
        "Claude reads the lyrics and picks which image appears on which word by meaning. The full lyrics are sent to Anthropic and may be kept for 30 days. Usage is billed to the key's account.";
    anahtar_bakiliyor: "Anahtara bakılıyor", "Looking for the key";
    anahtar_deneniyor: "Anahtar deneniyor", "Trying the key";
    anahtar_var: "Anahtar bilgisayarının anahtarlığında kayıtlı", "The key is saved in your computer's keyring";
    anahtar_yok: "Anahtar yok", "No key";
    anahtar_sil: "Anahtarı sil", "Delete the key";
    kaynak: "Görseller: Pixabay", "Images: Pixabay";
    anahtarlik_yok: "Anahtarlık açılamadı, anahtar kaydedilmedi", "The keyring could not be opened, the key was not saved";
    @islev
    kalan(u64): |s| if s < 60 { "1 dakikadan az kaldı".into() } else { format!("Yaklaşık {} dakika kaldı", s.div_ceil(60)) },
        |s| if s < 60 { "Less than a minute left".into() } else { format!("About {} min left", s.div_ceil(60)) };
    kuskulu(usize, usize): |k, t| format!("{t} kelimenin {k} tanesinin yeri kesin değil."),
        |k, t| format!("The timing of {k} out of {t} words is uncertain.");
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn metinler_tam_ve_dil_secimi() {
        assert!(CIFTLER.iter().all(|(t, e)| !t.is_empty() && !e.is_empty() && t != e));
        assert!(turkce_mi(["tr_TR.UTF-8", "en"]) && !turkce_mi(["en_US"]) && !turkce_mi(["C"]));
    }
}
