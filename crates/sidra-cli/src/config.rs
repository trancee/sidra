//! The config file (spec §3.14): defaults for flags, validated at the boundary.

use std::io::Read;
use std::path::{Path, PathBuf};

use sidra_player::{CombinedPreset, Config, FilterPreset, Preset};
use toml::Value;

/// The config schema this build reads.
const VERSION: i64 = 1;
/// The largest config file read.
const MAX_LEN: u64 = 64 * 1024;

/// The config file's settings; `None` where it sets nothing.
#[derive(Default)]
pub struct Settings {
    /// The System ROM directory.
    pub roms: Option<PathBuf>,
    /// The Songlengths.md5 database.
    pub songlengths: Option<PathBuf>,
    /// The output device's name or 1-based index.
    pub device: Option<String>,
    /// The sample rate in Hz.
    pub rate: Option<u32>,
    /// Every chip's filter preset.
    pub filter: Option<FilterPreset>,
    /// Every chip's combined-waveform preset.
    pub combined: Option<CombinedPreset>,
}

/// `$XDG_CONFIG_HOME/sidra/config.toml`, or `~/.config/sidra/config.toml` when
/// `XDG_CONFIG_HOME` is unset or empty.
fn path() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(xdg) => PathBuf::from(xdg),
        None => home()?.join(".config"),
    };
    Some(base.join("sidra").join("config.toml"))
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Reads the config file; none at all is no settings.
pub fn load() -> Result<Settings, String> {
    let Some(path) = path() else {
        return Ok(Settings::default());
    };
    let file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut bytes = Vec::new();
    file.take(MAX_LEN + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    parse(&bytes, dir, home().as_deref()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Validates a config file read from `dir`; `home` expands a leading `~`.
fn parse(bytes: &[u8], dir: &Path, home: Option<&Path>) -> Result<Settings, String> {
    if bytes.len() as u64 > MAX_LEN {
        return Err(format!("larger than {} KiB", MAX_LEN / 1024));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8".to_string())?;
    let mut table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    match table.remove("version") {
        Some(Value::Integer(VERSION)) => {}
        Some(Value::Integer(n)) => {
            return Err(format!(
                "`version = {n}` is not supported; this sidra reads version {VERSION}"
            ));
        }
        Some(_) => return Err("`version` must be an integer".into()),
        None => return Err(format!("missing `version = {VERSION}`")),
    }
    let mut settings = Settings::default();
    for (key, value) in table {
        match key.as_str() {
            "roms" => settings.roms = Some(resolve(&string(&key, value)?, dir, home)?),
            "songlengths" => {
                settings.songlengths = Some(resolve(&string(&key, value)?, dir, home)?);
            }
            "device" => settings.device = Some(device(value)?),
            "rate" => settings.rate = Some(rate(value)?),
            "filter" => settings.filter = Some(preset(&key, value)?),
            "combined" => settings.combined = Some(preset(&key, value)?),
            _ => return Err(format!("unknown key `{key}`")),
        }
    }
    Ok(settings)
}

fn string(key: &str, value: Value) -> Result<String, String> {
    match value {
        Value::String(s) => Ok(s),
        _ => Err(format!("`{key}` must be a string")),
    }
}

fn device(value: Value) -> Result<String, String> {
    match value {
        Value::String(name) => Ok(name),
        Value::Integer(n) if n >= 1 => Ok(n.to_string()),
        _ => Err("`device` must be a device name or a number from 1".into()),
    }
}

fn rate(value: Value) -> Result<u32, String> {
    let range = Config::RATES;
    match value {
        Value::Integer(n) if u32::try_from(n).is_ok_and(|n| range.contains(&n)) => Ok(n as u32),
        _ => Err(format!(
            "`rate` must be an integer from {} to {} (Hz)",
            range.start(),
            range.end()
        )),
    }
}

fn preset<T: Preset>(key: &str, value: Value) -> Result<T, String> {
    let name = string(key, value)?;
    T::from_name(&name).ok_or_else(|| {
        let names: Vec<_> = T::ALL.iter().map(|p| p.name()).collect();
        format!("`{key} = \"{name}\"` is not one of {}", names.join(", "))
    })
}

/// A path relative to the config file's directory, with a leading `~/` meaning `$HOME`.
fn resolve(text: &str, dir: &Path, home: Option<&Path>) -> Result<PathBuf, String> {
    let rest = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest.trim_start_matches('/'),
        _ => return Ok(dir.join(text)),
    };
    match home {
        Some(home) => Ok(home.join(rest)),
        None => Err(format!("`{text}` starts with ~ but $HOME is not set")),
    }
}
