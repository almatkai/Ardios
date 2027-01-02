use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ardios_fs::beneath::Folder;
use ardios_state::sync_engine::scope::TransportError;
use ardios_state::sync_engine::sync_core::{is_tag, vault};
use ardios_sync_link::{
    Address, Client, Invitation, LARGEST_FILE, LinkError, Paired, Pairing, SecretKey,
};
use parking_lot::Mutex;
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

use crate::keys::KeyStore;

const DIRECTORY: &str = "SyncLink";
const ADDRESS: &str = "server.json";
const LARGEST_ADDRESS: usize = 64 * 1024;
const READS_AT_ONCE: usize = 16;
const DOWN: Duration = Duration::from_secs(3);
const RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(60);
pub(crate) const PAYLOAD_LIMIT: usize = LARGEST_FILE as usize - 4096;

fn runtime() -> Result<&'static Runtime, LinkError> {
    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("ardia-sync-server")
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
        .ok_or(LinkError::Unreachable)
}

fn wait<T: Send + 'static>(
    work: impl Future<Output = Result<T, LinkError>> + Send + 'static,
) -> Result<T, LinkError> {
    let (tell, told) = std::sync::mpsc::sync_channel(1);
    runtime()?.spawn(async move { tell.send(Box::pin(work).await) });
    told.recv().unwrap_or(Err(LinkError::Unreachable))
}

fn directory(data_dir: &Path) -> PathBuf {
    data_dir.join(DIRECTORY)
}

fn account(server: &str) -> String {
    format!("link-{}", server.get(..48).unwrap_or(server))
}

fn read_address(data_dir: &Path, server: &str) -> Option<Address> {
    let folder = Folder::open_chosen(&directory(data_dir)).ok()?;
    let bytes = folder.read_bounded(ADDRESS, LARGEST_ADDRESS).ok()??;
    let address: Address = serde_json::from_slice(&bytes).ok()?;
    (address.server == server && address.endpoint_is_usable()).then_some(address)
}

fn save_address(data_dir: &Path, address: &Address) -> Result<(), LinkError> {
    let bytes = serde_json::to_vec_pretty(address).map_err(|_| LinkError::Storage)?;
    let directory = directory(data_dir);
    std::fs::create_dir_all(&directory).map_err(|_| LinkError::Storage)?;
    Folder::open_chosen(&directory)
        .and_then(|folder| folder.replace(ADDRESS, &bytes))
        .map_err(|_| LinkError::Storage)
}

fn key_of(bytes: &[u8]) -> Option<SecretKey> {
    let bytes: Zeroizing<[u8; 32]> = Zeroizing::new(bytes.try_into().ok()?);
    Some(SecretKey::from_bytes(&bytes))
}

pub fn told(problem: LinkError) -> String {
    match problem {
        LinkError::BadInvitation | LinkError::Malformed => {
            "That isn’t a code Ardia can use. Copy the whole code and paste it again."
        }
        LinkError::Expired => "That code was already used or has expired. Make a new one.",
        LinkError::Declined | LinkError::Cancelled => {
            "The request wasn’t approved. Make a new code to try again."
        }
        LinkError::Removed => {
            "This device was removed from your sync server. Connect it again with a new code."
        }
        LinkError::Full => "Your sync server is full.",
        LinkError::Storage => "Ardia couldn’t save the connection to your sync server.",
        LinkError::Missing | LinkError::Exists | LinkError::TooLarge | LinkError::Forbidden => {
            "Your sync server refused the request."
        }
        LinkError::Unreachable => {
            "Ardia can’t reach your sync server. Check that it’s running and connected to the internet."
        }
    }
    .to_owned()
}

pub struct Joining {
    pub code: String,
    key: SecretKey,
    pairing: Pairing,
}

pub struct Joined {
    pub server: String,
    pub entropy: Option<Zeroizing<Vec<u8>>>,
}

impl Joining {
    pub fn begin(text: &str, name: &str) -> Result<Joining, LinkError> {
        let invitation = Invitation::decode(text.trim())?;
        let key = SecretKey::generate();
        let (ours, name) = (key.clone(), name.to_owned());
        let pairing =
            wait(async move { Box::pin(Pairing::begin(&invitation, &ours, &name)).await })?;
        Ok(Joining {
            code: pairing.code.clone(),
            key,
            pairing,
        })
    }

    pub fn finish(self, data_dir: &Path, keys: &dyn KeyStore) -> Result<Joined, LinkError> {
        let Joining { key, pairing, .. } = self;
        let Paired { address, gift } = wait(pairing.approved())?;
        let bytes = Zeroizing::new(key.to_bytes());
        if !keys.save(&bytes[..], &account(&address.server)) {
            return Err(LinkError::Storage);
        }
        save_address(data_dir, &address)?;
        Ok(Joined {
            server: address.server,
            entropy: gift,
        })
    }
}

pub struct ServerLink {
    pub server: String,
    client: Arc<Client>,
    made: Mutex<HashSet<String>>,
    down: Mutex<Option<Instant>>,
    closed: AtomicBool,
}

pub type Fetched = (File, Result<Vec<u8>, LinkError>);

pub struct File {
    pub id: String,
    pub size: u64,
    pub modified_ms: Option<i64>,
}

impl File {
    pub fn age(&self) -> i64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_millis()).ok())
            .unwrap_or(0);
        self.modified_ms.map_or(0, |at| (now - at).max(0))
    }
}

pub(crate) fn failed(problem: LinkError) -> TransportError {
    TransportError::Unreadable(told(problem))
}

impl ServerLink {
    pub fn open(
        data_dir: &Path,
        keys: &dyn KeyStore,
        server: &str,
    ) -> Result<Arc<ServerLink>, LinkError> {
        let address = read_address(data_dir, server).ok_or(LinkError::Removed)?;
        let key = keys
            .load(&account(server))
            .as_deref()
            .and_then(|bytes| key_of(bytes))
            .ok_or(LinkError::Removed)?;
        Ok(Arc::new(ServerLink {
            server: server.to_owned(),
            client: Arc::new(Client::new(key, address)?),
            made: Mutex::default(),
            down: Mutex::default(),
            closed: AtomicBool::new(false),
        }))
    }

    fn ask<T: Send + 'static, F>(
        &self,
        work: impl FnOnce(Arc<Client>) -> F + Send + 'static,
    ) -> Result<T, LinkError>
    where
        F: Future<Output = Result<T, LinkError>> + Send + 'static,
    {
        if self.down.lock().is_some_and(|at| at.elapsed() < DOWN) {
            return Err(LinkError::Unreachable);
        }
        let answer = wait(work(Arc::clone(&self.client)));
        let unreachable = matches!(answer, Err(LinkError::Unreachable));
        *self.down.lock() = unreachable.then(Instant::now);
        answer
    }

    pub fn is_removed(&self) -> bool {
        self.client.is_removed()
    }

    pub fn chains(&self) -> Result<Vec<String>, LinkError> {
        let entries = self.ask(|client| async move { client.list("").await })?;
        Ok(entries
            .into_iter()
            .filter(|entry| entry.directory && is_tag(&entry.name))
            .map(|entry| entry.name)
            .collect())
    }

    pub fn has_chain(&self, chain: &str) -> Result<bool, LinkError> {
        Ok(self.chains()?.iter().any(|found| found == chain))
    }

    fn make(&self, path: String) -> Result<(), LinkError> {
        match self.ask(|client| async move { client.make_folder(&path).await }) {
            Err(LinkError::Exists) => Ok(()),
            other => other,
        }
    }

    pub fn create_chain(&self, chain: &str) -> Result<(), LinkError> {
        self.make(chain.to_owned())
    }

    pub fn files(&self, chain: &str, scope: &str) -> Result<Vec<File>, LinkError> {
        let path = format!("{chain}/{scope}");
        let suffix = format!(".{}", vault::FILE_EXTENSION);
        let entries = match self.ask(|client| async move { client.list(&path).await }) {
            Err(LinkError::Missing) => return Ok(Vec::new()),
            other => other?,
        };
        Ok(entries
            .into_iter()
            .filter(|entry| !entry.directory)
            .filter_map(|entry| {
                let id = entry.name.strip_suffix(&suffix).filter(|id| is_tag(id))?;
                Some(File {
                    id: id.to_owned(),
                    size: entry.size,
                    modified_ms: entry.modified_ms,
                })
            })
            .collect())
    }

    pub fn read(
        &self,
        chain: &str,
        scope: &str,
        files: Vec<File>,
    ) -> Result<Vec<Fetched>, LinkError> {
        let base = format!("{chain}/{scope}");
        self.ask(move |client| async move {
            let mut left = files.into_iter();
            let mut reading = tokio::task::JoinSet::new();
            let mut done = Vec::new();
            loop {
                while reading.len() < READS_AT_ONCE {
                    let Some(file) = left.next() else { break };
                    let client = Arc::clone(&client);
                    let path = format!("{base}/{}", vault::file_name(&file.id));
                    reading.spawn(async move {
                        let read = client.read(&path, LARGEST_FILE).await;
                        (file, read)
                    });
                }
                match reading.join_next().await {
                    None => return Ok(done),
                    Some(Ok((_, Err(LinkError::Unreachable)))) => {
                        return Err(LinkError::Unreachable);
                    }
                    Some(Ok((_, Err(LinkError::Removed)))) => return Err(LinkError::Removed),
                    Some(Ok(read)) => done.push(read),
                    Some(Err(_)) => return Err(LinkError::Unreachable),
                }
            }
        })
    }

    pub fn write(
        &self,
        chain: &str,
        scope: &str,
        id: &str,
        sealed: &[u8],
    ) -> Result<(), LinkError> {
        let folder = format!("{chain}/{scope}");
        if !self.made.lock().contains(&folder) {
            self.make(folder.clone())?;
            self.made.lock().insert(folder.clone());
        }
        let path = format!("{folder}/{}", vault::file_name(id));
        let sealed = sealed.to_vec();
        let written = self.ask(|client| async move { client.write(&path, &sealed).await });
        if written == Err(LinkError::Missing) {
            self.made.lock().remove(&folder);
        }
        written
    }

    pub fn remove(&self, chain: &str, scope: &str, ids: &[String]) -> Result<(), LinkError> {
        for id in ids {
            let path = format!("{chain}/{scope}/{}", vault::file_name(id));
            match self.ask(|client| async move { client.remove(&path).await }) {
                Ok(()) | Err(LinkError::Missing) => {}
                Err(problem) => return Err(problem),
            }
        }
        Ok(())
    }

    pub fn empty_chain(&self, chain: &str) -> Result<(), LinkError> {
        let path = chain.to_owned();
        let scopes = match self.ask(|client| async move { client.list(&path).await }) {
            Err(LinkError::Missing) => return Ok(()),
            other => other?,
        };
        for scope in scopes.into_iter().filter(|entry| entry.directory) {
            let files = self.files(chain, &scope.name)?;
            let ids: Vec<String> = files.into_iter().map(|file| file.id).collect();
            self.remove(chain, &scope.name, &ids)?;
        }
        Ok(())
    }

    pub fn follow(
        self: &Arc<Self>,
        data_dir: PathBuf,
        changed: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        let (link, client) = (Arc::downgrade(self), Arc::clone(&self.client));
        let Ok(runtime) = runtime() else { return };
        runtime.spawn(async move {
            let mut pause = RETRY;
            loop {
                if let Ok(address) = client.refresh_address().await {
                    let _ = save_address(&data_dir, &address);
                    pause = RETRY;
                }
                let mut wanted = true;
                let _ = client.watch(|_| wanted &= changed()).await;
                let open = link
                    .upgrade()
                    .is_some_and(|link| !link.closed.load(Ordering::Acquire));
                if !open || !wanted || client.is_removed() {
                    return;
                }
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(LONGEST_RETRY);
            }
        });
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.client.cancel();
        let client = Arc::clone(&self.client);
        if let Ok(runtime) = runtime() {
            runtime.spawn(async move { client.close().await });
        }
    }
}

impl Drop for ServerLink {
    fn drop(&mut self) {
        self.close();
    }
}

pub fn forget(data_dir: &Path, keys: &dyn KeyStore, server: &str) {
    keys.delete(&account(server));
    if read_address(data_dir, server).is_some()
        && let Ok(folder) = Folder::open_chosen(&directory(data_dir))
    {
        folder.remove(ADDRESS);
    }
}
