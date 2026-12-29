use super::adapters::is_web_url;
use super::cycle::Mutation;
use super::legacy::from_legacy_url;
use super::state::{Companion, CompanionError};
use super::view::{live_profiles, visible};
use crate::clock;
use crate::host::Host;
use crate::js;
use ardia_sync_merge::{Millis, Op, ScopeState, SyncRecord, assign_positions};
use serde_json::{Value, json};

const APP: &str = "app";
const FRONT: &str = "front:";
const TAB: &str = "pin:t:";
const GROUP: &str = "pin:g:";
const ROW: &str = "pinrow:";
const ORDER: &str = "pord:g:";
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
    writes.extend(left_behind(scope, key));
    writes.extend(groups_kept_in_place(scope, key));
    writes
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
        let writes = placing(scope, &key, input);
        Ok(Pinned {
            mutation: self.write_pins(&input.profile, writes, host, now)?,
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
        let mut writes: Writes = [TAB, ROW]
            .iter()
            .map(|prefix| format!("{prefix}{key}"))
            .filter(|k| live(scope, k).is_some())
            .map(|k| (k, Value::Null))
            .collect();
        writes.extend(left_behind(scope, key));
        writes.extend(groups_kept_in_place(scope, key));
        self.write_pins(profile, writes, host, now)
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
        self.write_scope(APP, vec![(key, value)], host, now)
    }

    fn pin_scope(&self, profile: &str) -> Result<Option<&ScopeState>, CompanionError> {
        let c = self.state().ok_or(CompanionError::NotLoaded)?;
        Ok(c.scopes
            .get(&format!("p:{profile}"))
            .filter(|s| s.joined && live_profiles(c.scopes.get("app")).contains_key(profile)))
    }

    fn write_pins(
        &mut self,
        profile: &str,
        writes: Writes,
        host: &dyn Host,
        now: Millis,
    ) -> Result<Mutation, CompanionError> {
        if writes.is_empty() {
            return Ok(Mutation::saved(true));
        }
        self.write_scope(&format!("p:{profile}"), writes, host, now)
    }

    fn write_scope(
        &mut self,
        name: &str,
        writes: Writes,
        host: &dyn Host,
        now: Millis,
    ) -> Result<Mutation, CompanionError> {
        let c = self.state_mut()?;
        let mut clock = clock::clock(&c.device, c.clock.as_deref(), now);
        let Some(scope) = c.scopes.get_mut(name) else {
            return Ok(Mutation::REFUSED);
        };
        let queued = scope.outbox.len();
        let before: Vec<(String, Option<SyncRecord>)> = writes
            .iter()
            .map(|(k, _)| (k.clone(), scope.records.get(k).cloned()))
            .collect();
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
        c.clock = Some(clock.last());
        let saved = self.save(true, host);
        if !saved && let Some(scope) = self.state_mut()?.scopes.get_mut(name) {
            scope.outbox.truncate(queued);
            for (key, record) in before {
                match record {
                    Some(record) => scope.put_record(&key, record),
                    None => scope.drop_record(&key),
                }
            }
        }
        Ok(Mutation::saved(saved))
    }
}
