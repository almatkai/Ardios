use crate::address::Address;
use crate::error::LinkError;
use iroh::endpoint::{
    Connection, IdleTimeout, QuicTransportConfig, RecvStream, SendStream, VarInt,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use zeroize::Zeroizing;

pub const LARGEST_FILE: u64 = 64 * 1024 * 1024;
pub(crate) const LARGEST_REQUEST: usize = 4 * 1024;
pub(crate) const LARGEST_REPLY: usize = 16 * 1024 * 1024;
pub(crate) const LONGEST_NAME: usize = 64;
pub(crate) const REMOVED: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub directory: bool,
    pub size: u64,
    pub modified_ms: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    List { path: String },
    Read { path: String, max: u64 },
    Write { path: String, size: u64 },
    MakeFolder { path: String },
    Remove { path: String },
    Watch,
    Address,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reply {
    Done,
    Listed(Vec<Entry>),
    File(u64),
    Changed(u64),
    Address(Address),
    Failed(LinkError),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Knock {
    pub token: String,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Welcome {
    Waiting,
    Approved {
        address: Address,
        gift: Option<String>,
    },
    Failed(LinkError),
}

pub(crate) async fn send<T: Serialize>(
    stream: &mut SendStream,
    message: &T,
) -> Result<(), LinkError> {
    let bytes = serde_json::to_vec(message)
        .map(Zeroizing::new)
        .map_err(|_| LinkError::Malformed)?;
    let size = u32::try_from(bytes.len()).map_err(|_| LinkError::TooLarge)?;
    stream
        .write_all(&size.to_be_bytes())
        .await
        .map_err(|_| LinkError::Unreachable)?;
    stream
        .write_all(&bytes)
        .await
        .map_err(|_| LinkError::Unreachable)
}

pub(crate) async fn receive<T: DeserializeOwned>(
    stream: &mut RecvStream,
    largest: usize,
) -> Result<T, LinkError> {
    let size = stream
        .read_u32()
        .await
        .map_err(|_| LinkError::Unreachable)?;
    let size = usize::try_from(size).map_err(|_| LinkError::Malformed)?;
    if size > largest {
        return Err(LinkError::Malformed);
    }
    let bytes = body(stream, size).await?;
    serde_json::from_slice(&bytes).map_err(|_| LinkError::Malformed)
}

pub(crate) async fn body(
    stream: &mut RecvStream,
    size: usize,
) -> Result<Zeroizing<Vec<u8>>, LinkError> {
    let mut bytes = Zeroizing::new(Vec::new());
    let limit = u64::try_from(size).map_err(|_| LinkError::TooLarge)?;
    stream
        .take(limit)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| LinkError::Unreachable)?;
    if bytes.len() == size {
        Ok(bytes)
    } else {
        Err(LinkError::Unreachable)
    }
}

pub(crate) async fn finish(stream: &mut SendStream) -> Result<(), LinkError> {
    stream.flush().await.map_err(|_| LinkError::Unreachable)?;
    stream.finish().map_err(|_| LinkError::Unreachable)
}

pub(crate) fn pairing_code(connection: &Connection, token: &[u8]) -> Result<String, LinkError> {
    let mut bytes = [0u8; 8];
    connection
        .export_keying_material(&mut bytes, b"ardios-pair-code", token)
        .map_err(|_| LinkError::Malformed)?;
    let number = u64::from_be_bytes(bytes) % 1_000_000;
    Ok(format!("{:03} {:03}", number / 1000, number % 1000))
}

pub(crate) fn transport(streams: u32) -> Result<QuicTransportConfig, LinkError> {
    let idle = IdleTimeout::try_from(Duration::from_secs(30)).map_err(|_| LinkError::Malformed)?;
    Ok(QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(VarInt::from_u32(streams))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .datagram_receive_buffer_size(None)
        .enable_segmentation_offload(false)
        .max_idle_timeout(Some(idle))
        .keep_alive_interval(Duration::from_secs(10))
        .build())
}
