use ardios_state::ProfileId;
use ardios_state::sync_engine::scope::{Adapter, ApplyRecords, ExtractContext, Extraction};
use ardios_state::sync_engine::{IndexMap, IndexSet};
use serde_json::{Value, json};

use super::open_tabs::{local_open_tabs, regular_open_tab};
use super::{PIN_TAB, UNPINNED, pinned_members};
use crate::adapters::CycleContext;

const KEPT_FOR: i64 = 45 * 86_400_000;

pub fn is_unpinned(mark: Option<&Value>) -> bool {
    mark.and_then(Value::as_f64) == Some(1.0)
}

pub struct UnpinnedAdapter {
    cx: CycleContext,
    profile: ProfileId,
}

impl UnpinnedAdapter {
    pub fn new(cx: &CycleContext, profile: &ProfileId) -> Self {
        UnpinnedAdapter {
            cx: cx.clone(),
            profile: profile.clone(),
        }
    }
}

impl Adapter for UnpinnedAdapter {
    fn prefix(&self) -> &str {
        UNPINNED
    }

    fn extract(&mut self, cx: &ExtractContext) -> Option<Extraction> {
        let s = self.cx.view.profile_view(&self.profile)?;
        let pinned = local_open_tabs(&s, &self.profile).pinned;
        let members = pinned_members(&s);
        let was_pinned = |key: &str| {
            cx.base(&format!("{PIN_TAB}{key}"))
                .is_some_and(|v| !v.is_null())
        };
        let values: IndexMap<String, Value> = s
            .tabs
            .values()
            .filter(|t| t.profile_id == self.profile && regular_open_tab(&s, t, &members))
            .map(|t| t.pin_key())
            .filter(|key| !pinned.contains(*key) && was_pinned(key))
            .map(|key| (format!("{UNPINNED}{key}"), json!(1)))
            .collect();
        let outdated: IndexSet<String> = cx
            .base_keys(UNPINNED)
            .into_iter()
            .filter(|k| {
                let key = &k[UNPINNED.len()..];
                let pinned_again = cx
                    .remote(&format!("{PIN_TAB}{key}"))
                    .is_some_and(|v| !v.is_null())
                    && pinned.contains(key);
                let old = cx.stamp(k).is_some_and(|h| {
                    ardios_state::sync_engine::hlc::hlc_wall(h) < cx.now - KEPT_FOR
                });
                pinned_again || old
            })
            .collect();
        Some(Extraction::of(values).ignoring(move |k| !outdated.contains(k)))
    }

    fn apply(
        &mut self,
        _visible: &IndexMap<String, Value>,
        _changed: &IndexSet<String>,
        _records: &ApplyRecords,
    ) -> bool {
        true
    }
}
