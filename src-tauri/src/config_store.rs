use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UserConfig {
    #[serde(default)]
    pub blueprints_dir: Option<String>,
    #[serde(default)]
    pub docs_path: Option<String>,
}

/// Resolve the persistent user data directory:
/// 1. `<exe_dir>/data` (portable mode) if writable
/// 2. Fallback: `%LOCALAPPDATA%\SatisfactoryBlueprintMaker`
pub fn resolve_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let portable = exe_dir.join("data");
            if std::fs::create_dir_all(&portable).is_ok() {
                let probe = portable.join(".write_probe");
                if std::fs::write(&probe, b"ok").is_ok() {
                    let _ = std::fs::remove_file(&probe);
                    return portable;
                }
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local_app).join("SatisfactoryBlueprintMaker");
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    PathBuf::from("data")
}

/// Resolve bundled read-only resources (`Machine_ref/`, `data/metadata.json`).
/// Checks `<exe_dir>/resources`, `<exe_dir>`, and dev workspace paths.
pub fn resolve_resources_dir() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources"));
            candidates.push(dir.to_path_buf());
            if let Some(p) = dir.parent() {
                candidates.push(p.join("resources"));
                if let Some(pp) = p.parent() {
                    candidates.push(pp.join("resources"));
                    if let Some(ppp) = pp.parent() {
                        candidates.push(ppp.join("resources"));
                    }
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("resources"));
        if let Some(p) = cwd.parent() {
            candidates.push(p.join("resources"));
        }
    }
    for c in &candidates {
        if c.join("Machine_ref").is_dir() {
            return c.clone();
        }
    }
    candidates.into_iter().next().unwrap_or_else(|| PathBuf::from("resources"))
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.json")
}

/// Migrate existing `config.json` from parent/source folder on first run if present.
pub fn maybe_migrate_legacy_config(data_dir: &Path) {
    let dst = config_path(data_dir);
    if dst.exists() {
        return;
    }
    let mut legacy_candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            legacy_candidates.push(dir.join("config.json"));
            if let Some(p) = dir.parent() {
                legacy_candidates.push(p.join("config.json"));
                if let Some(pp) = p.parent() {
                    legacy_candidates.push(pp.join("config.json"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        legacy_candidates.push(cwd.join("config.json"));
        if let Some(p) = cwd.parent() {
            legacy_candidates.push(p.join("config.json"));
        }
    }
    for src in legacy_candidates {
        if src != dst && src.is_file() {
            let _ = std::fs::copy(&src, &dst);
            break;
        }
    }
}

pub fn load_config(data_dir: &Path) -> UserConfig {
    maybe_migrate_legacy_config(data_dir);
    let path = config_path(data_dir);
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(cfg) = serde_json::from_str::<UserConfig>(&text) {
            return cfg;
        }
    }
    UserConfig::default()
}

pub fn save_config(data_dir: &Path, cfg: &UserConfig) -> Result<(), String> {
    std::fs::create_dir_all(data_dir)
        .map_err(|e| format!("Failed to create data dir: {}", e))?;
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    std::fs::write(config_path(data_dir), text)
        .map_err(|e| format!("Failed to write config.json: {}", e))
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub fn find_blueprints_root(data_dir: &Path) -> Option<PathBuf> {
    let cfg = load_config(data_dir);
    if let Some(custom) = cfg.blueprints_dir {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Some(home) = user_home() {
        let candidates = [
            home.join("AppData").join("Local").join("FactoryGame").join("Saved").join("SaveGames").join("blueprints"),
            home.join(".config").join("Epic").join("FactoryGame").join("Saved").join("SaveGames").join("blueprints"),
        ];
        for p in candidates {
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_docs_path(data_dir: &Path) -> Option<PathBuf> {
    let cfg = load_config(data_dir);
    if let Some(custom) = cfg.docs_path {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }
    let rel = PathBuf::from("CommunityResources").join("Docs").join("en-US.json");
    let mut candidates = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Satisfactory").join(&rel),
        PathBuf::from(r"C:\Program Files\Epic Games\SatisfactoryEarlyAccess").join(&rel),
        PathBuf::from(r"C:\Program Files\Epic Games\Satisfactory").join(&rel),
    ];
    for drive in ["C", "D", "E", "F", "G"] {
        candidates.push(PathBuf::from(format!(r"{}:\SteamLibrary\steamapps\common\Satisfactory", drive)).join(&rel));
        candidates.push(PathBuf::from(format!(r"{}:\Games\Satisfactory", drive)).join(&rel));
    }
    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }
    None
}
