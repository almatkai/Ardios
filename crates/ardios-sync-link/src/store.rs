use crate::error::LinkError;
use crate::place::Place;
use crate::wire::{Entry, LARGEST_FILE};
use ardia_sync_core::is_tag;
use ardia_sync_core::vault::{Name, classify, file_name};
use ardios_fs::beneath::Folder;
use parking_lot::Mutex;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MOST_ENTRIES: usize = 100_000;

pub struct Store {
    root: PathBuf,
    quota: Option<u64>,
    only: Option<String>,
    used: Mutex<u64>,
}

fn told(error: &Error) -> LinkError {
    match error.kind() {
        ErrorKind::NotFound => LinkError::Missing,
        ErrorKind::AlreadyExists => LinkError::Exists,
        ErrorKind::FileTooLarge => LinkError::TooLarge,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => LinkError::Full,
        _ => LinkError::Storage,
    }
}

fn millis(time: SystemTime) -> Option<i64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

impl Store {
    pub fn open(root: &Path, quota: Option<u64>) -> Result<Store, LinkError> {
        let store = Store {
            root: root.to_path_buf(),
            quota,
            only: None,
            used: Mutex::new(0),
        };
        let root = store.root()?;
        if quota.is_some() {
            *store.used.lock() = store.weigh(&root)?;
        }
        Ok(store)
    }

    pub fn only(mut self, chain: Option<String>) -> Store {
        self.only = chain;
        self
    }

    fn place(&self, path: &str) -> Result<Place, LinkError> {
        let place = Place::parse(path)?;
        let chain = match &place {
            Place::Root => return Ok(place),
            Place::Chain(chain) | Place::Scope { chain, .. } | Place::File { chain, .. } => chain,
        };
        if self.only.as_ref().is_some_and(|only| only != chain) {
            return Err(LinkError::Forbidden);
        }
        Ok(place)
    }

    fn root(&self) -> Result<Folder, LinkError> {
        Folder::open_chosen(&self.root).map_err(|_| LinkError::Storage)
    }

    fn weigh(&self, root: &Folder) -> Result<u64, LinkError> {
        let mut total = 0u64;
        for chain in folders(root)? {
            let chain = root.folder_at(&chain).map_err(|e| told(&e))?;
            for scope in folders(&chain)? {
                let scope = chain.folder_at(&scope).map_err(|e| told(&e))?;
                for name in scope.names().map_err(|e| told(&e))? {
                    total = total.saturating_add(size_of(&scope, &name)?);
                }
            }
        }
        Ok(total)
    }

    fn scope(&self, chain: &str, scope: &str) -> Result<Folder, LinkError> {
        self.root()?
            .folder_at(chain)
            .and_then(|chain| chain.folder_at(scope))
            .map_err(|e| told(&e))
    }

    pub fn list(&self, path: &str) -> Result<Vec<Entry>, LinkError> {
        let root = self.root()?;
        let place = self.place(path)?;
        let at_root = place == Place::Root;
        let folder = match place {
            Place::Root => root,
            Place::Chain(chain) => root.folder_at(&chain).map_err(|e| told(&e))?,
            Place::Scope { chain, scope } => return self.files(&self.scope(&chain, &scope)?),
            Place::File { .. } => return Err(LinkError::Forbidden),
        };
        Ok(folders(&folder)?
            .into_iter()
            .filter(|name| !at_root || self.only.as_ref().is_none_or(|only| only == name))
            .map(|name| Entry {
                name,
                directory: true,
                size: 0,
                modified_ms: None,
            })
            .collect())
    }

    fn files(&self, scope: &Folder) -> Result<Vec<Entry>, LinkError> {
        let mut entries = Vec::new();
        for name in scope.names().map_err(|e| told(&e))? {
            if classify(&name) == Name::Other {
                continue;
            }
            let Some(size) = scope.regular_size(&name).map_err(|e| told(&e))? else {
                continue;
            };
            if entries.len() >= MOST_ENTRIES {
                return Err(LinkError::TooLarge);
            }
            let modified = scope.regular_modified(&name).map_err(|e| told(&e))?;
            entries.push(Entry {
                name,
                directory: false,
                size,
                modified_ms: modified.and_then(millis),
            });
        }
        Ok(entries)
    }

    pub fn size(&self, path: &str) -> Result<u64, LinkError> {
        let Place::File { chain, scope, id } = self.place(path)? else {
            return Err(LinkError::Forbidden);
        };
        self.scope(&chain, &scope)?
            .regular_size(&file_name(&id))
            .map_err(|e| told(&e))?
            .ok_or(LinkError::Missing)
    }

    pub fn read(&self, path: &str, max: u64) -> Result<Vec<u8>, LinkError> {
        let Place::File { chain, scope, id } = self.place(path)? else {
            return Err(LinkError::Forbidden);
        };
        let limit = usize::try_from(max.min(LARGEST_FILE)).map_err(|_| LinkError::TooLarge)?;
        self.scope(&chain, &scope)?
            .read_bounded(&file_name(&id), limit)
            .map_err(|e| told(&e))?
            .ok_or(LinkError::Missing)
    }

    pub fn write(&self, path: &str, bytes: &[u8]) -> Result<(), LinkError> {
        let Place::File { chain, scope, id } = self.place(path)? else {
            return Err(LinkError::Forbidden);
        };
        let size = bytes.len() as u64;
        if size > LARGEST_FILE {
            return Err(LinkError::TooLarge);
        }
        let name = file_name(&id);
        let mut used = self.used.lock();
        let folder = self.scope(&chain, &scope)?;
        if folder.names().map_err(|e| told(&e))?.contains(&name) {
            return Err(LinkError::Exists);
        }
        if self
            .quota
            .is_some_and(|quota| used.saturating_add(size) > quota)
        {
            return Err(LinkError::Full);
        }
        folder.replace(&name, bytes).map_err(|e| told(&e))?;
        *used = used.saturating_add(size);
        Ok(())
    }

    pub fn make_folder(&self, path: &str) -> Result<(), LinkError> {
        let _held = self.used.lock();
        let root = self.root()?;
        let (parent, name) = match self.place(path)? {
            Place::Chain(chain) => (root, chain),
            Place::Scope { chain, scope } => (root.folder_at(&chain).map_err(|e| told(&e))?, scope),
            Place::Root | Place::File { .. } => return Err(LinkError::Forbidden),
        };
        let there = parent.names().map_err(|e| told(&e))?;
        if there.contains(&name) {
            return Err(LinkError::Exists);
        }
        if there.len() >= MOST_ENTRIES {
            return Err(LinkError::Full);
        }
        parent.create_folder(&name).map_err(|e| told(&e))
    }

    pub fn remove(&self, path: &str) -> Result<(), LinkError> {
        let Place::File { chain, scope, id } = self.place(path)? else {
            return Err(LinkError::Forbidden);
        };
        let mut used = self.used.lock();
        let folder = self.scope(&chain, &scope)?;
        let name = file_name(&id);
        let size = folder
            .regular_size(&name)
            .map_err(|e| told(&e))?
            .ok_or(LinkError::Missing)?;
        folder.remove(&name);
        if folder.regular_size(&name).map_err(|e| told(&e))?.is_some() {
            return Err(LinkError::Storage);
        }
        *used = used.saturating_sub(size);
        Ok(())
    }
}

fn size_of(folder: &Folder, name: &str) -> Result<u64, LinkError> {
    Ok(folder
        .regular_size(name)
        .map_err(|e| told(&e))?
        .unwrap_or(0))
}

fn folders(folder: &Folder) -> Result<Vec<String>, LinkError> {
    let mut names = folder.names().map_err(|e| told(&e))?;
    names.retain(|name| is_tag(name) && folder.folder_at(name).is_ok());
    Ok(names)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const CHAIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SCOPE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn file(letter: char) -> String {
        format!("{CHAIN}/{SCOPE}/{}.nns", letter.to_string().repeat(26))
    }

    fn store(quota: Option<u64>) -> (tempfile::TempDir, Store) {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path(), quota).unwrap();
        store.make_folder(CHAIN).unwrap();
        store.make_folder(&format!("{CHAIN}/{SCOPE}")).unwrap();
        (folder, store)
    }

    #[test]
    fn a_file_is_written_once_and_never_changed() {
        let (_folder, store) = store(None);
        store.write(&file('c'), b"first").unwrap();
        assert_eq!(store.write(&file('c'), b"second"), Err(LinkError::Exists));
        assert_eq!(store.read(&file('c'), 100).unwrap(), b"first");
        assert_eq!(store.read(&file('c'), 4), Err(LinkError::TooLarge));
        assert_eq!(store.list(&format!("{CHAIN}/{SCOPE}")).unwrap().len(), 1);
    }

    #[test]
    fn whole_folders_cant_be_removed_and_other_files_cant_be_seen() {
        let (folder, store) = store(None);
        std::fs::write(folder.path().join("private.txt"), b"mine").unwrap();
        std::fs::write(folder.path().join(CHAIN).join("notes"), b"mine").unwrap();
        assert_eq!(store.remove(CHAIN), Err(LinkError::Forbidden));
        assert_eq!(
            store.remove(&format!("{CHAIN}/{SCOPE}")),
            Err(LinkError::Forbidden)
        );
        assert_eq!(store.read("private.txt", 10), Err(LinkError::Forbidden));
        assert_eq!(store.list("").unwrap().len(), 1);
        assert_eq!(store.list(CHAIN).unwrap().len(), 1);
    }

    #[test]
    fn a_store_of_one_chain_hides_the_others() {
        let (folder, store) = store(None);
        store.write(&file('c'), b"first").unwrap();
        let other = "d".repeat(26);
        std::fs::create_dir_all(folder.path().join(&other).join(SCOPE)).unwrap();
        let store = store.only(Some(other.clone()));
        let seen = store.list("").unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen.first().map(|e| e.name.as_str()), Some(other.as_str()));
        assert_eq!(store.list(CHAIN), Err(LinkError::Forbidden));
        assert_eq!(store.read(&file('c'), 9), Err(LinkError::Forbidden));
        assert_eq!(store.write(&file('e'), b"x"), Err(LinkError::Forbidden));
        assert_eq!(store.remove(&file('c')), Err(LinkError::Forbidden));
        assert_eq!(
            store.make_folder(&"e".repeat(26)),
            Err(LinkError::Forbidden)
        );
        assert_eq!(store.list(&format!("{other}/{SCOPE}")).unwrap().len(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_folder_is_never_followed() {
        let (folder, store) = store(None);
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret");
        std::fs::write(&secret, b"secret").unwrap();
        let other = "dddddddddddddddddddddddddd";
        std::os::unix::fs::symlink(&secret, folder.path().join(file('c'))).unwrap();
        std::os::unix::fs::symlink(outside.path(), folder.path().join(other)).unwrap();
        assert!(store.read(&file('c'), 100).is_err());
        assert!(store.write(&file('c'), b"over").is_err());
        assert!(store.list(other).is_err());
        assert!(store.make_folder(&format!("{other}/{SCOPE}")).is_err());
        assert_eq!(store.list("").unwrap().len(), 1);
        assert_eq!(std::fs::read(&secret).unwrap(), b"secret");
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 1);
    }

    #[test]
    fn the_quota_holds_and_is_counted_again_on_opening() {
        let (folder, store) = store(Some(10));
        store.write(&file('c'), &[0; 6]).unwrap();
        assert_eq!(store.write(&file('d'), &[0; 5]), Err(LinkError::Full));
        let store = Store::open(folder.path(), Some(10)).unwrap();
        assert_eq!(store.write(&file('d'), &[0; 5]), Err(LinkError::Full));
        store.remove(&file('c')).unwrap();
        store.write(&file('d'), &[0; 10]).unwrap();
    }
}
