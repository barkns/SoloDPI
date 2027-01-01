<div align="center">

<img src="assets/logo.png" alt="SoloDPI Logo" width="112" />

# SoloDPI

**Sadece Discord'un engelini aç. Oyunlarına, pingine, bilgisayarına dokunma.**  
**Unblock only the apps you pick. Leave your games, ping, and system untouched.**

<p>
  <a href="https://github.com/barkns/SoloDPI/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/barkns/SoloDPI/ci.yml?style=flat-square&label=CI%20Build&labelColor=1a1a1a&color=2e7d32" alt="CI Status"></a>
  <a href="https://github.com/barkns/SoloDPI/releases/latest"><img src="https://img.shields.io/github/v/release/barkns/SoloDPI?style=flat-square&label=Release&labelColor=1a1a1a&color=111111" alt="Latest Release"></a>
  <a href="https://github.com/barkns/SoloDPI/releases"><img src="https://img.shields.io/github/downloads/barkns/SoloDPI/total?style=flat-square&label=Downloads&labelColor=1a1a1a&color=111111" alt="Downloads"></a>
  <a href="https://github.com/barkns/SoloDPI/stargazers"><img src="https://img.shields.io/github/stars/barkns/SoloDPI?style=flat-square&label=Stars&labelColor=1a1a1a&color=111111" alt="GitHub Stars"></a>
  <a href="https://github.com/barkns/SoloDPI/attestations"><img src="https://img.shields.io/badge/provenance-Sigstore%20Attested-111111?style=flat-square&labelColor=1a1a1a" alt="Sigstore Build Provenance"></a>
  <img src="https://img.shields.io/badge/idle%20CPU-0.0%25-111111?style=flat-square&labelColor=1a1a1a" alt="0.0% Idle CPU">
  <img src="https://img.shields.io/badge/idle%20RAM-~0.1%E2%80%930.3%20MB-111111?style=flat-square&labelColor=1a1a1a" alt="0.1-0.3 MB Idle RAM">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-111111?style=flat-square&labelColor=1a1a1a" alt="MIT License"></a>
</p>

<p>
  <a href="https://github.com/barkns/SoloDPI/releases/latest"><img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F%20%C4%B0ndir%20%2F%20Download%20SoloDPI%20Setup-Windows%20x64-eaeaea?style=for-the-badge&labelColor=111111" alt="Download SoloDPI Setup"></a>
</p>

<p>
  <b><a href="#-türkçe">🇹🇷 Türkçe</a></b> &nbsp;·&nbsp;
  <b><a href="#-english">🇬🇧 English</a></b> &nbsp;·&nbsp;
  <a href="#güvenlik-ve-virüssüzlük-kanıtı">Güvenlik & Doğrulama</a> &nbsp;·&nbsp;
  <a href="https://github.com/barkns/SoloDPI/attestations">Sigstore Kanıtı</a>
</p>

<br />

<img src="assets/demo.gif" alt="SoloDPI Live Demo" width="460" />

<p><sub>Gerçek uygulama içi kayıt — yumuşak grileşme/kararma geçişleri, canlı trafik nabzı, 4 İSS motoru ve tek tık erişim testi.</sub></p>

</div>

---

## 🇹🇷 Türkçe

### GoodbyeDPI'ın En Büyük Sorunu Artık Tarih Oldu

Klasik GoodbyeDPI `.cmd` dosyalarını veya Windows servislerini çalıştırdığınızda sistemdeki **her şey** — oyunlarınız, anti-cheat istemcileriniz, bankacılık siteleriniz, Steam indirmeleriniz ve normalde sorunsuz açılan tüm siteler — tek seferde DPI manipülasyonuna girer. Siyah CMD penceresi açık kalır, bir yöntem çalışmazsa servisi kaldırıp başka `.cmd` denemek zorunda kalırsınız.

**SoloDPI bu sorunu kökten çözer.**

```mermaid
flowchart LR
    G["Valorant / CS2 / Banka<br/>(Seçili Olmayanlar)"] -->|"Dokunulmaz · +0 ms"| NET["Normal İnternet"]
    A["Discord / Brave<br/>(Seçili Uygulamalar)"] --> FLOW["SoloDPI · WinDivert 2.2<br/>(Flow PID Eşleştirme)"]
    FLOW -->|"Sadece ilk el sıkışma"| DPI["TTL / BadSeq / 2B Ters Parçalama<br/>+ Yandex DNS · QUIC→TCP"]
    DPI -->|"Şifreli veride %0 yük"| OK["Engelsiz Bağlantı"]
```

- **Sadece İstediğin Uygulamalar DPI'da:** Discord'u mu açmak istiyorsun? Sadece Discord DPI'dan geçer. Yanına Brave veya Chrome mu eklemek istiyorsun? Tek tıkla ikisi birden DPI'ya bağlanır. Oyunların, indirmelerin ve diğer tüm programların **%100 kendi doğal internetinle** çalışmaya devam eder.
- **İstediğinde Tek Tıkla Tüm Sistem:** Tek bir anahtarla klasik GoodbyeDPI gibi tüm bilgisayarı komple DPI moduna alabilir, istediğin an kapatıp tekrar yalnızca seçili uygulamalara dönebilirsin.
- **VPN Değildir — Ping ve Hız Kaybı Sıfırdır:** Trafiğin yabancı bir sunucudan dolaşmaz. Yalnızca engelli bağlantının ilk TLS/HTTP el sıkışma paketine müdahale edilir; bağlantı kurulduktan sonra şifreli uygulama verisinin **%0'ı** kullanıcı alanına çekilir.
- **Tek Uygulamada Tüm Türkiye İSS Yöntemleri:** 7 farklı `.cmd` dosyası arasında gidip gelmeye, Windows servisi kurup kaldırmaya son. Türk Telekom, TurkNet, Kablonet, Millenicom ve Superonline Fiber için tüm yöntemler tek ekranda.
- **Oyun Dostu Gerçek Optimizasyon:** Electron yok, WebView2 yok, OpenGL/Direct2D GPU sürücü şişkinliği yok, COM/Shell şişkinliği yok. Saf Rust + Yerel Win32 ile yazıldı: tek `.exe` yalnızca **631 KB**, boştayken **%0.0 CPU**, Görev Yöneticisi özel bellek kullanımında **~0.1–0.3 MB RAM** (klasik arayüzsüz `goodbyedpi.exe` kıvamında).

---

### Neden SoloDPI? (Karşılaştırma)

| Özellik | **SoloDPI** | GoodbyeDPI (`.cmd` / Servis) | Electron / WebView2 Arayüzler | VPN |
|---|:---:|:---:|:---:|:---:|
| **Uygulama Bazlı Çoklu Seçim** | Evet (Sınırsız) | Hayır (Tüm Sistem) | Genelde Hayır | Sınırlı |
| **Tek Tıkla Tüm Sistem Modu** | Evet | Evet | Evet | Evet |
| **Tüm Türkiye İSS Profilleri** | 4 Motor / 7 Profil | Ayrı `.cmd` dosyaları | Değişken | — |
| **Oyunlarda Ping Artışı** | **0 ms** | 0 ms (tüm sistemi etkiler) | 0 ms | +25–90 ms |
| **Boşta CPU Kullanımı** | **`%0.0`** | `%0.0` | `%1–5` | `%1–3` |
| **Bellek Kullanımı (RAM)** | **`~0.1–0.3 MB`** | `~0.2–1 MB` | `90–250 MB` | `80–200 MB` |
| **Dosya Boyutu** | **`631 KB`** | `~150 KB` (Arayüzsüz) | `50–120 MB` | `100+ MB` |
| **Modern 1460B Post-Quantum TLS (`ML-KEM`)** | **Tam Destek** | Eski filtrelerde kopabilir | Değişken | Evet |
| **QUIC → TCP `<1 ms` Hızlı Geçiş** | **ICMP Port Unreachable** | Sessiz düşürme (1–4 sn bekler) | — | — |
| **Kriptografik Derleme Kanıtı (Sigstore)** | **Evet** | Hayır | Hayır | Hayır |

---

### Menü Menü Kullanım Rehberi

<p align="center">
  <img src="assets/preview.png" alt="SoloDPI Uygulamalar ve Durum Ekranları" width="840" />
</p>

#### 1. Uygulamalar Ekranı
- **Üst Durum Başlığı ve Canlı Nabız:** Sol üstteki gümüş nokta, DPI motorundan gerçekten bir paket geçtiğinde yumuşak bir nefes alır; hemen altında o an aktif olan uygulamalar (`Discord, Brave Browser` veya `Tüm Sistem`) görünür.
- **Tüm Sistem (Komple Açık) Bandı:** Tek tıkla bilgisayardaki tüm uygulamaları DPI'dan geçirir. Kapatıldığında ya da alttan herhangi bir uygulamaya tıklandığında anında uygulama bazlı moda döner.
- **Anlık Arama, `+ Ekle` ve `Yenile`:** Açık uygulamalar arasında anında filtreleme yapın. O an kapalı olan bir uygulamayı `+ Ekle` ile `.exe` seçerek listeye sabitleyin.
- **Çoklu İşlem Gruplaması:** Discord, Chrome ve Brave gibi Chromium/Electron uygulamaları ağ soketlerini arka plandaki *Network Service* alt işleminden açar. SoloDPI uygulamaları `.exe` yoluna göre gruplar (`Discord.exe · 6`, `brave.exe · 14`) ve tüm mevcut/yeni alt işlemleri otomatik olarak DPI kapsamına alır.
- **Sık Kullanılanlar Yıldızı (`★`):** İstediğiniz uygulamaları yıldızlayarak listenin en üstünde tutun — uygulama kapalıyken bile tek tıkla hazır bekler.
- **Canlı Trafik Nabzı:** DPI açık olan her satırın sol kenar çizgisi ve sağdaki mikro gümüş noktası, o uygulamadan gerçek DPI paketi aktığında anlık olarak parlar; sahte animasyon yoktur.

#### 2. Durum, İSS Profilleri ve Ayarlar Ekranı
- **Canlı Telemetri Şeridi (`DPI` · `DNS` · `NORMAL` · `QUIC→TCP`):** Kaç el sıkışma paketinin DPI engelini aştığını, kaç DNS sorgusunun yönlendirildiğini, seçili olmayan kaç paketin dokunulmadan geçtiğini ve tarayıcıların kaç QUIC paketinin `<1 ms` içinde TCP'ye çevrildiğini anlık izleyin.
- **DPI Yöntemi (İSS Profili) Seçici:** Varsayılan yöntem hattınızda çalışmazsa servis silip yeni `.cmd` aramak yerine tek tıkla diğer Türkiye yöntemlerine geçin ve alttaki **Test Et** tuşuna basın:

| SoloDPI Profili | DNS Anahtarı | Karşılık Gelen GoodbyeDPI-Turkey `.cmd` | Ne Zaman Seçilmeli? |
|---|:---:|---|---|
| **`-5 · TTL 5`** *(Varsayılan)* | Açık | `turkey_dnsredir.cmd` | Türk Telekom, TurkNet, Kablonet, Millenicom — çoğu hatta ilk seferde çalışır. |
| **`-5 · Auto-TTL`** | Açık / Kapalı | `alternative4_superonline.cmd` (DNS Açık)<br>`alternative2_superonline.cmd` (DNS Kapalı) | Bazı normal siteler yavaş açılıyorsa veya sabit TTL=5 sorun çıkarıyorsa. Sunucu mesafesini `SYN-ACK`'tan otomatik hesaplar. |
| **`-9 · BadSeq`** | Açık / Kapalı | `alternative5_superonline.cmd` (DNS Açık)<br>`alternative6_superonline.cmd` (DNS Kapalı) | **Superonline Fiber** ve CGNAT hatları. TTL düşürmez; yanlış TCP Sequence/Ack (`-10000`/`-66000`) + bozuk checksum + 2B ters parçalama kullanır. |
| **`TTL 3`** | Açık / Kapalı | `alternative3_superonline.cmd` (DNS Açık)<br>`alternative_superonline.cmd` (DNS Kapalı) | Superonline klasik hatlar — parçalamasız `TTL=3` sahte paket yöntemi. |

- **Otomatik Bağlanma & Windows ile Sessiz Başlatma:** Seçtiğiniz uygulamaları `solodpi.config.json` içinde hatırlar; Windows Görev Zamanlayıcı (`/RL HIGHEST`) ile UAC veya pencere açmadan sağ altta sistem tepsisinde hazır başlar.
- **DNS Yönlendirme & QUIC → TCP Hızlı Geçiş:** Hedef uygulama aktifken UDP:53 sorgularını Yandex DNS (`77.88.8.8:1253` / IPv6 `2a02:6b8::feed:0ff:1253`) üzerinden geçirir ve tarayıcılarda UDP:443 QUIC paketlerini anında **ICMP Port Unreachable** ile `<1 ms` içinde TCP/DPI'ya düşürür.
- **Tek Tık `Test Et`:** Aktif DNS ayarınızla `discord.com:443` TLS `ServerHello` el sıkışmasını gerçekten test eder ve milisaniye gecikmesini gösterir.
- **Sistem Tepsisi Yönetimi:** Pencereyi kapattığınızda uygulama sağ alt tepsiye iner, tüm zamanlayıcıları ve arayüz tamponlarını bırakarak belleği `~0.1 MB` seviyesine indirir. Tepsi ikonuna sağ tıklayarak pencereyi açmadan **Tüm Sistem Aç/Kapat**, **DPI'ı Durdur** ve **Uygulamayı Kapat** komutlarını anında çalıştırabilirsiniz.

---

### Kurulum ve Çalıştırma

[**Releases**](https://github.com/barkns/SoloDPI/releases/latest) sayfasından ihtiyacınıza göre üç resmi paketten birini seçebilirsiniz:

| Paket | Kimler İçin? | Öne Çıkan Avantaj |
|---|---|---|
| **`SoloDPI-v0.6.0-Setup.exe`** *(Önerilen)* | Çoğu kullanıcı | Koyu temalı yerel kurulum sihirbazı (Türkçe / İngilizce), özel klasör seçimi, isteğe bağlı sessiz başlangıç ve `Ayarlar → Uygulamalar` ile temiz kaldırma. |
| **`SoloDPI-v0.6.0-x64.msi`** | En düşük AV yanlış pozitif & kurumsal kullanım | Resmi Microsoft Windows Installer (WiX) paketi; sessiz kurulum (`msiexec /i SoloDPI-v0.6.0-x64.msi /qn`) destekler. |
| **`SoloDPI-v0.6.0-portable-win64.zip`** | Kurulumsuz kullanım | Ayıkla ve çalıştır; ayarlar ve günlükler doğrudan klasör içinde kalır. |

#### Scoop ile Tek Komutta Kurulum
```powershell
scoop install https://raw.githubusercontent.com/barkns/SoloDPI/main/scoop/solodpi.json
```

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
| **1. GitHub Sunucularında Derleme + Sigstore & SBOM Kanıtı** | `gh attestation verify SoloDPI-v0.6.0-Setup.exe --repo barkns/SoloDPI`<br>`gh attestation verify SoloDPI-v0.6.0-x64.msi --repo barkns/SoloDPI` *(veya [tarayıcıdan](https://github.com/barkns/SoloDPI/attestations))* | `.exe`, `.msi`, taşınabilir `.zip` ve CycloneDX 1.5 SBOM listesi şahsi bir bilgisayardan değil, doğrudan GitHub'ın herkese açık [`windows-latest`](.github/workflows/release.yml) sunucularında derlenip Sigstore ile kriptografik olarak mühürlenmiştir. |
| **2. SHA-256 Bütünlük Dosyası & CycloneDX SBOM** | `Get-FileHash SoloDPI-v0.6.0-x64.msi -Algorithm SHA256` | İndirdiğiniz dosyanın `SHA256SUMS.txt` ile bayt-bayt aynı olduğunu ve içindeki tüm kütüphanelerin `SoloDPI-v0.6.0-sbom.cdx.json` ile eşleştiğini doğrular. |
| **3. Resmi İmzalı `WinDivert64.sys`** | `Get-AuthenticodeSignature WinDivert64.sys` | Sürücü dosyası doğrudan resmi [`basil00/WinDivert v2.2.2`](https://github.com/basil00/WinDivert/releases/tag/v2.2.2) paketinden SHA-256 kontrolüyle alınır ve geçerli dijital imzaya (`Valid`) sahiptir. İsterseniz silip `reqrypt.org`'dan kendiniz indirip koyabilirsiniz. |
| **4. Yalnızca 3 Bağımlılık · Sıfır Telemetri** | [`Cargo.toml`](Cargo.toml) dosyasını inceleyin | Yalnızca `windows-sys`, `serde`, `serde_json` kullanılır. Tek bir HTTP istemcisi, analitik, şifreleyici veya paketleyici (`UPX`) yoktur. |
| **5. Sıfır Arka Plan İnternet Trafiği** | Windows Kaynak İzleyici (`resmon.exe`) | SoloDPI hiçbir geliştirici sunucusuna bağlanmaz. Kendi başına dışarı gönderdiği tek paket, siz elle **`Test Et`** tuşuna bastığınızda `discord.com:443` adresine giden erişim testidir. |
| **6. Sıfır Güven: Kendiniz Derleyin** | `git clone` → `.\build.ps1` | Hiçbir hazır `.exe`'ye güvenmek zorunda değilsiniz; proje yalnızca 9 küçük, okunabilir Rust dosyasından oluşur ve saniyeler içinde kendi bilgisayarınızda derlenir. |

<details>
<summary><b>Windows SmartScreen veya VirusTotal neden uyarı verebilir? (False Positive açıklaması)</b></summary>

1. **Windows SmartScreen ("Bilinmeyen Yayımcı"):** Ticari EV kod imzalama sertifikaları yıllık yüzlerce dolar maliyetli olduğu için bağımsız açık kaynak Windows uygulamaları ilk dönemlerde bu uyarıyı gösterir. `Ek Bilgi → Yine de Çalıştır` diyebilir veya doğrudan kaynak koddan derleyebilirsiniz.
2. **WinDivert Çekirdek Sürücüsü (`RiskTool` / `HackTool`):** `WinDivert64.sys` ağ paketlerini çekirdek seviyesinde yakaladığı için (VPN olmadan DPI aşmanın tek yolu budur) bazı antivirüsler — özellikle Kaspersky ve birkaç VirusTotal motoru — GoodbyeDPI dahil tüm WinDivert araçlarını yanlış pozitif olarak işaretler.
3. **İşlem Listeleme ve Başlangıç API'leri:** Hangi uygulamanın DPI'dan geçeceğini belirlemek için çalışan `.exe` yollarını okuması (`OpenProcess`) ve kullanıcı açarsa başlangıç görevi eklemesi (`schtasks.exe`) makine öğrenimi tabanlı tarayıcılarda (`Wacatac.B!ml` vb.) sahte uyarı üretebilir.

Detaylı doğrulama adımları için [`SECURITY.md`](SECURITY.md) dosyasına bakabilirsiniz.
</details>

<details>
<summary><b>Sık Sorulan Sorular (Oyunlarda Anti-Cheat, Superonline, Eski GoodbyeDPI, Kaspersky)</b></summary>

- **Oyunlarda (Vanguard / VAC / Faceit) sorun veya ban riski olur mu?**  
  Uygulama bazlı modda yalnızca seçtiğiniz uygulamaların (ör. Discord) el sıkışma paketlerine dokunulur; oyunlarınızın paketleri hiç değiştirilmeden normal internetinizden geçer.
- **Eski GoodbyeDPI servisini kaldırmalı mıyım?**  
  Evet. Eski GoodbyeDPI Windows servisi arka planda çalışıyorsa çakışma olmaması için önce `service_remove.cmd` ile kaldırın.
- **Superonline Fiber'de varsayılan yöntem çalışmazsa ne yapmalıyım?**  
  `Durum` sekmesindeki **DPI YÖNTEMİ** şeridinden sırasıyla **`-9 · BadSeq`**, **`TTL 3`** ve **`-5 · Auto-TTL`** profillerini seçip **`Test Et`** tuşuna basın.
- **Kaspersky kullanıyorsam neden çalışmıyor?**  
  Kaspersky, WinDivert sürücüsünü engellemektedir; bu durum tüm GoodbyeDPI tabanlı araçlar için geçerlidir.
</details>

---

## 🇬🇧 English

### The One Big Problem with GoodbyeDPI — Solved Permanently

Running classic GoodbyeDPI batch scripts or Windows services forces **every single process on your PC** through DPI packet manipulation — including online games, anti-cheat clients, banking portals, and sites that never needed it. You're stuck with black console windows, installing/removing services every time you want to test another ISP workaround, or disabling DPI manually before launching a game.

**SoloDPI solves all of it.**

```mermaid
flowchart LR
    G["Games / Anti-Cheat / Banking<br/>(Unselected Apps)"] -->|"Untouched · +0 ms"| NET["Native Internet"]
    A["Discord / Brave<br/>(Selected Apps)"] --> FLOW["SoloDPI · WinDivert 2.2<br/>(Flow PID Attribution)"]
    FLOW -->|"Initial handshake only"| DPI["TTL / BadSeq / 2B Reverse Frag<br/>+ Yandex DNS · QUIC→TCP"]
    DPI -->|"0% bulk payload overhead"| OK["Unblocked Connection"]
```

- **True Per-Application Routing:** Want only Discord behind DPI? Only Discord's packets are touched. Want Discord + Brave together? Flip both switches. Every other app, game, and download stays **100% on your untouched native connection**.
- **One-Click System-Wide Toggle:** Need full system-wide bypass for a moment? Toggle **Tüm Sistem** on, and switch back to per-app routing anytime with one click.
- **Not a VPN — Zero Latency Penalty:** No remote proxy, no bandwidth cap, no extra ping. SoloDPI only inspects initial outbound TLS `ClientHello` / HTTP request headers using WinDivert 2.2 kernel-level byte filters; **0% of encrypted TLS application data (`0x17`)** ever crosses into userspace.
- **All 7 Turkey ISP Workarounds in One Native App:** Built-in support for `-5 --set-ttl 5`, `-5 --auto-ttl` (live `SYN-ACK` hop estimation), `-9 --wrong-chksum --wrong-seq` (Superonline Fiber / CGNAT), and `--set-ttl 3`, paired with an independent Yandex DNS (`77.88.8.8:1253` / IPv6) redirect toggle.
- **Built for Gamers and Low-Overhead Purists:** Zero Electron, zero WebView2, zero OpenGL/Direct2D GPU drivers, zero shell32 COM bloat. Written in pure Rust + native Win32 (`CreateDIBSection` + ClearType GDI + `PrivateExtractIconsW`): **631 KB** single binary, **0.0% idle CPU**, **~0.1–0.3 MB Task Manager private RAM** (matching headless CLI `goodbyedpi.exe` with zero compromise on UI quality or features).

---

### Benchmark & Architecture Comparison

| Metric | **SoloDPI** | Legacy GoodbyeDPI CMD | Electron / WebView2 GUIs | VPN |
|---|:---:|:---:|:---:|:---:|
| **Per-App Multi-Select** | Yes (Unlimited) | No (System-Wide) | Rarely | Limited |
| **Multi-Process Grouping** | Yes (Discord / Chromium Network Service) | N/A | Varies | Varies |
| **Built-in ISP Bypass Engines** | 4 Engines / 7 Presets | Separate `.cmd` files | Varies | — |
| **Gaming Ping Overhead** | **0 ms** | 0 ms (affects games) | 0 ms | +25–90 ms |
| **Idle CPU Usage** | **`0.0%`** | `0.0%` | `1–5%` | `1–3%` |
| **Memory Footprint (RAM)** | **`~0.1–0.3 MB`** | `~0.2–1 MB` | `90–250 MB` | `80–200 MB` |
| **Executable Size** | **`631 KB`** | `~150 KB` (CLI only) | `50–120 MB` | `100+ MB` |
| **1460B Post-Quantum TLS (`ML-KEM-768`)** | **Full Kernel Support** | Missed by `<= 1200` filters | Varies | Yes |
| **QUIC → TCP Fallback** | **`<1 ms` (ICMP Port Unreachable)** | Silent drop (1–4 s stall) | — | — |
| **Sigstore Build Provenance** | **Yes** | No | No | No |

---

### Menu Walkthrough & Built-in ISP Engines

| Apps View (`Uygulamalar`) | Status & ISP Profiles (`Durum`) |
| :---: | :---: |
| <img src="assets/screenshot-apps.png" alt="SoloDPI Apps View" width="380" /> | <img src="assets/screenshot-status.png" alt="SoloDPI Status View" width="380" /> |

- **Apps View:** Toggle any running or pinned app independently, star favorites (`★`) so they stay pinned even when closed, monitor real per-app packet activity via the **Live Silver Traffic Pulse**, or switch to **System-Wide (`Tüm Sistem`)** with one click. Multi-process apps (Discord, Chrome, Brave) are grouped by `.exe` path so all *Network Service* child processes are automatically covered.
- **Status View:** Live 4-column telemetry (`DPI` · `DNS` · `NORMAL` · `QUIC→TCP`), instant **ISP Bypass Engine** switcher, Auto-Attach persistence, silent Windows Task Scheduler logon startup (`/RL HIGHEST --silent`), independent Yandex DNS toggle, `<1 ms` ICMP Port Unreachable QUIC → TCP fallback, and one-click `discord.com:443` reachability test (`Test Et`):

| SoloDPI Engine | DNS Toggle | Equivalent GoodbyeDPI-Turkey `.cmd` | Recommended For |
|---|:---:|---|---|
| **`-5 · TTL 5`** *(Default)* | On | `turkey_dnsredir.cmd` | Turk Telekom, TurkNet, Kablonet, Millenicom |
| **`-5 · Auto-TTL`** | On / Off | `alternative4` / `alternative2` | Networks where fixed `TTL=5` slows down certain sites (estimates hop distance from `SYN-ACK`) |
| **`-9 · BadSeq`** | On / Off | `alternative5` / `alternative6` | **Superonline Fiber** & CGNAT (preserves TTL; uses wrong Seq/Ack + corrupted TCP checksum + 2B reverse frag) |
| **`TTL 3`** | On / Off | `alternative3` / `alternative1` | Classic Superonline routes (`TTL=3` decoy without fragmentation) |

---

### Quick Start & Building from Source

Pick the package that fits your workflow from [**Releases**](https://github.com/barkns/SoloDPI/releases/latest):

| Package | Best For | Highlights |
|---|---|---|
| **`SoloDPI-v0.6.0-Setup.exe`** *(Recommended)* | Most Windows users | Native dark-mode Inno Setup 6 wizard (EN / TR), custom directory picker, optional silent logon task, clean **Settings → Apps** uninstall. |
| **`SoloDPI-v0.6.0-x64.msi`** | Lowest AV false-positive rate / Enterprise | Native Microsoft Windows Installer (WiX) package with silent deployment support (`msiexec /i SoloDPI-v0.6.0-x64.msi /qn`). |
| **`SoloDPI-v0.6.0-portable-win64.zip`** | Zero-install portable use | Unzip and run; settings and logs stay inside the app folder. |

#### Install via Scoop
```powershell
scoop install https://raw.githubusercontent.com/barkns/SoloDPI/main/scoop/solodpi.json
```

#### Build from Source
Requirements: **Windows 10/11 (x64)**, **Rust toolchain (MSVC)**, **Visual Studio C++ Build Tools**.

```powershell
git clone https://github.com/barkns/SoloDPI.git
cd SoloDPI
.\build.ps1
```
Run Clippy & unit tests (including WinDivert filter compilation and packet fragmentation tests):
```powershell
cargo clippy --all-targets -- -D warnings
cargo test
```

---

### Security, Verification & False Positives

Don't take *"it's virus-free"* on faith. Every SoloDPI release is independently and cryptographically verifiable (full guide in [`SECURITY.md`](SECURITY.md)):

- **GitHub Actions + Sigstore Build Provenance & CycloneDX SBOM:** Official releases (`Setup.exe`, `x64.msi`, portable `.zip`, and `SoloDPI.exe`) are compiled on GitHub's public `windows-latest` runners ([`.github/workflows/release.yml`](.github/workflows/release.yml)) — never uploaded privately from a personal PC — and attested with both **Sigstore Build Provenance** and a **CycloneDX 1.5 SBOM** (`SoloDPI-v0.6.0-sbom.cdx.json`). Inspect online at [attestations](https://github.com/barkns/SoloDPI/attestations) or verify locally:
  ```powershell
  gh attestation verify SoloDPI-v0.6.0-x64.msi --repo barkns/SoloDPI
  gh attestation verify SoloDPI-v0.6.0-Setup.exe --repo barkns/SoloDPI
  ```
- **SHA-256 Checksums (`SHA256SUMS.txt`):** Published alongside every release so you can verify file integrity via `Get-FileHash`.
- **Official Digitally Signed `WinDivert64.sys`:** Downloaded directly from [`basil00/WinDivert v2.2.2`](https://github.com/basil00/WinDivert/releases/tag/v2.2.2) with SHA-256 verification and valid kernel signature (`Get-AuthenticodeSignature WinDivert64.sys`). You can also drop in your own copy from `reqrypt.org`.
- **3 Dependencies · Zero Telemetry · Zero Phone-Home:** Only `windows-sys`, `serde`, and `serde_json` in [`Cargo.toml`](Cargo.toml). No HTTP clients, no analytics, no packers (`UPX`), and zero background connections.

<details>
<summary><b>FAQ (SmartScreen / VirusTotal False Positives, Anti-Cheat, Existing GoodbyeDPI Service)</b></summary>

- **Why does SmartScreen or VirusTotal sometimes flag it?**  
  Unsigned indie Windows `.exe` files trigger Windows SmartScreen (`More info → Run anyway`), and WinDivert's kernel packet driver triggers `RiskTool`/`HackTool` heuristics on some AV engines (the exact same false positives seen on GoodbyeDPI). Inspect all 9 readable Rust files or build locally with `.\build.ps1`.
- **Is it safe with online games / Anti-Cheat (Vanguard, VAC, Faceit)?**  
  In per-app mode, SoloDPI leaves unselected processes completely untouched — game packets never get modified.
- **Should I uninstall an existing GoodbyeDPI service first?**  
  Yes — run `service_remove.cmd` from your old GoodbyeDPI folder first so two WinDivert drivers don't compete.
</details>

---

### Credits & License

- Packet interception powered by [**WinDivert 2.2**](https://reqrypt.org/windivert.html) by `basil00` (LGPLv3 / GPLv2, dynamically loaded at runtime).
- DPI bypass strategies and Turkey ISP profiles inspired by [**GoodbyeDPI**](https://github.com/ValdikSS/GoodbyeDPI) by `ValdikSS` and [**GoodbyeDPI-Turkey**](https://github.com/cagritaskn/GoodbyeDPI-Turkey).
- Released under the [**MIT License**](LICENSE). Use responsibly and in accordance with your local laws.
