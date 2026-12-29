//! Şarkının anlık sesi: sözsüz bölümlerdeki şekiller bununla oynar.

/// Bant sayısı ve saniyedeki ölçüm.
pub const BANT: usize = 20;
pub const HZ: f32 = 30.0;

/// Pesten tize her bandın 0-1 arası gücü.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ses(pub Vec<[f32; BANT]>);

impl Ses {
    /// `hz` hızında tek kanallı sesten ölçer.
    pub fn olc(ornek: &[f32], hz: u32) -> Self {
        let adim = (hz as f32 / HZ) as usize;
        let mut v = vec![[0.0f32; BANT]; ornek.len().div_ceil(adim.max(1))];
        for b in 0..BANT {
            // 45 Hz ile 9 kHz arasında eşit aralıklı bant geçiren süzgeç.
            let f = 45.0 * 200f32.powf(b as f32 / (BANT - 1) as f32);
            let w = std::f32::consts::TAU * f / hz as f32;
            let alfa = w.sin() / (2.0 * 3.0);
            let (b0, a1, a2) = (alfa / (1.0 + alfa), -2.0 * w.cos() / (1.0 + alfa), (1.0 - alfa) / (1.0 + alfa));
            let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for (p, v) in ornek.chunks(adim).zip(&mut v) {
                let mut e = 0.0;
                for &x in p {
                    let y = b0 * (x - x2) - a1 * y1 - a2 * y2;
                    (x2, x1, y2, y1) = (x1, x, y1, y);
                    e += y * y;
                }
                v[b] = (e / p.len() as f32).sqrt();
            }
            let mut s: Vec<f32> = v.iter().map(|v| v[b]).collect();
            s.sort_by(f32::total_cmp);
            let tepe = s.get(s.len().saturating_sub(1) * 96 / 100).copied().unwrap_or(0.0);
            // Sessiz girişte de şekiller oynasın: ölçü çevredeki en yüksek sese göredir.
            const CEVRE: usize = (HZ * 4.0) as usize;
            let bolum: Vec<f32> = v.chunks(CEVRE).map(|c| c.iter().map(|v| v[b]).fold(0.0, f32::max)).collect();
            let yerel = |i: usize| {
                let x = (i as f32 / CEVRE as f32 - 0.5).max(0.0);
                let al = |n: usize| {
                    let n = n.min(bolum.len() - 1);
                    bolum[n.saturating_sub(1)..(n + 2).min(bolum.len())].iter().copied().fold(0.0, f32::max)
                };
                al(x as usize) * (1.0 - x.fract()) + al(x as usize + 1) * x.fract()
            };
            let yereller: Vec<f32> = (0..v.len()).map(yerel).collect();
            // Hızlı yükselir, ağır söner.
            let mut once = 0.0f32;
            for (v, yerel) in v.iter_mut().zip(yereller) {
                let olcu = tepe * 0.25 + yerel.min(tepe) * 0.75;
                let y = if olcu > 1e-5 { (v[b] / olcu).min(1.0).powf(0.8) } else { 0.0 };
                once = y.max(once * 0.84);
                v[b] = once;
            }
        }
        Self(v)
    }

    /// `b` bandının `t` anındaki gücü. Ses verilmediyse kendi kendine dalgalanır.
    pub fn bant(&self, t: f32, b: usize) -> f32 {
        if self.0.is_empty() {
            return 0.35 + 0.25 * (t * (1.3 + b as f32 * 0.21) + b as f32).sin();
        }
        let x = (t * HZ).max(0.0);
        let al = |i: usize| self.0.get(i).map_or(0.0, |v| v[b.min(BANT - 1)]);
        let (i, k) = (x as usize, x.fract());
        al(i) * (1.0 - k) + al(i + 1) * k
    }

    /// Davul girmeden de vuruş sayılacak pes güç.
    pub fn pes(&self, t: f32) -> f32 {
        (0..4).map(|b| self.bant(t, b)).sum::<f32>() / 4.0
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn ses_dogru_bantta_ve_zamaninda() {
        let hz = 22050;
        // İki saniye sessizlik, iki saniye 100 Hz.
        let o: Vec<f32> = (0..hz * 4)
            .map(|i| if i < hz * 2 { 0.0 } else { (i as f32 / hz as f32 * 100.0 * std::f32::consts::TAU).sin() * 0.5 })
            .collect();
        let s = Ses::olc(&o, hz as u32);
        assert!((s.0.len() as f32 - 4.0 * HZ).abs() < 3.0);
        assert!(s.pes(1.0) < 0.02 && s.bant(3.0, 3) > 0.8);
        assert!(s.bant(99.0, 3) == 0.0 && s.bant(-1.0, 3) == 0.0);
        assert!(Ses::olc(&[], hz as u32).0.is_empty());
        assert!(Ses::olc(&vec![0.0; hz], hz as u32).0.iter().flatten().all(|x| *x == 0.0));
    }
}
