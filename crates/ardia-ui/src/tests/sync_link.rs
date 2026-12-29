use super::sync_sheets::{folder, on, open, run, sheet, shown};
use crate::mock::MockUiHost;
use crate::settings::SettingsWindowView;
use crate::sync_api::{
    LinkAction, LinkAsking, LinkDevice, LinkView, SyncAction, SyncAnswer, SyncState,
};
use gpui::TestAppContext;
use std::sync::Arc;

fn png() -> SyncAnswer {
    SyncAnswer::Image(Some(Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        vec![1],
    ))))
}

fn asked(host: &MockUiHost, wanted: LinkAction) -> bool {
    host.sync_actions()
        .iter()
        .any(|action| matches!(action, SyncAction::Link(link) if *link == wanted))
}

fn waiting() -> LinkView {
    LinkView {
        on: true,
        seconds_left: Some(100),
        ..LinkView::default()
    }
}

#[gpui::test]
fn a_phone_is_approved_only_with_the_number_that_was_shown(cx: &mut TestAppContext) {
    let host = MockUiHost::fresh();
    host.set_sync_status(on(SyncState::Updated));
    host.queue_sync_answer(SyncAnswer::Folder(Some(folder())));
    let handle = open(cx, &host);
    assert!(shown(cx, handle, "sync-link-open"));
    host.queue_sync_answer(png());
    run(cx, handle, "link:open");
    assert_eq!(sheet(cx, handle), Some("link"));
    run(cx, handle, "link:approve");
    assert!(
        !host
            .sync_actions()
            .iter()
            .any(|a| matches!(a, SyncAction::Link(LinkAction::Approve(_))))
    );
    host.queue_sync_answer(SyncAnswer::Link(LinkView {
        asking: Some(LinkAsking {
            name: "Phone".into(),
            code: "123456".into(),
        }),
        ..waiting()
    }));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1100));
    cx.run_until_parked();
    assert!(shown(cx, handle, "sync-link-digits"));
    host.queue_sync_answer(SyncAnswer::Flag(true));
    run(cx, handle, "link:approve");
    assert!(asked(&host, LinkAction::Approve("123456".into())));
    assert!(shown(cx, handle, "sync-link-done"));
    run(cx, handle, "close");
    assert_eq!(sheet(cx, handle), None);
    assert!(asked(&host, LinkAction::Withdraw));
}

#[gpui::test]
fn closing_the_first_setup_offers_the_recovery_kit(cx: &mut TestAppContext) {
    let host = MockUiHost::fresh();
    host.queue_sync_answer(SyncAnswer::Folder(Some(folder())));
    let handle = open(cx, &host);
    host.queue_sync_answer(png());
    run(cx, handle, "link:open");
    run(cx, handle, "close");
    assert!(asked(&host, LinkAction::Withdraw));
    assert_eq!(sheet(cx, handle), Some("recoveryKit"));
}

#[gpui::test]
fn a_failure_is_told_and_a_new_code_can_be_made(cx: &mut TestAppContext) {
    let host = MockUiHost::fresh();
    host.set_sync_status(on(SyncState::Updated));
    host.queue_sync_answer(SyncAnswer::Folder(Some(folder())));
    let handle = open(cx, &host);
    host.queue_sync_answer(SyncAnswer::Failed("No network.".into()));
    run(cx, handle, "link:open");
    assert!(shown(cx, handle, "sync-link-problem"));
    host.queue_sync_answer(png());
    run(cx, handle, "link:again");
    assert!(!shown(cx, handle, "sync-link-problem"));
}

#[gpui::test]
fn a_connected_phone_has_its_own_row(cx: &mut TestAppContext) {
    let host = MockUiHost::fresh();
    host.set_sync_status(on(SyncState::Updated));
    host.queue_sync_answer(SyncAnswer::Folder(Some(folder())));
    host.queue_sync_answer(SyncAnswer::Link(LinkView {
        on: true,
        devices: vec![LinkDevice {
            id: "abc".into(),
            name: "Phone".into(),
        }],
        ..LinkView::default()
    }));
    let handle = open(cx, &host);
    assert!(shown(cx, handle, "sync-link-remove:abc"));
    assert!(shown(cx, handle, "sync-link-off"));
}

fn paste_code(cx: &mut TestAppContext, handle: gpui::WindowHandle<SettingsWindowView>) {
    handle
        .update(cx, |view, _, cx| {
            let input = view.sync.join_input.clone().unwrap();
            input.update(cx, |input, cx| input.set_text("code", false, cx));
        })
        .unwrap();
}

#[gpui::test]
fn another_server_is_joined_after_its_number_was_shown(cx: &mut TestAppContext) {
    let host = MockUiHost::fresh();
    let handle = open(cx, &host);
    assert!(shown(cx, handle, "sync-join-open"));
    run(cx, handle, "join:open");
    assert_eq!(sheet(cx, handle), Some("join"));
    run(cx, handle, "join:connect");
    let joins = |host: &MockUiHost| {
        host.sync_actions()
            .iter()
            .filter(|action| matches!(action, SyncAction::JoinServer(_)))
            .count()
    };
    assert_eq!(joins(&host), 0);
    paste_code(cx, handle);
    host.queue_sync_answer(SyncAnswer::Digits("123456".into()));
    host.queue_sync_answer(SyncAnswer::Phrase(Ok(())));
    run(cx, handle, "join:connect");
    assert_eq!(joins(&host), 1);
    assert_eq!(sheet(cx, handle), Some("joined"));
    let typed = handle
        .update(cx, |view, _, cx| {
            view.sync
                .join_input
                .clone()
                .unwrap()
                .read(cx)
                .text()
                .to_string()
        })
        .unwrap();
    assert_eq!(typed, "");
}

#[gpui::test]
fn a_refused_code_is_told_and_closing_gives_up(cx: &mut TestAppContext) {
    let host = MockUiHost::fresh();
    let handle = open(cx, &host);
    run(cx, handle, "join:open");
    paste_code(cx, handle);
    host.queue_sync_answer(SyncAnswer::Failed("Expired.".into()));
    run(cx, handle, "join:connect");
    assert!(shown(cx, handle, "sync-join-problem"));
    assert!(
        !host
            .sync_actions()
            .iter()
            .any(|action| matches!(action, SyncAction::FinishJoining))
    );
    run(cx, handle, "close");
    assert_eq!(sheet(cx, handle), None);
    assert!(
        host.sync_actions()
            .iter()
            .any(|action| matches!(action, SyncAction::CancelJoining))
    );
}
