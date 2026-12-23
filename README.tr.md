<p align="center"><img src="docs/media/hero-tr.png" alt="Nosedive. Söyle. Gör. Onayla." width="100%"></p>

<p align="center">
  <a href="https://github.com/emircesur/Nosedive/releases"><img src="https://img.shields.io/github/v/release/emircesur/Nosedive?style=flat-square&color=077652&label=s%C3%BCr%C3%BCm" alt="Son sürüm"></a>
  <a href="https://github.com/emircesur/Nosedive/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/emircesur/Nosedive/ci.yml?branch=main&style=flat-square&label=derleme" alt="Derleme durumu"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MIT-077652?style=flat-square" alt="MIT lisansı"></a>
  <img src="https://img.shields.io/badge/Rust-Tauri%202-073b2b?style=flat-square" alt="Rust ve Tauri 2">
</p>

<p align="center"><a href="README.md">English</a> · <b>Türkçe</b></p>

<p align="center">
  <a href="https://github.com/emircesur/Nosedive/releases"><b>Windows için indir</b></a> ·
  <a href="#hızlı-başlangıç">Hızlı başlangıç</a> ·
  <a href="docs/windows-control.md">Windows kontrolü</a> ·
  <a href="docs/safety.md">Güvenlik</a>
</p>

Nosedive, Rust ile yazılmış açık kaynak bir masaüstü yardımcısı. Görevi Türkçe veya İngilizce yaz ya da söyle. Kullanacağı düğmeyi veya alanı ekranda işaretler, sen o adıma izin verince yapar.

> [!WARNING]
> **Nosedive gerçek düğmelere basabilir ve gerçek metinleri değiştirebilir. Kullanım riski sana aittir.** Yazılım garantisiz sunulur, onayladığın işlemlerden sen sorumlusun. Kullanarak [risk ve sorumluluk bildirimini](DISCLAIMER.md) kabul edersin.

## Bir dive nasıl görünür

<p align="center"><img src="docs/media/dive-windows.gif" alt="İki test penceresinde, her işlemden önce onay isteyen bir görev" width="820"></p>

Tek görev, iki pencere, her işlemden önce onay. Bu, deneme formlarıyla yapılan bir Windows testinin yavaşlatılmış kaydı. Onayları test kodu verdi. [MP4 olarak izle](docs/media/dive-windows.mp4).

```text
bas Başlat > doğrula Continue | yaz Elif > bas Kaydet > doğrula Continue
```

`>` adımları ayırır, `|` sonraki pencereye geçer, sondaki `doğrula` görünür bir düğme arar.

## Pencereyle konuş

<p align="center"><img src="docs/media/live-tr.png" alt="Canlı mod geri sayarken, onay isterken ve araştırma sorusunu yanıtlarken" width="820"></p>

**Canlı** bölümünü aç, bütün bilgisayarda ya da tek pencerede başlat, sonra konuş ya da yaz: "aşağı in", "Ara'ya bas", "Elif yaz", "burada masa lambası ara", "araştır: güneş paneli". Kaydırma hemen olur. Basma ve yazma bir saniye bekler, o sırada "dur" diyebilirsin. **Hızlı** seçersen hiç beklemez. Gönderme önce sorar. Bunları genel olarak veya uygulama başına değiştirebilirsin. **Silme ve ödeme her zaman sorar.**

Üstteki şerit küçük kalır ve içine her an yazabilirsin. Yanıtlar sayfanın boş bir köşesindeki kartta görünür.

<p align="center"><img src="docs/media/card-tr.png" alt="Küçük şeride yazılmış bir soru ve listenin yanında kartta duran yanıt" width="820"></p>

"Başlığı kalın yap ve kaydet" gibi bütün bir işi de verebilirsin. O çalışırken konuşarak düzeltirsin. Görevler bağladığın modeli kullanır: ChatGPT, Claude, Gemini, DeepSeek, MiMo ya da Ollama ile yerel bir model. Görüntü alabilen modeller pencereyi de görür. Böylece birçok düzenleme programındaki gibi adı okunamayan düğmelere de tıklayıp sürükleyebilir. [Neyi görür](docs/windows-control.md#looking-at-the-screen).

<p align="center"><img src="docs/media/pointer-tr.png" alt="Yeşil imlecin bütün durumları" width="820"></p>

Yeşil imleç her hedefe uçar ve her tıklamayı gösterir. Ne yapıldığını hep görürsün, kendi farene de karışmaz.

Onayı tıklayarak ya da sesle ver. Yerleşik Whisper ile konuş, bir kez indirmen yeter, sunucu gerekmez. Ya da kendi anahtarınla [Gemini Live](docs/windows-control.md#talk-through-gemini-live) dinleyip yanıtlasın. Hiç dokunmadan başlamak için "Hey Nose" de, kayıtlı adımları tek cümleyle çalıştır, son işlemi "geri al" ile topla, araştırma yanıtlarını not olarak sakla.

Fareyi oynattığında Nosedive bekleyen işlemi bırakır. Yan yana çalışmak istersen **Birlikte çalış** seçeneğini aç. [Bütün komutlar ve ayarlar](docs/windows-control.md#live-mode).

## Ekranın üstüne sabitle

<p align="center"><img src="docs/media/dock-tr.png" alt="Üst panel, onay ve sohbet sırasında" width="820"></p>

Görev sürerken Nosedive'ı ekranın üstüne sabitle. Oradan yaz ya da mikrofonu basılı tutup konuş. Söylediklerin, yanıt, o anki adım ve onayı aynı panelde görünür. Ses yalnızca adımları yazar. Başlatmak ve onaylamak sende kalır. Altında kalan bir şey gerekirse paneli daralt.

## Neler yapar

| | |
|---|---|
| **Sen konuşurken yapar** | Canlı mod bütün bilgisayarda ya da tek pencerede basar, yazar, kaydırır, uygulama açar ve internette araştırır. |
| **Onaylı görev çalıştırır** | En fazla altı pencere, her birinde altı işlem. Görevde her işlem ayrı onay ister. |
| **Türkçe ve İngilizce anlar** | Yerel kurallar günlük komutları model ve hesap olmadan işler. |
| **İstediğin modelle sohbet eder** | Ollama ile yerel modeller, istersen ChatGPT, Claude, Gemini, DeepSeek ve MiMo. Anahtarları [`.env` dosyasından](docs/connections.md#saved-keys) da alır. |
| **Dinler ve konuşur** | Her pencerede bas konuş tuşu, konuşarak söz kesme. İnternetsiz çalışan yerleşik Whisper veya istersen bulut sesi. |
| **Ekibi vardır** | Nose, Dash, Pip, Sage, Poppy, Echo ve kendi tasarladığın botlar. Her birinin notları ve takvimi ayrıdır. |
| **Başka araçlara bağlanır** | Örnek veriyle önizleme sunan MCP sunucusu, USB ile Android uygulaması ve küçük bir VPS işçisi. |

<p align="center"><img src="docs/media/chat-tr.png" alt="Planlayıcı Echo ile sohbet" width="820"></p>

<p align="center"><sub>Uygulama görüntülerinde örnek veri kullanıldı.</sub></p>

### Kendi botunu tasarla

<p align="center"><img src="docs/media/create-bot.png" alt="Bot tasarlama ekranı" width="640"></p>

Şeklini, rengini ve adını seç, ne yapacağını kendi sözlerinle anlat.

## Hızlı başlangıç

1. [Sürümler](https://github.com/emircesur/Nosedive/releases) sayfasından `Nosedive-Windows-x64.zip` dosyasını indir ve klasörün tamamını çıkar.
2. `nosedive-desktop.exe` dosyasını aç. WebView2 yüklü Windows x64 gerekir.
3. **Asistan** bölümünde **Kontrol**'ü aç ve boş bir belgede **Rehber**'i dene. Rehber yalnızca hedefi işaretler.

Sürüm imzasız olduğu için Windows SmartScreen uyarabilir. Önce ZIP dosyasını `.sha256` dosyasıyla karşılaştır:

```powershell
Get-FileHash .\Nosedive-Windows-x64.zip -Algorithm SHA256
```

Yeni sürüm çıkınca üst çubukta **Yeni sürüm** görünür. Tek tıkla kurulur ve uygulama yeniden açılır. Kontrolü **Ayarlar → Sürüm** bölümünden kapatabilirsin.

Sohbeti ve canlı modu buluta çıkmadan kullanmak için [Ollama](https://ollama.com)'yı başlat ve **Ayarlar → Ollama** bölümünden bir model seç. Diğer seçenekler ve ücretleri [bağlantılar](docs/connections.md) sayfasında.

## Kontrol sende

Görev her adımdan önce sorar:

```mermaid
flowchart LR
  A[Yaz veya söyle] --> B[Pencereyi seç]
  B --> C[Hedefi gör]
  C --> D{Bir kez izin?}
  D -- Evet --> E[Tekrar kontrol et, yap]
  E --> F[Pencereyi yeniden oku]
  F --> C
  D -- "Hayır veya 15 sn" --> G[Dur]
```

- **Bir onay, bir işlem.** Canlı mod dışında her işlem sorar. Onay tekrar kullanılmaz.
- **İki kez Esc**, hangi pencerede olursan ol her şeyi durdurur. Yapılmış bir tıklama geri alınamaz.
- **Şifre alanları reddedilir.** Çok adımlı görevler sil, öde ve gönder gibi düğmeleri de iki dilde atlar.
- **Varsayılan yerel.** Metin, sen bir bulut hizmeti seçmeden buluta gitmez.

[Güvenlik kurallarını](docs/safety.md) ve [veri akışını](docs/privacy.md) oku.

## Cargo ile derle

Kararlı Rust sürümü gerekir. Komut satırı çevrimdışı önizleme yapar, bilgisayarına girdi göndermez.

```sh
cargo run --release -- run "aşağı kaydır"
```

Masaüstü uygulaması için ayrıca Node 24, MSVC derleme araçları ve WebView2 gerekir. Bunları Windows'ta çalıştır:

```sh
npm ci --prefix apps/desktop
npm --prefix apps/desktop run build
cargo build --release --locked --workspace
cargo build --release --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
python scripts/package-windows.py
```

Paket `target/packages` klasörüne yazılır. Testler, Linux paketleri ve sürüm adımları için [geliştirme](docs/development.md) sayfasına bak.

## Şu anki durum

| Platform | Durum |
|---|---|
| Windows x64 | Önizleme, onaylı kontrolle |
| Android | Geliştirme aşamasında, kaynaktan derlenir |
| macOS ve Linux | Komut satırı önizlemesi, masaüstü kontrolü henüz yok |

## Daha fazlası

Ayrıntılı belgeler İngilizce.

[Nose ve cihazlar](docs/nose.md) · [Windows kontrolü](docs/windows-control.md) · [Bağlantılar](docs/connections.md) · [Komutlar](docs/commands.md) · [Ölçümler](BENCHMARKS.md) · [Araştırma](docs/research.md) · [Tasarım kararları](docs/adr) · [Değişiklikler](CHANGELOG.md)

[MIT lisansı](LICENSE) · [Üçüncü taraf bildirimleri](THIRD_PARTY_NOTICES.md)
