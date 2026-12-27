# StackKey

Drop + Stack Overflow **The Key** klavyesinin üç tuşuna istediğin görevi ata.
Windows ve macOS için, Rust ile yazıldı. [English](README.md)

Bir tuşa basınca sırayla birden çok adım çalışabilir: kısayola basmak, metin yazmak,
uygulama, dosya ya da web sitesi açmak, bir programı parametreyle çalıştırmak, medya
tuşuna basmak ve beklemek.

## Kurulum

Sistemine uygun dosyayı [Releases](../../releases) sayfasından indir. Kurulum dosyaları
ücretli bir sertifikayla imzalanmadığı için iki sistem de ilk seferde uyarır.

- **Windows 10 ve 11**: `StackKey_…_x64-setup.exe` dosyasını çalıştır. SmartScreen
  "Windows kişisel bilgisayarınızı korudu" derse **Ek bilgi**, sonra **Yine de çalıştır** de.
- **macOS 13 ve sonrası** (Apple silicon ve Intel): `StackKey_…_universal.dmg` dosyasını aç,
  StackKey'i Uygulamalar'a sürükle. İlk açılış engellenir. Sistem Ayarları > Gizlilik ve
  Güvenlik bölümünde aşağı in ve **Yine de Aç** de.

Kendin derlemek istersen: [README.md](README.md#building).

## Başlarken

1. Uygulamayı yukarıdaki gibi kur.
2. Aç ve sağ üstteki klavye durumuna tıkla. Oradaki adımlarla klavyeye bir kez küçük bir
   yazılım yükle. Klavye fabrikadan Ctrl, C ve V gönderir; bilgisayar bunları asıl
   klavyenden ayırt edemez.
3. Bir tuşa tıkla, görevini düzenle, kaydet.

Pencereyi kapatınca uygulama tepside çalışmaya devam eder.

macOS'ta kısayol ve metin adımları için Sistem Ayarları > Gizlilik ve Güvenlik >
Erişilebilirlik bölümünden izin gerekir.

## Lisans

[GPL-3.0-or-later](LICENSE): StackKey'i kullanabilir, değiştirebilir ve paylaşabilirsin;
dağıttığın sürümlerin de aynı koşullarla açık kaynak kalması gerekir. QMK tabanlı
[`firmware`](firmware) klasörü GPL-2.0-or-later lisanslıdır. Anahtar ve tuş kapağı modelleri MIT lisanslı iki
projeden alındı; kaynakları [`ui/src/assets`](ui/src/assets/README.md) içinde.

Bu resmi olmayan bir projedir; Stack Overflow veya Drop ile bağı yoktur. Adlar ve
logolar sahiplerine aittir, yalnızca ürünü göstermek için kullanılır.
