//! Şarkı sözlerinin çözümlenmesi ve Türkçe harf işleri.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kelime {
    pub metin: String,
    pub satir: usize,
    /// Parantez içindeki geri vokal.
    pub geri: bool,
    /// Düette söyleyenin sırası; tek kişilik ya da birlikte söylenen yerde yoktur.
    pub kisi: Option<u8>,
}

/// Dosyadaki yazıyı okur. UTF-8 değilse eski Windows Türkçesi sayılır.
pub fn yazi(veri: &[u8]) -> String {
    let y = String::from_utf8(veri.to_vec()).unwrap_or_else(|_| {
        gtk::glib::convert(veri, "UTF-8", "WINDOWS-1254")
            .map_or_else(|_| String::from_utf8_lossy(veri).into(), |(v, _)| String::from_utf8_lossy(&v).into())
    });
    y.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n")
}

/// Ayrık yazılmış işaretleri harfle birleştirir, `[00:12.34]` gibi zaman etiketlerini atar.
fn temizle(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let s: String = s.nfc().filter(|h| *h != '\u{307}').collect();
    let (mut cikti, mut kalan) = (String::new(), s.as_str());
    while let Some(a) = kalan.find(['[', '<']) {
        let ic = &kalan[a + 1..];
        let Some(k) = ic.find([']', '>']) else { break };
        cikti.push_str(&kalan[..a]);
        let zaman = ic[..k].contains(':')
            && ic[..k].chars().all(|h| h.is_ascii_digit() || matches!(h, ':' | '.' | ','));
        cikti.push_str(if zaman { " " } else { &kalan[a..a + k + 2] });
        kalan = &ic[k + 1..];
    }
    cikti + kalan
}

/// Satır tek başına bir bölüm adı mı (`Nakarat:`, `Verse 2`)?
fn bolum_adi(s: &str) -> bool {
    // Şarkı sözü olamayacak adlar tek başına da başlıktır; ötekiler sayı ya da iki nokta ister.
    const KESIN: [&str; 14] = [
        "nakarat", "ön nakarat", "ara nakarat", "son nakarat", "köprü", "verse", "chorus", "pre-chorus", "pre chorus",
        "post-chorus", "bridge", "intro", "outro", "hook",
    ];
    const SUPHELI: [&str; 10] =
        ["giriş", "çıkış", "kıta", "bölüm", "söz", "solo", "ara", "final", "refrain", "interlude"];
    let k = kucult(s);
    let isaretli = k.contains(':') || k.chars().any(|h| h.is_ascii_digit());
    let ad = k.trim_matches(|h: char| !h.is_alphabetic());
    KESIN.contains(&ad) || isaretli && SUPHELI.contains(&ad)
}

/// `x2`, `2x`, `(2 kez)` gibi tekrar yazısının sayısı.
fn tekrar(s: &str) -> Option<usize> {
    let k = kucult(s.trim_matches(|h: char| "()[]{}*. ".contains(h))).replace('×', "x");
    let n = k
        .strip_prefix('x')
        .or_else(|| ["x", "kez", "kere", "defa"].iter().find_map(|e| k.strip_suffix(e)))?;
    n.trim().parse().ok().filter(|n| (2..=8).contains(n))
}

/// Satırın sonundaki tekrar yazısını ayırır.
fn tekrari_ayir(s: &str) -> (&str, usize) {
    let s = s.trim();
    // `(2 kez)` iki, `x2` tek parçadır; uzun olan önce denenir.
    let sinirlar: Vec<usize> = s.char_indices().filter(|(_, h)| h.is_whitespace() || "([".contains(*h)).map(|(i, _)| i).collect();
    for i in sinirlar.iter().rev().take(3).rev().copied().chain((s.len() < 10).then_some(0)) {
        if let Some(n) = tekrar(&s[i..]) {
            return (s[..i].trim_end(), n);
        }
    }
    (s, 1)
}

/// Düette herkesin birlikte söylediği yerin adı.
const BIRLIKTE: &str = "Birlikte";

/// Satırın söylediği kişi: `[Verse 1: Biri]`, `Verse 1: Biri` ya da tek başına `Biri:`.
fn kisi_adi(s: &str) -> Option<&str> {
    const SOZ: [&str; 8] = ["dedi", "diyo", "sordu", "söyle", "dinle", "bak", "ama", "hey"];
    let s = s.trim();
    let ic = s.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    let (ad, kalan) = ic.unwrap_or(s).split_once(':')?;
    let kalan = tekrari_ayir(kalan).0;
    let isim = if kalan.is_empty() {
        (ic.is_none() && !bolum_adi(s)).then_some(ad)?
    } else {
        (bolum_adi(&format!("{ad}:")) && (ic.is_some() || ad.chars().any(|h| h.is_ascii_digit()))).then_some(kalan)?
    }
    .trim();
    let buyuk = |k: &str| k.chars().next().is_some_and(|h| h.is_uppercase() || h.is_ascii_digit());
    let kucuk = kucult(isim);
    let uygun = (1..=4).contains(&isim.split_whitespace().count())
        && isim.split_whitespace().all(|k| buyuk(k) || k == "&" || k == "ve")
        && !SOZ.iter().any(|s| kucuk.starts_with(s));
    uygun.then_some(isim)
}

/// Birden çok kişi tek satırda anılıyorsa sözü birlikte söylerler.
fn tek_kisi(ad: &str) -> bool {
    kucult(ad) != kucult(BIRLIKTE) && !ad.contains(['&', ',', '+']) && !ad.contains(" ve ")
}

/// Düetteki kişiler, ilk göründükleri sırayla. Tek kişi varsa düet değildir.
fn kisiler(sozler: &str) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    for ad in sozler.lines().filter_map(kisi_adi).filter(|a| tek_kisi(a)) {
        let ad = kucult(ad);
        if !l.contains(&ad) {
            l.push(ad);
        }
    }
    if l.len() < 2 { Vec::new() } else { l }
}

/// Yalnız şarkının sözleri kalır: köşeli parantezler, bölüm adları ve zaman etiketleri
/// silinir, `x2` gibi tekrarlar açık yazılır. Düette kimin söylediği `Biri:` satırıyla kalır.
pub fn ayikla(sozler: &str) -> String {
    let mut cikti: Vec<String> = Vec::new();
    // Kıtanın başladığı yer ve başlığının istediği tekrar.
    let (mut bas, mut kat) = (0, 1);
    let bitir = |cikti: &mut Vec<String>, bas: usize, kat: usize| {
        let kita = cikti[bas..].to_vec();
        for _ in 1..kat {
            cikti.extend(kita.iter().cloned());
        }
    };
    let sozler = temizle(sozler);
    let duet = !kisiler(&sozler).is_empty();
    let mut kisi = String::new();
    for s in sozler.lines() {
        let s = s.trim();
        let ic = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')).filter(|i| !i.contains('['));
        let (mut govde, n) = tekrari_ayir(ic.unwrap_or(s));
        if let (None, Some((ad, kalan))) = (ic, govde.split_once(':'))
            && !kalan.trim().is_empty()
            && bolum_adi(&format!("{ad}:"))
        {
            // `Verse 1: Biri` söyleyenin adıdır, `Nakarat: duy beni` sözdür.
            let numarali = ad.chars().any(|h| h.is_ascii_digit());
            govde = if numarali { ad } else { kalan.trim() };
        }
        if (s.is_empty() || ic.is_some() || bolum_adi(govde)) && !(ic.is_some() && govde.is_empty()) {
            bitir(&mut cikti, bas, kat);
            // Başlık silinse de kıtaların arası açık kalır.
            if cikti.last().is_some_and(|s| !s.is_empty()) {
                cikti.push(String::new());
            }
            (bas, kat) = (cikti.len(), if s.is_empty() { 1 } else { n });
            if duet && !s.is_empty() {
                let ad = kisi_adi(s).filter(|a| tek_kisi(a)).unwrap_or(BIRLIKTE);
                // Söyleyen değişmediyse yeniden yazılmaz.
                if ad != kisi && (ad != BIRLIKTE || !kisi.is_empty()) {
                    cikti.push(format!("{ad}:"));
                    kisi = ad.into();
                    bas += 1;
                }
            }
            continue;
        }
        if govde.is_empty() {
            // Kendi satırındaki `x2` üstündeki kıtayı yineler.
            if n > 1 {
                if bas == cikti.len() && bas > 0 {
                    bas = cikti[..bas - 1].iter().rposition(String::is_empty).map_or(0, |i| i + 1);
                    cikti.pop();
                }
                bitir(&mut cikti, bas, n);
                bas = cikti.len();
            }
            continue;
        }
        if duet && let Some(ad) = kisi_adi(s) {
            cikti.push(format!("{ad}:"));
            kisi = ad.into();
            bas = cikti.len();
            continue;
        }
        let mut soz = String::new();
        let mut kalan = govde;
        while let Some(a) = kalan.find('[') {
            let Some(k) = kalan[a..].find(']') else { break };
            soz.push_str(&kalan[..a]);
            kalan = &kalan[a + k + 1..];
        }
        soz.push_str(kalan);
        let soz = soz.split_whitespace().collect::<Vec<_>>().join(" ");
        if !soz.is_empty() {
            cikti.extend(vec![soz; n]);
        }
    }
    bitir(&mut cikti, bas, kat);
    cikti.join("\n").trim().into()
}

/// Sözleri kelimelere ayırır. Köşeli parantezli başlıklar (`[Nakarat]`) atlanır.
pub fn coz(sozler: &str) -> Vec<Kelime> {
    let mut kelimeler = Vec::new();
    let mut satir = 0;
    let sozler = temizle(sozler);
    let kisiler = kisiler(&sozler);
    let mut kisi = None;
    for s in sozler.lines() {
        let s = s.trim();
        if !kisiler.is_empty()
            && let Some(ad) = kisi_adi(s)
        {
            kisi = kisiler.iter().position(|k| tek_kisi(ad) && *k == kucult(ad)).map(|i| i as u8);
            continue;
        }
        if s.is_empty() || (s.starts_with('[') && s.ends_with(']')) {
            continue;
        }
        let mut geri = false;
        let once = kelimeler.len();
        for parca in s.split_whitespace() {
            geri |= parca.starts_with('(');
            let kapandi = parca.contains(')');
            let metin: String = parca
                .chars()
                .filter(|h| !matches!(h, '(' | ')' | '"' | '“' | '”' | '\u{feff}'))
                .collect();
            if metin.chars().any(char::is_alphanumeric) || metin == "&" {
                kelimeler.push(Kelime { metin, satir, geri, kisi });
            }
            geri &= !kapandi;
        }
        satir += usize::from(kelimeler.len() > once);
    }
    kelimeler
}

pub fn kucult(s: &str) -> String {
    s.chars()
        .flat_map(|h| match h {
            'I' => vec!['ı'],
            'İ' => vec!['i'],
            _ => h.to_lowercase().collect(),
        })
        .collect()
}

pub fn buyut(s: &str) -> String {
    s.chars()
        .flat_map(|h| match h {
            'i' => vec!['İ'],
            'ı' => vec!['I'],
            _ => h.to_uppercase().collect(),
        })
        .collect()
}

/// Ekranda görünecek hâli: büyük harf, kenar noktalaması atılmış.
pub fn ekran(s: &str) -> String {
    let s = s.replace(['′', '’', '‘', '`'], "'");
    let s = s.trim_matches(|h: char| matches!(h, ',' | '.' | ';' | ':' | '-' | '\'' | '…'));
    buyut(s)
}

/// Hizalama modelinin bildiği harflere indirger. Rakamlar okunuşa çevrilir.
pub fn sade(s: &str) -> String {
    if s == "&" {
        return "ve".into();
    }
    let mut cikti = String::new();
    let mut sayi = String::new();
    let bosalt = |sayi: &mut String, cikti: &mut String| {
        if !sayi.is_empty() {
            match sayi.parse::<u32>() {
                Ok(n) if n < 1_000_000 => cikti.push_str(&okunus(n)),
                _ => sayi.chars().for_each(|r| {
                    cikti.push_str(&okunus(r.to_digit(10).unwrap_or(0)));
                }),
            }
            sayi.clear();
        }
    };
    for h in kucult(s).chars() {
        if h.is_ascii_digit() {
            sayi.push(h);
            continue;
        }
        bosalt(&mut sayi, &mut cikti);
        match h {
            'a'..='z' | 'ç' | 'ğ' | 'ı' | 'ö' | 'ş' | 'ü' => cikti.push(h),
            'â' | 'á' | 'à' | 'ä' => cikti.push('a'),
            'î' | 'í' => cikti.push('i'),
            'û' | 'ú' => cikti.push('u'),
            'é' | 'è' | 'ê' => cikti.push('e'),
            'ô' | 'ó' => cikti.push('o'),
            'ñ' => cikti.push('n'),
            _ => {}
        }
    }
    bosalt(&mut sayi, &mut cikti);
    cikti
}

fn okunus(n: u32) -> String {
    const BIR: [&str; 10] = [
        "", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz",
    ];
    const ON: [&str; 10] = [
        "", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan",
    ];
    if n == 0 {
        return "sıfır".into();
    }
    let ucluk = |n: u32| {
        let yuz = match n / 100 {
            0 => String::new(),
            1 => "yüz".into(),
            y => format!("{}yüz", BIR[y as usize]),
        };
        format!("{yuz}{}{}", ON[(n / 10 % 10) as usize], BIR[(n % 10) as usize])
    };
    let bin = match n / 1000 {
        0 => String::new(),
        1 => "bin".into(),
        b => format!("{}bin", ucluk(b)),
    };
    bin + &ucluk(n % 1000)
}

/// 0 ile 1 arası harf benzerliği.
pub fn benzerlik(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let uzun = a.len().max(b.len());
    if uzun == 0 {
        return 0.0;
    }
    let mut onceki: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut yeni = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let degis = onceki[j] + usize::from(x != y);
            yeni.push(degis.min(onceki[j + 1] + 1).min(yeni[j] + 1));
        }
        onceki = yeni;
    }
    1.0 - onceki[b.len()] as f32 / uzun as f32
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn satirlar_ve_geri_vokal() {
        let k = coz("\u{feff}Sabaha kadar (sabaha kadar) bak\n\n[Nakarat]\n - \nHer yol");
        let ozet: Vec<_> = k.iter().map(|k| (k.metin.as_str(), k.satir, k.geri)).collect();
        assert_eq!(
            ozet,
            [
                ("Sabaha", 0, false),
                ("kadar", 0, false),
                ("sabaha", 0, true),
                ("kadar", 0, true),
                ("bak", 0, false),
                ("Her", 1, false),
                ("yol", 1, false),
            ]
        );
        assert!(coz(" \n\n").is_empty());
    }

    #[test]
    fn zaman_etiketi_ve_yazi_bicimi() {
        let m = |s: &str| coz(s).into_iter().map(|k| k.metin).collect::<Vec<_>>();
        assert_eq!(m("[ar:Biri]\n[00:12.34]Dağ <00:13.00>gibi\n[x] [00:15.1"), ["Dağ", "gibi", "[x]", "[00:15.1"]);
        assert_eq!(m("dag\u{306} i\u{307}ş I\u{307}ş"), ["dağ", "iş", "İş"]);
        assert_eq!(yazi(&[0xfe, 0xf0, 0xfd, 0xdd, b'\r', b'\n', b'a']), "şğıİ\na");
        assert_eq!(yazi("\u{feff}şğ".as_bytes()), "şğ");
    }

    #[test]
    fn yalniz_sozler_kalir() {
        assert_eq!(
            ayikla("[Verse 1: Biri]\nGece iner\nYol uzar x2\n\nNakarat:\nDuy beni (duy beni)\n[00:12.5]Gel [fısıltı] artık (2 kez)\n\n2. Kıta\nSon söz"),
            "Gece iner\nYol uzar\nYol uzar\n\nDuy beni (duy beni)\nGel artık\nGel artık\n\nSon söz"
        );
        assert_eq!(ayikla("Verse 1: Biri\nz\nNakarat: duy beni"), "z\nduy beni");
        // Başlıktaki ve kendi satırındaki tekrar bütün kıtayı yineler.
        assert_eq!(ayikla("[Nakarat x2]\na\nb\n\nc"), "a\nb\na\nb\n\nc");
        assert_eq!(ayikla("z\n\na\nb\n(x2)\n\nc"), "z\n\na\nb\na\nb\n\nc");
        assert_eq!(ayikla("z\n\na\nb\n\n2x\nc"), "z\n\na\nb\na\nb\nc");
        // Söz olan satırlara dokunulmaz.
        for s in ["Nakarat gibi döner dilimde", "Giriş", "Solo", "Saat 2", "x", "Bu köprü yıkılır", "Mix 2 kere"] {
            assert_eq!(ayikla(s), if s == "Mix 2 kere" { "Mix\nMix" } else { s });
        }
        let t = ayikla("[Nakarat x2]\na\n\nIntro\nb (3x)");
        assert_eq!(ayikla(&t), t);
        assert_eq!(ayikla("[Nakarat]\n\n[Solo]"), "");
    }

    #[test]
    fn duette_soyleyen_kalir() {
        let ham = "[Verse 1: Ada]\nGece iner\n\n[Nakarat]\nDuy beni\n\n[Verse 2: Can]\nYol uzar\nBiter yol";
        let t = ayikla(ham);
        assert_eq!(t, "Ada:\nGece iner\n\nBirlikte:\nDuy beni\n\nCan:\nYol uzar\nBiter yol");
        assert_eq!(ayikla(&t), t);
        let k: Vec<_> = coz(&t).iter().map(|k| (k.satir, k.kisi)).collect();
        assert_eq!(k, [(0, Some(0)), (0, Some(0)), (1, None), (1, None), (2, Some(1)), (2, Some(1)), (3, Some(1)), (3, Some(1))]);
        // Tek kişinin adı ve iki noktayla biten söz düet sayılmaz.
        assert_eq!(ayikla("[Verse 1: Ada]\nbir\n[Verse 2: Ada]\niki"), "bir\n\niki");
        assert_eq!(coz("Dedi:\ngel\nSordum ki:\nkal").len(), 5);
        assert_eq!(coz("Ada:\nbir\nAda & Can:\niki\nCan:\nüç").iter().map(|k| k.kisi).collect::<Vec<_>>(), [Some(0), None, Some(1)]);
    }

    #[test]
    fn turkce_harfler() {
        assert_eq!(buyut("ilık"), "İLIK");
        assert_eq!(kucult("ILIK İŞ"), "ılık iş");
        assert_eq!(ekran("Mehmed′im,"), "MEHMED'İM");
        assert_eq!(sade("Pkk′ye"), "pkkye");
        assert_eq!(sade("alevî"), "alevi");
    }

    #[test]
    fn sayilar_okunur() {
        assert_eq!(sade("3"), "üç");
        assert_eq!(sade("1453'te"), "bindörtyüzelliüçte");
        assert_eq!(sade("99999999"), "dokuz".repeat(8));
        assert_eq!(sade("мир"), "");
    }

    #[test]
    fn benzerlik_olcusu() {
        assert_eq!(benzerlik("vize", "vize"), 1.0);
        assert_eq!(benzerlik("vize", "bize"), 0.75);
        assert_eq!(benzerlik("", ""), 0.0);
    }
}
