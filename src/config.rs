use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";

fn default_base_url() -> String {
    DEFAULT_BASE_URL.to_string()
}

/// Key, base URL, and model. The key is redacted in [`Debug`] output.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            api_key: String::new(),
            model: String::new(),
        }
    }
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .finish()
    }
}

impl Config {
    pub fn is_ready(&self) -> bool {
        !self.api_key.trim().is_empty()
            && !self.model.trim().is_empty()
            && !self.base_url.trim().is_empty()
    }

    pub fn trimmed(&self) -> Self {
        let base_url = self.base_url.trim().to_string();
        Self {
            base_url: if base_url.is_empty() {
                DEFAULT_BASE_URL.to_string()
            } else {
                base_url
            },
            api_key: self.api_key.trim().to_string(),
            model: self.model.trim().to_string(),
        }
    }

    pub fn model_label(&self) -> String {
        let model = self.model.trim();
        if model.is_empty() {
            "no model".to_string()
        } else {
            model.to_string()
        }
    }

    /// Host only, for the header. Never the key.
    pub fn host_label(&self) -> String {
        reqwest::Url::parse(self.base_url.trim())
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
            .unwrap_or_else(|| "custom endpoint".to_string())
    }
}

/// Values that override the file when they are non-empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overlay {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
}

impl Overlay {
    pub fn from_env() -> Self {
        Self {
            base_url: nonempty_env("MISS_MINUTES_BASE_URL"),
            api_key: nonempty_env("MISS_MINUTES_API_KEY"),
            model: nonempty_env("MISS_MINUTES_MODEL"),
        }
    }
}

fn nonempty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn apply_overlay(mut config: Config, overlay: Overlay) -> Config {
    if let Some(base_url) = overlay.base_url {
        config.base_url = base_url;
    }
    if let Some(api_key) = overlay.api_key {
        config.api_key = api_key;
    }
    if let Some(model) = overlay.model {
        config.model = model;
    }
    config
}

pub fn config_path() -> PathBuf {
    config_home().join("miss-minutes").join("config.toml")
}

fn config_home() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".config"))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

pub fn load() -> Result<Config, String> {
    Ok(apply_overlay(
        load_from(&config_path())?,
        Overlay::from_env(),
    ))
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|err| format!("could not read {}: {err}", path.display()))?;
    let config: Config =
        toml::from_str(&text).map_err(|err| format!("config is not valid TOML: {err}"))?;
    Ok(config.trimmed())
}

pub fn save(config: &Config) -> Result<(), String> {
    save_to(&config_path(), config)
}

pub fn save_to(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("could not create {}: {err}", parent.display()))?;
    }
    let config = config.trimmed();
    let text =
        toml::to_string_pretty(&config).map_err(|err| format!("could not write config: {err}"))?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|err| format!("could not open {}: {err}", path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|err| format!("could not write {}: {err}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|err| format!("could not lock down {}: {err}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "miss-minutes-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn debug_redacts_the_key() {
        let config = Config {
            base_url: DEFAULT_BASE_URL.to_string(),
            api_key: "super-secret-key-xyz".to_string(),
            model: "gpt-4o-mini".to_string(),
        };
        let rendered = format!("{config:?}");
        assert!(!rendered.contains("super-secret-key-xyz"));
        assert!(rendered.contains("<redacted>"));
        assert!(rendered.contains("gpt-4o-mini"));
    }

    #[test]
    fn round_trip_and_file_mode() {
        let dir = scratch("config");
        let path = dir.join("config.toml");
        let config = Config {
            base_url: "http://127.0.0.1:9/v1".to_string(),
            api_key: "super-secret-key-xyz".to_string(),
            model: "desk-model".to_string(),
        };
        save_to(&path, &config).unwrap();
        let loaded = load_from(&path).unwrap();
        assert_eq!(loaded, config);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_the_default_desk() {
        let dir = scratch("missing");
        let loaded = load_from(&dir.join("nope.toml")).unwrap();
        assert_eq!(loaded.base_url, DEFAULT_BASE_URL);
        assert!(loaded.api_key.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_replaces_only_what_is_set() {
        let config = Config {
            base_url: DEFAULT_BASE_URL.to_string(),
            api_key: "file-key".to_string(),
            model: "file-model".to_string(),
        };
        let overlaid = apply_overlay(
            config,
            Overlay {
                base_url: None,
                api_key: Some("env-key".to_string()),
                model: Some("env-model".to_string()),
            },
        );
        assert_eq!(overlaid.api_key, "env-key");
        assert_eq!(overlaid.model, "env-model");
        assert_eq!(overlaid.base_url, DEFAULT_BASE_URL);
    }

    #[test]
    fn host_label_hides_the_path_and_the_key() {
        let config = Config {
            base_url: "https://api.openai.com/v1".to_string(),
            api_key: "super-secret-key-xyz".to_string(),
            model: "m".to_string(),
        };
        assert_eq!(config.host_label(), "api.openai.com");
    }
}
