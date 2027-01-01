# Güvenlik ve Doğrulama Politikası / Security & Verification Policy

## 🇹🇷 Türkçe — SoloDPI'ın Temiz ve Değiştirilmemiş Olduğunu Nasıl Doğrularsınız?

Sadece *"virüssüzdür, güvenin"* demek yetmez. SoloDPI'ın her sürümü kullanıcı tarafından bağımsız ve kriptografik olarak doğrulanabilir:

### 1. GitHub Actions + Sigstore Kriptografik Derleme Kanıtı (Build Provenance)
Resmi Release paketlerindeki `SoloDPI.exe` dosyası geliştiricinin kişisel bilgisayarında değil, doğrudan **GitHub'ın herkese açık `windows-latest` sunucularında** [.github/workflows/release.yml](.github/workflows/release.yml) akışıyla derlenir, resmi `basil00/WinDivert v2.2.2` sürücüsünü SHA-256 doğrulamasıyla indirir ve **Sigstore / GitHub Artifact Attestations** ile kriptografik olarak mühürlenir.

- **Tarayıcıdan (komut yazmadan) kontrol:** [github.com/barkns/SoloDPI/attestations](https://github.com/barkns/SoloDPI/attestations) sayfasından her sürümün imzalı derleme kaydını görebilirsiniz.
- **Komut satırından kriptografik doğrulama** (GitHub CLI yoksa `winget install GitHub.Cli`):
  ```powershell
  gh attestation verify SoloDPI.exe --repo barkns/SoloDPI
  gh attestation verify SoloDPI-v0.3.1-win64.zip --repo barkns/SoloDPI
  ```
Doğrulama başarılı olduğunda, elinizdeki dosyanın bu repodaki herkese açık kaynak koddan, GitHub sunucularında hiçbir müdahale olmadan üretildiği matematiksel olarak kanıtlanır.

### 2. SHA-256 Bütünlük Kontrolü
Her sürümde `SHA256SUMS.txt` dosyası yayınlanır. PowerShell ile karşılaştırabilirsiniz:
```powershell
Get-FileHash SoloDPI.exe, WinDivert.dll, WinDivert64.sys -Algorithm SHA256
```

### 3. Resmi Dijital İmzalı `WinDivert64.sys` Sürücüsü
Paketteki `WinDivert64.sys`, resmi açık kaynak [WinDivert 2.2.2](https://github.com/basil00/WinDivert/releases/tag/v2.2.2) sürücüsüdür ve geçerli Windows çekirdek imzasına (`Status: Valid`) sahiptir:
```powershell
Get-AuthenticodeSignature WinDivert64.sys
```
Dilerseniz paketteki `WinDivert.dll` ve `WinDivert64.sys` dosyalarını silip doğrudan [reqrypt.org/windivert.html](https://reqrypt.org/windivert.html) adresinden kendiniz indirip koyabilirsiniz.

### 4. Sıfır Telemetri, Sıfır Arka Plan Bağlantısı, Yalnızca 3 Bağımlılık
- [`Cargo.toml`](Cargo.toml) yalnızca 3 çalışma zamanı bağımlılığı içerir: `windows-sys`, `serde`, `serde_json` (`build.rs` için yalnızca derleme aşamasında `winres`).
- Kodda hiçbir HTTP istemcisi (`reqwest`/`hyper`), analitik SDK'sı, güncelleme sunucusu, şifreleyici veya paketleyici (`UPX`) bulunmaz.
- SoloDPI geliştiriciye veya dış bir sunucuya **asla veri göndermez**. Uygulamanın kendisinin dışarıya yaptığı tek ağ işlemi, siz elle **`Test Et`** tuşuna bastığınızda `discord.com:443` (ve DNS Yönlendirme açıksa `77.88.8.8:1253`) adresine gönderilen tek bir erişim testidir.

### 5. Antivirüs / SmartScreen / VirusTotal Neden Uyarı Verebilir?
1. **Windows SmartScreen ("Bilinmeyen Yayımcı"):** Ticari EV kod imzalama sertifikaları yıllık yüzlerce dolar tuttuğu için bağımsız açık kaynak Windows uygulamalarının tamamı ilk dönemlerde bu uyarıyı gösterir (`Ek Bilgi → Yine de Çalıştır`).
2. **WinDivert Sürücüsü (`RiskTool` / `HackTool` / `PUP`):** WinDivert çekirdek seviyesinde ağ paketlerini okuduğu için bazı antivirüsler (özellikle Kaspersky ve birkaç VirusTotal motoru) GoodbyeDPI dahil tüm WinDivert araçlarını sezgisel olarak işaretler.
3. **İşlem Listeleme ve Başlangıç Görevi API'leri:** Uygulama bazlı yönlendirme için çalışan `.exe` yollarını okuması (`OpenProcess`) ve kullanıcı açarsa başlangıç görevi eklemesi (`schtasks.exe`) makine öğrenimi tabanlı tarayıcılarda (`Wacatac.B!ml` vb.) yanlış pozitif üretebilir.

### 6. Sıfır Güven (Zero-Trust) Seçeneği: Kendiniz Derleyin
Hiçbir hazır `.exe`'ye güvenmek zorunda değilsiniz. Proje yalnızca **9 küçük, okunabilir Rust dosyasından** oluşur; inceleyip saniyeler içinde kendi bilgisayarınızda derleyebilirsiniz:
```powershell
git clone https://github.com/barkns/SoloDPI.git
cd SoloDPI
.\build.ps1
```

---

## 🇬🇧 English — How to Independently Verify SoloDPI

Never rely on "trust me" claims for Windows executables. SoloDPI provides verifiable cryptographic proof at every layer:

1. **GitHub Actions + Sigstore Build Provenance:** Official release binaries are compiled on GitHub's public `windows-latest` runners via [.github/workflows/release.yml](.github/workflows/release.yml) (never uploaded from a private machine), bundle official SHA-256 verified `basil00/WinDivert v2.2.2`, and are cryptographically attested with Sigstore (`actions/attest-build-provenance`).
   - Inspect in browser: [github.com/barkns/SoloDPI/attestations](https://github.com/barkns/SoloDPI/attestations)
   - Verify locally via CLI (`winget install GitHub.Cli`):
     ```powershell
     gh attestation verify SoloDPI.exe --repo barkns/SoloDPI
     gh attestation verify SoloDPI-v0.3.1-win64.zip --repo barkns/SoloDPI
     ```
2. **SHA-256 Checksums:** Every release includes `SHA256SUMS.txt`. Verify locally via `Get-FileHash`.
3. **Officially Signed `WinDivert64.sys`:** Verify via `Get-AuthenticodeSignature WinDivert64.sys` (`Status: Valid`), or replace it directly with fresh files from [reqrypt.org/windivert.html](https://reqrypt.org/windivert.html).
4. **Minimal Attack Surface (3 Crates, Zero Telemetry):** Only `windows-sys`, `serde`, and `serde_json` — zero HTTP clients, zero telemetry, zero obfuscation/packers (`UPX`), and zero background connections.
5. **Why False Positives Occur:** Unsigned indie Windows executables trigger SmartScreen (`More info → Run anyway`); WinDivert's kernel packet-interception driver triggers `RiskTool`/`HackTool` heuristics on some VirusTotal engines (the exact same false positives seen on GoodbyeDPI); and process/task-scheduler Win32 APIs can trigger generic ML detections (`Wacatac`).
6. **Build From Source:** Inspect all 9 readable Rust source files and compile locally in seconds with `.\build.ps1` or `cargo build --release`.

### Reporting a Vulnerability / Güvenlik Açığı Bildirimi
If you discover a security issue or packet-handling bug, please report it via GitHub Security Advisories or open an Issue with reproduction steps.
