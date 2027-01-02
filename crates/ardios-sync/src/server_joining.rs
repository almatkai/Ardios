use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use ardios_state::sync_api::{FolderInfo, PhraseProblem, sync_server_location};
use zeroize::Zeroizing;

use super::{COMPUTER, PROMPT_TAB_MS, Phrase, SyncEngine, device_name, server_link};

impl SyncEngine {
    pub(super) fn server_info(&self, location: &str, server: &str, default: &Path) -> FolderInfo {
        let chains = self.server_link(server).and_then(|link| link.chains()).ok();
        FolderInfo {
            path: location.to_owned(),
            default_path: default.to_string_lossy().into_owned(),
            icloud_available: self.icloud_available(),
            in_icloud: false,
            exists: chains.is_some(),
            writable: chains.is_some(),
            has_sync_data: chains.is_some_and(|chains| !chains.is_empty()),
            drive_cleanup_pending: false,
        }
    }

    pub(super) fn server_link(
        &self,
        server: &str,
    ) -> Result<Arc<server_link::ServerLink>, ardios_sync_link::LinkError> {
        let mut held = self.server.lock();
        if let Some(link) = held.as_ref().filter(|link| link.server == server) {
            return Ok(link.clone());
        }
        let link = server_link::ServerLink::open(&self.data_dir, self.key_store.as_ref(), server)?;
        let (schedule, wake) = (Arc::downgrade(&self.schedule), Arc::downgrade(&self.wake));
        link.follow(self.data_dir.clone(), move || {
            let Some((schedule, wake)) = schedule.upgrade().zip(wake.upgrade()) else {
                return false;
            };
            let mut schedule = schedule.lock();
            let now = schedule.now();
            schedule.note_folder_changed(now, &[]);
            wake.notify_all();
            true
        });
        self.on_server.store(true, Ordering::Release);
        *held = Some(link.clone());
        Ok(link)
    }

    pub(super) fn forget_server(&self, server: &str) {
        let mut held = self.server.lock();
        if held.as_ref().is_some_and(|link| link.server == server) {
            *held = None;
            self.on_server.store(false, Ordering::Release);
        }
        drop(held);
        server_link::forget(&self.data_dir, self.key_store.as_ref(), server);
    }

    pub fn join_server(&self, code: &str) -> Result<String, String> {
        self.cancel_joining();
        let joining =
            server_link::Joining::begin(code, &device_name()).map_err(server_link::told)?;
        let shown = joining.code.clone();
        *self.joining.lock() = Some(joining);
        Ok(shown)
    }

    pub fn cancel_joining(&self) {
        self.join_turn.fetch_add(1, Ordering::AcqRel);
        self.joining.lock().take();
    }

    pub fn finish_joining(&self) -> Result<(String, Option<Phrase>), String> {
        let turn = self.join_turn.load(Ordering::Acquire);
        let joining = self.joining.lock().take();
        let joining =
            joining.ok_or_else(|| server_link::told(ardios_sync_link::LinkError::Expired))?;
        let (enabled, folder) = {
            let doc = self.doc.lock();
            (doc.enabled, doc.folder.clone())
        };
        let joined = joining
            .finish(&self.data_dir, self.key_store.as_ref())
            .map_err(server_link::told)?;
        let location = sync_server_location(&joined.server);
        if self.join_turn.load(Ordering::Acquire) != turn {
            if folder.as_deref() != Some(location.as_str()) {
                self.forget_server(&joined.server);
            }
            return Err(server_link::told(ardios_sync_link::LinkError::Cancelled));
        }
        if enabled && folder.as_deref() != Some(location.as_str()) {
            self.forget_server(&joined.server);
            return Err(format!(
                "Turn off sync on this {COMPUTER} before using another sync server."
            ));
        }
        self.server
            .lock()
            .take_if(|link| link.server == joined.server);
        if enabled {
            self.schedule(Duration::ZERO);
        } else {
            self.set_folder(&location);
        }
        ardios_telemetry::counts::count("sync_server_joined");
        Ok((location, joined.entropy))
    }

    pub fn enter_entropy(&self, folder: &str, entropy: &[u8]) -> Result<(), PhraseProblem> {
        if self.enabled() {
            return Ok(());
        }
        let entropy: Zeroizing<[u8; 32]> =
            Zeroizing::new(entropy.try_into().map_err(|_| PhraseProblem::Unavailable)?);
        let words = ardios_state::sync_engine::sync_core::phrase::words(&entropy);
        self.enter_phrase(folder, &Zeroizing::new(words.join(" ")))
    }

    pub fn note_tab_edit(&self) {
        if self.is_prompt() && self.enabled() && !self.schedule.lock().running {
            self.schedule(Duration::from_millis(PROMPT_TAB_MS));
        }
    }

    pub(super) fn is_prompt(&self) -> bool {
        self.prompt.load(Ordering::Acquire) || self.on_server.load(Ordering::Acquire)
    }

    pub fn sync_promptly(&self, prompt: bool) {
        self.prompt.store(prompt, Ordering::Release);
    }
}
