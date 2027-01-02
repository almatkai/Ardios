use crate::access::{Access, Devices, INVITATION_MS};
use crate::error::LinkError;
use crate::server::{PairingRequest, Reach, Server, ServerOptions, read_devices, save_devices};
use iroh::SecretKey;
use parking_lot::Mutex;
use qrcodegen::{QrCode, QrCodeEcc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

const SAVED: &str = "host.json";
const DEVICES: &str = "devices.json";
const STOP_WAIT: Duration = Duration::from_millis(500);
const LARGEST_SAVED: usize = 64 * 1024;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub folder: String,
    pub chain: String,
    #[serde(default)]
    pub port: u16,
}

impl Saved {
    pub fn read(directory: &Path) -> Option<Saved> {
        let folder = ardios_fs::beneath::Folder::open_chosen(directory).ok()?;
        let bytes = folder.read_bounded(SAVED, LARGEST_SAVED).ok()??;
        serde_json::from_slice(&bytes).ok()
    }

    fn write(&self, directory: &Path) -> Result<(), LinkError> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| LinkError::Storage)?;
        ardios_fs::beneath::Folder::open_chosen(directory)
            .and_then(|folder| folder.replace(SAVED, &bytes))
            .map_err(|_| LinkError::Storage)
    }
}

pub fn forget(directory: &Path) {
    if let Ok(folder) = ardios_fs::beneath::Folder::open_chosen(directory) {
        folder.remove(SAVED);
        folder.remove(DEVICES);
    }
}

pub fn known(directory: &Path) -> Vec<Linked> {
    read_devices(&directory.join(DEVICES))
        .map(listed)
        .unwrap_or_default()
}

pub fn remove_stopped(directory: &Path, device: &str) -> Result<(), LinkError> {
    let path = directory.join(DEVICES);
    let next = Access::new(read_devices(&path)?).without(device);
    save_devices(&path, &next)
}

fn listed(known: Devices) -> Vec<Linked> {
    known
        .devices
        .into_iter()
        .map(|(id, device)| Linked {
            id,
            name: device.name,
        })
        .collect()
}

#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    pub side: usize,
    pub dark: Vec<bool>,
}

impl Code {
    fn of(text: &str) -> Result<Code, LinkError> {
        let code = QrCode::encode_text(text, QrCodeEcc::Low).map_err(|_| LinkError::TooLarge)?;
        let side = code.size();
        let dark = (0..side)
            .flat_map(|y| (0..side).map(move |x| (x, y)))
            .map(|(x, y)| code.get_module(x, y))
            .collect();
        Ok(Code {
            side: usize::try_from(side).map_err(|_| LinkError::TooLarge)?,
            dark,
        })
    }
}

pub struct Invited {
    pub code: Code,
    pub text: Zeroizing<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linked {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    pub name: String,
    pub code: String,
}

pub struct Host {
    runtime: Option<Runtime>,
    server: Arc<Server>,
    asking: Arc<Mutex<Option<PairingRequest>>>,
    invited: Mutex<Option<Instant>>,
    saved: Saved,
}

impl Host {
    pub fn start(
        key: SecretKey,
        directory: &Path,
        folder: &str,
        chain: &str,
        reach: Reach,
    ) -> Result<Host, LinkError> {
        std::fs::create_dir_all(directory).map_err(|_| LinkError::Storage)?;
        let known = Saved::read(directory)
            .filter(|saved| saved.folder == folder && saved.chain == chain)
            .unwrap_or_else(|| {
                forget(directory);
                Saved {
                    folder: folder.to_owned(),
                    chain: chain.to_owned(),
                    port: 0,
                }
            });
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("ardia-sync-link")
            .enable_all()
            .build()
            .map_err(|_| LinkError::Unreachable)?;
        let started = runtime.block_on(Box::pin(Server::start(ServerOptions {
            key,
            folder: PathBuf::from(folder),
            chain: Some(chain.to_owned()),
            devices: directory.join(DEVICES),
            port: known.port,
            quota: None,
            reach,
            public: Vec::new(),
        })));
        let (server, mut requests) = match started {
            Ok(started) => started,
            Err(problem) => {
                runtime.shutdown_background();
                return Err(problem);
            }
        };
        let saved = Saved {
            port: server.port().unwrap_or(0),
            ..known
        };
        saved.write(directory)?;
        let asking: Arc<Mutex<Option<PairingRequest>>> = Arc::default();
        let waiting = Arc::clone(&asking);
        runtime.spawn(async move {
            while let Some(request) = requests.recv().await {
                let mut waiting = waiting.lock();
                if waiting.as_ref().is_some_and(PairingRequest::is_waiting) {
                    request.decline();
                } else {
                    *waiting = Some(request);
                }
            }
        });
        Ok(Host {
            runtime: Some(runtime),
            server: Arc::new(server),
            asking,
            invited: Mutex::new(None),
            saved,
        })
    }

    pub fn serves(&self, folder: &str, chain: &str) -> bool {
        self.saved.folder == folder && self.saved.chain == chain
    }

    pub fn invite(&self) -> Result<Invited, LinkError> {
        self.decline();
        let invitation = self.server.invite();
        *self.invited.lock() = Some(Instant::now());
        Ok(Invited {
            code: Code::of(&invitation.encode_short())?,
            text: invitation.encode(),
        })
    }

    pub fn withdraw(&self) {
        self.server.withdraw_invitation();
        *self.invited.lock() = None;
        self.decline();
    }

    pub fn invitation_left(&self) -> Option<Duration> {
        if !self.server.invitation_is_open() {
            return None;
        }
        let since = (*self.invited.lock())?.elapsed();
        Duration::from_millis(INVITATION_MS.unsigned_abs())
            .checked_sub(since)
            .filter(|left| !left.is_zero())
    }

    pub fn asking(&self) -> Option<Asking> {
        let asking = self.asking.lock();
        asking
            .as_ref()
            .filter(|request| request.is_waiting())
            .map(|request| Asking {
                name: request.name.clone(),
                code: request.code.clone(),
            })
    }

    pub fn approve(&self, code: &str, gift: Zeroizing<Vec<u8>>) -> bool {
        let mut asking = self.asking.lock();
        if asking.as_ref().is_none_or(|request| request.code != code) {
            return false;
        }
        let approved = asking.take().is_some_and(|request| request.approve(gift));
        *self.invited.lock() = None;
        approved
    }

    pub fn decline(&self) {
        if let Some(request) = self.asking.lock().take() {
            request.decline();
        }
    }

    pub fn devices(&self) -> Vec<Linked> {
        let known = self.server.devices().into_iter();
        known
            .map(|(id, device)| Linked {
                id,
                name: device.name,
            })
            .collect()
    }

    pub fn remove(&self, device: &str) -> Result<(), LinkError> {
        self.server.remove(device)
    }

    pub fn changed(&self) {
        self.server.changed();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let Some(runtime) = self.runtime.take() else {
            return;
        };
        let server = Arc::clone(&self.server);
        runtime.block_on(async move {
            let _ = tokio::time::timeout(STOP_WAIT, server.stop()).await;
        });
        runtime.shutdown_background();
    }
}
