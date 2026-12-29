use crate::access::{Access, Device, Devices};
use crate::address::{Address, Invitation, TOKEN_BYTES};
use crate::error::LinkError;
use crate::store::Store;
use crate::wire::{
    self, Knock, LARGEST_FILE, LARGEST_REQUEST, LONGEST_NAME, Reply, Request, Welcome,
};
use crate::{PAIR_PROTOCOL, SYNC_PROTOCOL};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use iroh::endpoint::{Connection, Incoming, RecvStream, SendStream, VarInt, presets};
use iroh::protocol::{AcceptError, IncomingFilterOutcome, ProtocolHandler, Router};
use iroh::{Endpoint, RelayMode, SecretKey};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Handle;
use tokio::sync::{Semaphore, mpsc, oneshot, watch};
use tokio::time::timeout;
use zeroize::Zeroizing;

const REQUEST_WAIT: Duration = Duration::from_secs(10);
const BODY_WAIT: Duration = Duration::from_secs(120);
const APPROVAL_WAIT: Duration = Duration::from_secs(120);
const REACHABLE_WAIT: Duration = Duration::from_secs(8);
const STREAMS: u32 = 16;
const CONNECTIONS_PER_DEVICE: usize = 4;
const PAIRINGS_AT_ONCE: usize = 4;
const BODY_UNIT: u64 = 1024 * 1024;
const BODY_UNITS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    Nearby,
    Anywhere,
    Through(Vec<String>),
}

pub struct ServerOptions {
    pub key: SecretKey,
    pub folder: PathBuf,
    pub chain: Option<String>,
    pub devices: PathBuf,
    pub port: u16,
    pub quota: Option<u64>,
    pub reach: Reach,
    pub public: Vec<SocketAddr>,
}

pub struct PairingRequest {
    pub device: String,
    pub name: String,
    pub code: String,
    answer: oneshot::Sender<Option<Zeroizing<Vec<u8>>>>,
}

impl PairingRequest {
    pub fn approve(self, gift: Zeroizing<Vec<u8>>) -> bool {
        self.answer.send(Some(gift)).is_ok()
    }

    pub fn decline(self) {
        let _ = self.answer.send(None);
    }

    pub fn is_waiting(&self) -> bool {
        !self.answer.is_closed()
    }
}

struct Shared {
    endpoint: Endpoint,
    store: Arc<Store>,
    access: Mutex<Access>,
    devices: PathBuf,
    changes: watch::Sender<u64>,
    live: Mutex<BTreeMap<String, Vec<Connection>>>,
    pairing: Semaphore,
    bodies: Semaphore,
    requests: mpsc::Sender<PairingRequest>,
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SyncServer")
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

fn clean_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !c.is_control() && !is_formatting(*c))
        .take(LONGEST_NAME)
        .collect();
    let kept = kept.trim();
    if kept.is_empty() {
        "Device".to_owned()
    } else {
        kept.to_owned()
    }
}

fn is_formatting(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

fn read_devices(path: &std::path::Path) -> Result<Devices, LinkError> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| LinkError::Storage),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Devices::default()),
        Err(_) => Err(LinkError::Storage),
    }
}

fn save_devices(path: &std::path::Path, devices: &Devices) -> Result<(), LinkError> {
    let bytes = serde_json::to_vec_pretty(devices).map_err(|_| LinkError::Storage)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(LinkError::Storage)?;
    let parent = path.parent().ok_or(LinkError::Storage)?;
    ardia_fs::beneath::Folder::open_chosen(parent)
        .and_then(|folder| folder.replace(name, &bytes))
        .map_err(|_| LinkError::Storage)
}

pub struct Server {
    shared: Arc<Shared>,
    router: Router,
    runtime: Handle,
}

impl Server {
    pub async fn start(
        options: ServerOptions,
    ) -> Result<(Server, mpsc::Receiver<PairingRequest>), LinkError> {
        let known = read_devices(&options.devices)?;
        let store =
            Arc::new(Store::open(&options.folder, options.quota)?.only(options.chain.clone()));
        let endpoint = listen(&options).await?;
        if options.reach != Reach::Nearby {
            let _ = timeout(REACHABLE_WAIT, endpoint.online()).await;
        }
        let (requests, waiting) = mpsc::channel(PAIRINGS_AT_ONCE);
        let shared = Arc::new(Shared {
            endpoint: endpoint.clone(),
            store,
            access: Mutex::new(Access::new(known)),
            devices: options.devices,
            changes: watch::Sender::new(0),
            live: Mutex::default(),
            pairing: Semaphore::new(PAIRINGS_AT_ONCE),
            bodies: Semaphore::new(BODY_UNITS),
            requests,
        });
        let router = Router::builder(endpoint)
            .incoming_filter(Arc::new(prove_address))
            .accept(SYNC_PROTOCOL, SyncDoor(Arc::clone(&shared)))
            .accept(PAIR_PROTOCOL, PairDoor(Arc::clone(&shared)))
            .spawn();
        Ok((
            Server {
                shared,
                router,
                runtime: Handle::current(),
            },
            waiting,
        ))
    }

    pub fn address(&self) -> Address {
        Address::of(&self.shared.endpoint.addr())
    }

    pub fn port(&self) -> Option<u16> {
        self.shared
            .endpoint
            .bound_sockets()
            .first()
            .map(SocketAddr::port)
    }

    pub fn invite(&self) -> Invitation {
        let token = Zeroizing::new(SecretKey::generate().to_bytes().to_vec());
        debug_assert_eq!(token.len(), TOKEN_BYTES);
        self.shared.access.lock().invite(token.clone(), now_ms());
        Invitation {
            address: self.address(),
            token,
        }
    }

    pub fn withdraw_invitation(&self) {
        self.shared.access.lock().withdraw();
    }

    pub fn devices(&self) -> Vec<(String, Device)> {
        let access = self.shared.access.lock();
        let known = &access.known().devices;
        known.iter().map(|(k, d)| (k.clone(), d.clone())).collect()
    }

    pub fn remove(&self, device: &str) -> Result<(), LinkError> {
        let saved = {
            let mut access = self.shared.access.lock();
            let next = access.without(device);
            access.adopt(next.clone());
            save_devices(&self.shared.devices, &next)
        };
        let cut = self.shared.live.lock().remove(device).unwrap_or_default();
        for connection in cut {
            connection.close(VarInt::from_u32(wire::REMOVED), b"removed");
        }
        saved
    }

    pub fn changed(&self) {
        self.shared.changed();
    }

    pub async fn stop(&self) {
        let _ = self.router.shutdown().await;
    }

    pub fn runtime(&self) -> &Handle {
        &self.runtime
    }
}

fn prove_address(incoming: &Incoming) -> IncomingFilterOutcome {
    if incoming.remote_addr_validated() {
        IncomingFilterOutcome::Accept
    } else {
        IncomingFilterOutcome::Retry
    }
}

async fn listen(options: &ServerOptions) -> Result<Endpoint, LinkError> {
    let relays = match &options.reach {
        Reach::Nearby => RelayMode::Disabled,
        Reach::Anywhere => RelayMode::Default,
        Reach::Through(urls) => {
            let address = Address {
                server: String::new(),
                relays: urls.clone(),
                direct: Vec::new(),
            };
            RelayMode::custom(address.relay_urls()?)
        }
    };
    let mut last = LinkError::Unreachable;
    for (port, v6) in [
        (options.port, true),
        (options.port, false),
        (0, true),
        (0, false),
    ] {
        let mut builder = Endpoint::builder(presets::Minimal)
            .secret_key(options.key.clone())
            .relay_mode(relays.clone())
            .dns_resolver(crate::names::system())
            .transport_config(wire::transport(STREAMS)?)
            .bind_addr((Ipv4Addr::UNSPECIFIED, port))
            .map_err(|_| LinkError::Unreachable)?;
        if v6 {
            builder = builder
                .bind_addr((Ipv6Addr::UNSPECIFIED, port))
                .map_err(|_| LinkError::Unreachable)?;
        }
        for address in &options.public {
            builder = builder.external_addr(*address);
        }
        match builder.bind().await {
            Ok(endpoint) => return Ok(endpoint),
            Err(error) => {
                log::warn!("[sync-link] couldn't listen: {error}");
                last = LinkError::Unreachable;
            }
        }
    }
    Err(last)
}

impl Shared {
    fn changed(&self) {
        self.changes
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    fn admit(&self, device: &str, connection: &Connection) -> bool {
        let mut live = self.live.lock();
        if !self.access.lock().allows(device) {
            return false;
        }
        let ours = live.entry(device.to_owned()).or_default();
        ours.retain(|open| open.close_reason().is_none());
        if ours.len() >= CONNECTIONS_PER_DEVICE {
            ours.remove(0).close(VarInt::from_u32(0), b"replaced");
        }
        ours.push(connection.clone());
        true
    }

    async fn serve(self: Arc<Self>, device: String, mut send: SendStream, mut recv: RecvStream) {
        let asked = timeout(REQUEST_WAIT, wire::receive(&mut recv, LARGEST_REQUEST)).await;
        let Ok(Ok(request)) = asked else {
            return;
        };
        if !self.access.lock().allows(&device) {
            return;
        }
        let answered = match request {
            Request::Watch => self.watch(&mut send).await,
            Request::Read { path, max } => self.read(&mut send, path, max).await,
            Request::Write { path, size } => {
                let written = self.write(&mut recv, path, size).await;
                answer(&mut send, written.map(|()| Reply::Done)).await
            }
            Request::List { path } => {
                let found = self.on_store(move |store| store.list(&path)).await;
                answer(&mut send, found.map(Reply::Listed)).await
            }
            Request::MakeFolder { path } => {
                let made = self.on_store(move |store| store.make_folder(&path)).await;
                answer(&mut send, made.map(|()| Reply::Done)).await
            }
            Request::Remove { path } => {
                let removed = self.on_store(move |store| store.remove(&path)).await;
                if removed.is_ok() {
                    self.changed();
                }
                answer(&mut send, removed.map(|()| Reply::Done)).await
            }
            Request::Address => {
                let address = Address::of(&self.endpoint.addr());
                answer(&mut send, Ok(Reply::Address(address))).await
            }
        };
        if answered.is_ok() {
            let _ = wire::finish(&mut send).await;
        }
    }

    async fn on_store<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, LinkError> + Send + 'static,
    ) -> Result<T, LinkError> {
        let store = Arc::clone(&self.store);
        tokio::task::spawn_blocking(move || work(&store))
            .await
            .unwrap_or(Err(LinkError::Storage))
    }

    async fn room(&self, size: u64) -> Result<tokio::sync::SemaphorePermit<'_>, LinkError> {
        let units = u32::try_from(size.min(LARGEST_FILE).div_ceil(BODY_UNIT).max(1))
            .map_err(|_| LinkError::TooLarge)?;
        timeout(BODY_WAIT, self.bodies.acquire_many(units))
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(LinkError::Unreachable)
    }

    async fn read(&self, send: &mut SendStream, path: String, max: u64) -> Result<(), LinkError> {
        let size = {
            let found = self
                .on_store({
                    let path = path.clone();
                    move |store| store.size(&path)
                })
                .await;
            match found {
                Ok(size) if size <= max.min(LARGEST_FILE) => size,
                Ok(_) => return answer(send, Err(LinkError::TooLarge)).await,
                Err(problem) => return answer(send, Err(problem)).await,
            }
        };
        let _room = self.room(size).await?;
        match self.on_store(move |store| store.read(&path, size)).await {
            Ok(bytes) => {
                wire::send(send, &Reply::File(bytes.len() as u64)).await?;
                timeout(BODY_WAIT, send.write_all(&bytes))
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .ok_or(LinkError::Unreachable)
            }
            Err(problem) => answer(send, Err(problem)).await,
        }
    }

    async fn write(&self, recv: &mut RecvStream, path: String, size: u64) -> Result<(), LinkError> {
        if size > LARGEST_FILE {
            return Err(LinkError::TooLarge);
        }
        let _room = self.room(size).await?;
        let size = usize::try_from(size).map_err(|_| LinkError::TooLarge)?;
        let bytes = timeout(BODY_WAIT, wire::body(recv, size))
            .await
            .map_err(|_| LinkError::Unreachable)??;
        self.on_store(move |store| store.write(&path, &bytes))
            .await?;
        self.changed();
        Ok(())
    }

    async fn watch(&self, send: &mut SendStream) -> Result<(), LinkError> {
        let mut changes = self.changes.subscribe();
        loop {
            let count = *changes.borrow_and_update();
            wire::send(send, &Reply::Changed(count)).await?;
            changes
                .changed()
                .await
                .map_err(|_| LinkError::Unreachable)?;
        }
    }

    async fn greet(&self, connection: &Connection) -> Result<(), LinkError> {
        let _turn = self
            .pairing
            .try_acquire()
            .map_err(|_| LinkError::Unreachable)?;
        let accepted = timeout(REQUEST_WAIT, connection.accept_bi()).await;
        let (mut send, mut recv) = accepted
            .ok()
            .and_then(Result::ok)
            .ok_or(LinkError::Unreachable)?;
        let outcome = self.pair(connection, &mut send, &mut recv).await;
        if let Err(problem) = outcome {
            wire::send(&mut send, &Welcome::Failed(problem)).await?;
        }
        wire::finish(&mut send).await?;
        let _ = timeout(REQUEST_WAIT, connection.closed()).await;
        Ok(())
    }

    async fn pair(
        &self,
        connection: &Connection,
        send: &mut SendStream,
        recv: &mut RecvStream,
    ) -> Result<(), LinkError> {
        let knock: Knock = timeout(REQUEST_WAIT, wire::receive(recv, LARGEST_REQUEST))
            .await
            .map_err(|_| LinkError::Unreachable)??;
        let token = URL_SAFE_NO_PAD
            .decode(&knock.token)
            .map(Zeroizing::new)
            .map_err(|_| LinkError::Expired)?;
        self.access.lock().redeem(&token, now_ms())?;
        let device = connection.remote_id().to_string();
        let name = clean_name(&knock.name);
        let (answer, answered) = oneshot::channel();
        let request = PairingRequest {
            device: device.clone(),
            name: name.clone(),
            code: wire::pairing_code(connection, &token)?,
            answer,
        };
        self.requests
            .try_send(request)
            .map_err(|_| LinkError::Declined)?;
        wire::send(send, &Welcome::Waiting).await?;
        let gift = tokio::select! {
            answer = timeout(APPROVAL_WAIT, answered) => {
                answer.ok().and_then(Result::ok).flatten().ok_or(LinkError::Declined)?
            }
            _ = connection.closed() => return Err(LinkError::Unreachable),
        };
        {
            let mut access = self.access.lock();
            let next = access.with(&device, &name, now_ms())?;
            save_devices(&self.devices, &next)?;
            access.adopt(next);
        }
        let gift = (!gift.is_empty()).then(|| URL_SAFE_NO_PAD.encode(&*gift));
        let approved = Welcome::Approved {
            address: Address::of(&self.endpoint.addr()),
            gift,
        };
        wire::send(send, &approved).await
    }
}

async fn answer(send: &mut SendStream, reply: Result<Reply, LinkError>) -> Result<(), LinkError> {
    wire::send(send, &reply.unwrap_or_else(Reply::Failed)).await
}

#[derive(Debug, Clone)]
struct SyncDoor(Arc<Shared>);

impl ProtocolHandler for SyncDoor {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let device = connection.remote_id().to_string();
        if !self.0.admit(&device, &connection) {
            connection.close(VarInt::from_u32(wire::REMOVED), b"removed");
            return Ok(());
        }
        while let Ok((send, recv)) = connection.accept_bi().await {
            let work = Arc::clone(&self.0).serve(device.clone(), send, recv);
            let open = connection.clone();
            tokio::spawn(async move {
                tokio::select! {
                    () = work => {}
                    _ = open.closed() => {}
                }
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct PairDoor(Arc<Shared>);

impl ProtocolHandler for PairDoor {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let _ = self.0.greet(&connection).await;
        connection.close(VarInt::from_u32(0), b"done");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_name_cant_disguise_itself() {
        assert_eq!(
            clean_name("  Almat\u{202e}\n\u{200b} phone "),
            "Almat phone"
        );
        assert_eq!(clean_name("\u{7}\u{200f}"), "Device");
        assert_eq!(clean_name(&"x".repeat(500)).len(), LONGEST_NAME);
    }
}
