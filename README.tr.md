<div align="center">

<img src="simge/io.tellal.Tellal.svg" width="112" alt="Tellal ikonu">

# Tellal

**Şarkıdan ve sözlerinden 3B sözlü video yapar.**

Şarkıyı bırak, sözleri yapıştır, *Videoyu yap*'a bas. Rust, GTK4 ve wgpu ile yazıldı.

[English](README.md) | Türkçe

<img src="docs/sahneler.jpg" width="860" alt="Tellal videolarından dokuz sahne: yanan kelimeler, neon harfler, söz duvarı, gazete başlığı, ayna zemin ve cam gibi kırılan sahne">

</div>

## Ne yapar

- **Sözlerin yerini kendi bulur.** Sesi müzikten ayırır, her kelimenin söylendiği anı arar, sonucu ikinci bir modelle sınar. Bu iş bilgisayarında yapılır.
- **Şarkının tamamı ya da bir bölümü.** Bölümü ses dalgasında seç ya da en iyi 15, 30, 60 saniyeyi Tellal önersin. Sözlerin tamamını da bir kısmını da yapıştırabilirsin: Tellal sesi dinler, yalnız orada söylenen satırları kullanır, sözlerde eksik kalan kelimeyi duyduğu gibi ekler.
- **İki tarz.** *Karışık* tarzda sahne, renk ve düzen durmadan değişir. *Söz duvarı* sözleri değişik yazı tipleriyle koyu, büyük bir duvara dizer; kamera sözden söze uçar.
- **3B sahneler.** Kelimeler dev boyda girip uzaklaşır, birbirine çarpar, düşer, halkada döner, tünelden geçer. Harfler gerçek fizikle dağılır, sahne cam gibi kırılır.
- **Söze göre etki.** "Ateş" kıvılcım saçar, "bomba" ekranı sarsar, "dön" kamerayı döndürür.
- **Önemli kelimelere nesne.** Sözlerin yanında polis arabası, telefon, uçak ya da yağan para belirir. Polis, ambulans ve itfaiye sözlerinde kırmızı mavi siren ışığı yanar.
- **Balon, telefon, tabela ve gazete.** Bazı satırlar konuşma balonunda, telefon ekranında, sallanan tabelada ya da gazete başlığında yazar.
- **Başka görünüşler.** Neon harfler, ayna zemin, harflerin içinde oynayan video, toza dönen sözler, güçlü vuruşlarda bozulan görüntü.
- **Nakaratı tanır.** Aynı nakarat aynı gösteriyle, her seferinde biraz daha güçlü ve başka bir görselle gelir.
- **Sözsüz bölümler de canlı.** Giriş, ara ve çıkış birkaç sahneye bölünür: harf girdabı, müzikle dalgalanan kutular, iç içe kapılar, plak. Söz yaklaşırken sahne gerilir.
- **Girişte ad.** Sanatçı ve şarkı adı hareketle gelir, dört beş saniye sonra gider. Dört giriş vardır: vuruşla açılış, sokak duvarı, fragman ve kaset. Söz hemen başlarsa ad köşede belirir.
- **Üç çıkış.** Şarkının bütün sözleri adını örer, video geri sarılır ya da son bir darbeyle kapanır.
- **Hesap imzası.** Ayarlar'a bir kez girilen kullanıcı adı ve baş harfler her videoya konur, sonda logo olarak belirir.
- **Rap için.** Kafiyeli heceler aynı renkte parlar. En vurucu satır karanlıkta tek başına patlar. Sözlerde `Ad:` satırları varsa her sesin kendi rengi ve tarafı olur.
- **Şarkıya göre renk.** Renkler kapak resminden, kapak yoksa şarkının havasından gelir.
- **Görselsiz video.** "Görsel ekle" kapatılırsa videoda yalnız sözler, sahneler ve efektler olur; sözler hiçbir yere gönderilmez.
- **Okuma hızı göstergesi (isteğe bağlı).** Köşedeki kadran saniyede söylenen heceyi, toplam heceyi ve rekoru gösterir.
- **Önizleme ve karıştırma.** Hızlı, düşük kaliteli önizleme sonucu önceden gösterir; Karıştır başka sahne ve renkler dener, kilitlediğin sahneler aynı kalır.
- **Düzeltme.** Kelimeyi ses dalgasında sürükleyip zamanını düzelt; yeri kesin olmayanlar işaretlidir. Her kelimenin görselini değiştir, kaldır ya da ara.
- **Paylaşım paketi.** Tek düğme dikey videoyu, kapak resmini, açıklamayı ve etiketleri bir klasörde toplar.
- **Yatay, dikey ya da ikisi birden, 4K veya 1080p**, saniyede 60 kare. Şarkılar sırada bekleyebilir.

### İsteğe bağlı anahtarlar

İki anahtar da Ayarlar'dan girilir ve masaüstünün anahtarlığında saklanır. Anahtar yoksa Tellal kendi kelime listesini ve hazır siluetlerini kullanır.

- **[Pixabay](https://pixabay.com/api/docs/):** arka planı kesilmiş gerçek fotoğraflar ve bulanık arka plan videoları. Yalnız aranan kelimeler gönderilir.
- **Claude ([Anthropic API](https://platform.claude.com/)):** sözleri okur, hangi kelimede hangi görselin geleceğini ve en vurucu satırı seçer. Sözlerin tamamı Anthropic'e gönderilir ve 30 gün saklanabilir; kullanım hesabından ücretlenir.

Videolar `Videolar/Tellal` klasörüne kaydedilir.

<img src="docs/ekran.png" width="640" alt="Tellal penceresi: solda sözler ve ses dalgası, sağda şarkı, biçim, tarz ve kalite">

## Gerekenler

| | |
|---|---|
| Kitaplıklar | GTK 4.14 veya yenisi, libadwaita 1.5 veya yenisi |
| Araçlar | `ffmpeg` |
| Ekran kartı | Vulkan. NVIDIA kartta video kart üzerinde kodlanır, ötekilerde işlemciyle |
| Bellek | Ses ayrılırken yaklaşık 5 GB boş bellek |
| Derleme araçları | Rust 1.95 veya yenisi, C derleyicisi |

İlk videoda dinleme modelleri indirilir. Hizalama modeli Türkçe içindir.

`~/.local/share/tellal/araclar/whisper-cli` ve bir Whisper modeli varsa bulunan yerler onunla da sınanır; yoksa bu adım atlanır.

## Kurulum

[Farika](https://github.com/FarukSavur/farika) ile tek tıkla kur ya da kaynaktan derle:

```bash
./kur.sh
```

Kaldırmak için `./kaldir.sh`. Videoların silinmez.

## Lisans

MIT. Yazı tipleri (Bebas Neue, Anton, Abril Fatface, Caveat Brush, Courier Prime, Lobster) SIL Open Font License ile dağıtılır; metinleri `yazi/` klasöründedir. Siluetler [game-icons.net](https://game-icons.net) derlemesinden, CC BY 3.0 ile alınmıştır; yazarları [`nesne/KAYNAK.txt`](nesne/KAYNAK.txt) dosyasındadır. Fotoğraflar ve videolar [Pixabay](https://pixabay.com)'dendir.
