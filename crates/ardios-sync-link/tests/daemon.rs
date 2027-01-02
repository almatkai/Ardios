#![cfg(all(unix, feature = "daemon"))]
#![allow(clippy::unwrap_used, clippy::panic, clippy::large_futures)]

use ardios_sync_link::{Client, Invitation, LinkError, Pairing, SecretKey};
use std::path::Path;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdout, Command};

fn command(data: &Path, arguments: &[&str]) -> (Child, Lines<BufReader<ChildStdout>>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ardios-sync-server"))
        .args(arguments)
        .env("ARDIOS_SYNC_DATA", data)
        .env("ARDIOS_SYNC_PORT", "0")
        .env("ARDIOS_SYNC_RELAY", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    (child, lines)
}

async fn until(lines: &mut Lines<BufReader<ChildStdout>>, found: impl Fn(&str) -> bool) -> String {
    loop {
        let line = lines.next_line().await.unwrap().unwrap();
        if found(&line) {
            return line;
        }
    }
}

async fn attempt(data: &Path, said: &str) -> Result<Client, LinkError> {
    let (mut inviting, mut shown) = command(data, &["invite"]);
    let code = until(&mut shown, Invitation::looks_like_one).await;
    let key = SecretKey::generate();
    let invitation = Invitation::decode(&code).unwrap();
    let pairing = Pairing::begin(&invitation, &key, "Pixel").await.unwrap();
    let asked = until(&mut shown, |line| line.contains("wants to sync")).await;
    assert!(asked.contains("Pixel") && asked.contains(&pairing.code));
    let mut typed = inviting.stdin.take().unwrap();
    typed.write_all(said.as_bytes()).await.unwrap();
    let paired = pairing.approved().await;
    inviting.wait().await.unwrap();
    let paired = paired?;
    assert!(paired.gift.is_none());
    Client::new(key, paired.address)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owner_adds_and_removes_a_device_from_the_terminal() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    let (_server, mut told) = command(&data, &["run"]);
    until(&mut told, |line| line.contains("invite")).await;

    assert_eq!(
        attempt(&data, "no\n").await.err(),
        Some(LinkError::Declined)
    );
    let client = attempt(&data, "yes\n").await.unwrap();
    assert!(client.list("").await.unwrap().is_empty());

    let (_devices, mut listed) = command(&data, &["devices"]);
    let line = until(&mut listed, |line| line.contains("Pixel")).await;
    let id = line.split_whitespace().next().unwrap();
    let (mut removing, _told) = command(&data, &["remove", id]);
    assert!(removing.wait().await.unwrap().success());
    assert_eq!(client.list("").await, Err(LinkError::Removed));
}
