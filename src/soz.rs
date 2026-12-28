//! Şarkı sözlerinin çözümlenmesi ve Türkçe harf işleri.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kelime {
    pub metin: String,
    pub satir: usize,
    /// Parantez içindeki geri vokal.
    pub geri: bool,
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

/// Sözleri kelimelere ayırır. Köşeli parantezli başlıklar (`[Nakarat]`) atlanır.
pub fn coz(sozler: &str) -> Vec<Kelime> {
    let mut kelimeler = Vec::new();
    let mut satir = 0;
    for s in temizle(sozler).lines() {
        let s = s.trim();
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
                kelimeler.push(Kelime { metin, satir, geri });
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
