#![cfg(feature = "host")]
#![allow(clippy::unwrap_used, clippy::large_futures, clippy::indexing_slicing)]

use ardios_sync_link::host::{Host, Saved, known, remove_stopped};
use ardios_sync_link::{Client, Invitation, LinkError, Paired, Pairing, Reach, SecretKey};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

const CHAIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "cccccccccccccccccccccccccc";

fn start(key: &SecretKey, home: &Path, chain: &str) -> Host {
    let folder = home.join("Sync");
    std::fs::create_dir_all(folder.join(chain)).unwrap();
    let directory = home.join("link");
    let folder = folder.to_str().unwrap().to_owned();
    Host::start(key.clone(), &directory, &folder, chain, Reach::Nearby).unwrap()
}

fn begin(phones: &Runtime, host: &Host, key: &SecretKey) -> Pairing {
    let invited = host.invite().unwrap();
    assert!(invited.code.side > 20);
    assert_eq!(invited.code.dark.len(), invited.code.side.pow(2));
    let invitation = Invitation::decode(&invited.text).unwrap();
    phones
        .block_on(Pairing::begin(&invitation, key, "Phone"))
        .unwrap()
}

fn asked(host: &Host) -> String {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(asking) = host.asking() {
            return asking.code;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn pair(phones: &Runtime, host: &Host, key: &SecretKey) -> Paired {
    let pairing = begin(phones, host, key);
    let code = asked(host);
    assert_eq!(host.invitation_left(), None);
    assert_eq!(code, pairing.code);
    assert!(!host.approve("000000x", Zeroizing::new(vec![7; 32])));
    assert!(host.approve(&code, Zeroizing::new(vec![7; 32])));
    phones.block_on(pairing.approved()).unwrap()
}

#[test]
fn the_same_computer_is_found_again_after_a_restart() {
    let phones = Runtime::new().unwrap();
    let home = tempfile::tempdir().unwrap();
    let (key, phone) = (SecretKey::generate(), SecretKey::generate());
    let host = start(&key, home.path(), CHAIN);
    let paired = pair(&phones, &host, &phone);
    assert_eq!(paired.gift.as_ref().unwrap().to_vec(), vec![7; 32]);
    assert_eq!(host.devices()[0].name, "Phone");
    assert_eq!(host.invitation_left(), None);
    let port = Saved::read(&home.path().join("link")).unwrap().port;
    let linked = host.devices();
    drop(host);
    assert_eq!(known(&home.path().join("link")), linked);

    let host = start(&key, home.path(), CHAIN);
    assert_eq!(Saved::read(&home.path().join("link")).unwrap().port, port);
    let client = Client::new(phone, paired.address).unwrap();
    assert_eq!(phones.block_on(client.list("")).unwrap().len(), 1);
    host.remove(&host.devices()[0].id).unwrap();
    assert_eq!(phones.block_on(client.list("")), Err(LinkError::Removed));
}

#[test]
fn a_new_recovery_phrase_lets_no_old_phone_in() {
    let phones = Runtime::new().unwrap();
    let home = tempfile::tempdir().unwrap();
    let (key, phone) = (SecretKey::generate(), SecretKey::generate());
    let host = start(&key, home.path(), CHAIN);
    let paired = pair(&phones, &host, &phone);
    drop(host);
    let host = start(&key, home.path(), OTHER);
    assert!(host.devices().is_empty());
    let client = Client::new(phone, paired.address).unwrap();
    let answer = phones.block_on(client.list(""));
    assert!(matches!(
        answer,
        Err(LinkError::Removed | LinkError::Unreachable)
    ));
}

#[test]
fn a_closed_sheet_turns_the_phone_away() {
    let phones = Runtime::new().unwrap();
    let home = tempfile::tempdir().unwrap();
    let host = start(&SecretKey::generate(), home.path(), CHAIN);
    let pairing = begin(&phones, &host, &SecretKey::generate());
    let code = asked(&host);
    host.withdraw();
    assert!(!host.approve(&code, Zeroizing::new(vec![7; 32])));
    assert!(matches!(
        phones.block_on(pairing.approved()),
        Err(LinkError::Declined)
    ));
    assert!(host.devices().is_empty());
}

#[test]
fn a_device_removed_while_the_host_is_stopped_stays_out() {
    let phones = Runtime::new().unwrap();
    let home = tempfile::tempdir().unwrap();
    let (key, phone) = (SecretKey::generate(), SecretKey::generate());
    let host = start(&key, home.path(), CHAIN);
    let paired = pair(&phones, &host, &phone);
    let id = host.devices()[0].id.clone();
    drop(host);
    remove_stopped(&home.path().join("link"), &id).unwrap();
    let host = start(&key, home.path(), CHAIN);
    assert!(host.devices().is_empty());
    let client = Client::new(phone, paired.address).unwrap();
    assert_eq!(phones.block_on(client.list("")), Err(LinkError::Removed));
}
