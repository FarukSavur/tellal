//! Şarkının bir parçasını dinletir. Parça ayrı bir ses dosyasına yazılır:
//! mp3 içinde ileri sarmak kelimeyi bulacak kadar kesin değildir.

use crate::{ayir, modeller};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::Instant;

/// Dinletilen sesin hızı.
pub const HZ: u32 = 22050;

struct Calan {
    medya: gtk::MediaFile,
    bas: f32,
    son: f32,
    /// Oynatıcının verdiği son an ve onu gördüğümüz zaman: arası saatle doldurulur.
    damga: Cell<(f32, Instant)>,
}

#[derive(Default)]
pub struct Calar {
    an: RefCell<Option<Calan>>,
    sira: Cell<u32>,
}

impl Calar {
    fn dosya(&self, n: u32) -> PathBuf {
        let ben = std::ptr::from_ref(self) as usize;
        modeller::onbellek().join(format!("dinle-{}-{ben:x}-{}.wav", std::process::id(), n % 2))
    }

    /// `ornek` sesinin `a..b` arasını (sn) baştan çalar.
    pub fn cal(&self, ornek: &[f32], a: f32, b: f32) {
        self.dur();
        let yer = |t: f32| ((t.max(0.0) * HZ as f32) as usize).min(ornek.len());
        let mut parca = ornek[yer(a)..yer(b).max(yer(a))].to_vec();
        // Kesik uçlar çıt sesi çıkarmasın.
        let n = (HZ as usize / 200).min(parca.len() / 2);
        for i in 0..n {
            let o = i as f32 / n as f32;
            let j = parca.len() - 1 - i;
            parca[i] *= o;
            parca[j] *= o;
        }
        self.sira.set(self.sira.get() + 1);
        let y = self.dosya(self.sira.get());
        if parca.is_empty() || ayir::wav(&y, &parca, HZ, 1).is_err() {
            return;
        }
        let medya = gtk::MediaFile::for_filename(&y);
        medya.play();
        let son = a.max(0.0) + parca.len() as f32 / HZ as f32;
        self.an.replace(Some(Calan { medya, bas: a.max(0.0), son, damga: Cell::new((0.0, Instant::now())) }));
    }

    pub fn dur(&self) {
        if let Some(c) = self.an.take() {
            c.medya.pause();
        }
    }

    /// Şu an çalınan yer (sn); çalmıyorsa `None`.
    pub fn konum(&self) -> Option<f32> {
        let bitti = {
            let an = self.an.borrow();
            let c = an.as_ref()?;
            if !c.medya.is_ended() && c.medya.error().is_none() {
                let t = c.medya.timestamp() as f32 / 1e6;
                if t != c.damga.get().0 {
                    c.damga.set((t, Instant::now()));
                }
                let (t, z) = c.damga.get();
                // Oynatıcı daha başlamadıysa çizgi yerinde bekler.
                let gecen = if t > 0.0 { z.elapsed().as_secs_f32().min(0.3) } else { 0.0 };
                return Some((c.bas + t + gecen).min(c.son));
            }
            true
        };
        if bitti {
            self.dur();
        }
        None
    }
}

impl Drop for Calar {
    fn drop(&mut self) {
        self.dur();
        for n in 0..2 {
            let _ = std::fs::remove_file(self.dosya(n));
        }
    }
}
