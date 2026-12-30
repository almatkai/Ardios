mod address;
mod client;
mod error;
#[cfg(feature = "host")]
pub mod host;
mod names;
mod place;
mod short;
mod wire;

#[cfg(feature = "server")]
pub mod access;
#[cfg(feature = "server")]
mod server;
#[cfg(feature = "server")]
mod store;

pub use address::{Address, Invitation};
pub use client::{Client, Paired, Pairing};
pub use error::LinkError;
pub use iroh::SecretKey;
pub use place::Place;
#[cfg(feature = "server")]
pub use server::{PairingRequest, Reach, Server, ServerOptions};
#[cfg(feature = "server")]
pub use store::Store;
pub use wire::{Entry, LARGEST_FILE};

pub const SYNC_PROTOCOL: &[u8] = b"ardios-sync/1";
pub const PAIR_PROTOCOL: &[u8] = b"ardios-pair/1";
