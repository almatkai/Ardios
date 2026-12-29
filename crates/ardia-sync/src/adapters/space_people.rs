use std::collections::HashMap;

use ardia_state::actions::Action;
use ardia_state::ids::DEFAULT_PROFILE_ID;
use ardia_state::people;
use ardia_state::profiles::ColorChoice;
use ardia_state::sync_engine::canonical;
use ardia_state::sync_engine::scope::{Adapter, ApplyRecords, ExtractContext, Extraction};
use ardia_state::sync_engine::{IndexMap, IndexSet};
use ardia_state::{BrowserState, ProfileId};
use ardia_theme::ProfileColor;
use serde_json::{Value, json};

use super::app::{enabled_links, profile_extraction};
use super::{CycleContext, FRONT, PERSON, PROFILE, SHARE, SPACE, record_id};

type SyncIds = HashMap<ProfileId, String>;

fn sync_ids(cx: &CycleContext) -> SyncIds {
    enabled_links(cx)
        .into_iter()
        .map(|(id, link)| (id, link.sync_id))
        .collect()
}

fn local_id<'a>(ids: &'a SyncIds, sync_id: &str) -> Option<&'a ProfileId> {
    ids.iter()
        .find(|(_, known)| *known == sync_id)
        .map(|(id, _)| id)
}

fn space_sync_id(state: &BrowserState, ids: &SyncIds, id: &ProfileId) -> Option<String> {
    ids.get(&people::space_key(state, id)).cloned().or_else(|| {
        people::members(state, id)
            .iter()
            .filter_map(|member| ids.get(member))
            .min()
            .cloned()
    })
}

fn person_profile(key: &str) -> ProfileId {
    ProfileId::new(if key.is_empty() {
        DEFAULT_PROFILE_ID
    } else {
        key
    })
}

fn person_key(id: &ProfileId) -> String {
    if id.as_str() == DEFAULT_PROFILE_ID {
        String::new()
    } else {
        id.to_string()
    }
}

fn person_sync_id(state: &BrowserState, ids: &SyncIds, id: &ProfileId) -> Option<String> {
    let key = state.profiles.get(id)?.engine_profile();
    ids.get(&person_profile(&key)).cloned()
}

fn waits_to_apply(cx: &ExtractContext, key: &str) -> bool {
    cx.remote(key).is_some_and(|value| {
        !value.is_null()
            && canonical(value)
                != cx
                    .base_json(key)
                    .map_or_else(|| "null".to_owned(), str::to_owned)
    })
}

fn text<'a>(value: Option<&'a Value>, field: &str) -> Option<&'a str> {
    value?.get(field)?.as_str()
}

pub struct SpaceMembersAdapter {
    cx: CycleContext,
}

impl SpaceMembersAdapter {
    pub fn new(cx: &CycleContext) -> Self {
        SpaceMembersAdapter { cx: cx.clone() }
    }
}

impl Adapter for SpaceMembersAdapter {
    fn prefix(&self) -> &str {
        SPACE
    }

    fn adopt_remote_on_join(&self) -> bool {
        true
    }

    fn extract(&mut self, cx: &ExtractContext) -> Option<Extraction> {
        let state = self.cx.view.state();
        let ids = sync_ids(&self.cx);
        let mut values = IndexMap::new();
        for (id, sync_id) in &ids {
            let key = format!("{SPACE}{sync_id}");
            let Some(space) = space_sync_id(&state, &ids, id) else {
                continue;
            };
            if (space != *sync_id || cx.known(&key)) && !waits_to_apply(cx, &key) {
                values.insert(key, json!({ "s": space }));
            }
        }
        values.sort_keys();
        Some(profile_extraction(values, &self.cx, cx))
    }

    fn apply(
        &mut self,
        visible: &IndexMap<String, Value>,
        changed: &IndexSet<String>,
        records: &ApplyRecords,
    ) -> bool {
        let ids = sync_ids(&self.cx);
        let mut ok = true;
        for key in changed {
            let Some(space) = text(visible.get(key), "s") else {
                continue;
            };
            let sync_id = record_id(SPACE, key);
            let (Some(profile), Some(space_here)) =
                (local_id(&ids, sync_id), local_id(&ids, space))
            else {
                records.defer(key);
                continue;
            };
            if space == sync_id {
                continue;
            }
            ok &= self
                .cx
                .host
                .dispatch(Action::JoinSpace {
                    profile: profile.clone(),
                    space: space_here.clone(),
                })
                .is_ok();
        }
        ok
    }
}

pub struct PeopleAdapter {
    cx: CycleContext,
}

impl PeopleAdapter {
    pub fn new(cx: &CycleContext) -> Self {
        PeopleAdapter { cx: cx.clone() }
    }
}

impl Adapter for PeopleAdapter {
    fn prefix(&self) -> &str {
        PERSON
    }

    fn adopt_remote_on_join(&self) -> bool {
        true
    }

    fn extract(&mut self, cx: &ExtractContext) -> Option<Extraction> {
        let state = self.cx.view.state();
        let ids = sync_ids(&self.cx);
        let mut values = IndexMap::new();
        for (person, meta) in &state.settings.people {
            let Some(sync_id) = ids.get(&person_profile(person)) else {
                continue;
            };
            let key = format!("{PERSON}{sync_id}");
            if waits_to_apply(cx, &key) {
                continue;
            }
            values.insert(
                key,
                json!({
                    "n": meta.name,
                    "i": meta.icon,
                    "c": meta.color.as_ref().map(ColorChoice::key),
                }),
            );
        }
        Some(profile_extraction(values, &self.cx, cx))
    }

    fn apply(
        &mut self,
        visible: &IndexMap<String, Value>,
        changed: &IndexSet<String>,
        records: &ApplyRecords,
    ) -> bool {
        let state = self.cx.host.state();
        let ids = sync_ids(&self.cx);
        let mut ok = true;
        for key in changed {
            let record = visible.get(key);
            let Some(name) = text(record, "n").filter(|name| !name.trim().is_empty()) else {
                continue;
            };
            let person = local_id(&ids, record_id(PERSON, key)).map(person_key);
            let Some(person) = person.filter(|person| {
                people::people(&state)
                    .iter()
                    .any(|known| known.key == *person)
            }) else {
                records.defer(key);
                continue;
            };
            ok &= self
                .cx
                .host
                .dispatch(Action::UpdatePerson {
                    person,
                    name: Some(name.to_owned()),
                    icon: Some(text(record, "i").map(str::to_owned)),
                    color: text(record, "c")
                        .and_then(ProfileColor::from_key)
                        .map(ColorChoice::from),
                })
                .is_ok();
        }
        ok
    }
}

pub struct SpaceFrontsAdapter {
    cx: CycleContext,
}

impl SpaceFrontsAdapter {
    pub fn new(cx: &CycleContext) -> Self {
        SpaceFrontsAdapter { cx: cx.clone() }
    }
}

fn member_offered(records: &ApplyRecords, space: &str, person: &str) -> bool {
    records
        .state()
        .records_with(PROFILE)
        .iter()
        .any(|(key, found)| {
            let sync_id = record_id(PROFILE, key);
            let place = records.record(&format!("{SPACE}{sync_id}")).map(|r| &r.v);
            let owner = records.record(&format!("{SHARE}{sync_id}")).map(|r| &r.v);
            !found.v.is_null()
                && text(place, "s").unwrap_or(sync_id) == space
                && text(owner, "o").unwrap_or(sync_id) == person
        })
}

impl Adapter for SpaceFrontsAdapter {
    fn prefix(&self) -> &str {
        FRONT
    }

    fn adopt_remote_on_join(&self) -> bool {
        true
    }

    fn extract(&mut self, cx: &ExtractContext) -> Option<Extraction> {
        let state = self.cx.view.state();
        let ids = sync_ids(&self.cx);
        let mut values = IndexMap::new();
        for front in people::spaces(&state) {
            let (Some(space), Some(person)) = (
                space_sync_id(&state, &ids, &front),
                person_sync_id(&state, &ids, &front),
            ) else {
                continue;
            };
            let key = format!("{FRONT}{space}");
            let shared = people::members(&state, &front).len() > 1;
            if (shared || cx.known(&key)) && !waits_to_apply(cx, &key) {
                values.insert(key, json!({ "p": person }));
            }
        }
        Some(profile_extraction(values, &self.cx, cx))
    }

    fn apply(
        &mut self,
        visible: &IndexMap<String, Value>,
        changed: &IndexSet<String>,
        records: &ApplyRecords,
    ) -> bool {
        let mut ok = true;
        for key in changed {
            let Some(person) = text(visible.get(key), "p") else {
                continue;
            };
            let state = self.cx.host.state();
            let ids = sync_ids(&self.cx);
            let space_id = record_id(FRONT, key);
            let space = ids
                .keys()
                .find(|id| space_sync_id(&state, &ids, id).as_deref() == Some(space_id))
                .cloned();
            let (Some(space), Some(owner)) = (space, local_id(&ids, person)) else {
                records.defer(key);
                continue;
            };
            let person_here = person_key(owner);
            let member_here = people::members(&state, &space).iter().any(|member| {
                state
                    .profiles
                    .get(member)
                    .is_some_and(|found| found.engine_profile() == person_here)
            });
            if !member_here && member_offered(records, space_id, person) {
                records.defer(key);
                continue;
            }
            ok &= self
                .cx
                .host
                .dispatch(Action::ShowSpacePerson {
                    space,
                    person: person_here,
                })
                .is_ok();
        }
        ok
    }
}
