use std::path::Path;
use std::time::{Duration, Instant};

use ardios_state::sync_api::{SyncState, sync_server_id};
use ardios_sync_link::host::Host;
use ardios_sync_link::{PairingRequest, Reach, SecretKey, Server, ServerOptions};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use zeroize::Zeroizing;

use super::tests::{Mac, mac, tmp};

struct Home {
    runtime: Runtime,
    server: Server,
    requests: mpsc::Receiver<PairingRequest>,
}

fn options(folder: &Path, key: SecretKey, port: u16) -> ServerOptions {
    std::fs::create_dir_all(folder.join("data")).unwrap();
    ServerOptions {
        key,
        folder: folder.join("data"),
        chain: None,
        devices: folder.join("devices.json"),
        port,
        quota: None,
        reach: Reach::Nearby,
        public: Vec::new(),
    }
}

fn home(folder: &Path) -> Home {
    let runtime = Runtime::new().unwrap();
    let options = options(folder, SecretKey::generate(), 0);
    let (server, requests) = runtime.block_on(Box::pin(Server::start(options))).unwrap();
    Home {
        runtime,
        server,
        requests,
    }
}

fn join(home: &mut Home, mac: &Mac) -> String {
    let code = home.server.invite().encode();
    let digits = mac.engine.join_server(&code).unwrap();
    let request = home.runtime.block_on(home.requests.recv()).unwrap();
    assert_eq!(request.code, digits);
    assert!(request.approve(Zeroizing::new(Vec::new())));
    let (location, entropy) = mac.engine.finish_joining().unwrap();
    assert!(entropy.is_none());
    location
}

fn devices(mac: &Mac) -> usize {
    mac.engine.published().view.devices.len()
}

#[test]
fn two_computers_sync_through_a_server_that_knows_nothing() {
    let folder = tmp();
    let mut home = home(folder.path());
    let (a, b) = (mac("Ann’s MacBook Pro"), mac("Office Mac mini"));
    let location = join(&mut home, &a);
    assert!(sync_server_id(&location).is_some());
    let info = a.engine.folder_info(Some(&location));
    assert!(info.exists && !info.has_sync_data);
    a.engine.turn_on(&location).unwrap();
    a.cycles(2);
    assert_eq!(a.engine.published().status.state, SyncState::Updated);
    assert_eq!(a.engine.watched_folder(), None);

    assert_eq!(join(&mut home, &b), location);
    assert!(b.engine.folder_info(Some(&location)).has_sync_data);
    let mut wrong = vec!["abandon"; 23];
    wrong.push("art");
    assert_eq!(
        b.engine.enter_phrase(&location, &wrong.join(" ")),
        Err(ardios_state::sync_api::PhraseProblem::Mismatch)
    );
    b.engine.enter_phrase(&location, &a.words()).unwrap();
    b.cycles(1);
    a.cycles(1);
    b.cycles(1);
    assert_eq!((devices(&a), devices(&b)), (2, 2));

    let id = home.server.devices();
    for (device, _) in id {
        home.server.remove(&device).unwrap();
    }
    b.cycles(1);
    let gone = b.engine.published();
    assert_eq!(gone.status.state, SyncState::Offline);
    assert!(gone.status.error.unwrap().contains("removed"));
    assert_eq!(gone.view.devices.len(), 2);
    assert_eq!(join(&mut home, &b), location);
    b.cycles(1);
    assert_eq!(b.engine.published().status.state, SyncState::Updated);
}

#[test]
fn a_lost_server_keeps_everything_and_stopping_forgets_it() {
    let folder = tmp();
    let mut home = home(folder.path());
    let a = mac("Ann’s MacBook Pro");
    let location = join(&mut home, &a);
    a.engine.turn_on(&location).unwrap();
    a.cycles(2);
    assert!(a.data.path().join("SyncLink/server.json").exists());
    let Home {
        runtime, server, ..
    } = home;
    runtime.block_on(server.stop());
    drop(server);
    a.cycles(1);
    let away = a.engine.published();
    assert_eq!(away.status.state, SyncState::Offline);
    assert!(!away.status.data_missing);
    assert!(away.enabled);
    a.engine.stop_checked(false).unwrap();
    assert!(!a.data.path().join("SyncLink/server.json").exists());
    assert_eq!(a.engine.published().folder, None);
}

#[test]
fn another_computer_joins_with_one_code_and_no_typing() {
    let shared = tmp();
    let (a, b) = (mac("Ann’s MacBook Pro"), mac("Office Mac mini"));
    let path = a.turn_on_dir(&shared.path().join("Phone Sync"));
    let chain = a.engine.keys().keys().unwrap().chain_tag().to_owned();
    let host = Host::start(
        SecretKey::generate(),
        &a.data.path().join("SyncLink"),
        &path,
        &chain,
        Reach::Nearby,
    )
    .unwrap();
    let invited = host.invite().unwrap();
    let digits = b.engine.join_server(&invited.text).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while host.asking().is_none() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(host.approve(&digits, a.engine.keys().entropy().unwrap()));
    let (location, entropy) = b.engine.finish_joining().unwrap();
    b.engine
        .enter_entropy(&location, &entropy.unwrap())
        .unwrap();
    assert_eq!(b.words(), a.words());
    b.cycles(1);
    a.cycles(1);
    b.cycles(1);
    assert_eq!((devices(&a), devices(&b)), (2, 2));
}

#[test]
fn a_cancelled_connection_changes_nothing() {
    let folder = tmp();
    let mut home = home(folder.path());
    let a = mac("Ann’s MacBook Pro");
    let code = home.server.invite().encode();
    a.engine.join_server(&code).unwrap();
    let request = home.runtime.block_on(home.requests.recv()).unwrap();
    let before = a.engine.published().folder;
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| a.engine.finish_joining());
        std::thread::sleep(Duration::from_millis(100));
        a.engine.cancel_joining();
        request.approve(Zeroizing::new(Vec::new()));
        assert!(waiting.join().unwrap().is_err());
    });
    assert_eq!(a.engine.published().folder, before);
    assert!(!a.data.path().join("SyncLink/server.json").exists());
    assert!(a.engine.join_server("ardios-link:1:nonsense").is_err());
    assert!(a.engine.finish_joining().is_err());
}
