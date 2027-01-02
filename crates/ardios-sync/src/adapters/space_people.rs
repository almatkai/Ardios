use std::collections::HashMap;

use ardios_state::actions::Action;
use ardios_state::ids::DEFAULT_PROFILE_ID;
use ardios_state::people;
use ardios_state::profiles::ColorChoice;
use ardios_state::sync_engine::canonical;
use ardios_state::sync_engine::scope::{Adapter, ApplyRecords, ExtractContext, Extraction};
use ardios_state::sync_engine::{IndexMap, IndexSet};
use ardios_state::{BrowserState, ProfileId};
use ardios_theme::ProfileColor;
use serde_json::{Value, json};

use super::app::{enabled_links, profile_extraction};
use super::{CycleContext, FRONT, HOLDER, PERSON, PROFILE, SHARE, SPACE, record_id};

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

fn holds(state: &BrowserState, id: &ProfileId, person: &str) -> bool {
    state
        .profiles
        .get(id)
        .is_some_and(|profile| profile.engine_profile() == person)
}

fn holder_of<'a>(
    state: &BrowserState,
    ids: &SyncIds,
    person: &str,
    told: impl Fn(&str) -> Option<&'a Value>,
) -> Option<String> {
    let mut members: Vec<&String> = ids
        .iter()
        .filter(|(id, _)| holds(state, id, person))
        .map(|(_, sync_id)| sync_id)
        .collect();
    members.sort();
    members
        .iter()
        .find_map(|member| {
            let holder = text(told(&format!("{HOLDER}{member}")), "o")?;
            members
                .iter()
                .any(|known| *known == holder)
                .then(|| holder.to_owned())
        })
        .or_else(|| members.first().map(|first| (*first).clone()))
}

fn person_sync_id<'a>(
    state: &BrowserState,
    ids: &SyncIds,
    person: &str,
    told: impl Fn(&str) -> Option<&'a Value>,
) -> Option<String> {
    ids.get(&person_profile(person))
        .cloned()
        .or_else(|| holder_of(state, ids, person, told))
}

fn person_at(state: &BrowserState, id: &ProfileId) -> String {
    let own = person_key(id);
    let origin = people::people(state).iter().any(|known| known.key == own);
    match state.profiles.get(id) {
        Some(profile) if !origin => profile.engine_profile(),
        _ => own,
    }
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

pub struct PersonHoldersAdapter {
    cx: CycleContext,
}

impl PersonHoldersAdapter {
    pub fn new(cx: &CycleContext) -> Self {
        PersonHoldersAdapter { cx: cx.clone() }
    }
}

impl Adapter for PersonHoldersAdapter {
    fn prefix(&self) -> &str {
        HOLDER
    }

    fn adopt_remote_on_join(&self) -> bool {
        true
    }

    fn extract(&mut self, cx: &ExtractContext) -> Option<Extraction> {
        let state = self.cx.view.state();
        let ids = sync_ids(&self.cx);
        let mut values = IndexMap::new();
        for (id, sync_id) in &ids {
            let Some(person) = state.profiles.get(id).map(|p| p.engine_profile()) else {
                continue;
            };
            let key = format!("{HOLDER}{sync_id}");
            if ids.contains_key(&person_profile(&person)) || waits_to_apply(cx, &key) {
                continue;
            }
            let Some(holder) = holder_of(&state, &ids, &person, |key| cx.remote(key)) else {
                continue;
            };
            let told = cx
                .remote(&key)
                .filter(|told| text(Some(told), "o") == Some(&holder));
            let mut value = json!({ "o": holder });
            if person.is_empty() {
                value["d"] = json!(true);
            }
            values.insert(key, told.cloned().unwrap_or(value));
        }
        values.sort_keys();
        Some(profile_extraction(values, &self.cx, cx))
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
            let Some(sync_id) = person_sync_id(&state, &ids, person, |key| cx.remote(key)) else {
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
            let person = local_id(&ids, record_id(PERSON, key)).map(|id| person_at(&state, id));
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
            let owner = [SHARE, HOLDER]
                .iter()
                .filter_map(|prefix| records.record(&format!("{prefix}{sync_id}")))
                .map(|r| &r.v)
                .find(|v| text(Some(v), "o").is_some());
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
                state.profiles.get(&front).and_then(|profile| {
                    person_sync_id(&state, &ids, &profile.engine_profile(), |key| {
                        cx.remote(key)
                    })
                }),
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
            let person_here = person_at(&state, owner);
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
