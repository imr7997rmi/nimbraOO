//! nimbraOO: public Nextcloud links in place of attachments (ported from emailOO, #4).
//!
//! A file dropped on the composer from the folder the Nextcloud desktop client syncs is
//! already on the server: instead of attaching it, the message can carry a public link to
//! it, made through the OCS share API without uploading anything again. The desktop
//! client's `nextcloud.cfg` says which local folder maps to which remote path.
//!
//! What the user set lives in `nextcloud.json` in the data folder; the app password never
//! does: it is kept in the encrypted store (`Store::open_shared("nextcloud")`, its key in
//! the system keychain), read and written only off the main thread.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use nimbra_core::store::Store;
use serde::{Deserialize, Serialize};

const FILE: &str = "nextcloud.json";
const PASSWORD_RECORD: &str = "app-password";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The server, as `https://cloud.example.com`.
    pub url: String,
    pub username: String,
    /// The synced folder on this computer; empty: read from the desktop client.
    pub local_path: String,
    /// The folder on the server it syncs to (`/` for the whole account).
    pub remote_path: String,
    /// Whether an app password is saved: only that, never the password.
    pub has_password: bool,
}

impl Settings {
    /// The synced folder and its remote path: as set, else as the desktop client says.
    pub fn folder(&self) -> Option<(String, String)> {
        if self.local_path.trim().is_empty() {
            detect_folder()
        } else {
            let remote = if self.remote_path.trim().is_empty() {
                "/".to_owned()
            } else {
                self.remote_path.clone()
            };
            Some((self.local_path.clone(), remote))
        }
    }

    /// Set up enough to make links.
    pub fn ready(&self) -> bool {
        !self.url.trim().is_empty() && !self.username.trim().is_empty() && self.has_password
    }

    /// Whether `path` is in the synced folder, so a link can be made to it.
    pub fn holds(&self, path: &Path) -> bool {
        self.ready()
            && self
                .folder()
                .is_some_and(|(local, _)| path_inside(&local, path))
    }
}

fn current() -> &'static RwLock<Option<Settings>> {
    static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);
    &CURRENT
}

/// The settings. Reads a small file the first time: fine on any thread.
pub fn load() -> Settings {
    if let Some(s) = current()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
    {
        return s;
    }
    let settings: Settings = crate::folders::data_file(FILE)
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    *current().write().unwrap_or_else(PoisonError::into_inner) = Some(settings.clone());
    settings
}

/// Changes the settings and saves them (written atomically).
pub fn change(edit: impl FnOnce(&mut Settings)) -> Settings {
    let mut settings = load();
    edit(&mut settings);
    *current().write().unwrap_or_else(PoisonError::into_inner) = Some(settings.clone());
    if let Err(e) = save(&settings) {
        eprintln!("nimbra: could not save the Nextcloud settings ({e})");
    }
    settings
}

fn save(settings: &Settings) -> std::io::Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    let path =
        crate::folders::data_file(FILE).ok_or_else(|| std::io::Error::other("no data folder"))?;
    crate::folders::write_whole(&path, &serde_json::to_vec_pretty(settings)?)
}

/// The store the app password is kept in, opened once. Blocking (the keychain may ask):
/// never on the main thread.
fn store() -> anyhow::Result<Arc<Store>> {
    static STORE: OnceLock<Arc<Store>> = OnceLock::new();
    static OPENING: Mutex<()> = Mutex::new(());
    if let Some(store) = STORE.get() {
        return Ok(store.clone());
    }
    let _opening = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(store) = STORE.get() {
        return Ok(store.clone());
    }
    let store = Arc::new(
        Store::open_shared("nextcloud")
            .map_err(|e| anyhow::anyhow!("the secure store could not be opened ({e:?})"))?,
    );
    Ok(STORE.get_or_init(|| store).clone())
}

/// The saved app password. Blocking.
fn password() -> anyhow::Result<Option<String>> {
    Ok(store()?
        .load::<String>(PASSWORD_RECORD)
        .filter(|p| !p.is_empty()))
}

/// Saves (or, empty, forgets) the app password. Blocking.
pub fn set_password(password: &str) -> anyhow::Result<()> {
    store()?
        .save(PASSWORD_RECORD, &password.to_owned())
        .map_err(|e| anyhow::anyhow!("the password could not be saved ({e:?})"))?;
    let has = !password.is_empty();
    if load().has_password != has {
        change(|s| s.has_password = has);
    }
    Ok(())
}

fn nextcloud_cfg_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        paths.push(home.join(
            "Library/Containers/com.nextcloud.desktopclient/Data/Library/Preferences/Nextcloud/nextcloud.cfg",
        ));
        paths.push(home.join("Library/Preferences/Nextcloud/nextcloud.cfg"));
        paths.push(home.join(".config/Nextcloud/nextcloud.cfg"));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        paths.push(PathBuf::from(appdata).join("Nextcloud/nextcloud.cfg"));
    }
    paths
}

/// The first folder mapping in the desktop client's configuration: local folder and
/// remote path.
pub fn detect_folder() -> Option<(String, String)> {
    for path in nextcloud_cfg_paths() {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let mut local = None;
        let mut target = None;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            if key.ends_with("localPath") && local.is_none() && !value.is_empty() {
                local = Some(value.to_owned());
            }
            if key.ends_with("targetPath") && target.is_none() {
                target = Some(value.to_owned());
            }
            if local.is_some() && target.is_some() {
                break;
            }
        }
        if let Some(local) = local {
            return Some((local, target.unwrap_or_else(|| "/".to_owned())));
        }
    }
    None
}

/// True when `path` is inside `folder` (both canonicalized so symlinks match).
pub fn path_inside(folder: &str, path: &Path) -> bool {
    let folder = folder.trim();
    if folder.is_empty() {
        return false;
    }
    let (Ok(folder), Ok(path)) = (Path::new(folder).canonicalize(), path.canonicalize()) else {
        return false;
    };
    path.starts_with(folder)
}

fn join_remote(base: &str, relative: &Path) -> String {
    let mut remote = base.trim_end_matches('/').to_owned();
    for component in relative.components() {
        let Some(part) = component.as_os_str().to_str() else {
            continue;
        };
        if part.is_empty() {
            continue;
        }
        remote.push('/');
        remote.push_str(part);
    }
    if remote.is_empty() { "/".to_owned() } else { remote }
}

fn xml_value(body: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&close)? + start;
    Some(body[start..end].trim().to_owned())
}

fn unescape_xml(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// A random password for a public link: 20 characters from an alphabet without look-alikes.
pub fn generate_share_password() -> String {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 20];
    if getrandom::fill(&mut bytes).is_err() {
        // Never a fixed password: fall back on the clock's noise.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = (seed >> ((i % 16) * 8)) as u8 ^ (i as u8).wrapping_mul(97);
        }
    }
    bytes
        .iter()
        .map(|b| ALPHABET[usize::from(*b) % ALPHABET.len()] as char)
        .collect()
}

/// How long a link works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expiry {
    OneDay,
    ThirtyDays,
    Never,
}

impl Expiry {
    pub const ALL: [Expiry; 3] = [Expiry::OneDay, Expiry::ThirtyDays, Expiry::Never];

    fn days(self) -> Option<u32> {
        match self {
            Expiry::OneDay => Some(1),
            Expiry::ThirtyDays => Some(30),
            Expiry::Never => None,
        }
    }
}

/// Makes a public link to `file`, which must be in the synced folder, read-only, with
/// `password` if given and working until `expiry`. Returns its address. Blocking (network,
/// keychain): never on the main thread.
pub fn create_public_share(
    file: &Path,
    password: Option<&str>,
    expiry: Expiry,
) -> anyhow::Result<String> {
    let settings = load();
    if settings.url.trim().is_empty() || settings.username.trim().is_empty() {
        anyhow::bail!("set up Nextcloud in Settings › Composing first");
    }
    let login = self::password()?.ok_or_else(|| anyhow::anyhow!("no app password saved"))?;
    let (local, remote_base) = settings
        .folder()
        .ok_or_else(|| anyhow::anyhow!("no synced Nextcloud folder found"))?;
    let base = Path::new(&local).canonicalize()?;
    let file = file.canonicalize()?;
    let relative = file
        .strip_prefix(&base)
        .map_err(|_| anyhow::anyhow!("the file is not in the synced Nextcloud folder"))?;
    let remote = join_remote(&remote_base, relative);
    let server = settings.url.trim().trim_end_matches('/').to_owned();
    let endpoint = format!("{server}/ocs/v2.php/apps/files_sharing/api/v1/shares");

    let mut form: Vec<(&str, String)> = vec![
        ("path", remote),
        ("shareType", "3".into()),
        ("permissions", "1".into()),
    ];
    if let Some(password) = password.filter(|p| !p.is_empty()) {
        form.push(("password", password.to_owned()));
    }
    if let Some(days) = expiry.days() {
        let date = chrono::Local::now().date_naive() + chrono::Duration::days(i64::from(days));
        form.push(("expireDate", date.format("%Y-%m-%d").to_string()));
    }

    use base64::Engine as _;
    let auth = base64::engine::general_purpose::STANDARD
        .encode(format!("{}:{}", settings.username.trim(), login));
    let agent = crate::http::agent(
        crate::http::settings()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(60)))
            .build(),
    );
    let mut response = agent
        .post(&endpoint)
        .header("Authorization", &format!("Basic {auth}"))
        .header("OCS-APIRequest", "true")
        .header("Accept", "application/xml")
        .send_form(form.iter().map(|(k, v)| (*k, v.as_str())))?;
    let status = response.status();
    let body = response.body_mut().read_to_string()?;
    if let Some(url) = xml_value(&body, "url").filter(|u| !u.is_empty()) {
        return Ok(unescape_xml(&url));
    }
    if let Some(token) = xml_value(&body, "token").filter(|t| !t.is_empty()) {
        return Ok(format!("{server}/s/{token}"));
    }
    let message = xml_value(&body, "message")
        .filter(|m| !m.is_empty())
        .map(|m| unescape_xml(&m))
        .unwrap_or_else(|| body.chars().take(200).collect());
    anyhow::bail!("the server answered {} ({message})", status.as_u16())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_paths_join_the_synced_folder() {
        assert_eq!(join_remote("/", Path::new("a/b.pdf")), "/a/b.pdf");
        assert_eq!(join_remote("/Docs/", Path::new("b.pdf")), "/Docs/b.pdf");
        assert_eq!(join_remote("", Path::new("")), "/");
    }

    #[test]
    fn the_share_answer_gives_its_link() {
        let body = "<ocs><data><token>AbC</token><url>https://c.example/s/AbC</url></data></ocs>";
        assert_eq!(xml_value(body, "url").as_deref(), Some("https://c.example/s/AbC"));
        assert_eq!(xml_value(body, "token").as_deref(), Some("AbC"));
    }

    #[test]
    fn passwords_are_twenty_unambiguous_characters() {
        let p = generate_share_password();
        assert_eq!(p.chars().count(), 20);
        assert!(!p.contains(['0', 'O', 'l', 'I', '1']));
    }
}
