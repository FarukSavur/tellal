<div align="center">

<img src="simge/io.tellal.Tellal.svg" width="112" alt="Tellal ikonu">

# Tellal

**Şarkıdan ve sözlerinden 3B sözlü video yapar.**

Şarkıyı bırak, sözleri yapıştır, *Videoyu yap*'a bas. Rust, GTK4 ve wgpu ile yazıldı.

[English](README.md) | Türkçe

<img src="docs/sahneler.jpg" width="860" alt="Tellal videosundan altı sahne: yanan kelimeler, kameranın yanından geçen bir kelime, dizilen bloklar ve cam gibi kırılan sahne">

</div>

## Ne yapar

- **Sözlerin yerini kendi bulur.** Sesi müzikten ayırır, her kelimenin söylendiği anı arar, sonucu ikinci bir modelle sınar. Her şey bilgisayarında çalışır.
- **3B sahneler.** Kelimeler dev boyda girip uzaklaşır, birbirine çarpar, düşer, halkada döner, tünelden geçer. Harfler gerçek fizikle dağılır, sahne cam gibi kırılır.
- **Söze göre etki.** "Ateş" kıvılcım saçar, "bomba" ekranı sarsar, "dön" kamerayı döndürür.
- **Nakaratı tanır.** Aynı nakarat aynı sahneyle, her seferinde biraz daha güçlü gelir.
- **Yatay veya dikey, 4K veya 1080p**, saniyede 60 kare.
- **Karıştır:** aynı şarkıyı başka sahneler ve renklerle yeniden yapar.

Videolar `Videolar/Tellal` klasörüne kaydedilir.

<img src="docs/ekran.png" width="640" alt="Tellal penceresi: solda sözler, sağda şarkı, biçim ve kalite">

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

MIT. Yazı tipleri (Bebas Neue, Anton) SIL Open Font License ile dağıtılır; metinleri `yazi/` klasöründedir.
