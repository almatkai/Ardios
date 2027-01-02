use ardios_state::ProfileId;
use ardios_state::actions::{Action, ProfilePatch};
use ardios_theme::ProfileColor;

use super::rebase_tests::default_profile;
use super::tests::{Mac, mac, tmp};

#[derive(Debug, PartialEq, Eq)]
struct Look {
    name: String,
    color: ProfileColor,
    share_top_apps: bool,
    sync_tabs: bool,
}

fn look(mac: &Mac, profile: &ProfileId) -> Look {
    let state = mac.store.snapshot();
    let found = &state.profiles[profile];
    Look {
        name: found.name.clone(),
        color: found.color.preset(),
        share_top_apps: found.share_top_apps,
        sync_tabs: found.sync_tabs,
    }
}

fn changed() -> Look {
    Look {
        name: "Renamed on A".into(),
        color: ProfileColor::Green,
        share_top_apps: true,
        sync_tabs: true,
    }
}

fn change(mac: &Mac, profile: &ProfileId) {
    let to = changed();
    let patch = ProfilePatch {
        name: Some(to.name),
        color: Some(to.color),
        share_top_apps: Some(to.share_top_apps),
        sync_tabs: Some(to.sync_tabs),
        ..ProfilePatch::default()
    };
    mac.store
        .dispatch(Action::UpdateProfile {
            profile: profile.clone(),
            patch,
        })
        .unwrap();
}

fn settle(a: &Mac, b: &Mac) {
    for _ in 0..3 {
        b.cycles(1);
        a.cycles(1);
    }
}

#[test]
fn changes_made_elsewhere_while_a_profile_is_off_land_when_it_is_turned_on_in_every_sync_order() {
    let profile = default_profile();
    for order in 0..16_u32 {
        let (folder, a, b) = (tmp(), mac("skipped-a"), mac("skipped-b"));
        let path = a.turn_on_dir(folder.path());
        b.engine.enter_phrase(&path, &a.words()).unwrap();
        b.cycles(2);
        let before = look(&b, &profile);
        assert!(b.engine.set_profile_synced(&profile, false));
        change(&a, &profile);
        for step in 0..4 {
            if order >> step & 1 == 0 { &a } else { &b }.cycles(1);
            assert_eq!(look(&b, &profile), before, "order {order:04b}");
        }
        assert!(b.engine.set_profile_synced(&profile, true));
        settle(&a, &b);
        assert_eq!(look(&b, &profile), changed(), "order {order:04b}");
        assert_eq!(look(&a, &profile), changed(), "order {order:04b}");
    }
}

#[test]
fn a_rename_made_here_after_the_profile_is_back_on_still_syncs_out() {
    let profile = default_profile();
    let (folder, a, b) = (tmp(), mac("back-on-a"), mac("back-on-b"));
    let path = a.turn_on_dir(folder.path());
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    b.cycles(2);
    assert!(b.engine.set_profile_synced(&profile, false));
    b.cycles(1);
    assert!(b.engine.set_profile_synced(&profile, true));
    b.cycles(1);
    change(&b, &profile);
    settle(&a, &b);
    assert_eq!(look(&a, &profile), changed());
    assert_eq!(look(&b, &profile), changed());
}

#[test]
fn a_space_keeps_its_profiles_names_and_choice_on_another_computer() {
    use ardios_state::people::{front_of, members, person_of};

    let home = default_profile();
    let (folder, a, b) = (tmp(), mac("places-a"), mac("places-b"));
    let path = a.turn_on_dir(folder.path());
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    b.cycles(2);
    let max_space = a
        .store
        .dispatch(Action::CreatePerson { name: "Max".into() })
        .unwrap()
        .profile
        .unwrap();
    let max = person_of(&a.store.snapshot(), &max_space).unwrap().key;
    let twin = a
        .store
        .dispatch(Action::ShowSpacePerson {
            space: home.clone(),
            person: max,
        })
        .unwrap()
        .profile
        .unwrap();
    settle(&a, &b);
    let sync_id =
        |mac: &Mac, id: &ProfileId| mac.engine.doc.lock().profiles[id.as_str()].sync_id.clone();
    let before = b.store.snapshot();
    assert_eq!(
        before.profiles.len(),
        1,
        "nothing is made before it is asked for"
    );
    assert_eq!(front_of(&before, &home), home);
    let max_here = b
        .engine
        .add_remote_profile(&sync_id(&a, &max_space))
        .unwrap();
    let twin_here = b.engine.add_remote_profile(&sync_id(&a, &twin)).unwrap();
    settle(&a, &b);
    let after = b.store.snapshot();
    assert_eq!(after.profiles.len(), 3);
    assert_eq!(members(&after, &home).len(), 2);
    assert_eq!(front_of(&after, &home), twin_here);
    assert_eq!(person_of(&after, &max_here).unwrap().name, "Max");
    b.store
        .dispatch(Action::ShowSpacePerson {
            space: home.clone(),
            person: String::new(),
        })
        .unwrap();
    settle(&a, &b);
    assert_eq!(front_of(&a.store.snapshot(), &home), home);
    assert_eq!(a.store.snapshot().profiles.len(), 3);
}
