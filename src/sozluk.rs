//! Claude anahtarı yokken görselleri seçen küçük sözlük.

use crate::soz::{self, Kelime};
use crate::yonetmen::{Hareket, Plan, Secim, Zemin};

/// kökler | Pixabay araması | hareket | hazır siluet. Siren satırları `!` ile başlar.
const SATIRLAR: &str = "
!polis,aynasız|police car|Gecer|polis
!ambulans|ambulance|Gecer|ambulans
!itfaiye|fire truck|Gecer|itfaiye
!siren|police siren|Atar|siren
araba,otomobil|car|Gecer|araba
taksi|taxi|Gecer|taksi
kamyon|truck|Gecer|kamyon
motosiklet|motorcycle|Gecer|motor
otobüs|bus|Gecer|otobus
tren,metro|train|Gecer|tren
uçak,uçağ|airplane|Ucar|ucak
helikopter|helicopter|Ucar|helikopter
gemi,vapur|ship|Gecer|gemi
yelken,yelkenli|sailboat|Gecer|yelken
roket|rocket|Ucar|roket
bisiklet|bicycle|Gecer|bisiklet
telefon|smartphone|Titrer|cep
radyo|radio|Atar|radyo
televizyon,ekran|television|Otur|televizyon
bilgisayar|laptop|Otur|bilgisayar
kamera|security camera|Otur|guvenlik
fotoğraf,resim,resm|camera|Otur|foto
mikrofon|microphone|Atar|mikrofon
kulaklık,kulaklığ|headphones|Atar|kulaklik
gitar|guitar|Otur|gitar
piyano|piano|Otur|piyano
davul|drum|Atar|davul
hoparlör,bas|speaker|Atar|hoparlor
para,dolar,euro|money|Yagar|para
altın|gold coin|Yagar|altin
elmas,pırlanta|diamond|Doner|elmas
taç,tac,kral,kraliçe|crown|Otur|tac
yüzük,yüzüğ|ring|Doner|yuzuk
kupa,şampiyon|trophy|Otur|kupa
madalya|medal|Otur|madalya
zar,kumar|dice|Doner|zar
hedef|target|Otur|hedef
kalp,kalb,yürek,yüreğ|heart|Atar|kalp
çiçek,çiçeğ,papatya|flower|Otur|cicek
güller,gülüm|rose|Otur|gul
ağaç,ağac|tree|Otur|agac
yaprak,yaprağ|leaf|Yagar|yaprak
kelebek,kelebeğ|butterfly|Ucar|kelebek
kuş|bird|Ucar|kus
güvercin|dove|Ucar|guvercin
kartal|eagle|Ucar|kartal
aslan|lion|Otur|aslan
kurt|wolf|Otur|kurt
köpek,köpeğ|dog|Otur|kopek
kedi|cat|Otur|kedi
yılan|snake|Otur|yilan
akrep,akreb|scorpion|Otur|akrep
örümcek,örümceğ|spider|Otur|orumcek
güneş|sun|Doner|gunes
yıldız|star|Yagar|yildiz
bulut|cloud|Ucar|bulut
gözyaşı|water drop|Yagar|damla
kar|snowflake|Yagar|kar
şimşek,şimşeğ,yıldırım|lightning|Titrer|simsek
ateş,alev|fire flame|Atar|ates
dağ|mountain|Otur|dag
dünya|earth globe|Doner|dunya
bomba|bomb|Duser|bomba
bıçak,bıçağ|knife|Duser|bicak
kılıç,kılıc|sword|Duser|kilic
silah,tabanca|pistol|Titrer|tabanca
mermi,kurşun|bullet|Gecer|mermi
tank|tank|Gecer|tank
kelepçe|handcuffs|Otur|kelepce
parmaklık,parmaklığ,hapis,hapishane,mapus,zindan|prison bars|Duser|parmaklik
zincir|chain|Otur|zincir
kilit,kilid|padlock|Otur|kilit
anahtar|key|Otur|anahtar
saat|clock|Titrer|saat
kitap,kitab|book|Otur|kitap
kalem|pen|Otur|kalem
mektup,mektub|envelope|Ucar|mektup
ev|house|Otur|ev
hastane|hospital|Otur|hastane
kapı|door|Otur|kapi
pencere|window|Otur|pencere
mum|candle|Otur|mum
ampul,lamba|light bulb|Otur|ampul
sigara|cigarette|Otur|sigara
kahve,çay|coffee cup|Otur|cay
şarap,şarab,kadeh|wine glass|Otur|sarap
ilaç,ilac|pills|Yagar|ilac
kurukafa,iskelet|skull|Otur|kafatasi
tabut|coffin|Duser|tabut
mezar|tombstone|Duser|mezar
yumruk,yumruğ|fist|Duser|yumruk
beyin,beyn|brain|Atar|beyin
valiz,bavul|suitcase|Otur|valiz
şemsiye|umbrella|Otur|semsiye
ayakkabı|sneakers|Otur|ayakkabi
gözlük,gözlüğ|sunglasses|Otur|gozluk
şapka|hat|Otur|sapka
terazi|scales|Otur|terazi
tekerlek,tekerleğ,direksiyon|wheel|Doner|teker
dümen|ship wheel|Doner|dumen
merdiven|ladder|Otur|merdiven
ayna|mirror|Otur|ayna
pusula|compass|Doner|pusula
harita|map|Otur|harita
çekiç,çekic|hammer|Duser|cekic
balon|balloon|Ucar|balon
hediye|gift box|Otur|hediye
satranç,satranc|chess piece|Otur|satranc
çapa|anchor|Duser|capa
";

/// kökler | arka planda oynayacak görüntü
const YERLER: &str = "
gece,karanlık,karanlığ|city night
şehir,şehr,istanbul,ankara|city traffic
sokak,sokağ,cadde,mahalle|street night
yol,otoban|road driving
deniz,sahil,dalga|sea waves
yağmur|rain window
kar|snow falling
ateş,alev,yangın|fire
orman|forest
gökyüzü,bulut|clouds sky
güneş,sabah,şafak,şafağ|sunrise
yıldız|starry sky
dağ|mountains
duman,sis|smoke
çöl|desert
nehir,ırmak,ırmağ|river
";

/// İki film arasında en az bu kadar kelime geçer.
const ZEMIN_ARASI: usize = 14;

fn yerler(k: &[Kelime]) -> Vec<Zemin> {
    let mut y: Vec<Zemin> = Vec::new();
    for (i, k) in k.iter().enumerate() {
        if y.last().is_some_and(|y| i < y.kelime + ZEMIN_ARASI) {
            continue;
        }
        let s = soz::sade(&k.metin);
        let bulunan = YERLER.lines().filter_map(|y| y.split_once('|')).find(|(kokler, _)| {
            !HARIC.contains(&s.as_str()) && kokler.split(',').any(|k| kokten(&s, &[k]))
        });
        y.extend(bulunan.map(|b| Zemin { kelime: i, arama: b.1.into() }));
    }
    y
}

const EKLER: &[&str] = &[
    "lar", "ler", "ı", "i", "u", "ü", "a", "e", "yı", "yi", "yu", "yü", "ya", "ye", "da", "de", "ta", "te", "dan", "den",
    "tan", "ten", "ın", "in", "un", "ün", "nın", "nin", "nun", "nün", "m", "ım", "im", "um", "üm", "n", "mız", "miz",
    "muz", "müz", "ımız", "imiz", "umuz", "ümüz", "nız", "niz", "nuz", "nüz", "ınız", "iniz", "unuz", "ünüz", "sı",
    "si", "su", "sü", "na", "ne", "nı", "ni", "nu", "nü", "nda", "nde", "ndan", "nden", "la", "le", "yla", "yle",
    "cı", "ci", "cu", "cü", "çı", "çi", "çu", "çü", "lı", "li", "lu", "lü", "sız", "siz", "suz", "süz", "ki",
];

/// Köke benzeyen ama başka anlama gelen sözler.
const HARIC: &[&str] = &[
    "karın", "karım", "karı", "karına", "karımı", "karımın", "karla", "bası", "basın", "basma", "basa", "basta", "eve",
    "parası", "kapın", "tanka", "çaya", "zarı", "mumu", "ayna",
];

fn ek_mi(s: &str, kat: usize) -> bool {
    s.is_empty() || kat > 0 && EKLER.iter().any(|e| s.strip_prefix(e).is_some_and(|k| ek_mi(k, kat - 1)))
}

/// Sade söz bu köklerden birinin ekli hâli mi?
pub fn kokten(sade: &str, kokler: &[&str]) -> bool {
    kokler.iter().any(|k| sade.strip_prefix(k).is_some_and(|k| ek_mi(k, 4)))
}

fn satirlar() -> impl Iterator<Item = (bool, [&'static str; 4])> {
    SATIRLAR.lines().filter(|s| !s.is_empty()).map(|s| {
        let k: Vec<&str> = s.trim_start_matches('!').split('|').collect();
        (s.starts_with('!'), [k[0], k[1], k[2], k[3]])
    })
}

fn bul(sade: &str) -> Option<(bool, [&'static str; 4])> {
    let uyan = |kok: &str| sade == kok || sade.strip_prefix(kok).is_some_and(|k| ek_mi(k, 4)) && !HARIC.contains(&sade);
    satirlar()
        .filter_map(|s| s.1[0].split(',').filter(|k| uyan(k)).map(str::len).max().map(|b| (b, s)))
        .max_by_key(|(b, _)| *b)
        .map(|(_, s)| s)
}

fn hareket(ad: &str) -> Hareket {
    match ad {
        "Gecer" => Hareket::Gecer,
        "Titrer" => Hareket::Titrer,
        "Ucar" => Hareket::Ucar,
        "Atar" => Hareket::Atar,
        "Yagar" => Hareket::Yagar,
        "Doner" => Hareket::Doner,
        "Duser" => Hareket::Duser,
        _ => Hareket::Otur,
    }
}

pub fn sec(k: &[Kelime]) -> Plan {
    let secimler = k
        .iter()
        .enumerate()
        .filter_map(|(i, k)| {
            let (siren, [_, arama, h, _]) = bul(&soz::sade(&k.metin))?;
            let yedek = arama.rsplit(' ').next().unwrap_or(arama).into();
            Some(Secim { kelime: i, arama: arama.into(), yedek, hareket: hareket(h), siren })
        })
        .collect();
    Plan { secimler, zeminler: yerler(k), vurucu: None }
}

/// Sözün sözlükteki silueti.
pub fn kelime_silueti(sade: &str) -> Option<&'static str> {
    bul(sade).map(|s| s.1[3])
}

/// Fotoğraf bulunamayınca kullanılacak hazır siluet.
pub fn siluet(arama: &str) -> Option<&'static str> {
    satirlar().find(|(_, s)| s[1].eq_ignore_ascii_case(arama)).map(|(_, s)| s[3])
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::cizim::nesne;

    #[test]
    fn kokler_ve_ekler() {
        let ad = |s: &str| bul(&soz::sade(s)).map(|s| s.1[3]);
        for (s, n) in [
            ("Polisler", "polis"), ("ambulansın", "ambulans"), ("köpeğim", "kopek"), ("arabamda", "araba"),
            ("karlar", "kar"), ("evimizde", "ev"), ("paralarını", "para"), ("yıldızlardan", "yildiz"),
        ] {
            assert_eq!(ad(s), Some(n), "{s}");
        }
        for s in ["karar", "karın", "parça", "evet", "güle", "davet", "başka", "bastı", "kurtul", "kusur", "zarar", "trend"] {
            assert_eq!(ad(s), None, "{s}");
        }
    }

    #[test]
    fn yerler_seyrek_secilir() {
        let y = sec(&soz::coz("gecenin karanlığında yürüdüm\ndenize baktım ve sustum ve durdum ve bir daha sustum ve kaldım orada\nyağmurda ıslandım")).zeminler;
        assert_eq!(y.iter().map(|y| y.arama.as_str()).collect::<Vec<_>>(), ["city night", "rain window"]);
    }

    #[test]
    fn her_satirin_silueti_var() {
        for (_, s) in satirlar() {
            assert!(nesne::no(s[3]).is_some(), "{}", s[3]);
            assert!(s[2] == "Otur" || hareket(s[2]) != Hareket::Otur, "{}", s[2]);
        }
    }
}
