//! Şarkının dalgası ve en can alıcı bölümünün önerilmesi.

/// Dalganın saniyedeki çubuğu.
pub const HZ: f32 = 50.0;
/// Öznitelik adımı (sn).
const ADIM: f32 = 0.5;
/// Bundan yakın benzerlik yineleme değil, aynı bölümün sürmesidir (sn).
const UZAK: f32 = 12.0;

#[derive(Debug, Clone, Default)]
pub struct Ozet {
    /// Her yirmi milisaniyelik dilimin tepe değeri, 0-1.
    pub dalga: Vec<f32>,
    pub sure: f32,
    /// Her adımın notaları ve gücü.
    notalar: Vec<[f32; 12]>,
    guc: Vec<f32>,
}

fn ortalama(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

/// Ortalaması sıfır, yayılımı bir olacak biçimde ölçekler.
fn dengele(v: &mut [f32]) {
    let o = ortalama(v);
    let s = (v.iter().map(|x| (x - o).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x = (*x - o) / s);
}

/// Her dilimin tepe değeri, en yükseği 1.
pub fn dalga(ornek: &[f32], hz: u32) -> Vec<f32> {
    // Dilim boyu tam sayı olmayabilir; sınırlar baştan hesaplanır ki uzun şarkıda kayma birikmesin.
    let sinir = |i: usize| ((i as f64 * f64::from(hz) / f64::from(HZ)) as usize).min(ornek.len());
    let adet = (ornek.len() as f64 * f64::from(HZ) / f64::from(hz)).ceil() as usize;
    let mut d: Vec<f32> =
        (0..adet).map(|i| ornek[sinir(i)..sinir(i + 1)].iter().fold(0.0f32, |a, x| a.max(x.abs()))).collect();
    let tepe = d.iter().copied().fold(1e-6, f32::max);
    d.iter_mut().for_each(|x| *x /= tepe);
    d
}

/// `hz` hızında tek kanallı sesten ölçer.
pub fn olc(ornek: &[f32], hz: u32) -> Ozet {
    let hz_ = hz as f32;
    let dalga = dalga(ornek, hz);
    let adim = (hz_ * ADIM) as usize;
    let guc = ornek.chunks(adim).map(|p| (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt()).collect();
    let mut notalar = vec![[0.0f32; 12]; ornek.len().div_ceil(adim)];
    // 110 Hz'ten başlayan dört oktavda her yarım sese bir süzgeç; oktavlar üst üste toplanır.
    std::thread::scope(|s| {
        let isler: Vec<_> = (0..12)
            .map(|n| {
                s.spawn(move || {
                    let mut e = vec![0.0f32; ornek.len().div_ceil(adim)];
                    for oktav in 0..4 {
                        let f = 110.0 * 2f32.powf(oktav as f32 + n as f32 / 12.0);
                        let w = std::f32::consts::TAU * f / hz_;
                        let alfa = w.sin() / (2.0 * 24.0);
                        let (b0, a1, a2) = (alfa / (1.0 + alfa), -2.0 * w.cos() / (1.0 + alfa), (1.0 - alfa) / (1.0 + alfa));
                        let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                        for (p, e) in ornek.chunks(adim).zip(&mut e) {
                            for &x in p {
                                let y = b0 * (x - x2) - a1 * y1 - a2 * y2;
                                (x2, x1, y2, y1) = (x1, x, y1, y);
                                *e += y * y;
                            }
                        }
                    }
                    e
                })
            })
            .collect();
        for (n, i) in isler.into_iter().enumerate() {
            for (hedef, e) in notalar.iter_mut().zip(i.join().unwrap_or_default()) {
                hedef[n] = e.sqrt();
            }
        }
    });
    // Şarkının genel tınısı çıkarılır, kalan yön karşılaştırılır.
    for v in &mut notalar {
        let t = v.iter().sum::<f32>().max(1e-6);
        v.iter_mut().for_each(|x| *x /= t);
    }
    let orta: [f32; 12] = std::array::from_fn(|n| ortalama(&notalar.iter().map(|v| v[n]).collect::<Vec<_>>()));
    for v in &mut notalar {
        v.iter_mut().zip(orta).for_each(|(x, o)| *x -= o);
        let b = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        v.iter_mut().for_each(|x| *x /= b);
    }
    Ozet { dalga, sure: ornek.len() as f32 / hz_, notalar, guc }
}

impl Ozet {
    /// `boy` saniyelik en iyi bölüm: güçlü, şarkıda yinelenen ve bir çıkışla başlayan yer.
    pub fn oner(&self, boy: f32) -> (f32, f32) {
        let n = self.guc.len();
        let w = (boy / ADIM) as usize;
        if n <= w + 1 || w == 0 {
            return (0.0, self.sure);
        }
        let uzak = (UZAK / ADIM) as usize;
        let benzer = |a: usize, b: usize| self.notalar[a].iter().zip(&self.notalar[b]).map(|(x, y)| x * y).sum::<f32>();
        // Yineleme en çok yirmi saniyelik parçalarda aranır: nakarat bundan uzun değildir.
        let p = w.min((20.0 / ADIM) as usize);
        let mut yineleme = vec![0.0f32; n - w];
        for kay in uzak..n {
            let k: Vec<f32> = (0..n - kay).map(|i| benzer(i, i + kay)).collect();
            if k.len() < p {
                break;
            }
            let mut t: f32 = k[..p].iter().sum();
            for i in 0..=k.len() - p {
                if i > 0 {
                    t += k[i + p - 1] - k[i - 1];
                }
                // Hem ilk söylenişi hem yinelenmesi adaydır.
                for j in [i, i + kay] {
                    if let Some(y) = yineleme.get_mut(j) {
                        *y = y.max(t / p as f32);
                    }
                }
            }
        }
        let mut guc: Vec<f32> = (0..n - w).map(|i| ortalama(&self.guc[i..i + w])).collect();
        let mut cikis: Vec<f32> = (0..n - w)
            .map(|i| ortalama(&self.guc[i..i + 4]) - ortalama(&self.guc[i.saturating_sub(4)..i.max(1)]))
            .collect();
        for v in [&mut yineleme, &mut guc, &mut cikis] {
            dengele(v);
        }
        let puan = |i: usize| guc[i] + 0.8 * yineleme[i] + 0.35 * cikis[i].clamp(-2.0, 3.0);
        let i = (0..n - w).max_by(|&a, &b| puan(a).total_cmp(&puan(b))).unwrap_or(0);
        let a = self.sessiz(i as f32 * ADIM, 0.0);
        let b = self.sessiz(a + boy, a + boy * 0.9);
        (a, b)
    }

    /// Verilen ana yakın en sessiz an: kesik orada duyulmaz.
    fn sessiz(&self, t: f32, en_az: f32) -> f32 {
        let (a, b) = (((t - 0.45).max(en_az) * HZ) as usize, ((t + 0.45).min(self.sure) * HZ) as usize);
        let ses = |i: usize| ortalama(&self.dalga[i.saturating_sub(2)..(i + 3).min(self.dalga.len())]);
        (a..b.min(self.dalga.len())).min_by(|&x, &y| ses(x).total_cmp(&ses(y))).map_or(t.min(self.sure), |i| i as f32 / HZ)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dalga_uzun_sarkida_kaymaz() {
        // 240. saniyedeki tek vuruş, kesirli dilim boyunda da kendi yerinde görünür.
        let hz = 11025;
        let mut o = vec![0.0; hz * 250];
        o[hz * 240 + 50] = 1.0;
        let d = dalga(&o, hz as u32);
        assert_eq!((d.len(), d.iter().position(|x| *x == 1.0)), (12500, Some(12000)));
    }

    #[test]
    fn yinelenen_guclu_bolum_bulunur() {
        // 20 sn'lik bölümler: kıta, nakarat, başka kıta, nakarat, bitiş. Nakaratın ezgisi aynı ve sesi yüksek.
        let hz = 11025;
        let ezgi = [[0, 4, 7, 9], [2, 5, 11, 7], [1, 3, 8, 6], [2, 5, 11, 7], [10, 0, 6, 3]];
        let mut s = Vec::new();
        for (b, e) in ezgi.iter().enumerate() {
            let guc = if b % 2 == 1 { 0.6 } else { 0.25 };
            for i in 0..20 * hz {
                let t = i as f32 / hz as f32;
                let f = 220.0 * 2f32.powf(e[(t * 2.0) as usize % 4] as f32 / 12.0);
                s.push(guc * (t * f * std::f32::consts::TAU).sin());
            }
        }
        let o = olc(&s, hz as u32);
        assert!((o.sure - 100.0).abs() < 0.1 && (o.dalga.len() as f32 / HZ - 100.0).abs() < 0.5);
        let (a, b) = o.oner(15.0);
        let n = |x: f32| (19.0..41.0).contains(&x) || (59.0..81.0).contains(&x);
        assert!(n(a) && n(b) && (13.0..16.0).contains(&(b - a)), "{a} {b}");
        assert_eq!(o.oner(300.0), (0.0, o.sure));
        assert_eq!(Ozet::default().oner(10.0), (0.0, 0.0));
    }
}
