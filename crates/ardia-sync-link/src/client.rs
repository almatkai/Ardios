use crate::address::{Address, Invitation};
use crate::error::LinkError;
use crate::wire::{
    self, Entry, Knock, LARGEST_FILE, LARGEST_REPLY, LARGEST_REQUEST, Reply, Request, Welcome,
};
use crate::{PAIR_PROTOCOL, SYNC_PROTOCOL};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use iroh::endpoint::{Connection, ConnectionError, RecvStream, SendStream, VarInt, presets};
use iroh::{Endpoint, RelayMode, SecretKey};
use parking_lot::Mutex;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::{Mutex as Turn, watch};
use tokio::time::timeout;
use zeroize::Zeroizing;

const CONNECT_WAIT: Duration = Duration::from_secs(15);
const ANSWER_WAIT: Duration = Duration::from_secs(30);
const BODY_WAIT: Duration = Duration::from_secs(120);
const APPROVAL_WAIT: Duration = Duration::from_secs(150);

pub struct Paired {
    pub address: Address,
    pub gift: Option<Zeroizing<Vec<u8>>>,
}

pub struct Pairing {
    pub code: String,
    endpoint: Endpoint,
    connection: Connection,
    recv: RecvStream,
    server: String,
}

async fn endpoint(key: &SecretKey, address: &Address) -> Result<Endpoint, LinkError> {
    let relays = address.relay_urls()?;
    let relays = if relays.is_empty() {
        RelayMode::Disabled
    } else {
        RelayMode::custom(relays)
    };
    Endpoint::builder(presets::Minimal)
        .secret_key(key.clone())
        .relay_mode(relays)
        .dns_resolver(crate::names::system())
        .transport_config(wire::transport(0)?)
        .bind()
        .await
        .map_err(|error| {
            log::warn!("[sync-link] couldn't open a socket: {error}");
            LinkError::Unreachable
        })
}

impl Pairing {
    pub async fn begin(
        invitation: &Invitation,
        key: &SecretKey,
        name: &str,
    ) -> Result<Pairing, LinkError> {
        let endpoint = endpoint(key, &invitation.address).await?;
        let begun = Pairing::knock(&endpoint, invitation, name).await;
        match begun {
            Ok((connection, recv, code)) => Ok(Pairing {
                code,
                endpoint,
                connection,
                recv,
                server: invitation.address.server.clone(),
            }),
            Err(problem) => {
                endpoint.close().await;
                Err(problem)
            }
        }
    }

    async fn knock(
        endpoint: &Endpoint,
        invitation: &Invitation,
        name: &str,
    ) -> Result<(Connection, RecvStream, String), LinkError> {
        let connecting = endpoint.connect(invitation.address.endpoint()?, PAIR_PROTOCOL);
        let connection = timeout(CONNECT_WAIT, connecting)
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(LinkError::Unreachable)?;
        let (mut send, mut recv) = connection
            .open_bi()
            .await
            .map_err(|_| LinkError::Unreachable)?;
        let knock = Knock {
            token: URL_SAFE_NO_PAD.encode(&*invitation.token),
            name: name.chars().take(wire::LONGEST_NAME).collect(),
        };
        wire::send(&mut send, &knock).await?;
        wire::finish(&mut send).await?;
        let first = timeout(ANSWER_WAIT, wire::receive(&mut recv, LARGEST_REQUEST));
        match first.await.map_err(|_| LinkError::Unreachable)?? {
            Welcome::Waiting => {
                let code = wire::pairing_code(&connection, &invitation.token)?;
                Ok((connection, recv, code))
            }
            Welcome::Failed(problem) => Err(problem),
            Welcome::Approved { .. } => Err(LinkError::Malformed),
        }
    }

    pub async fn approved(mut self) -> Result<Paired, LinkError> {
        let heard = timeout(
            APPROVAL_WAIT,
            wire::receive(&mut self.recv, LARGEST_REQUEST),
        )
        .await;
        self.connection.close(VarInt::from_u32(0), b"done");
        self.endpoint.close().await;
        match heard.map_err(|_| LinkError::Declined)?? {
            Welcome::Approved { address, gift } if address.server == self.server => {
                address.endpoint()?;
                let gift = gift
                    .map(Zeroizing::new)
                    .map(|gift| URL_SAFE_NO_PAD.decode(&*gift).map(Zeroizing::new))
                    .transpose()
                    .map_err(|_| LinkError::Malformed)?;
                Ok(Paired { address, gift })
            }
            Welcome::Failed(problem) => Err(problem),
            Welcome::Approved { .. } | Welcome::Waiting => Err(LinkError::Malformed),
        }
    }
}

pub struct Client {
    key: SecretKey,
    address: Mutex<Address>,
    open: Turn<Option<(Endpoint, Connection)>>,
    cancelled: watch::Sender<bool>,
    removed: AtomicBool,
}

impl Client {
    pub fn new(key: SecretKey, address: Address) -> Result<Client, LinkError> {
        address.endpoint()?;
        Ok(Client {
            key,
            address: Mutex::new(address),
            open: Turn::new(None),
            cancelled: watch::Sender::new(false),
            removed: AtomicBool::new(false),
        })
    }

    pub fn address(&self) -> Address {
        self.address.lock().clone()
    }

    pub fn is_removed(&self) -> bool {
        self.removed.load(Ordering::Acquire)
    }

    pub fn cancel(&self) {
        self.cancelled.send_replace(true);
    }

    pub fn resume(&self) {
        self.cancelled.send_replace(false);
    }

    pub async fn close(&self) {
        self.cancel();
        if let Some((endpoint, _)) = self.open.lock().await.take() {
            endpoint.close().await;
        }
    }

    async fn unless_cancelled<T>(
        &self,
        work: impl Future<Output = Result<T, LinkError>>,
    ) -> Result<T, LinkError> {
        let mut cancelled = self.cancelled.subscribe();
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|cancelled| *cancelled) => Err(LinkError::Cancelled),
            done = work => done,
        }
    }

    async fn connection(&self) -> Result<Connection, LinkError> {
        let mut open = self.open.lock().await;
        if let Some((_, connection)) = open.as_ref()
            && connection.close_reason().is_none()
        {
            return Ok(connection.clone());
        }
        let address = self.address();
        let ready = match open.take() {
            Some((endpoint, _)) if !endpoint.is_closed() => endpoint,
            _ => endpoint(&self.key, &address).await?,
        };
        let connecting = ready.connect(address.endpoint()?, SYNC_PROTOCOL);
        let connected = timeout(CONNECT_WAIT, connecting).await;
        match connected {
            Ok(Ok(connection)) => {
                *open = Some((ready, connection.clone()));
                Ok(connection)
            }
            _ => {
                ready.close().await;
                Err(LinkError::Unreachable)
            }
        }
    }

    async fn ask(&self, request: &Request, body: &[u8]) -> Result<(Reply, RecvStream), LinkError> {
        let mut last = LinkError::Unreachable;
        for _ in 0..2 {
            let connection = Box::pin(self.connection()).await?;
            match Box::pin(exchange(&connection, request, body)).await {
                Ok((Reply::Failed(problem), _)) => return Err(problem),
                Ok(answer) => {
                    self.removed.store(false, Ordering::Release);
                    return Ok(answer);
                }
                Err(LinkError::Unreachable) => {
                    last = self.why(&connection);
                    if last == LinkError::Removed {
                        break;
                    }
                    connection.close(VarInt::from_u32(0), b"retry");
                }
                Err(problem) => return Err(problem),
            }
        }
        Err(last)
    }

    async fn done(&self, request: Request, body: &[u8]) -> Result<(), LinkError> {
        match self.unless_cancelled(self.ask(&request, body)).await?.0 {
            Reply::Done => Ok(()),
            _ => Err(LinkError::Malformed),
        }
    }

    pub async fn list(&self, path: &str) -> Result<Vec<Entry>, LinkError> {
        let request = Request::List { path: path.into() };
        match self.unless_cancelled(self.ask(&request, &[])).await?.0 {
            Reply::Listed(entries) => Ok(entries),
            _ => Err(LinkError::Malformed),
        }
    }

    pub async fn read(&self, path: &str, max: u64) -> Result<Vec<u8>, LinkError> {
        let request = Request::Read {
            path: path.into(),
            max,
        };
        self.unless_cancelled(async {
            let (reply, mut recv) = self.ask(&request, &[]).await?;
            let Reply::File(size) = reply else {
                return Err(LinkError::Malformed);
            };
            if size > max.min(LARGEST_FILE) {
                return Err(LinkError::TooLarge);
            }
            let size = usize::try_from(size).map_err(|_| LinkError::TooLarge)?;
            let bytes = timeout(BODY_WAIT, wire::body(&mut recv, size))
                .await
                .map_err(|_| LinkError::Unreachable)??;
            Ok(bytes.to_vec())
        })
        .await
    }

    pub async fn write(&self, path: &str, bytes: &[u8]) -> Result<(), LinkError> {
        let size = bytes.len() as u64;
        if size > LARGEST_FILE {
            return Err(LinkError::TooLarge);
        }
        let request = Request::Write {
            path: path.into(),
            size,
        };
        match self.done(request, bytes).await {
            Err(LinkError::Exists) => Ok(()),
            other => other,
        }
    }

    pub async fn make_folder(&self, path: &str) -> Result<(), LinkError> {
        self.done(Request::MakeFolder { path: path.into() }, &[])
            .await
    }

    pub async fn remove(&self, path: &str) -> Result<(), LinkError> {
        self.done(Request::Remove { path: path.into() }, &[]).await
    }

    pub async fn refresh_address(&self) -> Result<Address, LinkError> {
        let asked = self.unless_cancelled(self.ask(&Request::Address, &[]));
        let Reply::Address(fresh) = asked.await?.0 else {
            return Err(LinkError::Malformed);
        };
        fresh.endpoint()?;
        let mut address = self.address.lock();
        if fresh.server != address.server {
            return Err(LinkError::Malformed);
        }
        if !fresh.relays.is_empty() || !fresh.direct.is_empty() {
            *address = fresh;
        }
        Ok(address.clone())
    }

    pub async fn watch(&self, mut seen: impl FnMut(u64)) -> Result<(), LinkError> {
        self.unless_cancelled(async {
            let (first, mut recv) = self.ask(&Request::Watch, &[]).await?;
            let mut reply = first;
            loop {
                let Reply::Changed(count) = reply else {
                    return Err(LinkError::Malformed);
                };
                seen(count);
                reply = match wire::receive(&mut recv, LARGEST_REQUEST).await {
                    Ok(reply) => reply,
                    Err(_) => return Err(self.lost().await),
                };
            }
        })
        .await
    }

    fn why(&self, connection: &Connection) -> LinkError {
        match connection.close_reason() {
            Some(ConnectionError::ApplicationClosed(closed))
                if closed.error_code == VarInt::from_u32(wire::REMOVED) =>
            {
                self.removed.store(true, Ordering::Release);
                LinkError::Removed
            }
            _ => LinkError::Unreachable,
        }
    }

    async fn lost(&self) -> LinkError {
        match self.open.lock().await.as_ref() {
            Some((_, connection)) => self.why(connection),
            None => LinkError::Unreachable,
        }
    }
}

async fn exchange(
    connection: &Connection,
    request: &Request,
    body: &[u8],
) -> Result<(Reply, RecvStream), LinkError> {
    let opened = connection.open_bi().await;
    let (mut send, mut recv): (SendStream, RecvStream) =
        opened.map_err(|_| LinkError::Unreachable)?;
    wire::send(&mut send, request).await?;
    let uploading = async {
        let sent = send.write_all(body).await;
        if sent.is_ok() {
            let _ = wire::finish(&mut send).await;
        }
    };
    timeout(BODY_WAIT, uploading)
        .await
        .map_err(|_| LinkError::Unreachable)?;
    let reply = timeout(ANSWER_WAIT, wire::receive(&mut recv, LARGEST_REPLY));
    let reply = reply.await.map_err(|_| LinkError::Unreachable)??;
    Ok((reply, recv))
}
