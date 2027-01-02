use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ardios_sync::keys::KeyStore;
use ardios_sync_link::host::{self, Host, Saved};
use ardios_sync_link::{LinkError, Reach, SecretKey};
use ardios_ui::sync_api::{
    LinkAction, LinkAsking, LinkDevice, LinkView, SyncAnswer, SyncState, is_online_location,
};
use parking_lot::Mutex;
use zeroize::Zeroizing;

use super::actions::{ActionContext, platform};
use super::{SyncEngine, owner_check};
use crate::AppCoordinator;

const DIRECTORY: &str = "SyncLink";
const OWN_FOLDER: &str = "Phone Sync";
const KEY_ACCOUNT: &str = "link-host";
const QR_SCALE: usize = 6;
const QR_QUIET: usize = 4;
pub const REASON: &str = "let this device sync with your computer";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    folder: String,
    chain: String,
}

#[derive(Default)]
struct Inner {
    host: Mutex<Option<Arc<Host>>>,
    code: Mutex<Option<Zeroizing<String>>>,
    problem: Mutex<Option<String>>,
    seen: Mutex<Option<(Option<Target>, bool)>>,
    work: Mutex<()>,
    closed: AtomicBool,
}

#[derive(Clone, Default)]
pub struct LinkHost(Arc<Inner>);

fn directory(engine: &SyncEngine) -> PathBuf {
    engine.data_dir().join(DIRECTORY)
}

fn target(engine: &SyncEngine) -> Option<Target> {
    Some(Target {
        folder: engine.watched_folder()?,
        chain: engine.keys().keys()?.chain_tag().to_owned(),
    })
}

fn told(problem: LinkError) -> String {
    match problem {
        LinkError::Storage => "Ardia can’t use the sync folder right now.".to_owned(),
        LinkError::Unreachable => {
            "Ardia couldn’t get ready for other devices. Check your network and try again."
                .to_owned()
        }
        other => format!("Ardia couldn’t get ready for other devices: {other}."),
    }
}

fn server_key(keys: &dyn KeyStore) -> Result<SecretKey, String> {
    let unreadable = || "Ardia couldn’t save its key for other devices.".to_owned();
    if let Some(known) = keys.lookup(KEY_ACCOUNT).map_err(|_| unreadable())? {
        let bytes: Zeroizing<[u8; 32]> =
            Zeroizing::new(known.as_slice().try_into().map_err(|_| unreadable())?);
        return Ok(SecretKey::from_bytes(&bytes));
    }
    let key = SecretKey::generate();
    let bytes = Zeroizing::new(key.to_bytes());
    keys.save(&bytes[..], KEY_ACCOUNT)
        .then_some(key)
        .ok_or_else(unreadable)
}

fn png(code: &host::Code) -> Option<Arc<gpui::Image>> {
    let side = u32::try_from((code.side + QR_QUIET * 2) * QR_SCALE).ok()?;
    let image = image::GrayImage::from_fn(side, side, |x, y| {
        let at = |value: u32| (value as usize / QR_SCALE).checked_sub(QR_QUIET);
        let dark = at(x)
            .zip(at(y))
            .filter(|(x, y)| *x < code.side && *y < code.side)
            .and_then(|(x, y)| code.dark.get(y * code.side + x))
            .is_some_and(|dark| *dark);
        image::Luma([if dark { 0 } else { 255 }])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        bytes.into_inner(),
    )))
}

impl LinkHost {
    fn running(&self) -> Option<Arc<Host>> {
        self.0.host.lock().clone()
    }

    pub fn changed(&self) {
        if let Some(host) = self.running() {
            host.changed();
        }
    }

    pub fn follow(
        &self,
        engine: &Arc<SyncEngine>,
        keys: impl FnOnce() -> Box<dyn KeyStore> + Send + 'static,
    ) {
        let offline = engine.published().status.state == SyncState::Offline;
        let wanted = Some((target(engine), offline));
        if self.0.closed.load(Ordering::Acquire)
            || std::mem::replace(&mut *self.0.seen.lock(), wanted.clone()) == wanted
        {
            return;
        }
        let (link, engine) = (self.clone(), engine.clone());
        let started =
            crate::counted::utility_under("ardia-sync-link-host", crate::counted::token(), {
                move || link.settle(&engine, keys)
            });
        if let Err(problem) = started {
            log::warn!("[sync-link] this computer can't serve other devices: {problem}");
        }
    }

    fn settle(&self, engine: &Arc<SyncEngine>, keys: impl FnOnce() -> Box<dyn KeyStore>) {
        let _working = self.0.work.lock();
        let directory = directory(engine);
        let Some(saved) = Saved::read(&directory) else {
            self.set(engine, None);
            return;
        };
        let Some(target) = target(engine) else {
            self.set(engine, None);
            return;
        };
        if saved.folder != target.folder || saved.chain != target.chain {
            self.set(engine, None);
            host::forget(&directory);
            return;
        }
        if self
            .running()
            .is_some_and(|host| host.serves(&target.folder, &target.chain))
        {
            return;
        }
        if let Err(problem) = self.start(engine, &target, keys().as_ref()) {
            log::warn!("[sync-link] {problem}");
        }
    }

    fn start(
        &self,
        engine: &Arc<SyncEngine>,
        target: &Target,
        keys: &dyn KeyStore,
    ) -> Result<Arc<Host>, String> {
        self.set(engine, None);
        let started = server_key(keys).and_then(|key| {
            Host::start(
                key,
                &directory(engine),
                &target.folder,
                &target.chain,
                Reach::Anywhere,
            )
            .map_err(told)
        });
        match started {
            Ok(host) => {
                let host = Arc::new(host);
                self.set(engine, Some(host.clone()));
                ardios_telemetry::counts::count("sync_link_hosts_started");
                Ok(host)
            }
            Err(problem) => {
                *self.0.problem.lock() = Some(problem.clone());
                Err(problem)
            }
        }
    }

    fn set(&self, engine: &SyncEngine, host: Option<Arc<Host>>) {
        let host = host.filter(|_| !self.0.closed.load(Ordering::Acquire));
        *self.0.code.lock() = None;
        *self.0.problem.lock() = None;
        let previous = std::mem::replace(&mut *self.0.host.lock(), host);
        drop(previous);
        self.set_pace(engine);
    }

    fn set_pace(&self, engine: &SyncEngine) {
        let linked = self
            .running()
            .is_some_and(|host| !host.devices().is_empty());
        engine.sync_promptly(linked);
    }

    pub fn close(&self) {
        self.0.closed.store(true, Ordering::Release);
        *self.0.code.lock() = None;
        let running = self.0.host.lock().take();
        drop(running);
    }

    fn view(&self, engine: &SyncEngine) -> LinkView {
        let host = self.running();
        let host = host.as_deref();
        LinkView {
            on: host.is_some() || Saved::read(&directory(engine)).is_some(),
            devices: host
                .map_or_else(|| host::known(&directory(engine)), Host::devices)
                .into_iter()
                .map(|device| LinkDevice {
                    id: device.id,
                    name: device.name,
                })
                .collect(),
            asking: host.and_then(Host::asking).map(|asking| LinkAsking {
                name: asking.name,
                code: asking.code,
            }),
            seconds_left: host
                .and_then(Host::invitation_left)
                .map(|left| left.as_secs()),
            problem: self.0.problem.lock().clone(),
        }
    }

    fn turned_on(&self, context: &ActionContext) -> Result<Arc<Host>, String> {
        let engine = context.engine();
        let _working = self.0.work.lock();
        if !engine.enabled() {
            let own = engine.data_dir().join(OWN_FOLDER);
            engine
                .turn_on(&own.to_string_lossy())
                .map_err(|problem| problem.text())?;
        }
        if engine
            .published()
            .folder
            .as_deref()
            .is_some_and(is_online_location)
        {
            return Err(
                "Sync is stored somewhere else, so connect other devices there.".to_owned(),
            );
        }
        let target =
            target(engine).ok_or("Unlock Sync with your recovery phrase first.".to_owned())?;
        if let Some(host) = self
            .running()
            .filter(|host| host.serves(&target.folder, &target.chain))
        {
            return Ok(host);
        }
        let app = context.app.upgrade();
        let scratch = app.is_none_or(|app| app.config.scratch);
        let keys = super::keys::store_for(engine.data_dir(), scratch);
        self.start(engine, &target, keys.as_ref())
    }

    fn invite(&self, context: &ActionContext) -> SyncAnswer {
        let invited = self
            .turned_on(context)
            .and_then(|host| host.invite().map_err(told));
        match invited {
            Ok(invited) => {
                *self.0.code.lock() = Some(invited.text);
                ardios_telemetry::counts::count("sync_link_codes_shown");
                SyncAnswer::Image(png(&invited.code))
            }
            Err(problem) => SyncAnswer::Failed(problem),
        }
    }

    fn approve(&self, context: &ActionContext, code: &str) -> SyncAnswer {
        if !owner_check::alone(|| platform::confirm_disclosure(context, REASON)) {
            return SyncAnswer::Link(self.view(context.engine()));
        }
        SyncAnswer::Flag(self.approve_confirmed(context.engine(), code))
    }

    fn approve_confirmed(&self, engine: &SyncEngine, code: &str) -> bool {
        let Some(host) = self.running() else {
            return false;
        };
        let served = target(engine).is_some_and(|now| host.serves(&now.folder, &now.chain));
        let approved = served
            && engine
                .keys()
                .entropy()
                .is_some_and(|entropy| host.approve(code, entropy));
        *self.0.code.lock() = None;
        if approved {
            engine.sync_promptly(true);
            ardios_telemetry::counts::count("sync_link_devices_added");
        }
        approved
    }

    pub fn turn_off(&self, context: &ActionContext) {
        let engine = context.engine();
        let _working = self.0.work.lock();
        self.set(engine, None);
        host::forget(&directory(engine));
        let app = context.app.upgrade();
        let scratch = app.is_none_or(|app| app.config.scratch);
        super::keys::store_for(engine.data_dir(), scratch).delete(KEY_ACCOUNT);
    }

    pub fn run(&self, context: &ActionContext, action: LinkAction) -> SyncAnswer {
        let engine = context.engine();
        match action {
            LinkAction::Look => {}
            LinkAction::Invite => return self.invite(context),
            LinkAction::Approve(code) => return self.approve(context, &code),
            LinkAction::Withdraw => {
                *self.0.code.lock() = None;
                if let Some(host) = self.running() {
                    host.withdraw();
                }
            }
            LinkAction::Decline => {
                if let Some(host) = self.running() {
                    host.withdraw();
                    ardios_telemetry::counts::count("sync_link_devices_declined");
                }
            }
            LinkAction::Copy => {
                let code = self.0.code.lock().clone();
                return SyncAnswer::Flag(
                    code.is_some_and(|code| platform::copy_concealed(context, &code)),
                );
            }
            LinkAction::Remove(device) => {
                let removed = {
                    let _working = self.0.work.lock();
                    self.running().map_or_else(
                        || host::remove_stopped(&directory(engine), &device),
                        |host| host.remove(&device),
                    )
                };
                self.set_pace(engine);
                if let Err(problem) = removed {
                    return SyncAnswer::Failed(told(problem));
                }
            }
            LinkAction::TurnOff => self.turn_off(context),
        }
        SyncAnswer::Link(self.view(engine))
    }
}

pub fn follow(coordinator: &AppCoordinator, engine: &Arc<SyncEngine>) {
    let link = coordinator
        .bridge
        .lock()
        .sync_init
        .folder_watch
        .link
        .clone();
    let (data_dir, scratch) = (engine.data_dir().to_path_buf(), coordinator.config.scratch);
    link.follow(engine, move || super::keys::store_for(&data_dir, scratch));
}

#[cfg(all(test, unix))]
mod tests;
