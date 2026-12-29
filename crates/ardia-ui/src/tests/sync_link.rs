use super::sync_sheets::{folder, on, open, run, sheet, shown};
use crate::mock::MockUiHost;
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
        .advance_clock(std::time::Duration::from_millis(600));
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
