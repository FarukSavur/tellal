# Tellal Aşama 1 Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Adımlar `- [ ]` ile izlenir.

**Goal:** mp3 ve sözlerden, sözleri doğru anda beliren Blok tarzında yatay veya dikey, 4K 60 kareye kadar video çıkarmak.

**Architecture:** Zamanlama (ayır, hizala, sağla) bir `Zamanli` listesi üretir ve şarkının özetiyle saklanır. Koreografi bu listeden zamandan bağımsız bir `Kurgu` kurar. Tek bir `ciz(tuval, kurgu, t)` işlevi hem önizlemeyi hem videoyu çizer.

**Tech Stack:** Rust 2024, gtk4 0.11, libadwaita 0.9, stem-splitter-core 1.2.0, ort =2.0.0-rc.11, wgpu, rapier3d, lyon_tessellation, rustybuzz, ffmpeg, whisper-cli.

**Spec:** docs/superpowers/specs/2026-12-28-tellal-design.md

## Global Constraints

- `ort` tam olarak `=2.0.0-rc.11`.
- Boyutlar: 3840x2160, 2160x3840, 1920x1080, 1080x1920; hepsi 60 kare. 4K HEVC, 1080p H.264.
- Çıktı `~/Videolar/Tellal/`; var olan dosyanın üstüne yazılmaz.
- Hareket saniyeye bağlıdır, kare sayısına değil.
- Modeller sırayla yüklenir. Parseh: 356292447 bayt, sha256 `parseh/SHA256SUMS` değeri.
- Arayüz metinleri Türkçe ve İngilizce, `dil.rs` içinde.
- Şarkı, söz ve örnek videolar git'e girmez.

## Review Focus

- Sözlerde olmayan uzun bölüm (giriş, solo): sahne boş kalmaz, sözler kaymaz (Görev 2, 4).
- Sözlerde rakam, `′`, `&`, Latin dışı harf: çökmez, kelime yine zaman alır (Görev 1, 2).
- Boş söz dosyası veya sesi olmayan dosya: anlaşılır hata, yarım video kalmaz (Görev 1, 5).
- Çok uzun kelime veya dikey biçim: yazı kenardan taşmaz (Görev 4).
- İptal veya ffmpeg hatası: yarım dosya silinir, süreçler kapanır (Görev 5).

## Görevler

### Görev 1: Sözler ve ses (`src/soz.rs`, `src/ses.rs`)

Üretir: `soz::coz(&str) -> Vec<Kelime>`; `Kelime { metin, satir, geri }`; `soz::sade(&str) -> String` (yalnız a-z ve çğıöşü); `soz::buyut(&str) -> String` (i→İ, ı→I); `ses::oku(&Path, hz: u32, kanal: u16) -> Result<Vec<f32>>`; `ses::vuruslar(&[f32], hz: u32) -> Vec<(f32, f32)>` (an, güç 0-1).

- [ ] Testler: parantez içi `geri`; `buyut("ilık") == "İLIK"`; `sade("Pkk′ye") == "pkkye"`; `sade("3")` okunuş `"üç"`; boş metin boş liste; 0,5 sn aralıklı tıklar 0,03 sn içinde bulunur.
- [ ] Çalıştır, düştüğünü gör, yaz, geçtiğini gör.

### Görev 2: Zamanlama (`src/hizala.rs`, `src/ayir.rs`, `src/sagla.rs`, `src/modeller.rs`, `src/proje.rs`)

Üretir: `Zamanli { metin, satir, geri, bas: f32, son: f32, guven: f32, kuskulu: bool }`; `hizala::yerlestir(olasilik: &[[f32; 38]], kelimeler: &[String]) -> Vec<(usize, usize, f32)>`; `sagla::duzelt(&mut [Zamanli], &[(String, f32)], &[[f32; 38]])`; `proje::zamanla(sarki, sozler, &dyn Fn(Adim, f32), &AtomicBool) -> Result<Sonuc>`.

- [ ] Testler: yapay olasılıkta üç kelime doğru kareye oturur; araya giren yabancı ses kaydırmaz; harfsiz kelime komşusundan zaman alır; 1 sn'den fazla ayrılan kelime ya düzelir ya `kuskulu` olur; zamanlar hiç geri gitmez.
- [ ] Zeytin Dalı ile ölç: Whisper'a göre ortanca fark en çok 0,15 sn.

### Görev 3: 3B yazı ve çizim motoru (`src/cizim/yazi.rs`, `src/cizim/motor.rs`, `src/cizim/golge.wgsl`)

Üretir: `Yazi::harfler(&self, metin) -> Vec<Harf>` (gövdeli üçgen ağı, yer, en, boy); `Motor::yeni(en, boy) -> Result<Motor>`; `Motor::ciz(&mut self, &[Kare]) -> Result<&[u8]>` (alt kareler ortalanır: hareket bulanıklığı).

- [ ] Testler: "İĞŞ" bütün harfleri çizilir; gövde kapalıdır; boş sahne arka plan rengindedir; aynı girdi aynı kareyi verir.

### Görev 4: Gösteriler (`src/sahne/*.rs`)

Üretir: `sahne::kur(&[Zamanli], &[(f32, f32)], sure, Bicim, tohum, &Baslik) -> Kurgu`; `Kurgu::kare(&self, t: f32) -> Kare`.

- [ ] Testler: bütün kelimeler tam bir kez yer alır; kelime `bas` anından önce görünmez, `bas + 0,25` sn'de güvenli alanda ve okunur; yatay ve dikeyde taşma yok; aynı tohum aynı kurgu, ayrı tohum ayrı kurgu; 3 sn'den uzun boşlukta sahne boş kalmaz; aynı nakarat aynı gösteriyi alır.
- [ ] Göz denetimi: Zeytin Dalı'ndan kare tablosu.

### Görev 5: Kayıt (`src/kayit.rs`)

Üretir: `kayit::kaydet(&Kurgu, sarki, Kalite, hedef, ilerleme, iptal) -> Result<PathBuf>`.

- [ ] Testler: 2 sn'lik kayıt istenen boyut, 60 kare ve sesle çıkar; iptalde dosya kalmaz; aynı ad ikinci kez `(2)` olur.
- [ ] 4K 60 hızını ölç.

### Görev 6: Arayüz (`src/uygulama.rs`, `src/pencere.rs`, `src/onizle.rs`, `src/dil.rs`, `kur.sh`, `kaldir.sh`)

- [ ] Şarkı bırakma, söz yapıştırma, biçim ve kalite, "Videoyu yap", ilerleme, iptal, önizleme, Karıştır, klasörü aç.
- [ ] Ekran görüntüsüyle denetle; Zeytin Dalı ile baştan sona dene.

## Kararlar

- Zamanlama ile video bitince tek bağımsız inceleme yapılır, görev başına yapılmaz.
- Commit adımları yok: kullanıcı istemeden commit atılmaz.
- Whisper için ayrı derleme yapılmaz; Yaver için derlenen `whisper-cli` kopyalanır. Yoksa sağlama atlanır ve düşük güvenli kelimeler işaretlenir.
- 2026-12-28: kullanıcı 3B giriş ve çarpışma istedi, işi bana bıraktı. Skia yerine wgpu ve rapier3d. Yanlışsa bedeli: yalnız `src/cizim` yeniden yazılır.
- 2026-12-28: kullanıcı kelimelerin dev boyda girip uzaklaşmasını ve bütün sahnenin cam gibi kırılmasını istedi. `Giris::Uzaklas` ve `Cikis::Cam` eklendi. Cam, nakarata girerken ve "kır, parça" gibi sözlerde çıkar; 9 saniyede en çok bir kez.
- Ayrı bir canlı önizleme yok: "Karıştır" zamanlamayı yeniden hesaplamadan videoyu baştan çizer. Yanlışsa bedeli: beğenilmeyen sahne düzeni ancak video bitince görülür.
- 4K'da hareket izi 5, 1080p'de 8 ara kareyle çizilir. Yanlışsa bedeli: çok hızlı harflerde izin katmanları seçilir.
- 2026-12-28 bağımsız inceleme: 6 önemli ve 7 küçük bulgu testle düzeltildi. Ertelenen küçükler: Kiril, Arap, Çin gibi yazı tipinde olmayan harfler görünmez; ayırma modeli iş bitene dek bellekte kalır; `~/.cache/tellal` budanmaz (şarkı başına yaklaşık 34 MB) ve `kaldir.sh` ondan söz etmez.
- Logo: kullanıcı davullu ilk taslağı sıradan buldu. Fesli, bıyıklı, bağıran tellal yüzü; dişleri ses çubukları, bıyık ve ağız T harfi.
