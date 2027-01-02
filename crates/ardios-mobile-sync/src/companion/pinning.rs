use super::adapters::is_web_url;
use super::cycle::Mutation;
use super::legacy::from_legacy_url;
use super::state::{Companion, CompanionError};
use super::view::{data_owner, live_profiles, visible};
use crate::clock;
use crate::host::Host;
use crate::js;
use ardios_sync_merge::{Millis, Op, ScopeState, SyncRecord, assign_positions};
use serde_json::{Value, json};

const APP: &str = "app";
const FRONT: &str = "front:";
const TAB: &str = "pin:t:";
const GROUP: &str = "pin:g:";
const ROW: &str = "pinrow:";
const ORDER: &str = "pord:g:";
const UNPINNED: &str = "unpin:";
const SHARES_FAVORITES: &str = "pta:";
const LEFT_BEHIND: [&str; 3] = ["tilefold:", "pinn:t:", "pgh:"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinPlace {
    Favorites,
    Pinned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinInput {
    pub profile: String,
    pub key: String,
    pub url: String,
    pub title: String,
    pub place: PinPlace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    pub mutation: Mutation,
    pub key: String,
}

type Writes = Vec<(String, Value)>;

struct Before {
    name: String,
    queued: usize,
    records: Vec<(String, Option<SyncRecord>)>,
}

fn scope_of(profile: &str) -> String {
    format!("p:{profile}")
}

fn live<'a>(scope: &'a ScopeState, key: &str) -> Option<&'a Value> {
    scope
        .records
        .get(key)
        .map(|r| &r.v)
        .filter(|v| !v.is_null())
}

fn is_row(scope: &ScopeState, key: &str) -> bool {
    live(scope, &format!("{ROW}{key}")).and_then(Value::as_f64) == Some(1.0)
}

fn is_loose(value: &Value) -> bool {
    js::non_empty(js::field(value, "g")).is_none()
}

fn same_page(scope: &ScopeState, url: &str) -> Option<String> {
    visible(scope, TAB)
        .find(|(_, v)| is_loose(v) && from_legacy_url(js::str_or(js::field(v, "u"), "")) == url)
        .and_then(|(k, _)| k.strip_prefix(TAB).map(str::to_owned))
}

fn last_position(scope: &ScopeState, key: &str, place: PinPlace) -> String {
    let mut slots: Vec<(String, usize)> = visible(scope, TAB)
        .filter_map(|(k, v)| {
            let id = k.strip_prefix(TAB)?;
            let pos = js::non_empty(js::field(v, "pos"))?;
            (id != key && is_loose(v)).then(|| (pos, usize::from(is_row(scope, id))))
        })
        .chain(
            visible(scope, GROUP)
                .filter_map(|(_, v)| Some((js::non_empty(js::field(v, "pos"))?, 2))),
        )
        .collect();
    slots.sort_by(|a, z| js::order(&a.0, &z.0));
    let most = usize::from(place == PinPlace::Pinned);
    let at = slots
        .iter()
        .rposition(|(_, rank)| *rank <= most)
        .map_or(0, |i| i + 1);
    let mut existing: Vec<Option<&str>> = slots.iter().map(|(pos, _)| Some(pos.as_str())).collect();
    existing.insert(at, None);
    assign_positions(&existing)
        .into_iter()
        .nth(at)
        .unwrap_or_default()
}

fn placing(scope: &ScopeState, key: &str, input: &PinInput) -> Writes {
    let known = live(scope, &format!("{TAB}{key}"));
    let row = json!(u8::from(input.place == PinPlace::Pinned));
    if let Some(value) = known
        && is_loose(value)
        && live(scope, &format!("tilefold:{key}")).is_none()
        && is_row(scope, key) == (input.place == PinPlace::Pinned)
    {
        return Writes::new();
    }
    let mut value = known
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({ "u": input.url, "t": null, "i": null, "ti": input.title }));
    if let Some(fields) = value.as_object_mut() {
        fields.insert("g".into(), Value::Null);
        fields.insert(
            "pos".into(),
            Value::String(last_position(scope, key, input.place)),
        );
    }
    let mut writes = vec![(format!("{ROW}{key}"), row), (format!("{TAB}{key}"), value)];
    if live(scope, &format!("{UNPINNED}{key}")).is_some() {
        writes.push((format!("{UNPINNED}{key}"), Value::Null));
    }
    writes.extend(left_behind(scope, key));
    writes.extend(groups_kept_in_place(scope, key));
    writes
}

fn removing(scope: &ScopeState, key: &str) -> Writes {
    let mut writes: Writes = [TAB, ROW]
        .iter()
        .map(|prefix| format!("{prefix}{key}"))
        .filter(|k| live(scope, k).is_some())
        .map(|k| (k, Value::Null))
        .collect();
    writes.extend(left_behind(scope, key));
    writes.extend(groups_kept_in_place(scope, key));
    writes
}

fn is_favorite(scope: &ScopeState, key: &str) -> bool {
    live(scope, &format!("{TAB}{key}")).is_some_and(is_loose) && !is_row(scope, key)
}

fn row_before(scope: &ScopeState, key: &str) -> Option<String> {
    let mut rows: Vec<(String, &str)> = visible(scope, TAB)
        .filter_map(|(k, v)| {
            let id = k.strip_prefix(TAB)?;
            let pos = js::non_empty(js::field(v, "pos")).unwrap_or_else(|| format!("\u{ffff}{id}"));
            (is_loose(v) && is_row(scope, id)).then_some((pos, id))
        })
        .collect();
    rows.sort_by(|a, z| js::order(&a.0, &z.0).then_with(|| js::order(a.1, z.1)));
    let at = rows.iter().position(|(_, id)| *id == key)?;
    at.checked_sub(1)
        .and_then(|i| rows.get(i))
        .map(|(_, id)| (*id).to_owned())
}

fn groups_kept_in_place(scope: &ScopeState, key: &str) -> Writes {
    let mut writes: Writes = visible(scope, ORDER)
        .filter(|(_, v)| js::as_str(js::field(v, "a")) == Some(key))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if writes.is_empty() {
        return writes;
    }
    let anchor = row_before(scope, key).map_or(Value::Null, Value::String);
    for (_, value) in &mut writes {
        if let Some(fields) = value.as_object_mut() {
            fields.insert("a".into(), anchor.clone());
        }
    }
    writes
}

fn left_behind(scope: &ScopeState, key: &str) -> Writes {
    LEFT_BEHIND
        .iter()
        .map(|prefix| format!("{prefix}{key}"))
        .filter(|k| live(scope, k).is_some())
        .map(|k| (k, Value::Null))
        .collect()
}

impl Companion {
    pub fn pin(
        &mut self,
        input: &PinInput,
        host: &dyn Host,
        now: Millis,
    ) -> Result<Pinned, CompanionError> {
        let refused = Pinned {
            mutation: Mutation::REFUSED,
            key: input.key.clone(),
        };
        let Some(scope) = self.pin_scope(&input.profile)? else {
            return Ok(refused);
        };
        let known = live(scope, &format!("{TAB}{}", input.key)).is_some();
        if !known && !is_web_url(&input.url) {
            return Ok(refused);
        }
        let key = if known {
            input.key.clone()
        } else {
            same_page(scope, &input.url).unwrap_or_else(|| input.key.clone())
        };
        let was_favorite = is_favorite(scope, &key);
        let mut input = input.clone();
        if let Some(value) = live(scope, &format!("{TAB}{key}")) {
            js::str_or(js::field(value, "u"), "").clone_into(&mut input.url);
            js::str_or(js::field(value, "ti"), "").clone_into(&mut input.title);
        }
        let mut writes = vec![(scope_of(&input.profile), placing(scope, &key, &input))];
        for (name, scope) in self.favorites_siblings(&input.profile)? {
            let known = live(scope, &format!("{TAB}{key}")).is_some();
            let theirs = is_favorite(scope, &key);
            match input.place {
                PinPlace::Favorites if !known || theirs => {
                    writes.push((name, placing(scope, &key, &input)));
                }
                PinPlace::Pinned if was_favorite && theirs => {
                    writes.push((name, removing(scope, &key)));
                }
                _ => {}
            }
        }
        Ok(Pinned {
            mutation: self.write_scopes(writes, host, now)?,
            key,
        })
    }

    pub fn unpin(
        &mut self,
        key: &str,
        profile: &str,
        host: &dyn Host,
        now: Millis,
    ) -> Result<Mutation, CompanionError> {
        let Some(scope) = self.pin_scope(profile)? else {
            return Ok(Mutation::REFUSED);
        };
        let mut own = removing(scope, key);
        if live(scope, &format!("{TAB}{key}")).is_some() {
            own.push((format!("{UNPINNED}{key}"), json!(1)));
        }
        let mut writes = vec![(scope_of(profile), own)];
        if is_favorite(scope, key) {
            writes.extend(
                self.favorites_siblings(profile)?
                    .into_iter()
                    .filter(|(_, scope)| is_favorite(scope, key))
                    .map(|(name, scope)| (name, removing(scope, key))),
            );
        }
        self.write_scopes(writes, host, now)
    }

    pub fn show_person(
        &mut self,
        space: &str,
        owner: &str,
        host: &dyn Host,
        now: Millis,
    ) -> Result<Mutation, CompanionError> {
        let c = self.state().ok_or(CompanionError::NotLoaded)?;
        let Some(app) = c.scopes.get(APP).filter(|s| s.joined) else {
            return Ok(Mutation::REFUSED);
        };
        let profiles = live_profiles(Some(app));
        if !profiles.contains_key(owner) || !profiles.contains_key(space) {
            return Ok(Mutation::REFUSED);
        }
        let key = format!("{FRONT}{space}");
        let value = json!({ "p": owner });
        if live(app, &key) == Some(&value) {
            return Ok(Mutation::saved(true));
        }
        self.write_scopes(vec![(APP.to_owned(), vec![(key, value)])], host, now)
    }

    fn pin_scope(&self, profile: &str) -> Result<Option<&ScopeState>, CompanionError> {
        let c = self.state().ok_or(CompanionError::NotLoaded)?;
        Ok(c.scopes
            .get(&scope_of(profile))
            .filter(|s| s.joined && live_profiles(c.scopes.get("app")).contains_key(profile)))
    }

    fn favorites_siblings(
        &self,
        profile: &str,
    ) -> Result<Vec<(String, &ScopeState)>, CompanionError> {
        let c = self.state().ok_or(CompanionError::NotLoaded)?;
        let app = c.scopes.get(APP);
        let shares = |id: &str| {
            app.and_then(|app| live(app, &format!("{SHARES_FAVORITES}{id}")))
                .and_then(|v| js::field(v, "on"))
                .and_then(Value::as_bool)
                == Some(true)
        };
        if !shares(profile) {
            return Ok(Vec::new());
        }
        let owner = data_owner(app, profile);
        Ok(live_profiles(app)
            .keys()
            .filter(|id| {
                id.as_str() != profile
                    && shares(id.as_str())
                    && data_owner(app, id.as_str()) == owner
            })
            .filter_map(|id| {
                let name = scope_of(id);
                let scope = c.scopes.get(&name).filter(|s| s.joined)?;
                Some((name, scope))
            })
            .collect())
    }

    fn write_scopes(
        &mut self,
        writes: Vec<(String, Writes)>,
        host: &dyn Host,
        now: Millis,
    ) -> Result<Mutation, CompanionError> {
        if writes.iter().all(|(_, keys)| keys.is_empty()) {
            return Ok(Mutation::saved(true));
        }
        let c = self.state_mut()?;
        if writes.iter().any(|(name, _)| !c.scopes.contains_key(name)) {
            return Ok(Mutation::REFUSED);
        }
        let mut clock = clock::clock(&c.device, c.clock.as_deref(), now);
        let mut undo: Vec<Before> = Vec::new();
        for (name, writes) in writes {
            let Some(scope) = c.scopes.get_mut(&name) else {
                continue;
            };
            undo.push(Before {
                queued: scope.outbox.len(),
                records: writes
                    .iter()
                    .map(|(k, _)| (k.clone(), scope.records.get(k).cloned()))
                    .collect(),
                name,
            });
            for (k, v) in writes {
                let h = clock.tick();
                let origin = (c.device.clone(), scope.seq + 1);
                scope.put_record(
                    &k,
                    SyncRecord {
                        h: h.clone(),
                        v: v.clone(),
                        o: origin,
                    },
                );
                scope.outbox.push(Op { k, h, v });
            }
        }
        c.clock = Some(clock.last());
        let saved = self.save(true, host);
        if !saved {
            let c = self.state_mut()?;
            for before in undo {
                let Some(scope) = c.scopes.get_mut(&before.name) else {
                    continue;
                };
                scope.outbox.truncate(before.queued);
                for (key, record) in before.records {
                    match record {
                        Some(record) => scope.put_record(&key, record),
                        None => scope.drop_record(&key),
                    }
                }
            }
        }
        Ok(Mutation::saved(saved))
    }
}
