use std::future::Future;
use std::sync::{Arc, OnceLock};

use ardios_mobile_sync::FolderEntry;
use ardios_sync_link::{Address, Client, Invitation, LinkError, Pairing, SecretKey};
use parking_lot::Mutex;
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;
use zeroize::Zeroizing;

use super::SyncFolderError;

const KEY_BYTES: usize = 32;
const THREADS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum SyncLinkError {
    #[error("bad code")]
    BadCode,
    #[error("expired")]
    Expired,
    #[error("declined")]
    Declined,
    #[error("removed")]
    Removed,
    #[error("full")]
    Full,
    #[error("unreachable")]
    Unreachable,
}

impl From<LinkError> for SyncLinkError {
    fn from(error: LinkError) -> Self {
        match error {
            LinkError::BadInvitation => Self::BadCode,
            LinkError::Expired => Self::Expired,
            LinkError::Declined => Self::Declined,
            LinkError::Removed => Self::Removed,
            LinkError::Full => Self::Full,
            LinkError::Missing
            | LinkError::Exists
            | LinkError::TooLarge
            | LinkError::Forbidden
            | LinkError::Storage
            | LinkError::Unreachable
            | LinkError::Malformed
            | LinkError::Cancelled => Self::Unreachable,
        }
    }
}

fn folder_error(error: LinkError) -> SyncFolderError {
    match error {
        LinkError::Missing => SyncFolderError::Missing,
        LinkError::Exists => SyncFolderError::Exists,
        LinkError::TooLarge => SyncFolderError::TooLarge,
        LinkError::Full => SyncFolderError::Unavailable,
        LinkError::Forbidden
        | LinkError::Storage
        | LinkError::Removed
        | LinkError::Unreachable
        | LinkError::BadInvitation
        | LinkError::Expired
        | LinkError::Declined
        | LinkError::Malformed
        | LinkError::Cancelled => SyncFolderError::TimedOut,
    }
}

fn runtime() -> Result<&'static Runtime, SyncLinkError> {
    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(THREADS)
                .thread_name("ardia-sync-link")
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
        .ok_or(SyncLinkError::Unreachable)
}

struct Running<T>(JoinHandle<T>);

impl<T> Drop for Running<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn run<T: Send + 'static>(
    work: impl Future<Output = Result<T, LinkError>> + Send + 'static,
) -> Result<T, SyncLinkError> {
    let mut running = Running(runtime()?.spawn(work));
    match (&mut running.0).await {
        Ok(done) => Ok(done?),
        Err(_) => Err(SyncLinkError::Unreachable),
    }
}

fn wait<T: Send + 'static>(
    work: impl Future<Output = Result<T, LinkError>> + Send + 'static,
) -> Result<T, LinkError> {
    let (tell, told) = std::sync::mpsc::sync_channel(1);
    runtime()
        .map_err(|_| LinkError::Unreachable)?
        .spawn(async move { tell.send(work.await) });
    told.recv().unwrap_or(Err(LinkError::Unreachable))
}

fn key_of(bytes: &[u8]) -> Result<SecretKey, SyncLinkError> {
    let bytes: &[u8; KEY_BYTES] = bytes.try_into().map_err(|_| SyncLinkError::BadCode)?;
    Ok(SecretKey::from_bytes(bytes))
}

fn written(address: &Address) -> Result<String, SyncLinkError> {
    serde_json::to_string(address).map_err(|_| SyncLinkError::BadCode)
}

#[must_use]
#[uniffi::export]
pub fn sync_link_is_code(text: String) -> bool {
    Invitation::looks_like_one(&text)
}

#[must_use]
#[uniffi::export]
pub fn sync_link_is_whole_code(text: String) -> bool {
    Invitation::decode(&text).is_ok()
}

#[must_use]
#[uniffi::export]
pub fn sync_link_new_key() -> Vec<u8> {
    SecretKey::generate().to_bytes().to_vec()
}

#[derive(uniffi::Record)]
pub struct SyncLinkPaired {
    pub address: String,
    pub secret: Option<Vec<u8>>,
}

#[derive(uniffi::Object)]
pub struct SyncLinkPairing {
    code: String,
    pairing: Mutex<Option<Pairing>>,
}

#[uniffi::export]
impl SyncLinkPairing {
    #[uniffi::constructor]
    pub async fn begin(
        invitation: String,
        key: Vec<u8>,
        name: String,
    ) -> Result<Arc<Self>, SyncLinkError> {
        let invitation = Invitation::decode(&Zeroizing::new(invitation))?;
        let key = key_of(&Zeroizing::new(key))?;
        let pairing =
            run(async move { Box::pin(Pairing::begin(&invitation, &key, &name)).await }).await?;
        Ok(Arc::new(Self {
            code: pairing.code.clone(),
            pairing: Mutex::new(Some(pairing)),
        }))
    }

    pub fn code(&self) -> String {
        self.code.clone()
    }

    pub async fn approved(&self) -> Result<SyncLinkPaired, SyncLinkError> {
        let pairing = self.pairing.lock().take();
        let pairing = pairing.ok_or(SyncLinkError::Expired)?;
        let paired = run(pairing.approved()).await?;
        Ok(SyncLinkPaired {
            address: written(&paired.address)?,
            secret: paired.gift.map(|gift| gift.to_vec()),
        })
    }
}

#[uniffi::export(foreign)]
pub trait SyncLinkListener: Send + Sync {
    fn changed(&self);
}

#[derive(uniffi::Object)]
pub struct SyncLink {
    client: Arc<Client>,
}

impl SyncLink {
    fn on<T, F>(
        &self,
        work: impl FnOnce(Arc<Client>) -> F + Send + 'static,
    ) -> Result<T, SyncFolderError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, LinkError>> + Send + 'static,
    {
        wait(work(Arc::clone(&self.client))).map_err(folder_error)
    }
}

#[uniffi::export]
impl SyncLink {
    #[uniffi::constructor]
    pub fn new(address: String, key: Vec<u8>) -> Result<Arc<Self>, SyncLinkError> {
        let address = serde_json::from_str(&address).map_err(|_| SyncLinkError::BadCode)?;
        let client = Client::new(key_of(&Zeroizing::new(key))?, address)?;
        Ok(Arc::new(Self {
            client: Arc::new(client),
        }))
    }

    pub fn list(&self, path: String) -> Result<Vec<FolderEntry>, SyncFolderError> {
        let found = self.on(|client| async move { client.list(&path).await })?;
        Ok(found
            .into_iter()
            .map(|entry| FolderEntry {
                name: entry.name,
                directory: entry.directory,
                size: entry.size,
                modified_ms: entry.modified_ms,
                downloaded: true,
            })
            .collect())
    }

    pub fn read(&self, path: String, max_bytes: u64) -> Result<Vec<u8>, SyncFolderError> {
        self.on(move |client| async move { client.read(&path, max_bytes).await })
    }

    pub fn write(&self, path: String, bytes: Vec<u8>) -> Result<(), SyncFolderError> {
        self.on(|client| async move { client.write(&path, &bytes).await })
    }

    pub fn create_directory(&self, path: String) -> Result<(), SyncFolderError> {
        self.on(|client| async move { client.make_folder(&path).await })
    }

    pub fn remove(&self, path: String) -> Result<(), SyncFolderError> {
        self.on(|client| async move { client.remove(&path).await })
    }

    pub fn cancel(&self) {
        self.client.cancel();
    }

    pub fn resume(&self) {
        self.client.resume();
    }

    #[must_use]
    pub fn is_removed(&self) -> bool {
        self.client.is_removed()
    }

    pub async fn refresh_address(&self) -> Result<String, SyncLinkError> {
        let client = Arc::clone(&self.client);
        written(&run(async move { client.refresh_address().await }).await?)
    }

    pub async fn watch(&self, listener: Arc<dyn SyncLinkListener>) -> Result<(), SyncLinkError> {
        let client = Arc::clone(&self.client);
        run(async move { client.watch(|_| listener.changed()).await }).await
    }

    pub async fn hang_up(&self) {
        let client = Arc::clone(&self.client);
        let _ = run(async move {
            client.close().await;
            Ok(())
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE_CODE: &str = "ardios-link:1:eyJhIjp7InNlcnZlciI6IjU4NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjYiLCJyZWxheXMiOltdLCJkaXJlY3QiOlsiMTkyLjE2OC4xLjQ6NDQzMyJdfSwidCI6IkNRa0pDUWtKQ1FrSkNRa0pDUWtKQ1FrSkNRa0pDUWtKQ1FrSkNRa0pDUWsifQ";

    #[test]
    fn a_code_cut_short_is_a_code_but_not_a_whole_one() {
        let whole = WHOLE_CODE.to_owned();
        assert!(sync_link_is_whole_code(whole.clone()));
        let cut = whole[..whole.len() - 4].to_owned();
        assert!(sync_link_is_code(cut.clone()));
        assert!(!sync_link_is_whole_code(cut));
        assert!(!sync_link_is_whole_code("twelve plain words".to_owned()));
    }
}
