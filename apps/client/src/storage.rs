use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const SERVICE_NAME: &str = "Super Debate";
pub const DEFAULT_SERVER_URL: &str = "https://super-debate-api-9qh6.onrender.com";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub server_url: String,
    pub username: String,
    pub dark_mode: bool,
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server_url: DEFAULT_SERVER_URL.to_owned(),
            username: String::new(),
            dark_mode: true,
            language: "da".to_owned(),
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    ProjectDirs::from("dk", "Super Debate", "Super Debate")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

pub fn load_settings() -> Settings {
    let Some(path) = settings_path() else { return Settings::default(); };
    let mut settings = fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str::<Settings>(&contents).ok())
        .unwrap_or_default();

    // Migrate the old first-run default to the deployed Render API.
    // Custom server URLs are preserved.
    let old_local_default = settings.server_url.trim().trim_end_matches('/');
    if old_local_default == "http://localhost:10000"
        || old_local_default == "http://127.0.0.1:10000"
    {
        settings.server_url = DEFAULT_SERVER_URL.to_owned();
        let _ = save_settings(&settings);
    }

    settings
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


fn pending_update_path() -> Option<PathBuf> {
    ProjectDirs::from("dk", "Super Debate", "Super Debate")
        .map(|dirs| dirs.data_dir().join("pending-update.json"))
}

#[derive(Serialize, Deserialize)]
struct PendingUpdate {
    version: String,
    notes: String,
}

pub fn save_pending_update(version: &str, notes: &str) -> Result<(), String> {
    let path = pending_update_path().ok_or_else(|| "Kunne ikke finde appens datamappe.".to_owned())?;
    let parent = path.parent().ok_or_else(|| "Ugyldig sti til opdateringslog.".to_owned())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let pending = PendingUpdate { version: version.to_owned(), notes: notes.to_owned() };
    let bytes = serde_json::to_vec_pretty(&pending).map_err(|error| error.to_string())?;
    fs::write(path, bytes).map_err(|error| error.to_string())
}

pub fn take_pending_update() -> Option<(String, String)> {
    let path = pending_update_path()?;
    let contents = fs::read_to_string(&path).ok()?;
    let pending = serde_json::from_str::<PendingUpdate>(&contents).ok()?;
    let _ = fs::remove_file(path);
    Some((pending.version, pending.notes))
}

pub fn clear_pending_update() {
    if let Some(path) = pending_update_path() {
        let _ = fs::remove_file(path);
    }
}
