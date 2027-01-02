use std::path::Path;
use std::time::{Duration, Instant};

use ardios_sync::keys::FileKeyStore;
use ardios_sync_link::{Client, Invitation, Pairing};
use tokio::runtime::Runtime;

use super::*;

fn context(data: &Path) -> ActionContext {
    let store = Arc::new(ardios_state::BrowserStore::in_memory(
        ardios_state::BrowserState::default(),
        ardios_state::IdGen::new(1),
    ));
    let engine = SyncEngine::with_parts(
        data,
        true,
        store,
        None,
        Box::new(FileKeyStore::new(data)),
        Arc::new(ardios_sync::vault::PlainFolders),
        "Studio".into(),
        Default::default(),
    );
    ActionContext::new(engine, std::sync::Weak::new())
}

fn target_of(context: &ActionContext) -> Target {
    target(context.engine()).expect("sync is on")
}

fn serving(context: &ActionContext, link: &LinkHost) -> Arc<Host> {
    let engine = context.engine();
    engine
        .turn_on(&engine.data_dir().join(OWN_FOLDER).to_string_lossy())
        .expect("sync turns on");
    let target = target_of(context);
    let keys = FileKeyStore::new(engine.data_dir());
    let key = server_key(&keys).expect("a key");
    let host = Host::start(
        key,
        &directory(engine),
        &target.folder,
        &target.chain,
        Reach::Nearby,
    )
    .expect("the host starts");
    let host = Arc::new(host);
    link.set(engine, Some(host.clone()));
    host
}

fn asked(link: &LinkHost, engine: &SyncEngine) -> LinkAsking {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(asking) = link.view(engine).asking {
            return asking;
        }
        assert!(Instant::now() < until, "nobody asked");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_approved_phone_gets_the_phrase_and_only_this_chain() {
    let data = tempfile::tempdir().unwrap();
    let context = context(data.path());
    let engine = context.engine();
    let link = LinkHost::default();
    let host = serving(&context, &link);
    let phones = Runtime::new().unwrap();
    let invited = host.invite().unwrap();
    assert!(png(&invited.code).is_some());
    let invitation = Invitation::decode(&invited.text).unwrap();
    let phone = SecretKey::generate();
    let pairing = phones
        .block_on(Pairing::begin(&invitation, &phone, "Phone"))
        .unwrap();
    let asking = asked(&link, engine);
    assert_eq!(asking.code, pairing.code);
    assert!(!link.approve_confirmed(engine, "wrong"));
    assert!(link.approve_confirmed(engine, &asking.code));
    let paired = phones.block_on(pairing.approved()).unwrap();
    assert_eq!(paired.gift, engine.keys().entropy());

    let client = Client::new(phone, paired.address).unwrap();
    let seen = phones.block_on(client.list("")).unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].name, target_of(&context).chain);
    let view = link.view(engine);
    assert!(view.on);
    assert_eq!(view.devices.len(), 1);
    link.run(&context, LinkAction::Remove(view.devices[0].id.clone()));
    assert!(phones.block_on(client.list("")).is_err());
}

#[test]
fn turning_off_forgets_the_devices_and_the_key() {
    let data = tempfile::tempdir().unwrap();
    let context = context(data.path());
    let engine = context.engine();
    let link = LinkHost::default();
    drop(serving(&context, &link));
    let keys = FileKeyStore::new(data.path());
    assert!(keys.load(KEY_ACCOUNT).is_some());
    assert!(link.view(engine).on);
    link.turn_off(&context);
    assert!(!link.view(engine).on);
    assert!(Saved::read(&directory(engine)).is_none());
    assert!(keys.load(KEY_ACCOUNT).is_none());
}

#[test]
fn a_stopped_sync_serves_nobody() {
    let data = tempfile::tempdir().unwrap();
    let context = context(data.path());
    let engine = context.engine();
    let link = LinkHost::default();
    drop(serving(&context, &link));
    engine.stop_checked(false).unwrap();
    let keys = data.path().to_path_buf();
    link.settle(engine, move || Box::new(FileKeyStore::new(&keys)));
    assert!(link.running().is_none());
}

#[test]
fn a_closed_host_never_starts_again() {
    let data = tempfile::tempdir().unwrap();
    let context = context(data.path());
    let link = LinkHost::default();
    let host = serving(&context, &link);
    link.close();
    link.set(context.engine(), Some(host));
    assert!(link.running().is_none());
}
