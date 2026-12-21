use std::{
    fs,
    io::{Read, Write},
    net::IpAddr,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{document::Document, network::FoundPrinter, protocol::Cut};

const MAX_DOCUMENT: u64 = 24 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub address: IpAddr,
    #[serde(default = "default_community")]
    pub community: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_id: Option<String>,
}

fn default_community() -> String {
    crate::network::DEFAULT_COMMUNITY.into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub grid: bool,
    pub snap: bool,
    pub zoom: f32,
    pub profiles: Vec<Profile>,
    pub selected: Option<IpAddr>,
    pub copies: u8,
    pub cut: Cut,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: false,
            grid: false,
            snap: true,
            zoom: 1.,
            profiles: Vec::new(),
            selected: None,
            copies: 1,
            cut: Cut::Full,
        }
    }
}

impl Settings {
    /// Keep a known selection, update its address by stable identity, or select a sole match.
    pub fn reconcile_discovery(&mut self, found: &[FoundPrinter]) -> bool {
        let mut changed = false;
        for index in 0..self.profiles.len() {
            let profile = &self.profiles[index];
            let old = profile.address;
            let at_old_address = found.iter().find(|printer| printer.address == old);
            let Some(identity) = &profile.discovery_id else {
                if let Some(new_id) = at_old_address.and_then(|printer| printer.identity.clone()) {
                    self.profiles[index].discovery_id = Some(new_id);
                    changed = true;
                }
                continue;
            };
            let new_address = found
                .iter()
                .find(|printer| printer.identity.as_ref() == Some(identity))
                .map(|printer| printer.address);
            if let Some(new) = new_address
                && new != old
                && self.profiles.iter().all(|other| other.address != new)
            {
                self.profiles[index].address = new;
                if self.selected == Some(old) {
                    self.selected = Some(new);
                }
                changed = true;
            } else if self.selected == Some(old)
                && at_old_address
                    .and_then(|printer| printer.identity.as_ref())
                    .is_some_and(|id| id != identity)
            {
                // A DHCP lease can be reused by an entirely different printer.
                self.selected = None;
                changed = true;
            }
        }
        if self.selected.is_none()
            && let [printer] = found
        {
            let known_different = self.profiles.iter().any(|profile| {
                profile.address == printer.address
                    && profile.discovery_id.is_some()
                    && profile.discovery_id != printer.identity
                    && printer.identity.is_some()
            });
            if !known_different {
                self.select_discovered(printer);
                return true;
            }
        }
        changed
    }

    pub fn select_discovered(&mut self, found: &FoundPrinter) {
        if let Some(profile) = self
            .profiles
            .iter_mut()
            .find(|profile| profile.address == found.address)
        {
            if found.identity.is_some() {
                profile.discovery_id.clone_from(&found.identity);
            }
        } else {
            self.profiles.push(Profile {
                name: found.name.clone(),
                address: found.address,
                community: default_community(),
                discovery_id: found.identity.clone(),
            });
        }
        self.selected = Some(found.address);
    }
}

#[cfg(target_os = "linux")]
pub fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(".config"))
        })?;
    Some(base.join("bandwerk").join("settings.json"))
}

#[cfg(not(target_os = "linux"))]
pub fn settings_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("Bandwerk").join("settings.json"))
}

pub fn load_settings() -> Result<Settings> {
    let Some(path) = settings_path() else {
        return Ok(Settings::default());
    };
    let bytes = match read_bounded(&path, 512 * 1024) {
        Ok(bytes) => bytes,
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
        {
            return Ok(Settings::default());
        }
        Err(error) => return Err(error),
    };
    let mut settings: Settings =
        serde_json::from_slice(&bytes).context("Einstellungen konnten nicht gelesen werden.")?;
    settings.zoom = settings.zoom.clamp(0.25, 4.);
    settings.copies = settings.copies.clamp(1, crate::protocol::MAX_COPIES);
    settings
        .profiles
        .retain(|p| !p.name.trim().is_empty() && p.name.len() <= 120);
    if settings
        .selected
        .is_some_and(|ip| !settings.profiles.iter().any(|p| p.address == ip))
    {
        settings.selected = None;
    }
    Ok(settings)
}

pub fn save_settings(settings: &Settings) -> Result<()> {
    let path = settings_path().context("Benutzerprofil ist nicht verfügbar.")?;
    fs::create_dir_all(path.parent().unwrap())?;
    write_atomic(&path, &serde_json::to_vec_pretty(settings)?)
}

pub fn open_document(path: &Path) -> Result<Document> {
    let document: Document = serde_json::from_slice(&read_bounded(path, MAX_DOCUMENT)?)
        .context("Datei ist kein gültiges Bandwerk-Dokument.")?;
    document.validate()?;
    Ok(document)
}

pub fn save_document(path: &Path, document: &Document) -> Result<()> {
    document.validate()?;
    let bytes = serde_json::to_vec_pretty(document)?;
    ensure!(
        bytes.len() as u64 <= MAX_DOCUMENT,
        "Das Dokument ist zu groß."
    );
    write_atomic(path, &bytes)
}

fn read_bounded(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= max,
        "Die Datei überschreitet die zulässige Größe."
    );
    Ok(bytes)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}
