# Tellal tasarımı

Tarih: 2026-12-28. Durum: onaylandı (2026-12-28).

## Amaç

Faruk bir şarkının mp3'ünü ve sözlerini verir, Tellal sözlerin müzikle aynı anda canlandığı bir video çıkarır. Kendi eğlencesi için kullanacak. Örnek alınan tarz `ornek-videolar/` klasöründeki üç videodur.

## Hedefler

- Kelimeler söylendiği anda ekrana gelir. Bunu Tellal kendisi bulur; elle düzeltme son çaredir.
- Videolar `~/Videolar/Tellal/` klasörüne kaydedilir. Var olan dosyanın üstüne yazılmaz.
- Aynı şarkıdan tek düğmeyle farklı görünümde yeni video çıkar.

## Hedef olmayanlar

- Şarkı sözünü internetten bulmak, videoyu bir yere yüklemek.
- Farika'da yayımlamak. İstenirse sonra ayrıca yapılır.

## Kaçınılacak sonuç

Kelimelerin geç kaldığı veya her satırı aynı hareketle gelen, şablon gibi duran bir video.

## Yaklaşımlar

| Konu | Seçilen | Elenen ve nedeni |
|---|---|---|
| Zamanlama | Verilen sözleri vokale hizalamak, Whisper ile sağlamak | Yalnızca Whisper: denemede sözleri yanlış duydu ve ilk nakaratı kaçırdı |
| Çizim | Rust içinde wgpu: gerçek 3B yazı, ışık, gölge | three.js ve gizli Chrome: Chrome'a bağımlı, 4K 60 kare kayıt yavaş. Skia: gerçek 3B yok |
| Çarpışma | rapier3d fizik motoru, önceden hesaplanır | Elle yazılmış hareket: çarpışma inandırıcı durmaz |
| Arayüz | GTK4 ve libadwaita | Diğer uygulamalarla aynı olması için |

Rust, Faruk'un kararıdır. Diğer teknik seçimler bana bırakıldı.

## Denemede ölçülen (Zeytin Dalı, 319 kelime)

- Videoda kelimenin belirdiği ana göre, iki hızlı bölümdeki 35 kelimede ortanca fark 0,20 sn. Ölçüm saniyede 5 kareyle yapıldı, kendisi 0,2 sn'ye kadar kayabilir.
- Whisper ile eşleşen 228 kelimede ortanca fark 0,12 sn. 8 kelimede 1 sn'den, 2 kelimede 2 sn'den fazla. Bunların 7'si son nakaratlarda.
- Eşleşmeyen 91 kelime için ikinci tanık yok. 73 kelimede model güveni 0,3'ün altında.
- Bilgisayar doluyken ayırma 3 dk 37 sn, hizalama 40 sn, Whisper 1 dk 56 sn sürdü.
- Bu sayılar tek şarkıdan geliyor. Adam Olmaz ve Alfabe denenmedi.

## Akış

1. **Ayırma.** `stem-splitter-core` (htdemucs) şarkıyı vokal, davul, bas ve diğer olarak ayırır.
2. **Hizalama.** Parseh Türkçe modeli (CTC) sözleri vokale oturtur. Kelimeler arasında serbest durum vardır; sözlerde olmayan bağırışlar hizalamayı kaydırmaz.
3. **Sağlama.** Whisper vokali ayrıca dinler. İki sonuç 0,5 sn'den fazla ayrılırsa ya da güven düşükse o aralık, iki yanındaki güvenilir kelimeler sabit tutularak yeniden hizalanır.
4. **İşaretleme.** İkinci turdan sonra hâlâ kuşkulu kelimeler düzeltme ekranında işaretlenir. Video yine de çıkarılabilir.
5. **Sahneleme.** Sözler gruplara bölünür, her gruba bir gösteri seçilir. Davul vuruşları sarsıntı ve parlamaları tetikler.
6. **Kayıt.** Kareler ekran kartında çizilip ffmpeg'e verilir, saniyede 60 kare, özgün ses. 4K için HEVC (`hevc_nvenc`), 1080p için H.264 (`h264_nvenc`); ekran kartı yoksa işlemci kodlayıcısı.

1-3 arası sonuçlar şarkının ses özetiyle saklanır. Aynı şarkı ikinci kez beklemez.

## Tarzlar

- **Blok** (Adam Olmaz, Zeytin Dalı): kalın dar harfler, blok blok dizilen kelimeler, yan duran satırlar, renkli vurgular, düz renk veya karartılmış görüntü üstünde.
  Blok tarzının sahneleri 3B gösterilerden oluşur:
  - **Blok:** eşit genişlikte satırlar; eski blok 90 derece dönüp yana yaslanır.
  - **Uzaklaşma:** kelime kameranın dibinden dev boyda girer, küçülerek yerine oturur.
  - **Çarpışma:** kelimeler iki yandan gelip çarpışır, önceki kelimeyi savurur; harfler gerçek fizikle dağılır.
  - **Yıkılış:** harfler gövdeli bloklar olarak yukarıdan düşer, yığılır.
  - **Tünel:** kelimeler derinlikten kameranın içinden geçer.
  - **Halka:** satır, dönen bir halkaya sarılır.
  - **Dev:** tek kelime ekranı kaplar, ışık üstünde gezer.
- **Nakarat:** tekrarlanan satırlar tanınır ve her seferinde aynı gösteriyle, giderek güçlenerek gelir.
- **Anlam:** bazı sözler kendi etkisini getirir: ateş kıvılcım, düşmek düşüş, dönmek dönüş, bölünmek yarılma, patlamak patlama.
- **Duvar** (Alfabe): siyah üstüne beyaz, büyük bir söz duvarı. Kamera söylenen kelimeye kayar, döner, yaklaşır.

Parantez içindeki sözler geri vokal sayılır, küçük ve soluk çizilir. Her video bir tohum sayısıyla üretilir; "Karıştır" düğmesi tohumu değiştirir.

Geçişler: harfler yere yığılır, dışarı saçılır ya da yandan süpürülür. Nakarata girerken ve "kır, parça" gibi sözlerde **bütün sahne cam gibi kırılır**; yeni sahne parçaların arkasından çıkar. Cam, etkisi azalmasın diye 9 saniyede en çok bir kez kırılır.

### Sözsüz bölümler, gösterge ve görsel çeşidi (0.3.0)

- İki saniyeden uzun sözsüz bölüm yaklaşık 5,5 saniyelik sahnelere bölünür; kesimler yakındaki güçlü vuruşa oturur. Havalar: Girdap, Kapılar, Dalga, Plak ve yeterli fotoğraf varsa Galeri. Şekiller davulla değil şarkının bütün sesiyle oynar, çünkü girişte davul çoğu zaman yoktur.
- Söze geçmeden önceki son sahne gerilir: kamera yaklaşır, bir an kararır, ilk söz ışıkla girer.
- Çıkış en az 6,1 saniyeyse son sahne Mozaik olur: şarkının sözleri şarkının adını örer.
- Gösterge saniyedeki heceyi verir (Türkçede hece sayısı ünlü sayısıdır). Ölçü 0,85 saniye geriye, 0,35 saniye ileriye bakan yumuşak bir penceredir. Üst üste yığılmış heceler söylenebilir aralığa yayılır ki yanlış zamanlanan kelimeler rekor kırmasın. Geri vokal sayılmaz.
- Yinelenen kelime ve nakarat her gelişinde başka görsel alır. Görsel yanda ya da sözlerin arkasında, dev ve soluk durur.
- Pixabay dakikada 100 aramaya izin verir; uygulama 90'da bekler.

## Biçim ve kalite

Video yapılırken seçilir, son seçim hatırlanır.

| | Yatay | Dikey |
|---|---|---|
| 4K 60 kare (varsayılan) | 3840x2160 | 2160x3840 |
| 1080p 60 kare (hızlı) | 1920x1080 | 1080x1920 |

- Dikey video yatayın kırpılmışı değildir. Sahneleme her biçim için ayrı yapılır: dikeyde satırlar kısa, kelimeler büyük, bloklar üst üste. Uygulamaların düğme koyduğu alt ve üst kenarlara söz konmaz.
- Söz zamanları ortaktır; ikinci biçim için ayırma ve hizalama yinelenmez.
- Hareketler kare sayısına değil saniyeye bağlıdır.
- Ölçüm (RTX 3050 Ti, bilgisayarda başka iş varken): 4K'da saniyede 79 kare HEVC, 1080p'de 240 kare H.264. Bu yalnızca kodlamadır, çizim süresi ölçülmedi.

## Arayüz

- **Başlangıç:** mp3'ü bırak, sözleri yapıştır veya txt seç, tarz, biçim (yatay veya dikey) ve kalite seç, "Videoyu yap". İş adımı ve ilerleme görünür, iptal edilebilir.
- **Önizleme:** videoyla aynı çizim kodu, düşük çözünürlükte, sesle birlikte.
- **Düzeltme:** vokal dalgası ve üstünde kelimeler. Kelime sürüklenir veya şarkı çalarken boşluk tuşuyla vurulur. "Sıradaki kuşkulu" düğmesi yalnızca işaretlileri gezdirir.

## Bölüm seçimi

- Bölüm ses dalgasındaki iki tutamaçla seçilir; en kısası 3 sn'dir. Zamanlar projede bölümün başına göre tutulur.
- Üç hizalama yarışır: bütün şarkının hizalamasından kesilen, verilen sözlerin tamamını bölüme sığdıran ve sözlerin içinden yalnız duyulan parçayı seçen. Kelimelerin güveni en yüksek olan kazanır.
- Kesim bir satırı ortasından bölerse uygulama satır sınırını önerir, kendiliğinden değiştirmez.
- En iyi bölüm önerisi müziğin yinelenen ve en güçlü yerini arar.
- Her video ayrı bir süreçte yapılır; sıradaki işler birbirini beklerken pencere kullanılabilir.

## Pixabay

İsteğe bağlı fotoğraf ve bulanık arka plan videosu. Anahtar uygulamanın ayarlarına girilir ve sistem anahtarlığında durur. Yalnızca aranan kelimeler Pixabay'e gider. Çizim, oyuncak ve konusu başka olan görseller etiketlerinden elenir. Anahtar yoksa ya da ağ yavaşsa nesneler hazır siluetlerle gelir.

Aranacak kelimeleri uygulama seçer: Claude anahtarı varsa sözlerin tamamı Claude'a gönderilir ve seçim anlama göre yapılır, yoksa `src/sozluk.rs` içindeki liste kullanılır. Aynı sözler bir kez sorulur.

## Kısıtlar

- Ekran kartı 4 GB: modeller aynı anda değil sırayla yüklenir. Ekran kartı kullanılamazsa işlemciyle çalışır.
- `stem-splitter-core` 1.2.0 `ort` paketinin tam olarak rc.11 sürümünü ister. İkinci bir `ort` sürümü aynı uygulamada kullanılamaz; hizalama da rc.11 ile yazılır.
- Modeller ilk açılışta iner (ayırma 210 MB, hizalama 356 MB) ve sha256 ile denetlenir. Yaver'in Whisper modeli varsa o kullanılır.
- Parseh modeli CC BY 4.0: kaynak, Hakkında ekranında belirtilir.
- Örnek videolar, şarkılar ve sözler git'e girmez.

## Aşamalar

1. mp3 ve sözlerden Blok tarzında, yatay veya dikey, 4K'ya kadar video. Zamanlamanın dört adımı, önizleme.
2. Düzeltme ekranı ve Duvar tarzı (0.4.0'da bitti; önizleme, iş sırası ve bölüm seçimi de onunla geldi).
3. Nesneler, Pixabay görselleri ve arka plan videoları (0.2.0'da bitti).

## Kabul ölçüsü

- Zeytin Dalı'nda Whisper ile eşleşen kelimelerde ortanca fark 0,15 sn'yi geçmez; 1 sn'den fazla ayrılan her kelime ya düzelmiştir ya işaretlidir.
- Adam Olmaz ve Alfabe, sözleri verildiğinde aynı ölçüyle denenir.
- Videonun sesi ile görüntüsü şarkının sonunda da kaymaz.
- Son sözü Faruk söyler: videoyu izleyip beğenir.

## Yapana bırakılan

Yazı tipleri (açık lisanslı ve Türkçe harfleri tam), renk takımları, hareketlerin ayrıntısı, modül düzeni.
