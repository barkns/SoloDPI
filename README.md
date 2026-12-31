<div align="center">

<img src="assets/logo.png" alt="SoloDPI Logo" width="112" />

# SoloDPI

**Uygulama bazlı, sıfır ping artışlı, ultra-hafif Windows DPI yönlendirici.**  
**Per-application, zero-latency, native Rust DPI bypass utility for Windows.**

<p>
  <a href="https://github.com/barkns/SoloDPI/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/barkns/SoloDPI/ci.yml?style=flat-square&label=CI%20Build&labelColor=222222&color=2e7d32" alt="CI Status"></a>
  <a href="https://github.com/barkns/SoloDPI/releases/latest"><img src="https://img.shields.io/github/v/release/barkns/SoloDPI?style=flat-square&label=Release&labelColor=222222&color=111111" alt="Latest Release"></a>
  <a href="https://github.com/barkns/SoloDPI/attestations"><img src="https://img.shields.io/badge/provenance-Sigstore%20Attested-111111?style=flat-square&labelColor=222222" alt="Sigstore Build Provenance"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-111111?style=flat-square&labelColor=222222" alt="Windows x64">
  <img src="https://img.shields.io/badge/idle%20CPU-0.0%25-111111?style=flat-square&labelColor=222222" alt="0.0% Idle CPU">
  <img src="https://img.shields.io/badge/tray%20RAM-~1.9%20MB-111111?style=flat-square&labelColor=222222" alt="1.9 MB Tray RAM">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-111111?style=flat-square&labelColor=222222" alt="MIT License"></a>
</p>

<p>
  <b><a href="#-türkçe">🇹🇷 Türkçe</a></b> &nbsp;·&nbsp;
  <b><a href="#-english">🇬🇧 English</a></b> &nbsp;·&nbsp;
  <a href="#güvenlik-ve-virüssüzlük-kanıtı">Güvenlik & Doğrulama</a> &nbsp;·&nbsp;
  <a href="https://github.com/barkns/SoloDPI/releases/latest">İndir / Download</a>
</p>

<br />

<img src="assets/preview.png" alt="SoloDPI Interface Preview" width="880" />

</div>

---

## 🇹🇷 Türkçe

### GoodbyeDPI'ın En Büyük Sorunu Artık Tarih Oldu

Klasik GoodbyeDPI `.cmd` dosyalarını veya Windows servislerini çalıştırdığınızda sistemdeki **her şey** — oyunlarınız, anti-cheat istemcileriniz, bankacılık siteleriniz, Steam indirmeleriniz ve normalde sorunsuz açılan tüm siteler — tek seferde DPI manipülasyonuna girer. Siyah CMD penceresi açık kalır, bir yöntem çalışmazsa servisi kaldırıp başka `.cmd` denemek zorunda kalırsınız, bazen normal siteler yavaşlar.

**SoloDPI bu sorunu kökten çözer.**

- **Sadece İstediğin Uygulamalar DPI'da:** Discord'u mu açmak istiyorsun? Sadece Discord DPI'dan geçer. Yanına Brave veya Chrome mu eklemek istiyorsun? Tek tıkla ikisi birden DPI'ya bağlanır. Oyunların, indirmelerin ve diğer tüm programların **%100 kendi doğal internetinle** çalışmaya devam eder.
- **İstediğinde Tek Tıkla Tüm Sistem:** Tek bir anahtarla klasik GoodbyeDPI gibi tüm bilgisayarı komple DPI moduna alabilir, istediğin an kapatıp tekrar yalnızca seçili uygulamalara dönebilirsin.
- **VPN Değildir — Ping ve Hız Kaybı Sıfırdır:** Trafiğin yabancı bir sunucudan dolaşmaz. Yalnızca engelli bağlantının ilk TLS/HTTP el sıkışma paketine müdahale edilir; bağlantı kurulduktan sonra şifreli uygulama verisinin **%0'ı** kullanıcı alanına çekilir.
- **Tek Uygulamada Tüm Türkiye İSS Yöntemleri:** 7 farklı `.cmd` dosyası arasında gidip gelmeye, Windows servisi kurup kaldırmaya son. Türk Telekom, TurkNet, Kablonet, Millenicom ve Superonline Fiber için tüm yöntemler tek ekranda.
- **Oyun Dostu Gerçek Optimizasyon:** Electron yok, WebView2 yok, OpenGL/Direct2D GPU sürücü şişkinliği yok. Saf Rust + Yerel Win32 ile yazıldı: tek `.exe` yalnızca **622 KB**, boştayken **%0.0 CPU**, sistem tepsisinde **~1.9 MB RAM**.

---

### Neden SoloDPI? (Karşılaştırma)

| Özellik | **SoloDPI** | GoodbyeDPI (`.cmd` / Servis) | Electron / WebView2 Arayüzler | VPN |
|---|:---:|:---:|:---:|:---:|
| **Uygulama Bazlı Çoklu Seçim** | Evet (Sınırsız) | Hayır (Tüm Sistem) | Genelde Hayır | Sınırlı |
| **Tek Tıkla Tüm Sistem Modu** | Evet | Evet | Evet | Evet |
| **Tüm Türkiye İSS Profilleri** | 4 Motor / 7 Profil | Ayrı `.cmd` dosyaları | Değişken | — |
| **Oyunlarda Ping Artışı** | **0 ms** | 0 ms (tüm sistemi etkiler) | 0 ms | +25–90 ms |
| **Boşta CPU Kullanımı** | **`%0.0`** | `%0.0` | `%1–5` | `%1–3` |
| **Bellek Kullanımı (RAM)** | **`~1.9–3.6 MB`** | `~5 MB` | `90–250 MB` | `80–200 MB` |
| **Dosya Boyutu** | **`622 KB`** | `~150 KB` (Arayüzsüz) | `50–120 MB` | `100+ MB` |
| **Modern 1460B Post-Quantum TLS (`ML-KEM`)** | **Tam Destek** | Eski filtrelerde kopabilir | Değişken | Evet |
| **QUIC → TCP `<1 ms` Hızlı Geçiş** | **ICMP Port Unreachable** | Sessiz düşürme (1–4 sn bekler) | — | — |

---

### Menü Menü Kullanım Rehberi

#### 1. Uygulamalar Ekranı

<p align="center">
  <img src="assets/screenshot-apps.png" alt="SoloDPI Uygulamalar Menüsü" width="410" />
</p>

- **Üst Durum Başlığı ve Canlı Nabız:** Sol üstteki gümüş nokta, DPI motorundan gerçekten bir paket geçtiğinde yumuşak bir nefes alır; hemen altında o an aktif olan uygulamalar (`Discord, Brave Browser` veya `Tüm Sistem`) görünür.
- **Tüm Sistem (Komple Açık) Bandı:** Tek tıkla bilgisayardaki tüm uygulamaları DPI'dan geçirir. Kapatıldığında ya da alttan herhangi bir uygulamaya tıklandığında anında uygulama bazlı moda döner.
- **Anlık Arama, `+ Ekle` ve `Yenile`:** Açık uygulamalar arasında anında filtreleme yapın. O an kapalı olan bir oyunu veya tarayıcıyı `+ Ekle` ile `.exe` seçerek listeye sabitleyin.
- **Uygulama Satırları ve Çoklu İşlem Desteği:** Discord, Chrome ve Brave gibi Chromium/Electron uygulamaları ağ bağlantısını arka plandaki *Network Service* alt işleminden açar. SoloDPI uygulamaları `.exe` yoluna göre gruplar (`Discord.exe · 6`, `brave.exe · 14`) ve tüm mevcut/yeni alt işlemleri otomatik olarak DPI kapsamına alır.
- **Sık Kullanılanlar Yıldızı (`★`):** İstediğiniz uygulamaları yıldızlayarak listenin en üstünde tutun — uygulama kapalıyken bile tek tıkla hazır bekler.
- **Canlı Trafik Nabzı:** DPI açık olan her satırın sol kenar çizgisi ve sağdaki mikro gümüş noktası, o uygulamadan gerçek DPI paketi aktığında anlık olarak parlar; sahte animasyon yoktur.
- **Alt Durum Çubuğu:** Aktif DPI profili, canlı `dpi` / `dns` paket sayaçları ve sağ altta `pencereler` / `tüm işlemler` liste filtresi.

---

#### 2. Durum, İSS Profilleri ve Ayarlar Ekranı

<p align="center">
  <img src="assets/screenshot-status.png" alt="SoloDPI Durum ve Ayarlar Menüsü" width="410" />
</p>

- **Canlı Telemetri Şeridi (`DPI` · `DNS` · `NORMAL` · `QUIC→TCP`):** Kaç el sıkışma paketinin DPI engelini aştığını, kaç DNS sorgusunun yönlendirildiğini, seçili olmayan kaç paketin dokunulmadan geçtiğini ve tarayıcıların kaç QUIC paketinin `<1 ms` içinde TCP'ye çevrildiğini anlık izleyin.
- **DPI Yöntemi (İSS Profili) Seçici:** Varsayılan yöntem hattınızda çalışmazsa servis silip yeni `.cmd` aramak yerine tek tıkla diğer Türkiye yöntemlerine geçin ve alttaki **Test Et** tuşuna basın:

| SoloDPI Profili | DNS Anahtarı | Karşılık Gelen GoodbyeDPI-Turkey `.cmd` | Ne Zaman Seçilmeli? |
|---|:---:|---|---|
| **`-5 · TTL 5`** *(Varsayılan)* | Açık | `turkey_dnsredir.cmd` | Türk Telekom, TurkNet, Kablonet, Millenicom — çoğu hatta ilk seferde çalışır. |
| **`-5 · Auto-TTL`** | Açık / Kapalı | `alternative4_superonline.cmd` (DNS Açık)<br>`alternative2_superonline.cmd` (DNS Kapalı) | Bazı normal siteler yavaş açılıyorsa veya sabit TTL=5 sorun çıkarıyorsa. Sunucu mesafesini `SYN-ACK`'tan otomatik hesaplar. |
| **`-9 · BadSeq`** | Açık / Kapalı | `alternative5_superonline.cmd` (DNS Açık)<br>`alternative6_superonline.cmd` (DNS Kapalı) | **Superonline Fiber** ve CGNAT hatları. TTL düşürmez; yanlış TCP Sequence/Ack (`-10000`/`-66000`) + bozuk checksum + 2B ters parçalama kullanır. |
| **`TTL 3`** | Açık / Kapalı | `alternative3_superonline.cmd` (DNS Açık)<br>`alternative_superonline.cmd` (DNS Kapalı) | Superonline klasik hatlar — parçalamasız `TTL=3` sahte paket yöntemi. |

- **Otomatik Bağlanma:** Seçtiğiniz uygulamaları `solodpi.config.json` içine kaydeder. Uygulamayı veya bilgisayarı yeniden başlattığınızda hiçbir şeye basmadan otomatik bağlar.
- **Windows ile Tepside Sessiz Başlat:** Windows Görev Zamanlayıcı (`/RL HIGHEST`) kullanarak UAC uyarısı veya pencere açmadan doğrudan sağ altta sistem tepsisinde başlar.
- **DNS Yönlendirme:** Hedef uygulama aktifken UDP:53 DNS sorgularını şeffaf biçimde Yandex DNS (`77.88.8.8:1253` / IPv6 `2a02:6b8::feed:0ff:1253`) üzerinden geçirir ve DNS önbelleğini temizler. Kendi sistem DNS'inizi (ör. Cloudflare/DoH) kullanmak isterseniz tek tıkla kapatabilirsiniz.
- **QUIC → TCP Hızlı Geçiş:** Chrome/Brave gibi tarayıcıların UDP:443 (HTTP/3 QUIC) paketlerini sessizce düşürüp 1–4 saniye bekletmek yerine anında gelen **ICMP Port Unreachable** paketi enjekte ederek `<1 ms` içinde TCP/DPI'ya geçirir.
- **Tek Tık `Test Et`:** `77.88.8.8:1253` DNS yanıtını ve `discord.com:443` TLS `ServerHello` el sıkışmasını gerçekten test eder ve milisaniye gecikmesini gösterir.
- **Sistem Tepsisi Yönetimi:** Pencereyi kapattığınızda uygulama sağ alt tepsiye iner ve RAM'i `~1.9 MB` seviyesine boşaltır. Tepsi ikonuna sağ tıklayarak pencereyi açmadan **Tüm Sistem Aç/Kapat**, **DPI'ı Durdur** ve **Uygulamayı Kapat** komutlarını anında çalıştırabilirsiniz.

---

### Kurulum ve Çalıştırma

#### Hazır Sürüm (Önerilen)
1. [**Releases**](https://github.com/barkns/SoloDPI/releases/latest) sayfasından `SoloDPI-v0.3.0-win64.zip` dosyasını indirin.
2. ZIP içeriğini kalıcı bir klasöre çıkarın (`SoloDPI.exe`, `WinDivert.dll` ve `WinDivert64.sys` aynı klasörde olmalıdır).
3. `SoloDPI.exe` dosyasına çift tıklayın (WinDivert çekirdek sürücüsü için Yönetici izni ister).
4. Listeden DPI'ya bağlamak istediğiniz uygulamaları açın — hepsi bu.

> **Önemli:** Bilgisayarınızda daha önce kurulu bir GoodbyeDPI Windows servisi varsa çakışma olmaması için önce eski servisi (`service_remove.cmd`) kaldırın.

#### Kaynak Koddan Derleme
Gereksinimler: **Windows 10/11 (x64)**, **Rust (MSVC)**, **Visual Studio Build Tools (C++)**.

```powershell
git clone https://github.com/barkns/SoloDPI.git
cd SoloDPI
.\build.ps1
```
Derlenen çalıştırılabilir dosya `dist\SoloDPI.exe` konumuna üretilir. Yanına [WinDivert 2.2](https://reqrypt.org/windivert.html) (`x64`) içindeki `WinDivert.dll` ve `WinDivert64.sys` dosyalarını koymanız yeterlidir.

---

### Güvenlik ve Virüssüzlük Kanıtı

*"Güvenin, virüs yok"* demek hiçbir zaman yeterli değildir. SoloDPI'ın tamamen temiz ve değiştirilmemiş olduğunu **sözle değil, kendinizin test edebileceği 6 somut kanıtla** doğrulayabilirsiniz:

| Kanıt Katmanı | Nasıl Doğrularsınız? | Ne Kanıtlar? |
|---|---|---|
| **1. GitHub Sunucularında Derleme + Sigstore İmzası** | `gh attestation verify SoloDPI.exe --repo barkns/SoloDPI` | `SoloDPI.exe` şahsi bir bilgisayardan değil, doğrudan GitHub'ın herkese açık [`windows-latest`](.github/workflows/release.yml) sunucularında bu kaynak koddan derlenip kriptografik olarak mühürlenmiştir. |
| **2. SHA-256 Bütünlük Dosyası** | `Get-FileHash SoloDPI.exe -Algorithm SHA256` | İndirdiğiniz dosyanın Release sayfasındaki `SHA256SUMS.txt` ile bayt-bayt aynı olduğunu doğrular. |
| **3. Resmi İmzalı `WinDivert64.sys`** | `Get-AuthenticodeSignature WinDivert64.sys` | Sürücü dosyası doğrudan resmi [`basil00/WinDivert v2.2.2`](https://github.com/basil00/WinDivert/releases/tag/v2.2.2) paketinden SHA-256 kontrolüyle alınır ve geçerli dijital imzaya (`Valid`) sahiptir. İsterseniz silip `reqrypt.org`'dan kendiniz indirip koyabilirsiniz. |
| **4. Yalnızca 3 Bağımlılık · Sıfır Telemetri** | [`Cargo.toml`](Cargo.toml) dosyasını inceleyin | Yalnızca `windows-sys`, `serde`, `serde_json` kullanılır. Tek bir HTTP istemcisi, analitik, şifreleyici veya paketleyici (`UPX`) yoktur. |
| **5. Sıfır Arka Plan İnternet Trafiği** | Windows Kaynak İzleyici (`resmon.exe`) | SoloDPI hiçbir geliştirici sunucusuna bağlanmaz. Kendi başına dışarı gönderdiği tek paket, siz elle **`Test Et`** tuşuna bastığınızda `discord.com:443` ve `77.88.8.8:1253`'e giden test isteğidir. |
| **6. Sıfır Güven: Kendiniz Derleyin** | `git clone` → `.\build.ps1` | Hiçbir hazır `.exe`'ye güvenmek zorunda değilsiniz; tüm proje ~2.500 satır açık Rust kodudur ve 15 saniyede kendi bilgisayarınızda derlenir. |

<details>
<summary><b>Windows SmartScreen veya VirusTotal neden uyarı verebilir? (False Positive açıklaması)</b></summary>

1. **Windows SmartScreen ("Bilinmeyen Yayımcı"):** Ticari EV kod imzalama sertifikaları yıllık yüzlerce dolar maliyetli olduğu için bağımsız açık kaynak Windows uygulamaları ilk dönemlerde bu uyarıyı gösterir. `Ek Bilgi → Yine de Çalıştır` diyebilir veya doğrudan kaynak koddan derleyebilirsiniz.
2. **WinDivert Çekirdek Sürücüsü (`RiskTool` / `HackTool`):** `WinDivert64.sys` ağ paketlerini çekirdek seviyesinde yakaladığı için (VPN olmadan DPI aşmanın tek yolu budur) bazı antivirüsler — özellikle Kaspersky ve birkaç VirusTotal motoru — GoodbyeDPI dahil tüm WinDivert araçlarını yanlış pozitif olarak işaretler.
3. **İşlem Listeleme ve Başlangıç API'leri:** Hangi uygulamanın DPI'dan geçeceğini belirlemek için çalışan `.exe` yollarını okuması (`OpenProcess`) ve kullanıcı açarsa başlangıç görevi eklemesi (`schtasks.exe`) makine öğrenimi tabanlı tarayıcılarda (`Wacatac.B!ml` vb.) sahte uyarı üretebilir.

Detaylı doğrulama adımları için [`SECURITY.md`](SECURITY.md) dosyasına bakabilirsiniz.
</details>

<details>
<summary><b>Sık Sorulan Sorular (Oyunlarda Anti-Cheat, Superonline, Kaspersky)</b></summary>

- **Oyunlarda (Vanguard / VAC / Faceit) sorun veya ban riski olur mu?**  
  Uygulama bazlı modda yalnızca seçtiğiniz uygulamaların (ör. Discord) el sıkışma paketlerine dokunulur; oyunlarınızın paketleri hiç değiştirilmeden normal internetinizden geçer.
- **Superonline Fiber'de varsayılan yöntem çalışmazsa ne yapmalıyım?**  
  `Durum` sekmesindeki **DPI YÖNTEMİ** şeridinden sırasıyla **`-9 · BadSeq`**, **`TTL 3`** ve **`-5 · Auto-TTL`** profillerini seçip **`Test Et`** tuşuna basın.
- **Kaspersky kullanıyorsam neden çalışmıyor?**  
  Kaspersky, WinDivert sürücüsünü engellemektedir; bu durum tüm GoodbyeDPI tabanlı araçlar için geçerlidir.
</details>

---

## 🇬🇧 English

### The One Big Problem with GoodbyeDPI — Solved Permanently

Running classic GoodbyeDPI batch scripts or Windows services forces **every single process on your PC** through DPI packet manipulation — including online games, anti-cheat clients, banking portals, and sites that never needed it. You're stuck with black console windows, installing/removing services every time you want to try a different ISP workaround, or disabling DPI manually before launching a game.

**SoloDPI fixes all of it.**

- **True Per-Application Routing:** Want only Discord behind DPI? Only Discord's packets are touched. Want Discord + Brave together? Flip both switches. Every other app, game, and download stays **100% on your untouched native connection**.
- **One-Click System-Wide Toggle:** Need full system-wide bypass for a moment? Toggle **Tüm Sistem** on, and switch back to per-app routing anytime with one click.
- **Not a VPN — Zero Latency Penalty:** No remote proxy, no bandwidth cap, no extra ping. SoloDPI only inspects initial outbound TLS `ClientHello` / HTTP request headers using WinDivert 2.2 kernel-level byte filters; **0% of encrypted TLS application data (`0x17`)** ever crosses into userspace.
- **All 7 Turkey ISP Workarounds in One Native App:** Built-in support for `-5 --set-ttl 5`, `-5 --auto-ttl` (live `SYN-ACK` hop estimation), `-9 --wrong-chksum --wrong-seq` (Superonline Fiber / CGNAT), and `--set-ttl 3`, paired with an independent Yandex DNS (`77.88.8.8:1253` / IPv6) redirect switch.
- **Built for Gamers and Low-Overhead Purists:** Zero Electron, zero WebView2, zero OpenGL/Direct2D GPU drivers loaded into RAM. Written in pure Rust + native Win32 (`CreateDIBSection` + ClearType GDI): **622 KB** single binary, **0.0% idle CPU**, **~3.6 MB RAM open / ~1.9 MB in system tray**.

---

### Benchmark & Architecture Comparison

| Metric | **SoloDPI** | Legacy GoodbyeDPI CMD | Electron / WebView2 GUIs | VPN |
|---|:---:|:---:|:---:|:---:|
| **Per-App Multi-Select** | Yes (Unlimited) | No (System-Wide) | Rarely | Limited |
| **Multi-Process Grouping** | Yes (Discord / Chromium Network Service) | N/A | Varies | Varies |
| **Built-in ISP Bypass Engines** | 4 Engines / 7 Presets | Separate `.cmd` files | Varies | — |
| **Gaming Ping Overhead** | **0 ms** | 0 ms (affects games) | 0 ms | +25–90 ms |
| **Idle CPU Usage** | **`0.0%`** | `0.0%` | `1–5%` | `1–3%` |
| **Memory Footprint (RAM)** | **`~1.9–3.6 MB`** | `~5 MB` | `90–250 MB` | `80–200 MB` |
| **Executable Size** | **`622 KB`** | `~150 KB` (CLI only) | `50–120 MB` | `100+ MB` |
| **1460B Post-Quantum TLS (`ML-KEM-768`)** | **Full Kernel Support** | Missed by `<= 1200` filters | Varies | Yes |
| **QUIC → TCP Fallback** | **`<1 ms` (ICMP Port Unreachable)** | Silent drop (1–4 s stall) | — | — |

---

### Technical Architecture Highlights

1. **Dual-Layer WinDivert 2.2 Engine (`FLOW` + `NETWORK`):**
   - `WINDIVERT_LAYER_FLOW` (`SNIFF | RECV_ONLY`) tracks socket ownership `(Protocol, LocalPort, RemotePort) → PID` directly from the kernel, backed by protocol-split `GetExtendedTcpTable` / `GetExtendedUdpTable` fallback for bursty parallel Chromium/Brave connections.
   - Processes are grouped by normalized `.exe` image path so multi-process apps (Discord, Chrome, Brave, Edge) automatically include all current and future *Network Service* child processes.
2. **Kernel-Level Byte Filtering (`0%` Bulk Payload Overhead):**
   - Outbound HTTPS traffic is filtered inside the WinDivert kernel driver using `tcp.Payload[0] == 0x16 and tcp.Payload[1] == 0x03 and tcp.Payload[5] == 0x01`, capturing modern 1440–1460 byte post-quantum `X25519MLKEM768` `ClientHello` packets while leaving encrypted `0x17` bulk streams completely untouched.
   - Zero heap allocations inside the packet hot loop.
3. **Instant `<1 ms` QUIC → TCP Browser Fallback:**
   - Instead of blackholing UDP:443 QUIC Initial packets (which causes browsers to stall 1–4 seconds retrying), SoloDPI injects a valid inbound **ICMPv4 (Type 3, Code 3)** or **ICMPv6 (Type 1, Code 4) Port Unreachable** packet exclusively for targeted apps, triggering instant TCP:443 + DPI fallback.
4. **Pure Rust + Native Win32 UI (`0.0%` Idle CPU):**
   - Renders directly onto a double-buffered 32-bit `CreateDIBSection` with native ClearType `Segoe UI` / `Consolas` text and subpixel SDF vector controls.
   - Animation timers automatically call `KillTimer` the instant hover/toggle transitions or real packet activity pulses settle; hiding to the system tray frees the backbuffer and calls `SetProcessWorkingSetSize(-1, -1)`.

---

### Quick Start & Building from Source

#### Prebuilt Release
1. Download `SoloDPI-v0.3.0-win64.zip` from [**Releases**](https://github.com/barkns/SoloDPI/releases/latest).
2. Extract all files (`SoloDPI.exe`, `WinDivert.dll`, `WinDivert64.sys`) into a folder.
3. Run `SoloDPI.exe` (UAC prompt is required to load the WinDivert kernel driver).
4. Flip the switch next to any app you want routed through DPI.

#### Build from Source
Requirements: **Windows 10/11 (x64)**, **Rust toolchain (MSVC)**, **Visual Studio C++ Build Tools**.

```powershell
git clone https://github.com/barkns/SoloDPI.git
cd SoloDPI
.\build.ps1
```
Run unit tests (including WinDivert filter compilation & packet fragmentation tests):
```powershell
cargo test
```

---

### Security, Verification & False Positives

Don't take *"it's virus-free"* on faith. Every SoloDPI release is independently and cryptographically verifiable (full guide in [`SECURITY.md`](SECURITY.md)):

- **GitHub Actions + Sigstore Build Provenance:** Official releases are compiled on GitHub's public `windows-latest` runners ([`.github/workflows/release.yml`](.github/workflows/release.yml)) — never built privately on a personal PC — and cryptographically attested with Sigstore. Verify any downloaded binary with one command:
  ```powershell
  gh attestation verify SoloDPI.exe --repo barkns/SoloDPI
  ```
- **SHA-256 Checksums (`SHA256SUMS.txt`):** Published alongside every release so you can verify file integrity via `Get-FileHash`.
- **Official Digitally Signed `WinDivert64.sys`:** Downloaded directly from [`basil00/WinDivert v2.2.2`](https://github.com/basil00/WinDivert/releases/tag/v2.2.2) with SHA-256 verification and valid kernel code signature (`Get-AuthenticodeSignature WinDivert64.sys`). You can also replace it with your own copy from `reqrypt.org`.
- **3 Dependencies · Zero Telemetry · Zero Phone-Home:** Only `windows-sys`, `serde`, and `serde_json` in [`Cargo.toml`](Cargo.toml). No HTTP clients, no analytics, no packers (`UPX`), and zero background connections.
- **Why SmartScreen / VirusTotal May Warn:** Unsigned indie Windows executables trigger Windows SmartScreen (`More info → Run anyway`), and WinDivert's kernel packet-interception driver triggers `RiskTool`/`HackTool` heuristics on some AV engines (the same false positives seen on GoodbyeDPI). You can always inspect the ~2,500 lines of Rust and build locally with `.\build.ps1`.

---

### Credits & License

- Packet interception powered by [**WinDivert 2.2**](https://reqrypt.org/windivert.html) by `basil00` (LGPLv3 / GPLv2, dynamically loaded at runtime).
- DPI bypass strategies and Turkey ISP profiles inspired by [**GoodbyeDPI**](https://github.com/ValdikSS/GoodbyeDPI) by `ValdikSS` and [**GoodbyeDPI-Turkey**](https://github.com/cagritaskn/GoodbyeDPI-Turkey).
- Released under the [**MIT License**](LICENSE). Use responsibly and in accordance with your local laws.
