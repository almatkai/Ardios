use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use ardios_mobile_sync::companion::{PinPlace, ViewPinned, ViewPinnedSection};
use ardios_state::actions::Action;
use ardios_state::model::TabPin;
use ardios_state::tabs::Tab;
use ardios_state::{ProfileId, TabId};

use super::growth_invariants::{Node, enable_all_types, node, pair};
use super::phone_interop_tests::{Phone, link_of, mac_cycles, main_window, open_tab, paired_mac};

const NEWS: &str = "https://news.example/";

fn pair_phone(mac: &Node, folder: &Path) -> Phone {
    static PAIRED: AtomicUsize = AtomicUsize::new(0);
    let device = format!("androidaaaaaaaaaaaaaaa{:03}", PAIRED.fetch_add(1, Relaxed));
    let mut phone = Phone::pair(mac, folder, &device);
    phone.cycle();
    phone
}

fn settle(phone: &mut Phone, macs: &[&Node]) {
    for _ in 0..3 {
        phone.cycle();
        for mac in macs {
            mac_cycles(mac, 2);
        }
    }
    phone.cycle();
}

fn copies(mac: &Node, profile: &ProfileId, url: &str) -> Vec<std::sync::Arc<Tab>> {
    let state = mac.store.snapshot();
    state
        .tabs
        .values()
        .filter(|t| t.profile_id == *profile && t.url == url)
        .cloned()
        .collect()
}

fn loose(mac: &Node, profile: &ProfileId, url: &str) -> usize {
    copies(mac, profile, url)
        .iter()
        .filter(|t| t.pin.is_none())
        .count()
}

fn held(mac: &Node, profile: &ProfileId, url: &str, pin: &TabPin) -> bool {
    copies(mac, profile, url)
        .iter()
        .any(|t| t.pin.as_ref() == Some(pin))
        || mac
            .store
            .snapshot()
            .persisted
            .parked_pins
            .get(profile)
            .is_some_and(|park| {
                park.tabs
                    .iter()
                    .any(|p| p.snapshot.url == url && p.snapshot.pin.as_ref() == Some(pin))
            })
}

fn on_phone(phone: &mut Phone, space: &str) -> ViewPinned {
    phone
        .view()
        .profiles
        .into_iter()
        .find(|p| p.sync_id == space)
        .unwrap()
        .pinned
}

fn tiles(pinned: &ViewPinned) -> Vec<&str> {
    pinned.tiles.iter().map(|t| t.tab.url.as_str()).collect()
}

fn rows(pinned: &ViewPinned) -> Vec<&str> {
    pinned
        .sections
        .iter()
        .filter_map(|s| match s {
            ViewPinnedSection::Tab(t) => Some(t.url.as_str()),
            ViewPinnedSection::Group(_) => None,
        })
        .collect()
}

fn two_spaces(mac: &Node) -> (ProfileId, ProfileId) {
    let home = ProfileId::default_profile();
    let work = mac
        .store
        .dispatch(Action::CreateSpace {
            person: String::new(),
            name: "Work".into(),
        })
        .unwrap()
        .profile
        .unwrap();
    (home, work)
}

fn second_mac(first: &Node, folder: &Path) -> Node {
    let other = node("Ann's iMac");
    pair(first, &other, folder);
    open_tab(&other, "https://imac.example/");
    other
}

#[test]
fn a_tab_unpinned_on_the_phone_stays_open_on_the_mac() {
    for place in [PinPlace::Pinned, PinPlace::Favorites] {
        let (folder, mac) = paired_mac();
        let home = ProfileId::default_profile();
        let mut phone = pair_phone(&mac, folder.path());
        let space = link_of(&mac, &home);
        let key = phone.engine.pin(None, NEWS, "News", place, &space).unwrap();
        settle(&mut phone, &[&mac]);
        assert!(
            copies(&mac, &home, NEWS)
                .iter()
                .all(|t| t.pin.is_some() && !t.page.has_page())
        );
        phone.engine.unpin(&key, &space).unwrap();
        settle(&mut phone, &[&mac]);
        assert_eq!(loose(&mac, &home, NEWS), 1, "{place:?}");
        assert_eq!(copies(&mac, &home, NEWS).len(), 1, "{place:?}");
        let pinned = on_phone(&mut phone, &space);
        assert!(tiles(&pinned).is_empty() && rows(&pinned).is_empty());
    }
}

#[test]
fn an_unpinned_tab_shown_in_two_windows_stays_once() {
    let (folder, mac) = paired_mac();
    let home = ProfileId::default_profile();
    mac.store
        .dispatch(Action::OpenWindow {
            kind: ardios_state::windows::WindowKind::Main,
            profile: Some(home.clone()),
            url: Some("https://second-window.example/".into()),
            frame: None,
        })
        .unwrap();
    let mut phone = pair_phone(&mac, folder.path());
    let space = link_of(&mac, &home);
    let key = phone
        .engine
        .pin(None, NEWS, "News", PinPlace::Pinned, &space)
        .unwrap();
    settle(&mut phone, &[&mac]);
    phone.engine.unpin(&key, &space).unwrap();
    settle(&mut phone, &[&mac]);
    assert_eq!(copies(&mac, &home, NEWS).len(), 1);
    assert_eq!(loose(&mac, &home, NEWS), 1);
}

#[test]
fn a_tab_pinned_again_on_the_phone_is_the_same_tab_on_the_mac() {
    let (folder, mac) = paired_mac();
    let home = ProfileId::default_profile();
    let mut phone = pair_phone(&mac, folder.path());
    let space = link_of(&mac, &home);
    let key = phone
        .engine
        .pin(None, NEWS, "News", PinPlace::Pinned, &space)
        .unwrap();
    settle(&mut phone, &[&mac]);
    phone.engine.unpin(&key, &space).unwrap();
    settle(&mut phone, &[&mac]);
    phone
        .engine
        .pin(Some(&key), NEWS, "News", PinPlace::Pinned, &space)
        .unwrap();
    settle(&mut phone, &[&mac]);
    assert_eq!(copies(&mac, &home, NEWS).len(), 1);
    assert_eq!(loose(&mac, &home, NEWS), 0);
    let tab = copies(&mac, &home, NEWS)[0].id.clone();
    mac.store.dispatch(Action::RemoveClosedPin { tab }).unwrap();
    settle(&mut phone, &[&mac]);
    assert!(copies(&mac, &home, NEWS).is_empty());
    assert!(rows(&on_phone(&mut phone, &space)).is_empty());
}

#[test]
fn favorites_changed_on_the_phone_change_in_every_space_of_the_profile() {
    let (folder, mac) = paired_mac();
    let (home, work) = two_spaces(&mac);
    mac_cycles(&mac, 3);
    let mut phone = pair_phone(&mac, folder.path());
    let (home_id, work_id) = (link_of(&mac, &home), link_of(&mac, &work));
    let key = phone
        .engine
        .pin(None, NEWS, "News", PinPlace::Favorites, &work_id)
        .unwrap();
    for id in [&home_id, &work_id] {
        assert_eq!(tiles(&on_phone(&mut phone, id)), [NEWS], "at once");
    }
    settle(&mut phone, &[&mac]);
    for space in [&home, &work] {
        assert!(held(&mac, space, NEWS, &TabPin::TILE), "added in {space}");
    }
    phone
        .engine
        .pin(Some(&key), "", "", PinPlace::Pinned, &home_id)
        .unwrap();
    settle(&mut phone, &[&mac]);
    assert!(held(&mac, &home, NEWS, &TabPin::Row));
    assert!(!held(&mac, &work, NEWS, &TabPin::TILE) && !held(&mac, &work, NEWS, &TabPin::Row));
    assert_eq!(loose(&mac, &work, NEWS), 0);
    assert!(tiles(&on_phone(&mut phone, &work_id)).is_empty());
    phone
        .engine
        .pin(Some(&key), "", "", PinPlace::Favorites, &home_id)
        .unwrap();
    settle(&mut phone, &[&mac]);
    for space in [&home, &work] {
        assert!(held(&mac, space, NEWS, &TabPin::TILE), "back in {space}");
    }
    phone.engine.unpin(&key, &home_id).unwrap();
    settle(&mut phone, &[&mac]);
    for (space, id) in [(&home, &home_id), (&work, &work_id)] {
        assert!(!held(&mac, space, NEWS, &TabPin::TILE), "gone from {space}");
        assert!(tiles(&on_phone(&mut phone, id)).is_empty());
    }
    assert_eq!(loose(&mac, &home, NEWS), 1);
    assert_eq!(loose(&mac, &work, NEWS), 0);
}

#[test]
fn unpinning_keeps_the_tab_on_every_mac_and_closing_a_pin_removes_it_everywhere() {
    let (folder, mac) = paired_mac();
    let other = second_mac(&mac, folder.path());
    let home = ProfileId::default_profile();
    let mut phone = pair_phone(&mac, folder.path());
    let space = link_of(&mac, &home);
    let urls = [
        "https://one.example/",
        "https://two.example/",
        "https://three.example/",
    ];
    let keys = urls.map(|url| {
        phone
            .engine
            .pin(None, url, "Page", PinPlace::Pinned, &space)
            .unwrap()
    });
    settle(&mut phone, &[&mac, &other]);
    assert!(urls.iter().all(|u| held(&other, &home, u, &TabPin::Row)));
    let tab_on = |mac: &Node, url: &str| -> TabId { copies(mac, &home, url)[0].id.clone() };
    phone.engine.unpin(&keys[0], &space).unwrap();
    mac.store
        .dispatch(Action::SetPin {
            tab: tab_on(&mac, urls[1]),
            pin: None,
        })
        .unwrap();
    mac.store
        .dispatch(Action::RemoveClosedPin {
            tab: tab_on(&mac, urls[2]),
        })
        .unwrap();
    settle(&mut phone, &[&mac, &other]);
    for each in [&mac, &other] {
        for url in &urls[..2] {
            assert_eq!(copies(each, &home, url).len(), 1, "{url}");
            assert_eq!(loose(each, &home, url), 1, "{url}");
        }
        assert!(copies(each, &home, urls[2]).is_empty());
    }
    assert!(rows(&on_phone(&mut phone, &space)).is_empty());
}

#[test]
fn synced_open_tabs_hold_one_copy_of_an_unpinned_tab() {
    let (folder, mac) = paired_mac();
    let other = second_mac(&mac, folder.path());
    let home = ProfileId::default_profile();
    for each in [&mac, &other] {
        enable_all_types(&each.engine);
        each.store
            .dispatch(Action::UpdateProfile {
                profile: home.clone(),
                patch: ardios_state::actions::ProfilePatch {
                    sync_tabs: Some(true),
                    ..Default::default()
                },
            })
            .unwrap();
    }
    let mut phone = pair_phone(&mac, folder.path());
    settle(&mut phone, &[&mac, &other]);
    let space = link_of(&mac, &home);
    let key = phone
        .engine
        .pin(None, NEWS, "News", PinPlace::Pinned, &space)
        .unwrap();
    settle(&mut phone, &[&mac, &other]);
    phone.engine.unpin(&key, &space).unwrap();
    settle(&mut phone, &[&mac, &other]);
    settle(&mut phone, &[&mac, &other]);
    for each in [&mac, &other] {
        assert_eq!(copies(each, &home, NEWS).len(), 1);
        assert_eq!(loose(each, &home, NEWS), 1);
    }
    assert!(main_window(&mac) != main_window(&other));
}

#[test]
fn a_space_no_window_shows_keeps_unpinned_tabs_and_drops_removed_ones() {
    let (folder, mac) = paired_mac();
    let (home, work) = two_spaces(&mac);
    mac_cycles(&mac, 3);
    let mut phone = pair_phone(&mac, folder.path());
    let space = link_of(&mac, &work);
    let urls = ["https://one.example/", "https://two.example/"];
    let keys = urls.map(|url| {
        phone
            .engine
            .pin(None, url, "Page", PinPlace::Pinned, &space)
            .unwrap()
    });
    settle(&mut phone, &[&mac]);
    assert!(urls.iter().all(|u| held(&mac, &work, u, &TabPin::Row)));
    assert!(copies(&mac, &work, urls[0]).is_empty(), "parked");
    phone.engine.unpin(&keys[0], &space).unwrap();
    settle(&mut phone, &[&mac]);
    assert_eq!(loose(&mac, &work, urls[0]), 1);
    assert!(held(&mac, &work, urls[1], &TabPin::Row));
    phone.engine.unpin(&keys[1], &space).unwrap();
    settle(&mut phone, &[&mac]);
    assert_eq!(loose(&mac, &work, urls[1]), 1);
    let window = main_window(&mac);
    assert_eq!(mac.store.snapshot().windows[&window].profile_id, home);
    mac.store
        .dispatch(Action::SwitchProfile {
            window,
            profile: work.clone(),
        })
        .unwrap();
    settle(&mut phone, &[&mac]);
    for url in urls {
        assert_eq!(copies(&mac, &work, url).len(), 1);
        assert_eq!(loose(&mac, &work, url), 1);
    }
    assert!(rows(&on_phone(&mut phone, &space)).is_empty());
}

#[test]
fn the_last_pin_removed_elsewhere_leaves_a_space_no_window_shows() {
    let (folder, mac) = paired_mac();
    let (_, work) = two_spaces(&mac);
    let other = second_mac(&mac, folder.path());
    let mut phone = pair_phone(&mac, folder.path());
    settle(&mut phone, &[&mac, &other]);
    let space = link_of(&mac, &work);
    let theirs = other.engine.add_remote_profile(&space).unwrap();
    other
        .store
        .dispatch(Action::SwitchProfile {
            window: main_window(&other),
            profile: theirs.clone(),
        })
        .unwrap();
    phone
        .engine
        .pin(None, NEWS, "News", PinPlace::Pinned, &space)
        .unwrap();
    settle(&mut phone, &[&mac, &other]);
    assert!(held(&mac, &work, NEWS, &TabPin::Row));
    assert!(copies(&mac, &work, NEWS).is_empty(), "parked");
    let tab = copies(&other, &theirs, NEWS)[0].id.clone();
    other
        .store
        .dispatch(Action::RemoveClosedPin { tab })
        .unwrap();
    settle(&mut phone, &[&mac, &other]);
    settle(&mut phone, &[&mac, &other]);
    assert!(!held(&mac, &work, NEWS, &TabPin::Row));
    assert!(copies(&mac, &work, NEWS).is_empty());
    assert!(copies(&other, &theirs, NEWS).is_empty());
    assert!(rows(&on_phone(&mut phone, &space)).is_empty());
}
