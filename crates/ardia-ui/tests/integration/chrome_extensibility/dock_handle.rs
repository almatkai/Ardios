use ardia_ui::sidebar::edge_peek::SidebarEdgeEvent;

use super::*;

const HANDLE: &str = "dock-handle-chat";

fn chat(cx: &mut TestAppContext, edge_handle: bool) -> chrome_slots::SlotHandle {
    cx.update(|cx| {
        let view = cx.new(|cx| Panel {
            name: "chat",
            kept: 0,
            focus: cx.focus_handle(),
        });
        chrome_slots::register_dock_panel(
            DockEdge::Right,
            DockPanel {
                id: "chat".into(),
                title: "chat".into(),
                owner: "dock-test".into(),
                view: view.into(),
                starts_hidden: true,
                own_header: false,
                edge_handle,
            },
            cx,
        )
    })
}

fn move_to(opened: &Opened, cx: &mut TestAppContext, x: f32, y: f32) {
    opened
        .visual(cx)
        .simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    cx.run_until_parked();
    opened.settle(cx);
}

fn edge(opened: &Opened, cx: &mut TestAppContext) -> (f32, f32) {
    opened
        .handle
        .read_with(cx, |view, _| {
            let layout = view.chrome_layout().expect("a layout");
            (layout.width - 1.0, layout.page().y + 200.0)
        })
        .expect("the window is open")
}

fn shown(opened: &Opened, cx: &mut TestAppContext) -> bool {
    opened.bounds(cx, HANDLE).is_some()
}

#[gpui::test]
fn the_right_edge_shows_a_thin_handle_and_only_a_click_opens_the_panel(cx: &mut TestAppContext) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |_| {});
    let handle = chat(cx, true);
    opened.settle(cx);
    let card = opened.card(cx);
    let (x, y) = edge(&opened, cx);
    assert!(!shown(&opened, cx));
    move_to(&opened, cx, x, 10.0);
    assert!(!shown(&opened, cx), "the corner above the page stays quiet");
    move_to(&opened, cx, x - 40.0, y);
    assert!(!shown(&opened, cx), "beside the edge is not the edge");

    move_to(&opened, cx, x, y);
    let target = opened.drawn(cx, HANDLE);
    let line = opened.drawn(cx, "dock-handle-line");
    assert_eq!(line.size.width, px(2.));
    assert!((f32::from(line.center().y) - y).abs() <= 1.0);
    if ardia_state::platform::Platform::current().is_mac() {
        let clear = x + 1.0 - f32::from(target.right());
        assert!((clear - 56.0).abs() <= 1.0, "room for the Dock: {target:?}");
        for at in [x - 30.0, f32::from(target.center().x)] {
            move_to(&opened, cx, at, y);
            assert!(shown(&opened, cx), "it waits for the pointer at {at}");
        }
        move_to(&opened, cx, x, y);
    } else {
        assert!(f32::from(line.left()) >= card.right(), "{line:?} {card:?}");
    }
    assert!(target.contains(&line.center()));
    assert_eq!(
        opened.visual(cx).window_control_under_mouse(),
        Some(gpui::WindowControlArea::Client),
        "a click on the handle is not a grab of the window edge"
    );
    opened.settle(cx);
    assert!(
        opened.bounds(cx, "panel:chat").is_none(),
        "hovering opens nothing"
    );
    assert_eq!(opened.card(cx), card);

    move_to(&opened, cx, x, y + 150.0);
    let along = opened.drawn(cx, HANDLE);
    assert!(
        along.top() <= px(y + 150.0) && along.bottom() >= px(y + 150.0),
        "it follows the pointer along the edge: {along:?}"
    );

    move_to(&opened, cx, x - 200.0, y);
    assert!(!shown(&opened, cx), "it leaves with the pointer");

    move_to(&opened, cx, x, y);
    click(&opened, cx, HANDLE);
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-rail-right").is_some());
    assert!(opened.bounds(cx, "panel:chat").is_some());
    assert!(!shown(&opened, cx));
    move_to(&opened, cx, x - 500.0, y);
    assert!(opened.bounds(cx, "panel:chat").is_some(), "it stays open");
    move_to(&opened, cx, x, y);
    assert!(!shown(&opened, cx), "an open panel needs no handle");

    set_visible(&opened, cx, "chat", false);
    move_to(&opened, cx, x - 500.0, y);
    move_to(&opened, cx, x, y);
    assert!(
        shown(&opened, cx),
        "closing the panel brings the handle back"
    );
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn the_handle_opens_a_panel_as_the_window_it_was(cx: &mut TestAppContext) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |_| {});
    let handle = chat(cx, true);
    set_visible(&opened, cx, "chat", true);
    click(&opened, cx, "dock-float-out-chat");
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-float-chat").is_some());
    set_visible(&opened, cx, "chat", false);
    let (x, y) = edge(&opened, cx);
    move_to(&opened, cx, x, y);
    click(&opened, cx, HANDLE);
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-float-chat").is_some());
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn the_edge_stays_quiet_for_other_panels_and_for_a_sidebar_on_the_right(cx: &mut TestAppContext) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |_| {});
    let plain = chat(cx, false);
    opened.settle(cx);
    let (x, y) = edge(&opened, cx);
    move_to(&opened, cx, x, y);
    assert!(
        !shown(&opened, cx),
        "only a panel that asks for a handle has one"
    );
    cx.update(|cx| assert!(plain.dispose(cx)));

    let handle = chat(cx, true);
    opened.act(
        cx,
        Action::UpdateSettings {
            patch: SettingsPatch::new().set("sidebarSide", "right"),
            from_sync: false,
        },
    );
    opened.settle(cx);
    move_to(&opened, cx, x - 500.0, y);
    move_to(&opened, cx, x, y);
    assert!(!shown(&opened, cx), "that edge belongs to the sidebar");
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn the_native_edge_watch_shows_the_handle_too(cx: &mut TestAppContext) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |_| {});
    let handle = chat(cx, true);
    opened.settle(cx);
    let (x, y) = edge(&opened, cx);
    let native = |over, x| SidebarEdgeEvent {
        over,
        point: [x, y],
        ..SidebarEdgeEvent::default()
    };
    let see = |event, cx: &mut TestAppContext| {
        assert!(opened.host.native_dock_edge(&opened.window, event));
        cx.run_until_parked();
        opened.settle(cx);
        shown(&opened, cx)
    };
    assert!(!see(native(true, x - 60.0), cx));
    assert!(!see(native(false, x - 60.0), cx));
    assert!(see(native(true, x), cx));
    assert!(!see(native(false, x - 60.0), cx));
    cx.update(|cx| assert!(handle.dispose(cx)));
    opened.settle(cx);
    assert!(
        !opened
            .host
            .native_dock_edge(&opened.window, native(true, x))
    );
}
