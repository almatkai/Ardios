#![cfg(feature = "server")]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::large_futures,
    clippy::indexing_slicing
)]

use ardios_sync_link::{
    Client, Invitation, LinkError, Paired, Pairing, PairingRequest, Reach, SecretKey, Server,
    ServerOptions,
};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::time::timeout;
use zeroize::Zeroizing;

const CHAIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
const SCOPE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa/bbbbbbbbbbbbbbbbbbbbbbbbbb";

struct Home {
    folder: tempfile::TempDir,
    server: Server,
    requests: mpsc::Receiver<PairingRequest>,
}

fn options(folder: &Path, key: SecretKey) -> ServerOptions {
    std::fs::create_dir_all(folder.join("data")).unwrap();
    ServerOptions {
        key,
        folder: folder.join("data"),
        chain: None,
        devices: folder.join("devices.json"),
        port: 0,
        quota: None,
        reach: Reach::Nearby,
        public: Vec::new(),
    }
}

async fn home() -> Home {
    let folder = tempfile::tempdir().unwrap();
    let key = SecretKey::generate();
    let (server, requests) = Server::start(options(folder.path(), key)).await.unwrap();
    Home {
        folder,
        server,
        requests,
    }
}

async fn pair(home: &mut Home, key: &SecretKey, gift: &[u8]) -> Paired {
    let invitation = home.server.invite();
    let pairing = Pairing::begin(&invitation, key, "Phone").await.unwrap();
    let request = home.requests.recv().await.unwrap();
    assert_eq!(request.code, pairing.code);
    assert_eq!(request.name, "Phone");
    assert!(request.approve(Zeroizing::new(gift.to_vec())));
    pairing.approved().await.unwrap()
}

fn file(letter: char) -> String {
    format!("{SCOPE}/{}.nns", letter.to_string().repeat(26))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paired_device_syncs_and_hears_of_changes_at_once() {
    let mut home = home().await;
    let key = SecretKey::generate();
    let paired = pair(&mut home, &key, &[5; 32]).await;
    assert_eq!(paired.gift.unwrap().to_vec(), vec![5; 32]);

    let client = Arc::new(Client::new(key, paired.address).unwrap());
    client.make_folder(CHAIN).await.unwrap();
    assert_eq!(client.make_folder(CHAIN).await, Err(LinkError::Exists));
    client.make_folder(SCOPE).await.unwrap();
    let big = vec![3u8; 5 * 1024 * 1024];
    client.write(&file('c'), &big).await.unwrap();
    client.write(&file('c'), b"again").await.unwrap();
    assert_eq!(client.read(&file('c'), u64::MAX).await.unwrap(), big);
    assert_eq!(client.read(&file('c'), 9).await, Err(LinkError::TooLarge));
    assert_eq!(client.list(SCOPE).await.unwrap().len(), 1);
    assert_eq!(client.list("../").await, Err(LinkError::Forbidden));
    assert_eq!(client.remove(SCOPE).await, Err(LinkError::Forbidden));

    let (tell, mut told) = mpsc::unbounded_channel();
    let watching = tokio::spawn({
        let client = Arc::clone(&client);
        async move { client.watch(|_| tell.send(Instant::now()).unwrap()).await }
    });
    told.recv().await.unwrap();
    let written = Instant::now();
    client.write(&file('d'), b"new").await.unwrap();
    let heard = told.recv().await.unwrap();
    assert!(heard.duration_since(written) < Duration::from_secs(2));
    home.server.changed();
    told.recv().await.unwrap();

    home.server.remove(&home.server.devices()[0].0).unwrap();
    assert_eq!(
        timeout(Duration::from_secs(5), watching)
            .await
            .unwrap()
            .unwrap(),
        Err(LinkError::Removed)
    );
    assert_eq!(client.list("").await, Err(LinkError::Removed));
    assert!(home.folder.path().join("data").join(file('d')).exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stranger_gets_nothing() {
    let mut home = home().await;
    let friend = SecretKey::generate();
    let paired = pair(&mut home, &friend, &[]).await;
    assert!(paired.gift.is_none());
    let stranger = Client::new(SecretKey::generate(), paired.address).unwrap();
    assert_eq!(stranger.list("").await, Err(LinkError::Removed));
    assert_eq!(
        stranger.write(&file('c'), b"x").await,
        Err(LinkError::Removed)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_works_once_and_a_refusal_lets_nobody_in() {
    let mut home = home().await;
    let invitation = home.server.invite();
    let first = SecretKey::generate();
    let pairing = Pairing::begin(&invitation, &first, "Phone").await.unwrap();
    let thief = SecretKey::generate();
    let second = Pairing::begin(&invitation, &thief, "Thief").await;
    assert_eq!(second.err(), Some(LinkError::Expired));
    home.requests.recv().await.unwrap().decline();
    assert_eq!(pairing.approved().await.err(), Some(LinkError::Declined));
    assert!(home.server.devices().is_empty());

    let invitation = home.server.invite();
    home.server.withdraw_invitation();
    let late = Pairing::begin(&invitation, &first, "Phone").await;
    assert_eq!(late.err(), Some(LinkError::Expired));
}

#[tokio::test(flavor = "multi_thread")]
async fn another_server_at_the_same_address_is_never_trusted() {
    let real = home().await;
    let fake = home().await;
    let mut invitation = real.server.invite();
    invitation.address.direct = fake.server.address().direct;
    let phone = SecretKey::generate();
    let fooled = timeout(
        Duration::from_secs(20),
        Pairing::begin(&invitation, &phone, "Phone"),
    );
    assert_eq!(fooled.await.unwrap().err(), Some(LinkError::Unreachable));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_keeps_the_devices_and_the_client_comes_back() {
    let folder = tempfile::tempdir().unwrap();
    let key = SecretKey::generate();
    let (server, requests) = Server::start(options(folder.path(), key.clone()))
        .await
        .unwrap();
    let port = server.port().unwrap();
    let mut home = Home {
        folder,
        server,
        requests,
    };
    let phone = SecretKey::generate();
    let paired = pair(&mut home, &phone, &[]).await;
    let client = Client::new(phone, paired.address).unwrap();
    client.make_folder(CHAIN).await.unwrap();
    let Home { folder, server, .. } = home;
    server.stop().await;
    drop(server);
    let mut again = options(folder.path(), key);
    again.port = port;
    let (server, _requests) = Server::start(again).await.unwrap();
    assert_eq!(server.port(), Some(port));
    assert_eq!(client.list("").await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_stops_a_wait_at_once() {
    let mut home = home().await;
    let key = SecretKey::generate();
    let paired = pair(&mut home, &key, &[]).await;
    let client = Arc::new(Client::new(key, paired.address).unwrap());
    let watching = tokio::spawn({
        let client = Arc::clone(&client);
        async move { client.watch(|_| {}).await }
    });
    client.list("").await.unwrap();
    client.cancel();
    let ended = timeout(Duration::from_secs(1), watching).await.unwrap();
    assert_eq!(ended.unwrap(), Err(LinkError::Cancelled));
    client.resume();
    assert!(client.list("").await.is_ok());
}

async fn detour(to: std::net::SocketAddr) -> std::net::SocketAddr {
    let front = Arc::new(tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let address = front.local_addr().unwrap();
    tokio::spawn(async move {
        let mut ways = std::collections::HashMap::new();
        let mut packet = vec![0u8; 65536];
        while let Ok((size, from)) = front.recv_from(&mut packet).await {
            if let std::collections::hash_map::Entry::Vacant(way) = ways.entry(from) {
                let back = Arc::new(tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
                back.connect(to).await.unwrap();
                way.insert(Arc::clone(&back));
                let front = Arc::clone(&front);
                tokio::spawn(async move {
                    let mut packet = vec![0u8; 65536];
                    while let Ok(size) = back.recv(&mut packet).await {
                        let _ = front.send_to(&packet[..size], from).await;
                    }
                });
            }
            let _ = ways[&from].send(&packet[..size]).await;
        }
    });
    address
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_that_knocks_by_several_ways_at_once_always_gets_in() {
    let mut home = home().await;
    let door = std::net::SocketAddr::from(([127, 0, 0, 1], home.server.port().unwrap()));
    let ways = [detour(door).await, detour(door).await, detour(door).await];
    for _ in 0..12 {
        let mut invitation = home.server.invite();
        invitation.address.direct = ways.to_vec();
        let key = SecretKey::generate();
        let pairing = Pairing::begin(&invitation, &key, "Phone").await.unwrap();
        let request = home.requests.recv().await.unwrap();
        assert_eq!(request.code, pairing.code);
        drop(request);
        assert!(matches!(pairing.approved().await, Err(LinkError::Declined)));
    }
}

#[test]
fn a_code_that_isnt_an_invitation_is_refused() {
    assert!(Invitation::decode("abandon abandon").is_err());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "@almatkai until 2027-06-30: opt-in, it talks to the public relays"]
async fn a_relay_alone_is_enough() {
    let folder = tempfile::tempdir().unwrap();
    let mut wide = options(folder.path(), SecretKey::generate());
    wide.reach = Reach::Anywhere;
    let (server, requests) = Server::start(wide).await.unwrap();
    let mut home = Home {
        folder,
        server,
        requests,
    };
    let mut invitation = home.server.invite();
    assert!(!invitation.address.relays.is_empty());
    invitation.address.direct.clear();
    let key = SecretKey::generate();
    let pairing = Pairing::begin(&invitation, &key, "Phone").await.unwrap();
    let request = home.requests.recv().await.unwrap();
    assert!(request.approve(Zeroizing::new(vec![5; 32])));
    let mut address = pairing.approved().await.unwrap().address;
    address.direct.clear();
    let client = Client::new(key, address).unwrap();
    client.make_folder(CHAIN).await.unwrap();
    for _ in 0..5 {
        let asked = Instant::now();
        client.list("").await.unwrap();
        println!("round trip {:?}", asked.elapsed());
    }
}
