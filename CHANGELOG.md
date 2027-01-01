# Changelog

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
