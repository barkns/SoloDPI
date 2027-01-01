# Changelog

## [v0.6.0] — 2027-01-01

### 🇹🇷 Yama Notları
- **Ultra-Düşük Bellek & `%0.0` CPU Mimarisi (`2.72 MB` → `~0.1–0.3 MB` RAM):** Kaliteden, animasyonlardan veya hiçbir özellikten ödün vermeden Görev Yöneticisi özel bellek kullanımı klasik arayüzsüz `goodbyedpi.exe` kıvamına indirildi:
  - **`SHGetFileInfoW` (`shell32`/COM/`windows.storage.dll`) & statik `comdlg32.dll` kaldırıldı:** Uygulama ikonları artık doğrudan `user32.dll` (`PrivateExtractIconsW`) ile DPI ölçeğine tam uyumlu ve sıfır COM yüküyle çıkarılıyor; `+ Ekle` dosya seçici yalnızca tıklandığında yüklenip serbest bırakılıyor (~150 daha az handle, `6.46 MB` → `1.65–2.12 MB` private commit).
  - **Boşta Sıfır-Kırpmalı `DibCanvas` Bırakma + `HeapCompact` + `K32EmptyWorkingSet`:** Animasyon durduktan 1 sn sonra veya odak dışına geçince DWM ekrandaki görüntüyü korurken özel piksel tamponu serbest bırakılır (`~0.03–0.26 MB` açık/boşta, `~0.03 MB` tepsi).
  - **Sıfır-Polling Olay Güdümlü Trafik Nabzı (`WM_ENGINE_PULSE`):** Eski `280 ms` polling zamanlayıcısı tamamen kaldırıldı; yalnızca gerçek DPI paketi veya aktif sekmede görünür sayaç değişimi olduğunda UI uyandırılır.
  - **Çekirdek Seviyesi `WINDIVERT_LAYER_FLOW` Filtresi & Sıfır-Thread Tüm Sistem Modu:** Uygulama bazlı modda FLOW katmanı yalnızca dışarı giden `443/80` (ve açıksa QUIC `443`) akışlarına daraltılarak alakasız soket uyanmaları **%95+** azaltıldı; Tüm Sistem modunda FLOW iş parçacığı hiç açılmaz. Paket sıcak yolu artık sıfır `String` tahsisli (`Copy` `FlowMatch` + kilitsiz `[AtomicU64; 64]` nabız).

### 🇬🇧 Patch Notes
- **Ultra-Low Memory & `0.0%` CPU Overhaul (`2.72 MB` → `~0.1–0.3 MB` RAM):** Matched headless CLI `goodbyedpi.exe` memory levels with zero compromise on UI crispness, 60 FPS animations, or features:
  - **Eliminated `SHGetFileInfoW` (`shell32`/COM/`windows.storage.dll`) & static `comdlg32.dll`:** App icons now extract directly via `user32.dll` `PrivateExtractIconsW` at exact DPI resolution; `+ Ekle` loads `comdlg32.dll` strictly on demand (~150 fewer handles, `6.46 MB` → `1.65–2.12 MB` private commit).
  - **Flicker-Free Idle `DibCanvas` Release + `HeapCompact` + `K32EmptyWorkingSet`:** Once animations settle (or window loses focus / hides to tray), DWM retains the rendered window while SoloDPI frees its private backbuffer (`~0.03–0.26 MB` open idle, `~0.03 MB` tray).
  - **Zero-Polling Event-Driven Pulse (`WM_ENGINE_PULSE`):** Removed the `280 ms` poll timer completely; the UI wakes only on real DPI traffic or visible counter updates, and pauses process scanning when unfocused.
  - **Kernel-Scoped `WINDIVERT_LAYER_FLOW` Filter & Zero-Flow-Thread Global Mode:** Cuts unrelated socket wakeups by **>95%** in per-app mode, skips the FLOW handle/thread entirely in System-Wide mode, and uses zero-allocation `Copy` `FlowMatch` + lock-free `[AtomicU64; 64]` pulse tracking on the packet hot path.

---

## [v0.5.0] — 2027-01-01

### 🇹🇷 Yama Notları
- **Yerel Microsoft `.msi` Kurulum Paketi (`SoloDPI-v0.5.0-x64.msi`):** Antivirüs yanlış pozitif (false positive) oranı en düşük Windows paketleme biçimi olan yerel Microsoft Windows Installer (WiX Toolset) paketi eklendi. Kurumsal ve sessiz kurulumu (`msiexec /i SoloDPI-v0.5.0-x64.msi /qn`) destekler.
- **Kriptografik CycloneDX 1.5 SBOM + Sigstore SBOM Kanıtı (`SoloDPI-v0.5.0-sbom.cdx.json`):** Her sürüm artık tüm bağımlılıkları (`windows-sys`, `serde`, `serde_json` + resmi `WinDivert 2.2.2`) içeren CycloneDX 1.5 yazılım malzeme listesi ve `actions/attest-sbom@v3` kriptografik mührüyle yayınlanır.
- **Scoop Paketi & WinGet Hazırlığı:** Tek komutla kurulum için resmi Scoop manifesti (`scoop/solodpi.json`) ve `microsoft/winget-pkgs` gönderimi için `winget/submit-winget.ps1` eklendi.
- **Geliştirilmiş Kurulu Mod Algılaması:** `src/config.rs` artık Inno Setup (`unins000.exe`), WiX MSI (`.installed`) veya `Program Files` altındaki kurulumları otomatik algılayarak kullanıcı ayarlarını `%APPDATA%\SoloDPI` altında korur.

### 🇬🇧 Patch Notes
- **Native Microsoft `.msi` Installer (`SoloDPI-v0.5.0-x64.msi`):** Added a native WiX Toolset Windows Installer package for the lowest antivirus false-positive rate and silent enterprise deployment (`msiexec /i SoloDPI-v0.5.0-x64.msi /qn`).
- **CycloneDX 1.5 SBOM + Sigstore SBOM Attestation (`SoloDPI-v0.5.0-sbom.cdx.json`):** Every release now publishes a full CycloneDX 1.5 Software Bill of Materials cryptographically bound to `.msi`, `Setup.exe`, portable `.zip`, and `SoloDPI.exe` via `actions/attest-sbom@v3`.
- **Scoop Support & WinGet Submission Helper:** Added a day-1 Scoop manifest (`scoop/solodpi.json`) with `checkver`/`autoupdate` and `winget/submit-winget.ps1` for `microsoft/winget-pkgs`.
- **Enhanced Installed-Mode Detection:** `src/config.rs` now detects Inno Setup (`unins000.exe`), WiX MSI (`.installed`), and `Program Files` paths to keep settings in `%APPDATA%\SoloDPI` across upgrades while preserving portable mode for ZIP and Scoop installs.

---

## [v0.4.0] — 2027-01-01

### 🇹🇷 Yama Notları
- **Tek Dosya Windows Kurulumu (`SoloDPI-v0.4.0-Setup.exe`):** Artık ZIP ayıklamaya gerek yok. Yerel koyu temalı (Inno Setup 6 `modern dark`) kurulum sihirbazıyla istediğiniz klasöre kurun (varsayılan `C:\Program Files\SoloDPI`), Başlat Menüsü / Masaüstü kısayollarını otomatik oluşturun ve istediğinizde Windows **Ayarlar → Uygulamalar** altından tek tıkla kaldırın.
- **Akıllı Ayar & Günlük Saklama (`%APPDATA%\SoloDPI`):** Kurulumlu sürümde ayarlarınız (`solodpi.config.json`) ve günlükleriniz `%APPDATA%\SoloDPI` altında saklanır; sürüm güncellemelerinde sık kullanılanlarınız ve seçili uygulamalarınız silinmez. Taşınabilir ZIP sürümü ise tam taşınabilir kalır.
- **Kriptografik Doğrulama:** `SoloDPI-v0.4.0-Setup.exe`, `SoloDPI-v0.4.0-portable-win64.zip` ve `SoloDPI.exe` doğrudan GitHub sunucularında derlenip Sigstore ile mühürlenir; kurulum betiği ([`installer/SoloDPI.iss`](installer/SoloDPI.iss)) sıfır gizli Pascal koduyla tamamen açıktır.

### 🇬🇧 Patch Notes
- **Single-EXE Windows Setup Installer (`SoloDPI-v0.4.0-Setup.exe`):** Native dark-mode Inno Setup 6 installer (`WizardStyle=modern dark`) with custom directory picker (default `C:\Program Files\SoloDPI`), Start Menu / Desktop / optional silent-logon tasks, and clean Windows **Settings → Apps** uninstaller (stops SoloDPI & removes scheduled task cleanly).
- **Smart Installed vs. Portable Data Path:** Installed copies store config and logs in `%APPDATA%\SoloDPI` so upgrades preserve favorites and selected apps; portable ZIP copies keep everything next to `SoloDPI.exe`.
- **Full Sigstore Provenance:** `SoloDPI-v0.4.0-Setup.exe`, `SoloDPI-v0.4.0-portable-win64.zip`, and `SoloDPI.exe` are built and attested on GitHub Actions with `SHA256SUMS.txt`.

---

## [v0.3.1] — 2027-01-01

### 🇹🇷 Yama Notları
- **Düzeltme — `DNS Yönlendirme` kapalıyken `Test Et`:** DNS yönlendirme kapatıldığında erişim testi artık sabit `77.88.8.8:1253` yerine doğrudan Windows sistem DNS'ini kullanarak doğru sonuç verir.
- **Düzeltme — IPv6 DNS Yanıt Portu:** Gelen IPv6 DNS yanıt kontrolü açıkça `DNS_V6_PORT` ile eşleştirildi.
- **Güvenlik & Gizlilik — Derleme Yolu Temizliği (`--remap-path-prefix`):** Release derlemesinde ikili dosya içine yerel kullanıcı yolu gömülmesi tamamen engellendi.
- **Güvenlik & Şeffaflık:** GitHub Actions CI (`cargo clippy -D warnings` + 11/11 test), Sigstore Build Provenance kriptografik imzalama (`actions/attest-build-provenance@v3`), `SHA256SUMS.txt` ve `SECURITY.md` eklendi.
- **Dokümantasyon:** Gerçek 20 FPS uygulama demo GIF'i, Mermaid trafik yönlendirme şeması, tam kapsamlı İngilizce rehber ve katlanabilir SSS eklendi.

### 🇬🇧 Patch Notes
- **Fix — Reachability Test (`Test Et`) with DNS Redirect Off:** When DNS redirection is disabled, the built-in `discord.com` test now resolves via Windows system DNS instead of forcing `77.88.8.8:1253`.
- **Fix — IPv6 DNS Reply Port Check:** Inbound IPv6 DNS replies now explicitly match `DNS_V6_PORT`.
- **Privacy & Reproducibility (`--remap-path-prefix`):** Stripped local build-machine paths from release binaries.
- **Security & CI:** Added GitHub Actions CI with strict Clippy lints (`-D warnings`), Sigstore build provenance attestations (`v3`, native Node 24), `SHA256SUMS.txt`, and `SECURITY.md`.
- **Docs:** Added live 20 FPS app demo GIF, Mermaid routing diagram, full English parity, and collapsible FAQ.

---

## [v0.3.0] — 2027-01-01

- İlk halka açık sürüm: Saf Rust + yerel Win32 arayüz (`~625 KB`, `%0.0` boşta CPU, `~1.9 MB` tepsi RAM).
- Çoklu uygulama bazlı DPI yönlendirme + tek tık Tüm Sistem modu + canlı trafik nabzı.
- Tüm Türkiye İSS profilleri: `-5 · TTL 5`, `-5 · Auto-TTL`, `-9 · BadSeq`, `TTL 3` + bağımsız Yandex DNS yönlendirme + `<1 ms` ICMP Port Unreachable QUIC → TCP geçişi.
- Sık Kullanılanlar, Otomatik Bağlanma, Windows ile Tepside Sessiz Başlatma ve özel monokrom logo.
