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
    gorsel_ekle: "Görsel ekle", "Add images";
    gorsel_ekle_acik: "Fotoğraf, siluet ve arka plan videosu. Claude anahtarın varsa sözleri okuyup o seçer",
        "Photos, silhouettes and background videos. With your Claude key, Claude reads the lyrics and picks them";
    vurgular: "Giriş, çıkış ve vurgular", "Intro, outro and highlights";
    otomatik: "Şarkıya uyanı seç", "Pick what suits the song";
    acilis: "Giriş", "Intro";
    acilis_vurus: "Vuruşla açılış", "Hit on the beat";
    acilis_sokak: "Sokak duvarı", "Street wall";
    acilis_fragman: "Fragman", "Trailer";
    acilis_kaset: "Kaset", "Cassette";
    kapanis: "Çıkış", "Outro";
    kapanis_mozaik: "Söz mozaiği", "Lyric mosaic";
    kapanis_geri: "Geri sarma", "Rewind";
    kapanis_darbe: "Son darbe", "Final blow";
    kafiye: "Kafiye vurgusu", "Rhyme highlights";
    kafiye_acik: "Kafiyeli heceler aynı renkte parlar", "Rhyming syllables glow in the same color";
    punch: "Punchline anı", "Punchline moment";
    punch_acik: "En vurucu satır karanlıkta tek başına patlar", "The hardest line hits alone in the dark";
    renk: "Şarkıya göre renk", "Colors from the song";
    renk_acik: "Renkler kapak resminden, yoksa şarkının havasından gelir", "Colors come from the cover art, or else from the song's mood";
    marka: "Marka", "Brand";
    marka_acik: "Hesap adın her videoda durur, sonda logonla birlikte belirir. Boş bırakırsan imza konmaz.",
        "Your handle stays on every video and closes it with your logo. Leave it empty for no signature.";
    marka_hesap: "Instagram kullanıcı adı", "Instagram username";
    marka_kisa: "Logodaki baş harfler", "Initials in the logo";
    marka_etiket: "Her gönderiye konacak etiketler", "Hashtags for every post";
    paylas: "Paylaşıma hazırla", "Prepare to share";
    paylas_ipucu: "Dikey video, kapak resmi, açıklama ve etiketleri bir klasörde toplar", "Puts a portrait video, cover image, caption and hashtags in one folder";
    paylas_bolum: "Reels için önce en çok 90 saniyelik bir bölüm seç", "For Reels, first choose a part of up to 90 seconds";
    paylas_suruyor: "Paylaşım paketi hazırlanıyor", "Preparing the share package";
    paylas_hazir: "Paylaşım paketin hazır", "Your share package is ready";
    paket_eki: "Paylaşım", "Share";
    kapak_dosyasi: "kapak.jpg", "cover.jpg";
    aciklama_dosyasi: "açıklama.txt", "caption.txt";
    aciklama: "Sesi aç, sonuna kadar izle. En sevdiğin satırı yoruma yaz.", "Sound on, watch to the end. Drop your favorite line in the comments.";
    sabit_etiketler: "#şarkısözleri #müzik #reels", "#lyrics #music #reels";
    kilitle: "Bu sahneyi kilitle", "Lock this scene";
    kilidi_ac: "Bu sahnenin kilidini aç", "Unlock this scene";
    kilit_ipucu: "Karıştır'a basınca kilitli sahneler aynı kalır", "Locked scenes stay the same when you shuffle";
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
    kapansin_acik: "Tellal kapanırsa yapılan video silinir, sıradakiler yapılmaz.", "If Tellal closes, the unfinished video is deleted and the queue is cleared.";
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
    dinle: "Dinle", "Listen";
    en_iyi: "En iyi bölüm", "Best part";
    en_iyi_ipucu: "Nakaratı ve en güçlü yeri bulup seçer", "Finds and selects the chorus and the strongest moment";
    sn15: "15 saniye", "15 seconds";
    sn30: "30 saniye", "30 seconds";
    sn60: "60 saniye", "60 seconds";
    tamami: "Tamamı", "Whole song";
    dalga_ipucu: "Bir bölüm seçmek için uçları sürükle. Dokunmazsan şarkının tamamı video olur.",
        "Drag the ends to pick a part. Leave it as is to use the whole song.";
    ses_okunuyor: "Şarkı okunuyor", "Reading the song";
    ikisi: "İkisi", "Both";
    tarz: "Tarz", "Style";
    tarz_karisik: "Karışık sahneler", "Mixed scenes";
    tarz_duvar: "Söz duvarı", "Word wall";
    onizle: "Önizle", "Preview";
    onizle_ipucu: "Küçük ve hızlı bir deneme videosu yapar", "Makes a small, quick trial video";
    onizleme: "Önizleme", "Preview";
    onizleme_hazir: "Önizleme hazır", "The preview is ready";
    duzelt: "Düzelt", "Correct";
    duzelt_baslik: "Sözleri ve görselleri düzelt", "Correct lyrics and images";
    duzelt_ipucu: "Kelimeyi sürükleyerek taşı, uçlarından uzat ya da kısalt. Turuncu kelimelerin yeri kesin değil. Dalgaya basınca oradan çalar.",
        "Drag a word to move it, or its ends to resize it. The timing of orange words is uncertain. Click the waveform to play from there.";
    yaklas: "Yaklaştır", "Zoom in";
    uzaklas: "Uzaklaştır", "Zoom out";
    kelime_sec: "Bir kelime seç", "Select a word";
    gorseller: "Videodaki görseller", "Images in the video";
    gorseller_hepsi: "Videodaki görsellere dön", "Back to images in the video";
    gorsel_hic: "Bu videoda görsel yok. Bir kelime seçip arayarak ekleyebilirsin.",
        "This video has no images. Select a word and search to add one.";
    gorsel_yok: "Bu kelimede görsel yok", "No image on this word";
    gorsel_cizim: "Bu kelimede hazır bir siluet var", "This word uses a built-in silhouette";
    gorsel_kaldir: "Görseli kaldır", "Remove the image";
    gorsel_ara: "Seçili kelimeye görsel ara", "Search an image for the selected word";
    gorsel_sonuclar: "Bulunan görseller", "Images found";
    gorsel_araniyor: "Görseller aranıyor", "Searching for images";
    gorsel_bulunmadi: "Bu aramayla arka planı boş bir fotoğraf bulunamadı", "No photo with an empty background was found";
    gorsel_anahtar: "Görsel aramak için Ayarlar'a Pixabay anahtarını gir.", "To search images, add your Pixabay key in Settings.";
    satir_kesik: "Bölüm bir satırı ortasından kesiyor", "The part cuts a line in the middle";
    satira_uydur: "Satıra uydur", "Fit to the line";
    uyusmuyor: "Sözler seçilen bölümle pek uyuşmuyor. Bölümü ve sözleri denetle.",
        "The lyrics do not match the selected part well. Check the part and the lyrics.";
    sira: "Sıra", "Queue";
    siraya_ekle: "Sıraya ekle", "Add to queue";
    siraya_eklendi: "Sıraya eklendi", "Added to the queue";
    once_bu: "Önce bu bitecek", "This one finishes first";
    sira_bekliyor: "Bekliyor", "Waiting";
    sira_yapiliyor: "Yapılıyor", "In progress";
    sira_hazir: "Hazır", "Ready";
    sira_kaldir: "Sıradan çıkar", "Remove from the queue";
    arkada: "Arkada sürsün", "Continue in the background";
    izle: "İzle", "Watch";
    @islev
    sonraki_kuskulu(usize): |n| format!("Sonraki kuşkulu kelime ({n})"), |n| format!("Next uncertain word ({n})");
    kilitli(usize): |n| format!("{n} sahne kilitli"), |n| format!("{n} locked");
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
