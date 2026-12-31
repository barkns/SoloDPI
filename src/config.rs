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

impl AppConfig {
    pub fn config_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("solodpi.config.json")))
            .unwrap_or_else(|| PathBuf::from("solodpi.config.json"))
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
