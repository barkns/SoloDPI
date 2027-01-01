use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// DPI bypass strategy presets matching all Turkey ISP workarounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DpiProfile {
    /// -5 --set-ttl 5 (default: Turk Telekom, TurkNet, Kablonet, Millenicom)
    #[default]
    TurkeyStandard,
    /// -5 --auto-ttl (dynamic hop-distance TTL + 2-byte reverse frag; avoids TTL slowdowns)
    AutoTtl5,
    /// -9 --wrong-chksum --wrong-seq (Superonline Fiber & CGNAT; no low-TTL drop)
    Superonline9,
    /// --set-ttl 3 (classic Superonline low-TTL fake packet without reverse frag)
    SuperonlineTtl3,
}

impl DpiProfile {
    pub const ALL: [DpiProfile; 4] = [
        DpiProfile::TurkeyStandard,
        DpiProfile::AutoTtl5,
        DpiProfile::Superonline9,
        DpiProfile::SuperonlineTtl3,
    ];

    pub fn short_label(self) -> &'static str {
        match self {
            DpiProfile::TurkeyStandard => "-5 · TTL 5",
            DpiProfile::AutoTtl5 => "-5 · Auto-TTL",
            DpiProfile::Superonline9 => "-9 · BadSeq",
            DpiProfile::SuperonlineTtl3 => "TTL 3",
        }
    }

    pub fn status_tag(self) -> &'static str {
        match self {
            DpiProfile::TurkeyStandard => "-5 · ttl 5",
            DpiProfile::AutoTtl5 => "-5 · auto-ttl",
            DpiProfile::Superonline9 => "-9 · badseq",
            DpiProfile::SuperonlineTtl3 => "ttl 3",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            DpiProfile::TurkeyStandard => {
                "Standart Türkiye profili (TT, TurkNet, Kablonet) · TTL=5 sahte paket + 2B ters parçalama"
            }
            DpiProfile::AutoTtl5 => {
                "Alternatif 2/4 · Otomatik mesafe TTL + 2B ters parçalama (bazı siteler yavaşsa deneyin)"
            }
            DpiProfile::Superonline9 => {
                "Alternatif 5/6 (Superonline) · Yanlış Seq/Checksum + 2B ters parçalama (TTL değiştirmez)"
            }
            DpiProfile::SuperonlineTtl3 => {
                "Alternatif 1/3 (Superonline) · Düşük TTL=3 sahte paket (parçalamasız klasik yöntem)"
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedApp {
    pub exe_path: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub global_mode: bool,
    #[serde(default)]
    pub dpi_profile: DpiProfile,
    #[serde(default = "default_true")]
    pub auto_attach: bool,
    #[serde(default)]
    pub last_active_keys: Vec<String>,
    #[serde(default)]
    pub favorites: Vec<PinnedApp>,
    pub dns_redir_enabled: bool,
    pub block_quic_for_targets: bool,
    pub minimize_to_tray: bool,
    pub pinned_apps: Vec<PinnedApp>,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            global_mode: false,
            dpi_profile: DpiProfile::TurkeyStandard,
            auto_attach: true,
            last_active_keys: Vec::new(),
            favorites: Vec::new(),
            dns_redir_enabled: true,
            block_quic_for_targets: true,
            minimize_to_tray: true,
            pinned_apps: Vec::new(),
        }
    }
}

/// Returns the active data directory for config and logs.
/// Installed copies (Inno Setup `unins000.exe`, MSI `.installed` marker, or residing under
/// `Program Files`) store user data in `%APPDATA%\SoloDPI` so upgrades keep preferences;
/// portable copies keep everything alongside `SoloDPI.exe`.
pub fn app_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return resolve_data_dir(
            dir,
            std::env::var("APPDATA").ok().as_deref(),
            std::env::var("ProgramFiles").ok().as_deref(),
            std::env::var("ProgramFiles(x86)").ok().as_deref(),
        );
    }
    PathBuf::from(".")
}

fn is_under_dir(path: &std::path::Path, base: Option<&str>) -> bool {
    let Some(base) = base.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let p = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let b = base
        .trim()
        .trim_end_matches('\\')
        .replace('/', "\\")
        .to_lowercase();
    p == b || p.starts_with(&format!("{b}\\"))
}

fn resolve_data_dir(
    exe_dir: &std::path::Path,
    appdata_env: Option<&str>,
    pf64_env: Option<&str>,
    pf32_env: Option<&str>,
) -> PathBuf {
    let is_installed = exe_dir.join("unins000.exe").exists()
        || exe_dir.join(".installed").exists()
        || is_under_dir(exe_dir, pf64_env)
        || is_under_dir(exe_dir, pf32_env);

    if is_installed
        && let Some(appdata) = appdata_env
        && !appdata.trim().is_empty()
    {
        let dir = PathBuf::from(appdata).join("SoloDPI");
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    exe_dir.to_path_buf()
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        app_data_dir().join("solodpi.config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = std::fs::read_to_string(&path)
            && let Ok(cfg) = serde_json::from_str::<AppConfig>(&content)
        {
            return cfg;
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_switches_between_portable_and_installed() {
        let base = std::env::temp_dir().join("solodpi_test_datadir_v5");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let fake_appdata = base.join("roaming");
        let appdata_str = fake_appdata.display().to_string();

        // 1. Portable mode: no markers and not inside Program Files
        assert_eq!(
            resolve_data_dir(&base, Some(&appdata_str), Some(r"C:\Program Files"), None),
            base
        );

        // 2. Program Files auto-detection (even without marker)
        assert_eq!(
            resolve_data_dir(
                std::path::Path::new(r"C:\Program Files\SoloDPI"),
                Some(&appdata_str),
                Some(r"C:\Program Files"),
                None
            ),
            fake_appdata.join("SoloDPI")
        );

        // 3. MSI installed mode (.installed marker on custom drive)
        std::fs::write(base.join(".installed"), b"").unwrap();
        assert_eq!(
            resolve_data_dir(&base, Some(&appdata_str), Some(r"C:\Program Files"), None),
            fake_appdata.join("SoloDPI")
        );
        let _ = std::fs::remove_file(base.join(".installed"));

        // 4. Inno Setup installed mode (unins000.exe on custom drive)
        std::fs::write(base.join("unins000.exe"), b"").unwrap();
        assert_eq!(
            resolve_data_dir(&base, Some(&appdata_str), Some(r"C:\Program Files"), None),
            fake_appdata.join("SoloDPI")
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
