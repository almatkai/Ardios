use std::path::Path;
use std::sync::Arc;

use ardios_mobile_sync::companion::View;
use ardios_mobile_sync::{
    ChainStatus, CycleOutcome, EngineOptions, FsFolder, LocalBrowsing, LocalStore, LocalTabRecord,
    LocalVisitRecord, MemoryStore, SyncEngine as PhoneEngine, SyncFolder,
};
use ardios_state::actions::Action;
use ardios_state::history::{History, HistoryEntry};
use ardios_state::windows::WindowKind;
use ardios_state::{ProfileId, TabId};

use super::growth_invariants::{Node, bookmark_tree, enable_all_types, install_fake, node};

const PHONE: &str = "iphoneaaaaaaaaaaaaaaaaaaaa";
const OTHER_PHONE: &str = "iphonebbbbbbbbbbbbbbbbbbbb";
const PLACES_PHONE: &str = "iphoneccccccccccccccccccc1";
const PICKING_PHONE: &str = "iphoneccccccccccccccccccc2";
const ORPHAN_PHONE: &str = "iphoneccccccccccccccccccc3";
const MAC_TAB: &str = "https://mac-tab.example/";
const MAC_SENT: &str = "https://mac-sent.example/";
const MAC_HISTORY: &str = "https://mac-history.example/";
const MAC_BOOKMARK: &str = "https://mac-bookmark.example/";
const MAC_LOGIN: (&str, &str, &str) = ("https://mac-login.example", "ann", "mac secret");
const PHONE_TAB: &str = "https://phone-tab.example/";
const PHONE_SENT: &str = "https://phone-sent.example/";
const PHONE_HISTORY: &str = "https://phone-history.example/";
const PHONE_BOOKMARK: &str = "https://phone-bookmark.example/";
const PHONE_LOGIN: (&str, &str, &str) = ("https://phone-login.example", "bea", "phone secret");

pub(super) fn open_tab(mac: &Node, url: &str) -> TabId {
    let window = mac
        .store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(ProfileId::default_profile()),
            url: Some(url.to_owned()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    mac.store.snapshot().windows[&window].tab_ids[0].clone()
}

fn seed_mac(mac: &Node) {
    let now = ardios_state::store::now_ms();
    let mut next = (*mac.store.snapshot()).clone();
    let engine = next.engine_profile(&ProfileId::default_profile());
    let entry = HistoryEntry {
        url: MAC_HISTORY.into(),
        title: "Mac history".into(),
        favicon: None,
        visits: 2,
        last_visit: now - 1_000,
        visit_times: vec![now - 5_000, now - 1_000],
    };
    Arc::make_mut(&mut next.history)
        .insert(engine.clone(), Arc::new(History::from_entries(vec![entry])));
    let tree = bookmark_tree(vec![(
        "0000000a-1111-4111-8111-00000000000a",
        "bar@default",
        Some(MAC_BOOKMARK),
        "Mac bookmark",
    )]);
    Arc::make_mut(&mut next.bookmarks).insert(engine, Arc::new(tree));
    mac.store.replace(next);
    let (origin, user, password) = MAC_LOGIN;
    mac.data
        .lock()
        .logins
        .push((origin.into(), user.into(), password.into()));
}

pub(super) fn mac_cycles(mac: &Node, n: usize) {
    for _ in 0..n {
        install_fake(&mac.engine, mac.fake.clone());
        mac.engine.run_cycle_now(false, true);
    }
}

fn phone_browsing() -> LocalBrowsing {
    let now = ardios_state::store::now_ms();
    LocalBrowsing {
        device_name: "Bea's iPhone".into(),
        tabs: Some(vec![LocalTabRecord {
            url: PHONE_TAB.into(),
            title: "Phone tab".into(),
            last_active_ms: now - 2_000,
            profile_sync_id: None,
        }]),
        visits: Some(vec![LocalVisitRecord {
            url: PHONE_HISTORY.into(),
            title: "Phone history".into(),
            visited_at_ms: vec![now - 9_000, now - 3_000],
            profile_sync_id: None,
        }]),
        fetched_due: Vec::new(),
    }
}

pub(super) struct Phone {
    pub(super) engine: PhoneEngine,
    entropy: Vec<u8>,
}

impl Phone {
    pub(super) fn pair(mac: &Node, folder: &Path, device: &str) -> Phone {
        let words = mac.engine.recovery_words().unwrap().join(" ");
        let entropy = ardios_mobile_sync::keys::entropy_of(&words).unwrap();
        let store: Arc<dyn LocalStore> = Arc::new(MemoryStore::new());
        PhoneEngine::prepare_fresh(store.as_ref(), device, &[]).unwrap();
        let folder: Arc<dyn SyncFolder> = Arc::new(FsFolder::new(folder));
        let engine = PhoneEngine::new(
            device,
            entropy.as_slice(),
            folder,
            "file:///sync/",
            store,
            EngineOptions::default(),
        )
        .unwrap();
        Phone {
            engine,
            entropy: entropy.to_vec(),
        }
    }

    pub(super) fn cycle(&mut self) -> CycleOutcome {
        let outcome = self.engine.cycle(&phone_browsing(), false, None).unwrap();
        assert_eq!(outcome.status, ChainStatus::Ok);
        outcome
    }

    pub(super) fn view(&mut self) -> View {
        self.engine.forget_view();
        self.cycle().snapshot.unwrap().view
    }
}

pub(super) fn paired_mac() -> (tempfile::TempDir, Node) {
    let folder = tempfile::tempdir().unwrap();
    let mac = node("Ann's MacBook Pro");
    enable_all_types(&mac.engine);
    seed_mac(&mac);
    open_tab(&mac, MAC_TAB);
    mac.engine
        .turn_on(&folder.path().to_string_lossy())
        .unwrap();
    mac_cycles(&mac, 2);
    (folder, mac)
}

fn sync_id_of(mac: &Node) -> String {
    mac.engine.doc.lock().profiles["default"].sync_id.clone()
}

#[test]
fn the_phone_reads_what_the_macs_rust_sync_wrote() {
    let (folder, mac) = paired_mac();
    let mut phone = Phone::pair(&mac, folder.path(), PHONE);
    phone.cycle();
    mac_cycles(&mac, 1);
    let sent = open_tab(&mac, MAC_SENT);
    assert!(
        mac.engine.send_tab(&sent, PHONE),
        "the Mac offers the phone as a send target"
    );
    mac_cycles(&mac, 1);
    let outcome = phone.cycle();
    assert!(
        outcome
            .received
            .iter()
            .any(|r| r.url == MAC_SENT
                && r.from_device_id == mac.engine.published().device_id.unwrap()),
        "send: {:?}",
        outcome.received
    );
    let view = phone.view();
    let me = mac.engine.published().device_id.unwrap();
    let device = view
        .devices
        .iter()
        .find(|d| d.id == me)
        .expect("dev: from the Mac");
    assert_eq!(device.name, "Ann's MacBook Pro");
    assert!(device.can_receive_tabs);
    let profile = view
        .profiles
        .iter()
        .find(|p| p.sync_id == sync_id_of(&mac))
        .expect("prof: from the Mac");
    assert!(
        profile
            .device_tabs
            .iter()
            .any(|d| d.device_id == me && d.tabs.iter().any(|t| t.url == MAC_TAB)),
        "tabs: {:?}",
        profile.device_tabs
    );
    assert!(
        profile
            .history
            .iter()
            .any(|h| h.url == MAC_HISTORY && h.visits >= 2.0),
        "h: {:?}",
        profile.history
    );
    let mut stack = profile.bookmarks.clone();
    let mut found = false;
    while let Some(b) = stack.pop() {
        found |= b.url.as_deref() == Some(MAC_BOOKMARK);
        stack.extend(b.children.unwrap_or_default());
    }
    assert!(found, "bm: {:?}", profile.bookmarks);
    let (origin, user, password) = MAC_LOGIN;
    let login = view
        .logins
        .iter()
        .find(|o| o.owner == profile.logins_owner)
        .and_then(|o| {
            o.logins
                .iter()
                .find(|l| l.origin == origin && l.username == user)
        })
        .expect("pws: from the Mac");
    assert_eq!(
        phone
            .engine
            .open_password(&login.sealed, origin, user, &phone.entropy)
            .unwrap()
            .as_str(),
        password
    );
}

#[test]
fn the_macs_rust_sync_applies_what_the_phone_wrote() {
    let (folder, mac) = paired_mac();
    let mut phone = Phone::pair(&mac, folder.path(), OTHER_PHONE);
    phone.cycle();
    mac_cycles(&mac, 1);
    let view = phone.view();
    let me = mac.engine.published().device_id.unwrap();
    let profile = view
        .profiles
        .iter()
        .find(|p| p.sync_id == sync_id_of(&mac))
        .unwrap()
        .clone();
    phone
        .engine
        .send(
            PHONE_SENT,
            "Phone sent",
            &me,
            &profile.sync_id,
            "phonesendaaaaaaaaaaaaaaaaa",
            None,
        )
        .unwrap();
    assert!(
        phone
            .engine
            .add_bookmark(PHONE_BOOKMARK, "Phone bookmark", &profile.sync_id)
            .unwrap()
    );
    let (origin, user, password) = PHONE_LOGIN;
    let sealed = phone
        .engine
        .seal_password(password, origin, user, &phone.entropy)
        .unwrap();
    phone
        .engine
        .save_login(
            &profile.logins_owner,
            origin,
            user,
            &sealed,
            &profile.sync_id,
        )
        .unwrap();
    phone.cycle();
    phone.cycle();
    mac_cycles(&mac, 3);

    let published = mac.engine.published();
    assert!(
        published.view.devices.iter().any(|d| d.id == OTHER_PHONE),
        "dev: {:?}",
        published.view.devices
    );
    let remote = &published.view.remote_tabs[&ProfileId::default_profile()];
    assert!(
        remote
            .iter()
            .any(|d| d.device_id == OTHER_PHONE && d.tabs.iter().any(|t| t.url == PHONE_TAB)),
        "tabs: {remote:?}"
    );
    let state = mac.store.snapshot();
    assert!(
        state.tabs.values().any(|t| t.url == PHONE_SENT),
        "send: the Mac opened the sent tab"
    );
    let calls = mac.fake.calls.lock().clone();
    assert!(
        calls.iter().any(
            |(name, args)| name == "ac_history_add" && args.to_string().contains(PHONE_HISTORY)
        ),
        "h: {:?}",
        calls.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    let engine = state.engine_profile(&ProfileId::default_profile());
    assert!(
        state.bookmarks[&engine].find_url(PHONE_BOOKMARK).is_some(),
        "bm: the Mac applied the phone's bookmark"
    );
    let logins = mac.data.lock().logins.clone();
    assert!(
        logins
            .iter()
            .any(|(o, u, p)| o == origin && u == user && p == password),
        "pws: {:?}",
        logins.iter().map(|(o, u, _)| (o, u)).collect::<Vec<_>>()
    );
}

pub(super) fn main_window(mac: &Node) -> ardios_state::WindowId {
    mac.store
        .snapshot()
        .main_window_for(Some(&ProfileId::default_profile()))
        .cloned()
        .unwrap()
}

fn add_person(mac: &Node, name: &str) -> (ProfileId, String) {
    let space = mac
        .store
        .dispatch(Action::CreatePerson { name: name.into() })
        .unwrap()
        .profile
        .unwrap();
    let state = mac.store.snapshot();
    let person = ardios_state::people::person_of(&state, &space).unwrap().key;
    (space, person)
}

pub(super) fn link_of(mac: &Node, profile: &ProfileId) -> String {
    mac.engine.doc.lock().profiles[profile.as_str()]
        .sync_id
        .clone()
}

#[test]
fn the_phone_sees_which_profiles_a_space_holds_and_switches_it_on_the_mac() {
    let (folder, mac) = paired_mac();
    let home = ProfileId::default_profile();
    let window = main_window(&mac);
    let (max_space, max) = add_person(&mac, "Max");
    let twin = mac
        .store
        .dispatch(Action::SetSpacePerson {
            window: window.clone(),
            space: home.clone(),
            person: max,
        })
        .unwrap()
        .profile
        .unwrap();
    mac_cycles(&mac, 3);
    let mut phone = Phone::pair(&mac, folder.path(), PLACES_PHONE);
    phone.cycle();
    let view = phone.view();
    let (home_id, twin_id, max_id) = (
        link_of(&mac, &home),
        link_of(&mac, &twin),
        link_of(&mac, &max_space),
    );
    let seen = |id: &str| view.profiles.iter().find(|p| p.sync_id == id).unwrap();
    assert_eq!(seen(&twin_id).space.as_deref(), Some(home_id.as_str()));
    assert_eq!(seen(&twin_id).logins_owner, max_id);
    assert_eq!(seen(&twin_id).person.as_ref().unwrap().name, "Max");
    assert!(seen(&twin_id).is_front && !seen(&home_id).is_front);
    assert_eq!(seen(&max_id).space, None);

    phone.engine.show_person(&home_id, &home_id).unwrap();
    phone.cycle();
    mac_cycles(&mac, 2);
    let state = mac.store.snapshot();
    assert_eq!(ardios_state::people::front_of(&state, &twin), home);
    assert_eq!(state.windows[&window].profile_id, home);
    assert_eq!(state.profiles.len(), 3);
    let view = phone.view();
    assert!(
        view.profiles
            .iter()
            .any(|p| p.sync_id == home_id && p.is_front)
    );
}

#[test]
fn a_profile_the_phone_picks_for_a_space_joins_that_space_on_the_mac() {
    let (folder, mac) = paired_mac();
    let home = ProfileId::default_profile();
    let (max_space, max) = add_person(&mac, "Max");
    mac_cycles(&mac, 2);
    let mut phone = Phone::pair(&mac, folder.path(), PICKING_PHONE);
    phone.cycle();
    let (home_id, max_id) = (link_of(&mac, &home), link_of(&mac, &max_space));
    phone.engine.show_person(&home_id, &max_id).unwrap();
    phone.cycle();
    mac_cycles(&mac, 3);
    let state = mac.store.snapshot();
    let front = ardios_state::people::front_of(&state, &home);
    assert_ne!(front, home);
    assert_eq!(state.profiles[&front].engine_profile(), max);
    assert_eq!(ardios_state::people::members(&state, &home).len(), 2);
    let view = phone.view();
    let made = view
        .profiles
        .iter()
        .find(|p| p.sync_id == link_of(&mac, &front))
        .unwrap();
    assert_eq!(made.space.as_deref(), Some(home_id.as_str()));
    assert!(made.is_front);
}

#[test]
fn profiles_whose_first_space_is_gone_stay_whole_on_the_phone() {
    let folder = tempfile::tempdir().unwrap();
    let mac = node("Ann's MacBook Pro");
    enable_all_types(&mac.engine);
    seed_mac(&mac);
    open_tab(&mac, MAC_TAB);
    let first = ProfileId::default_profile();
    let (max_first, max) = add_person(&mac, "Max");
    let act = |action| mac.store.dispatch(action).unwrap().profile;
    let mut mine = Vec::new();
    for name in ["Main", "Work"] {
        mine.push(
            act(Action::CreateSpace {
                person: String::new(),
                name: name.into(),
            })
            .unwrap(),
        );
    }
    let mut theirs = Vec::new();
    for space in &mine {
        act(Action::ShowSpacePerson {
            space: space.clone(),
            person: max.clone(),
        });
        let state = mac.store.snapshot();
        theirs.push(ardios_state::people::front_of(&state, space));
    }
    for gone in [&max_first, &first] {
        act(Action::DeleteProfile {
            profile: gone.clone(),
        });
    }
    assert_eq!(mac.store.snapshot().profiles.len(), 4);
    mac.engine
        .turn_on(&folder.path().to_string_lossy())
        .unwrap();
    mac_cycles(&mac, 4);

    let mut phone = Phone::pair(&mac, folder.path(), ORPHAN_PHONE);
    phone.cycle();
    let view = phone.view();
    let owner = |view: &View, id: &ProfileId| {
        let id = link_of(&mac, id);
        let found = view.profiles.iter().find(|p| p.sync_id == id).unwrap();
        found.logins_owner.clone()
    };
    assert_eq!(view.profiles.len(), 4);
    assert_eq!(owner(&view, &mine[0]), owner(&view, &mine[1]));
    assert_eq!(owner(&view, &theirs[0]), owner(&view, &theirs[1]));
    assert_ne!(owner(&view, &mine[0]), owner(&view, &theirs[0]));
    let shown = view.profiles.iter().find(|p| p.is_default).unwrap();
    assert_eq!(shown.logins_owner, owner(&view, &mine[0]));
    let named = view
        .profiles
        .iter()
        .find(|p| p.sync_id == link_of(&mac, &theirs[1]))
        .unwrap();
    assert_eq!(named.person.as_ref().unwrap().name, "Max");

    let place = link_of(&mac, &mine[1]);
    phone
        .engine
        .show_person(&place, &owner(&view, &mine[0]))
        .unwrap();
    phone.cycle();
    mac_cycles(&mac, 2);
    let state = mac.store.snapshot();
    assert_eq!(
        ardios_state::people::front_of(&state, &theirs[1]),
        mine[1],
        "the phone's choice reaches the Mac"
    );
    assert_eq!(state.profiles.len(), 4);
}
