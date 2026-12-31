//! Seste söylenenlerle yazılan sözlerin eşlenmesi. Sözlerin tamamı, bir kısmı ya da fazlası
//! yazılmış olabilir; söylenmeyen satır atılır, yinelenen yinelenir, eksik kalan yer duyulanla dolar.

use crate::hizala::{self, KARE, Olasilik, Yer};
use crate::proje::Zamanli;
use crate::soz::{self, Kelime};

/// Bundan düşük güvenli satır sıradan kopuksa söylenmemiş sayılır.
const SATIR_ESIGI: f32 = 0.2;
/// Kelimesiz kalan bundan uzun yer duyulan sözlerle doldurulur (sn).
const BOSLUK: f32 = 1.2;

/// Zamana göre dizili kelimeler. `no`: yazılan sözlerdeki sırası, yalnız duyulanda yoktur.
#[derive(Debug, Clone, Default)]
pub struct Eslesme {
    pub kelimeler: Vec<Zamanli>,
    pub no: Vec<Option<usize>>,
}

fn puan(y: impl Iterator<Item = f32>) -> f32 {
    y.map(|g| g - 0.12).sum()
}

/// Dinlenen karelerde hangi satırlar söyleniyor?
pub fn bul(olasilik: &[Olasilik], kelimeler: &[Kelime]) -> Eslesme {
    let sade: Vec<String> = kelimeler.iter().map(|k| soz::sade(&k.metin)).collect();
    let satir: Vec<usize> = kelimeler.iter().map(|k| k.satir).collect();
    let mut e = Eslesme::default();
    for (i, (bas, son, guven)) in hizala::satirlari_bul(olasilik, &sade, &satir) {
        let k = &kelimeler[i];
        e.no.push(Some(i));
        e.kelimeler.push(Zamanli {
            metin: k.metin.clone(),
            satir: k.satir,
            geri: k.geri,
            kisi: k.kisi,
            bas: bas as f32 * KARE,
            son: son as f32 * KARE,
            guven,
            kuskulu: false,
        });
    }
    e
}

impl Eslesme {
    /// Bütün sözler sırayla yerleşmişse bundan belirgin iyi mi?
    pub fn daha_iyi(&self, sirali: &[Option<Yer>]) -> bool {
        puan(self.kelimeler.iter().map(|k| k.guven)) > puan(sirali.iter().map(|y| y.map_or(0.0, |y| y.2))) + 4.0
    }

    /// Birlikte söylenen satırların aralıkları.
    fn satirlar(&self) -> Vec<std::ops::Range<usize>> {
        let mut l: Vec<std::ops::Range<usize>> = Vec::new();
        for i in 0..self.kelimeler.len() {
            let ayni = i > 0
                && self.kelimeler[i].satir == self.kelimeler[i - 1].satir
                && match (self.no[i - 1], self.no[i]) {
                    (Some(a), Some(b)) => a < b,
                    (None, None) => true,
                    _ => false,
                };
            match l.last_mut() {
                Some(s) if ayni => s.end = i + 1,
                _ => l.push(i..i + 1),
            }
        }
        l
    }

    /// Aslında söylenmeyen satırları atar. `duyulan`, Whisper'ın yazdıklarıdır.
    pub fn ele(&mut self, duyulan: &[(String, f32)]) {
        let l = self.satirlar();
        let ucu = |i: usize| (self.no[l[i].start], self.no[l[i].end - 1]);
        let ardisik = |i: usize, j: usize| matches!((ucu(i).1, ucu(j).0), (Some(a), Some(b)) if a + 1 == b);
        let kalan: Vec<bool> = l
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let z = &self.kelimeler[s.clone()];
                let guven = z.iter().map(|k| k.guven).sum::<f32>() / z.len() as f32;
                // Komşularıyla yazıldığı sırada gelen satır zor duyulsa da oradadır.
                let sirada = i > 0 && i + 1 < l.len() && ardisik(i - 1, i) && ardisik(i, i + 1);
                let (a, b) = (z[0].bas - 0.4, z[z.len() - 1].son + 0.4);
                let orada: Vec<_> = duyulan.iter().filter(|d| (a..b).contains(&d.1)).collect();
                let tanik = z
                    .iter()
                    .filter(|k| {
                        let s = soz::sade(&k.metin);
                        orada.iter().any(|d| soz::benzerlik(&s, &d.0) >= 0.6)
                    })
                    .count();
                let baska = orada.len() * 2 >= z.len() && tanik * 4 < z.len();
                !(guven < SATIR_ESIGI && !sirada || baska && guven < if sirada { 0.2 } else { 0.45 })
            })
            .collect();
        let mut i = 0;
        let kal: Vec<bool> = l.iter().zip(kalan).flat_map(|(s, k)| vec![k; s.len()]).collect();
        self.kelimeler.retain(|_| {
            i += 1;
            kal[i - 1]
        });
        i = 0;
        self.no.retain(|_| {
            i += 1;
            kal[i - 1]
        });
    }

    /// Sözlerde karşılığı olmayan yerleri duyulan kelimelerle doldurur; eklenen kelime sayısını döner.
    pub fn doldur(&mut self, duyulan: &[(String, f32)], olasilik: &[Olasilik]) -> usize {
        let sure = olasilik.len() as f32 * KARE;
        let mut bosluklar = Vec::new();
        let mut onceki = 0.0;
        for (i, k) in self.kelimeler.iter().enumerate() {
            bosluklar.push((i, onceki, k.bas));
            onceki = k.son.max(onceki);
        }
        bosluklar.push((self.kelimeler.len(), onceki, sure));
        let mut eklenen = 0;
        for (yer, a, b) in bosluklar.into_iter().rev().filter(|(_, a, b)| b - a > BOSLUK) {
            let l: Vec<&(String, f32)> = duyulan.iter().filter(|d| (a - 0.1..b - 0.15).contains(&d.1)).collect();
            let sade: Vec<String> = l.iter().map(|d| d.0.clone()).collect();
            let kare = (a / KARE) as usize..((b / KARE) as usize).min(olasilik.len());
            if l.len() < 2 || kare.is_empty() {
                continue;
            }
            // Whisper sessizlikte söz uydurabilir; seste de duyulan kabul edilir.
            let yerler = hizala::yerlestir(&olasilik[kare.clone()], &sade, &[]);
            let guven = yerler.iter().flatten().map(|y| y.2).sum::<f32>() / l.len() as f32;
            if guven < 0.3 {
                continue;
            }
            let mut z: Vec<Zamanli> = Vec::new();
            let mut satir = 0;
            for (metin, y) in sade.into_iter().zip(&yerler) {
                let Some((s, e, guven)) = *y else { continue };
                let (bas, son) = (a + s as f32 * KARE, a + e as f32 * KARE);
                // Duyulan sözün satırı yoktur: soluk alınan yerde bölünür.
                if let Some(o) = z.last() {
                    let boy = z.iter().rev().take_while(|k| k.satir == satir).count();
                    satir += usize::from(bas - o.son > 0.45 || boy >= 7);
                }
                z.push(Zamanli { metin, satir, geri: false, kisi: None, bas, son, guven, kuskulu: true });
            }
            eklenen += z.len();
            self.no.splice(yer..yer, vec![None; z.len()]);
            self.kelimeler.splice(yer..yer, z);
        }
        eklenen
    }

    /// Yazılan sözlerin kesintisiz bir parçasıysa ilk kelimenin sırası.
    pub fn bitisik(&self) -> Option<usize> {
        let ilk = (*self.no.first()?)?;
        self.no.iter().enumerate().all(|(i, n)| *n == Some(ilk + i)).then_some(ilk)
    }

    /// Söylendiği sırayla sözlerin yazısı; `soz::coz` aynı kelimeleri verir. Satır numaraları da ona uyar.
    pub fn yaziya(&mut self) -> String {
        let l = self.satirlar();
        let mut yazi = String::new();
        for (n, s) in l.into_iter().enumerate() {
            if n > 0 {
                yazi.push('\n');
            }
            let z = &mut self.kelimeler[s];
            for i in 0..z.len() {
                z[i].satir = n;
                let (once, sonra) = (i > 0 && z[i - 1].geri, z.get(i + 1).is_some_and(|k| k.geri));
                if i > 0 {
                    yazi.push(' ');
                }
                if z[i].geri && !once {
                    yazi.push('(');
                }
                yazi.push_str(&z[i].metin);
                if z[i].geri && !sonra {
                    yazi.push(')');
                }
            }
        }
        yazi
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::hizala::testler::{dizi, yapay};

    const SOZ: &str = "kara deniz\nmavi gemi\nyol uzun";

    fn metin(e: &Eslesme) -> String {
        e.kelimeler.iter().map(|k| k.metin.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn yinelenen_ve_atlanan_satir() {
        // Seste ilk satır iki kez geçer, ikinci satır hiç söylenmez.
        let ses = [dizi(20, "kara"), dizi(60, "deniz"), dizi(140, "yol"), dizi(170, "uzun"), dizi(260, "kara"), dizi(300, "deniz")];
        let mut e = bul(&yapay(400, &ses.concat()), &soz::coz(SOZ));
        assert_eq!(metin(&e), "kara deniz yol uzun kara deniz");
        assert_eq!(e.no, [0, 1, 4, 5, 0, 1].map(Some));
        assert!(e.kelimeler.windows(2).all(|w| w[0].bas < w[1].bas));
        assert_eq!(e.bitisik(), None);
        let y = e.yaziya();
        assert_eq!(y, "kara deniz\nyol uzun\nkara deniz");
        let k = soz::coz(&y);
        assert!(k.iter().zip(&e.kelimeler).all(|(a, b)| a.metin == b.metin && a.satir == b.satir));
    }

    #[test]
    fn sirali_sozler_oldugu_gibi_kalir() {
        let ses = [dizi(20, "mavi"), dizi(60, "gemi"), dizi(140, "yol"), dizi(170, "uzun")];
        let e = bul(&yapay(300, &ses.concat()), &soz::coz(SOZ));
        assert_eq!((metin(&e).as_str(), e.bitisik()), ("mavi gemi yol uzun", Some(2)));
    }

    #[test]
    fn yazilmayan_soz_duyulandan_gelir() {
        let ses = [dizi(20, "kara"), dizi(60, "deniz"), dizi(200, "eski"), dizi(240, "liman")];
        let o = yapay(400, &ses.concat());
        let d = |l: &[(&str, f32)]| l.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
        let mut e = bul(&o, &soz::coz("kara deniz"));
        assert_eq!(e.doldur(&d(&[("kara", 0.4), ("deniz", 1.2), ("eski", 4.0), ("liman", 4.8)]), &o), 2);
        assert_eq!(metin(&e), "kara deniz eski liman");
        assert!((e.kelimeler[2].bas - 4.0).abs() < 0.1 && e.kelimeler[2].kuskulu && e.no[2].is_none());
        // Sessizlikte uydurulan yazı gelmez.
        let mut e = bul(&o, &soz::coz("kara deniz eski liman"));
        assert_eq!(e.doldur(&d(&[("abone", 6.0), ("olun", 6.5)]), &o), 0);
    }

    #[test]
    fn soylenmeyen_satir_elenir() {
        let k = |metin: &str, satir, bas: f32, guven| Zamanli { metin: metin.into(), satir, bas, son: bas + 0.3, guven, ..Default::default() };
        let mut e = Eslesme {
            kelimeler: vec![k("kara", 0, 1.0, 0.8), k("deniz", 0, 1.5, 0.8), k("yol", 2, 3.0, 0.3), k("uzun", 2, 3.4, 0.3), k("mavi", 1, 5.0, 0.1)],
            no: vec![Some(0), Some(1), Some(4), Some(5), Some(2)],
        };
        let mut ayni = e.clone();
        ayni.ele(&[]);
        assert_eq!(metin(&ayni), "kara deniz yol uzun");
        // Whisper orada bambaşka sözler duyduysa zayıf satır da gider.
        e.ele(&[("eski".into(), 3.0), ("liman".into(), 3.4)]);
        assert_eq!(metin(&e), "kara deniz");
        assert_eq!(e.no.len(), 2);
    }

    #[test]
    fn geri_vokal_yazida_kalir() {
        let z = soz::coz("bak (bak bana) şimdi (hey)");
        let mut e = Eslesme {
            no: (0..z.len()).map(Some).collect(),
            kelimeler: z.iter().map(|k| Zamanli { metin: k.metin.clone(), geri: k.geri, ..Default::default() }).collect(),
        };
        assert_eq!(soz::coz(&e.yaziya()), z);
    }
}
