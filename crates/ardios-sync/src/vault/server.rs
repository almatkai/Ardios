use std::path::Path;
use std::sync::Arc;

use ardios_state::sync_engine::sync_core::SyncKeys;
use ardios_state::sync_engine::{Listing, TransportError};
use ardios_sync_link::LinkError;

use super::{PlainFolders, Vault, hide_legacy_passwords};
use crate::server_link::{self, ServerLink};

impl Vault {
    pub(crate) fn server(keys: Arc<SyncKeys>, link: Result<Arc<ServerLink>, LinkError>) -> Self {
        Self {
            sealed_limit: server_link::PAYLOAD_LIMIT,
            server: Some(link),
            ..Vault::new(Path::new(""), keys, Arc::new(PlainFolders))
        }
    }

    pub(super) fn on_server<T>(
        &self,
        ask: impl FnOnce(&ServerLink, &str) -> Result<T, LinkError>,
    ) -> Option<Result<T, LinkError>> {
        let link = self.server.as_ref()?;
        Some(match link {
            Ok(link) => ask(link, self.keys.chain_tag()),
            Err(problem) => Err(*problem),
        })
    }

    pub(crate) fn server_chain_exists(&self) -> Option<Result<bool, LinkError>> {
        self.on_server(|link, chain| link.has_chain(chain))
    }

    pub(super) fn read_server_with<F>(
        &self,
        scope: &str,
        is_known: &F,
    ) -> Result<Listing, TransportError>
    where
        F: Fn(&str) -> bool,
    {
        let scope = self.keys.scope_tag(scope);
        let mut listing = Listing::default();
        let read = self.on_server(|link, chain| {
            if !link.has_chain(chain)? {
                return Ok(None);
            }
            let files = link.files(chain, &scope)?;
            listing.present = files.iter().map(|file| file.id.clone()).collect();
            let news = files.into_iter().filter(|file| !is_known(&file.id));
            link.read(chain, &scope, news.collect()).map(Some)
        });
        let read = read
            .unwrap_or(Err(LinkError::Unreachable))
            .map_err(server_link::failed)?
            .ok_or(TransportError::ChainMissing)?;
        for (file, sealed) in read {
            let sealed = match sealed {
                Ok(sealed) => sealed,
                Err(LinkError::Missing) => {
                    listing.present.retain(|id| *id != file.id);
                    continue;
                }
                Err(_) => {
                    listing.pending.push(file.id);
                    continue;
                }
            };
            let opened = self.keys.open(&sealed, &scope, &file.id).ok();
            match opened.and_then(|plain| hide_legacy_passwords(&plain, &self.keys)) {
                Some(payload) => listing.files.push((file.id, payload)),
                None => listing.damaged.push((file.id.clone(), file.age())),
            }
        }
        Ok(listing)
    }
}
