# Lumo

[English](README.md) · **Türkçe**

Lumo, iki iş yapan küçük bir Windows sistem tepsisi uygulamasıdır:

- **Parlaklık** — harici monitörünüzün gerçek (arka ışık) parlaklığını, monitörün kendi
  menüsüyle uğraşmadan masaüstünden değiştirir.
- **Gece modu** — akşamları ekran renklerini sıcaklaştırır; elle ya da belirlediğiniz
  saatlerde otomatik.

Sistem tepsisinde durur, bir saniyede açılır, yönetici izni istemez ve neredeyse hiç kaynak
kullanmaz. Arayüz Türkçe ve İngilizce kullanılabilir.

![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6) ![Lisans: MIT](https://img.shields.io/badge/lisans-MIT-green)

## İndirme ve kurulum

1. [Son sürüm](https://github.com/0bera1/lumo/releases/latest) sayfasını açın.
2. **Assets** altından **`Lumo_<sürüm>_x64-setup.exe`** dosyasını indirin.
3. Dosyayı çalıştırın. Kurulum dosyası henüz dijital olarak imzalı olmadığından Windows
   SmartScreen *"Windows bilgisayarınızı korudu"* diyebilir — **Ek bilgi → Yine de çalıştır**'a
   tıklayın.
4. Lumo açılır ve sağ alttaki sistem tepsisinde görünür (gerekirse **^** okunun altında).

Gereksinimler: Windows 10 veya 11 (64 bit). WebView2 Windows 11'de zaten vardır; Windows
10'da eksikse kurulum sırasında otomatik yüklenir. Kurulum sihirbazı Windows dilinize göre
Türkçe ya da İngilizce açılır.

**Zaten yüklü mü?** `setup.exe`'yi yeniden çalıştırırsanız yüklü Lumo'yu algılar ve
**güncelleme** (eski sürüm yüklüyse), **onarma / yeniden kurma** (aynı sürüm) ya da
**kaldırma** seçeneklerini sunar. *Yüklü uygulamalar*'da ikinci bir kayıt oluşturmaz.

**Güncellemeler:** Lumo açılışta ve birkaç saatte bir GitHub'da yeni sürüm olup olmadığına
bakar. Varsa panelde *Yeni sürüm hazır — Güncelle* görünür; tek tıkla indirir, kurar ve
yeniden açılır. Güncellemeler imzalıdır; yalnızca resmi derlemeler kurulur.

Kaldırmak için: *Ayarlar → Uygulamalar → Yüklü uygulamalar → Lumo*.

> 0.1.2'ye kadarki sürümler `.msi` olarak da yayınlandı. Hem `.msi` hem `setup.exe` ile
> kurduysanız *Yüklü uygulamalar*'da iki *Lumo* görünür: ikisini de kaldırıp son
> `setup.exe` ile bir kez kurun.

## Kullanım

| İşlem | Ne yapar |
| --- | --- |
| Tepsi simgesine **sol tık** | Paneli açar (başka yere tıklayınca kapanır) |
| Tepsi simgesine **sağ tık** | Gece modu aç/kapat · Başlangıçta çalıştır · Çıkış |
| `Ctrl+Alt+Yukarı` / `Ctrl+Alt+Aşağı` | Parlaklık +10 / −10 |
| `Ctrl+Alt+N` | Gece modu aç / kapat |

Panelde:

- **Parlaklık** — kaydırıcıyı sürükleyin; monitör anında değişir.
- **Gece modu** ve **Sıcaklık** — açın ve ne kadar sıcak olacağını seçin (düşük K = daha sıcak).
- **Otomatik gece modu** — gece modunu iki saat arasında açıp kapatır (varsayılan
  22:00–07:00). Elle değiştirirseniz bir sonraki başlangıç/bitiş saatine kadar sizin
  seçiminiz geçerli olur.
- **Dil** — sağ üst köşede Türkçe / English. Sol üstte sürüm numarası görünür.

İpuçları:

- Windows'un kendi **Gece ışığı** da açıksa iki etki üst üste biner. Birini kullanın.
- Lumo'dan çıktığınızda ekran renkleri tam olarak eski haline döner.
- Ayarlar `%APPDATA%\com.beraekimci.lumo\settings.json` dosyasında saklanır.

## Desteklenen monitörler

**Parlaklık**, bilgisayarın monitörle görüntü kablosu üzerinden konuştuğu standart yol olan
**DDC/CI** ile çalışır. **Gece modu** renkleri bilgisayar tarafında değiştirdiği için her
ekranda çalışır.

| | Parlaklık | Gece modu |
| --- | --- | --- |
| DDC/CI destekli harici monitör (DisplayPort, HDMI, DVI, USB-C/Thunderbolt DP Alt Mode) | ✅ | ✅ |
| Dizüstü bilgisayarın kendi ekranı | ❌ (Windows / Fn tuşlarını kullanın) | ✅ |
| DisplayLink USB adaptörü, birçok dock ya da KVM switch arkasındaki monitör | ⚠️ genelde hayır — DDC/CI'ı iletmezler | ✅ |
| Televizyonlar | ⚠️ nadiren — çoğu TV DDC/CI desteklemez | ✅ |

**Test edildi:** Samsung Odyssey G40B (27", 240 Hz), NVIDIA RTX 4070 ile.

**Çalışması beklenenler:** son ~10 yılın masaüstü monitörlerinin çoğu DDC/CI destekler;
Samsung, Dell, LG, ASUS, Acer, AOC, BenQ, MSI, Gigabyte, HP, Lenovo, Philips, ViewSonic,
Huawei ve Xiaomi modelleri dahil. Ekran kartı markası fark etmez (NVIDIA, AMD, Intel).

Parlaklık değişmiyorsa:

1. Monitörün kendi menüsünde **DDC/CI** ayarının **Açık** olduğundan emin olun (bazı
   markalarda varsayılan olarak kapalıdır ya da *Sistem*, *Kurulum*, *Diğer* altında saklıdır).
2. Parlaklığı kilitleyen modları kapatın: *Eco*, *Dinamik kontrast*, *HDR* ya da otomatik
   parlaklık sensörü gibi.
3. Monitörü adaptör ya da dock yerine doğrudan DisplayPort veya HDMI ile bağlayın.

Birden fazla monitörde parlaklık DDC/CI destekleyen tüm monitörlere uygulanır; gece modu
ana ekrana uygulanır.

### İzin verilen sınırdan daha sıcak tonlar

Windows, ekran renklerinin ne kadar değiştirilebileceğini sınırlar. Bu sınırın altına
inerseniz Lumo, Windows'un kabul ettiği en sıcak değerde durur ve kısa bir not gösterir.
Daha sıcak değerlere izin vermek için şu kayıt defteri değerini ekleyin (yönetici izni ve
oturumu kapatıp açmak gerekir):

```
HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM
  GdiIcmGammaRange (DWORD) = 256
```

Lumo bu ayarı hiçbir zaman kendisi değiştirmez.

---

## Geliştiriciler için

Derleme, sürüm çıkarma ve kodun nasıl çalıştığı [İngilizce README](README.md#for-developers)'de
anlatılıyor. Kısaca:

```
npm install
npm run tauri dev      # geliştirme
npm run tauri build    # kurulum dosyaları
npm version patch      # yeni sürüm (minor / major)
git push --follow-tags
```

Sürümü GitHub sitesinden de çıkarabilirsiniz: **Releases → Draft a new release** → `v0.2.0`
gibi yeni bir etiket oluşturun → **Publish release**. Actions o etiketi derler (sürüm
numarasını etiketten alır) ve kurulum dosyalarını release'inize ekler. Notları boş
bırakırsanız İngilizce/Türkçe notlar otomatik yazılır.

Sürüm notları commit'lerden otomatik oluşur. Commit başlığı İngilizce yazılır; Türkçe
karşılığı için commit açıklamasına bir `TR:` satırı ekleyin:

```
Add brightness presets

TR: Parlaklık ön ayarları eklendi
```

## Lisans

MIT — bkz. [LICENSE](LICENSE).
