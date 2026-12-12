use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_UNPINNED: usize = 500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Text(String),
    Link(String),
    Image {
        thumb: Vec<u8>,
        digest: [u8; 32],
        width: u32,
        height: u32,
    },
    Files(Vec<String>),
}

impl Content {
    pub fn text(s: String) -> Self {
        let t = s.trim();
        let single = !t.is_empty() && !t.chars().any(char::is_whitespace);
        if single && (t.starts_with("https://") || t.starts_with("http://")) {
            Content::Link(t.to_string())
        } else {
            Content::Text(s)
        }
    }

    pub fn image(png: &[u8], thumb: Vec<u8>) -> Self {
        let (width, height) = png_size(png).unwrap_or((0, 0));
        Content::Image {
            thumb,
            digest: Sha256::digest(png).into(),
            width,
            height,
        }
    }

    fn same(&self, other: &Content) -> bool {
        match (self, other) {
            (Content::Image { digest: a, .. }, Content::Image { digest: b, .. }) => a == b,
            _ => self == other,
        }
    }
}

fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || &png[1..4] != b"PNG" {
        return None;
    }
    let w = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(png[20..24].try_into().ok()?);
    Some((w, h))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub created_ms: u64,
    pub pinned: bool,
    pub source: Option<String>,
    pub content: Content,
}

impl Item {
    pub fn new(content: Content, source: Option<String>) -> Self {
        Item {
            id: new_id(),
            created_ms: now_ms(),
            pinned: false,
            source,
            content,
        }
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn new_id() -> String {
    let mut buf = [0u8; 16];
    getrandom::getrandom(&mut buf).expect("system random source");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

impl AsRef<Item> for Item {
    fn as_ref(&self) -> &Item {
        self
    }
}

impl AsMut<Item> for Item {
    fn as_mut(&mut self) -> &mut Item {
        self
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Tidied {
    pub removed: Vec<String>,
    pub repinned: Vec<String>,
}

pub fn tidy<T: AsRef<Item> + AsMut<Item>>(items: &mut Vec<T>) -> Tidied {
    items.sort_by(|a, b| b.as_ref().created_ms.cmp(&a.as_ref().created_ms));
    let mut kept: Vec<T> = Vec::with_capacity(items.len());
    let mut out = Tidied::default();
    for item in items.drain(..) {
        let item_ref = item.as_ref();
        if let Some(newer) = kept.iter_mut().find(|k| k.as_ref().content.same(&item_ref.content)) {
            if item_ref.pinned && !newer.as_ref().pinned {
                newer.as_mut().pinned = true;
                out.repinned.push(newer.as_ref().id.clone());
            }
            out.removed.push(item_ref.id.clone());
            continue;
        }
        kept.push(item);
    }
    let mut unpinned = 0;
    for item in kept {
        if !item.as_ref().pinned {
            unpinned += 1;
            if unpinned > MAX_UNPINNED {
                out.removed.push(item.as_ref().id.clone());
                continue;
            }
        }
        items.push(item);
    }
    out
}

pub struct Store {
    dir: PathBuf,
    cipher: XChaCha20Poly1305,
}

impl Store {
    pub fn open(dir: PathBuf, key: &[u8; 32]) -> io::Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir.join("items"))?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        Ok(Store {
            dir,
            cipher: XChaCha20Poly1305::new(key.into()),
        })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join("items").join(name)
    }

    fn seal(&self, name: &str, plain: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; 24];
        getrandom::getrandom(&mut nonce).expect("system random source");
        let sealed = self
            .cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad: name.as_bytes() })
            .expect("encryption cannot fail for in-memory buffers");
        let mut out = nonce.to_vec();
        out.extend(sealed);
        out
    }

    fn unseal(&self, name: &str, blob: &[u8]) -> Option<Vec<u8>> {
        if blob.len() < 24 {
            return None;
        }
        let (nonce, sealed) = blob.split_at(24);
        self.cipher
            .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: name.as_bytes() })
            .ok()
    }

    fn write(&self, name: &str, plain: &[u8]) -> io::Result<()> {
        let tmp = self.path(&format!("{name}.tmp"));
        fs::write(&tmp, self.seal(name, plain))?;
        fs::rename(tmp, self.path(name))
    }

    pub fn save(&self, item: &Item) -> io::Result<()> {
        let plain = bincode::serialize(item).map_err(io::Error::other)?;
        self.write(&format!("{}.item", item.id), &plain)
    }

    pub fn save_image(&self, id: &str, png: &[u8]) -> io::Result<()> {
        self.write(&format!("{id}.img"), png)
    }

    pub fn load_image(&self, id: &str) -> Option<Vec<u8>> {
        let name = format!("{id}.img");
        self.unseal(&name, &fs::read(self.path(&name)).ok()?)
    }

    pub fn delete(&self, id: &str) {
        for ext in ["item", "img"] {
            let _ = fs::remove_file(self.path(&format!("{id}.{ext}")));
        }
    }

    pub fn load_all(&self) -> Vec<Item> {
        let Ok(entries) = fs::read_dir(self.dir.join("items")) else {
            return Vec::new();
        };
        let mut items = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".item") {
                continue;
            }
            let item = fs::read(entry.path())
                .ok()
                .and_then(|blob| self.unseal(&name, &blob))
                .and_then(|plain| bincode::deserialize::<Item>(&plain).ok());
            match item {
                Some(item) => items.push(item),
                None => eprintln!("skipping unreadable history file {name}"),
            }
        }
        items
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shortcut {
    pub key_code: u32,
    pub modifiers: u32,
    pub label: String,
}

impl Default for Shortcut {
    fn default() -> Self {
        Shortcut {
            key_code: 9,
            modifiers: 0x100 | 0x200,
            label: "⇧⌘V".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lock_after_minutes: u32,
    pub shortcut: Shortcut,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lock_after_minutes: 5,
            shortcut: Shortcut::default(),
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = fs::write(dir.join("settings.json"), json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("copia-test-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trips_encrypted_items() {
        let dir = temp_dir();
        let store = Store::open(dir.clone(), &[7; 32]).unwrap();
        let item = Item::new(Content::text("secret note".into()), Some("Notes".into()));
        store.save(&item).unwrap();
        store.save_image(&item.id, b"pixels").unwrap();

        let raw = fs::read(dir.join("items").join(format!("{}.item", item.id))).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"secret"));

        let loaded = store.load_all();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].content, item.content);
        assert_eq!(store.load_image(&item.id).unwrap(), b"pixels");

        let other = Store::open(dir.clone(), &[8; 32]).unwrap();
        assert!(other.load_all().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tidy_keeps_newest_copy_and_pins() {
        let mut old = Item::new(Content::text("a".into()), None);
        old.created_ms = 1;
        old.pinned = true;
        let mut new = Item::new(Content::text("a".into()), None);
        new.created_ms = 2;
        let mut items = vec![old.clone(), new.clone()];
        let tidied = tidy(&mut items);
        assert_eq!(tidied.removed, vec![old.id]);
        assert_eq!(tidied.repinned, vec![new.id.clone()]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, new.id);
        assert!(items[0].pinned);
    }

    #[test]
    fn classifies_links() {
        assert!(matches!(Content::text(" https://example.com/a ".into()), Content::Link(_)));
        assert!(matches!(Content::text("see https://example.com".into()), Content::Text(_)));
    }
}
