use crate::sync_engine::keys::{FileKeyStore, KeyStore};
use std::path::Path;
use zeroize::Zeroizing;

pub(crate) struct UnsignedKeyStore {
    file: FileKeyStore,
    keychain: Box<dyn KeyStore>,
}

impl UnsignedKeyStore {
    pub(crate) fn new(directory: &Path, keychain: Box<dyn KeyStore>) -> Self {
        UnsignedKeyStore {
            file: FileKeyStore::new(directory),
            keychain,
        }
    }
}

impl KeyStore for UnsignedKeyStore {
    fn lookup(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        if let Some(found) = self.file.lookup(account)? {
            return Ok(Some(found));
        }
        let Some(earlier) = self.keychain.lookup(account)? else {
            return Ok(None);
        };
        if !self.file.save(&earlier, account) {
            log::warn!("[sync] the sync key couldn't be copied out of the keychain yet");
        }
        Ok(Some(earlier))
    }

    fn save(&self, secret: &[u8], account: &str) -> bool {
        let saved = self.file.save(secret, account);
        if saved {
            self.keychain.delete(account);
        }
        saved
    }

    fn reachable(&self, account: &str) -> bool {
        matches!(self.file.lookup(account), Ok(Some(_))) || self.keychain.reachable(account)
    }

    fn delete(&self, account: &str) {
        self.keychain.delete(account);
        self.file.delete(account);
    }
}
