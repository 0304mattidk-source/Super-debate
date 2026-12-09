use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const SERVICE_NAME: &str = "Super Debate";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub server_url: String,
    pub username: String,
    pub dark_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server_url: "http://localhost:10000".to_owned(),
            username: String::new(),
            dark_mode: true,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    ProjectDirs::from("dk", "Super Debate", "Super Debate")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

pub fn load_settings() -> Settings {
    let Some(path) = settings_path() else { return Settings::default(); };
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let path = settings_path().ok_or_else(|| "Kunne ikke finde Windows' appdatamappe.".to_owned())?;
    let parent = path.parent().ok_or_else(|| "Ugyldig indstillingssti.".to_owned())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let contents = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
    fs::write(path, contents).map_err(|error| error.to_string())
}

pub fn save_token(username: &str, token: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE_NAME, username).map_err(|error| error.to_string())?;
    entry.set_password(token).map_err(|error| error.to_string())
}

pub fn load_token(username: &str) -> Option<String> {
    keyring::Entry::new(SERVICE_NAME, username).ok()?.get_password().ok()
}

pub fn delete_token(username: &str) {
    if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, username) {
        let _ = entry.delete_credential();
    }
}
