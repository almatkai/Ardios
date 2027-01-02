use std::time::Duration;

use ardios_state::commands::Command;
use ardios_state::shortcuts::Platform;
use gpui::{
    Bounds, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

use super::support::{Browser, DrawnPlatform, SteppedClock};
use crate::msg::MenuTarget;
use crate::popovers::context_menu::{MenuEntry, find, titles};
use crate::sidebar::menu_bar::{
    BarMenu, MAX_TITLE_PAD, ROW_HEIGHT, entries, holds_pointer, title_pad,
};
use crate::window::menu_bar_peek::{CLOSE_DELAY, REVEAL_DWELL, SLIDE};

const STEP: Duration = Duration::from_millis(20);

fn windows(cx: &mut TestAppContext) -> (Browser, DrawnPlatform, SteppedClock) {
    let clock = SteppedClock::start();
    let pin = DrawnPlatform::on(cx, Platform::Windows);
    let browser = Browser::open_on(cx, Platform::Windows);
    drag_sidebar(&browser, cx, 300.0);
    (browser, pin, clock)
}

fn drag_sidebar(browser: &Browser, cx: &mut TestAppContext, width: f32) {
    browser.update(cx, |view, _, cx| {
        view.ui.sidebar_drag = Some(width);
        cx.notify();
    });
    browser.redraw(cx);
}

fn wait(browser: &Browser, cx: &mut TestAppContext, by: Duration) {
    crate::sidebar::motion_clock::advance(by);
    cx.executor().advance_clock(by);
    cx.run_until_parked();
    browser.redraw(cx);
}

fn point_at(browser: &Browser, cx: &mut TestAppContext, at: Point<Pixels>) {
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(at, None::<MouseButton>, Modifiers::none());
    visual.run_until_parked();
    browser.redraw(cx);
}

fn reveal(browser: &Browser, cx: &mut TestAppContext) {
    let header = drawn(browser, cx, "sidebar-header");
    point_at(
        browser,
        cx,
        point(header.left() + px(120.0), header.top() + px(2.0)),
    );
    wait(browser, cx, REVEAL_DWELL + STEP);
    wait(browser, cx, SLIDE + STEP);
}

fn drawn(browser: &Browser, cx: &mut TestAppContext, selector: &'static str) -> Bounds<Pixels> {
    browser
        .bounds(cx, selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
}

fn shown_menu(browser: &Browser, cx: &mut TestAppContext) -> Option<MenuTarget> {
    browser.view(cx, |view| view.ui.menu.clone().map(|(target, _)| target))
}

#[test]
fn only_the_top_edge_reveals_the_bar_and_the_whole_header_keeps_it() {
    let header = [0.0, 0.0, 240.0, 46.0];
    assert!(holds_pointer(false, [100.0, 0.0], header));
    assert!(!holds_pointer(false, [100.0, 23.0], header), "the buttons");
    assert!(!holds_pointer(false, [300.0, 0.0], header), "the page");
    let open = [0.0, 0.0, 240.0, 46.0 + ROW_HEIGHT];
    assert!(holds_pointer(true, [100.0, 23.0], open));
    assert!(holds_pointer(true, [100.0, 70.0], open));
    assert!(!holds_pointer(true, [100.0, 120.0], open));
}

#[test]
fn the_titles_fit_the_default_sidebar_and_fold_when_they_cannot() {
    let segoe = 113.0;
    assert!(title_pad(ardios_theme::layout::DEFAULT_SIDEBAR_WIDTH, segoe).is_some());
    assert_eq!(title_pad(300.0, segoe), Some(MAX_TITLE_PAD));
    assert_eq!(title_pad(160.0, segoe), None);
    assert_eq!(title_pad(190.0, 200.0), None, "a longer translation");
}

#[gpui::test]
fn the_top_of_the_sidebar_shows_the_menu_bar_and_moves_no_button(cx: &mut TestAppContext) {
    let (browser, _pin, _clock) = windows(cx);
    assert!(browser.bounds(cx, "menu-bar").is_none());
    let still = [
        "traffic-light-close",
        "traffic-light-zoom",
        "arc-sidebar-toggle",
    ];
    let before = still.map(|selector| browser.bounds(cx, selector));
    let pages = drawn(&browser, cx, "sidebar-pages");
    reveal(&browser, cx);
    for menu in BarMenu::ALL {
        drawn(&browser, cx, menu.selector());
    }
    drawn(&browser, cx, "menu-bar-settings");
    assert_eq!(still.map(|selector| browser.bounds(cx, selector)), before);
    let moved = drawn(&browser, cx, "sidebar-pages").top() - pages.top();
    assert_eq!(moved, px(ROW_HEIGHT));

    point_at(&browser, cx, point(px(120.0), px(400.0)));
    wait(&browser, cx, CLOSE_DELAY + STEP);
    wait(&browser, cx, SLIDE + STEP);
    assert!(browser.bounds(cx, "menu-bar").is_none());
    assert_eq!(drawn(&browser, cx, "sidebar-pages"), pages);
}

#[gpui::test]
fn passing_over_the_top_edge_reveals_nothing(cx: &mut TestAppContext) {
    let (browser, _pin, _clock) = windows(cx);
    point_at(&browser, cx, point(px(120.0), px(2.0)));
    wait(&browser, cx, STEP);
    point_at(&browser, cx, point(px(120.0), px(300.0)));
    wait(&browser, cx, REVEAL_DWELL + STEP);
    wait(&browser, cx, SLIDE + STEP);
    assert!(browser.bounds(cx, "menu-bar").is_none());
}

#[gpui::test]
fn an_open_menu_keeps_the_bar_and_slides_to_the_next_title(cx: &mut TestAppContext) {
    let (browser, _pin, _clock) = windows(cx);
    reveal(&browser, cx);
    browser.click(cx, BarMenu::File.selector());
    assert_eq!(
        shown_menu(&browser, cx),
        Some(MenuTarget::Bar(BarMenu::File))
    );
    let view = drawn(&browser, cx, BarMenu::View.selector()).center();
    point_at(&browser, cx, view);
    assert_eq!(
        shown_menu(&browser, cx),
        Some(MenuTarget::Bar(BarMenu::View))
    );
    point_at(&browser, cx, point(px(120.0), px(400.0)));
    wait(&browser, cx, CLOSE_DELAY + STEP);
    wait(&browser, cx, SLIDE + STEP);
    drawn(&browser, cx, "menu-bar");
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert_eq!(shown_menu(&browser, cx), None);
    wait(&browser, cx, CLOSE_DELAY + STEP);
    wait(&browser, cx, SLIDE + STEP);
    assert!(browser.bounds(cx, "menu-bar").is_none());
}

#[gpui::test]
fn a_narrow_sidebar_folds_the_titles_into_one_menu_button(cx: &mut TestAppContext) {
    let (browser, _pin, _clock) = windows(cx);
    drag_sidebar(&browser, cx, 170.0);
    reveal(&browser, cx);
    drawn(&browser, cx, "menu-bar-settings");
    drawn(&browser, cx, "menu-bar-menu");
    assert!(browser.bounds(cx, BarMenu::File.selector()).is_none());
}

#[gpui::test]
fn the_mac_keeps_its_own_menu_bar(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let _pin = DrawnPlatform::on(cx, Platform::Mac);
    let browser = Browser::open_on(cx, Platform::Mac);
    browser.redraw(cx);
    reveal(&browser, cx);
    assert!(browser.bounds(cx, "menu-bar").is_none());
}

#[gpui::test]
fn every_menu_lists_only_commands_windows_can_run(cx: &mut TestAppContext) {
    let (browser, _pin, _clock) = windows(cx);
    let state = browser.state();
    let window = state.window(browser.window.as_str()).unwrap();
    for menu in BarMenu::ALL {
        let listed = entries(&state, window, menu);
        assert!(!listed.is_empty(), "{menu:?}");
        for entry in &listed {
            if let MenuEntry::Item(item) = entry {
                let (command, _) = Command::parse_id(&item.key).expect("a command");
                assert_eq!(command.refusal_on(Platform::Windows), None, "{command:?}");
            }
        }
    }
    let file = entries(&state, window, BarMenu::File);
    assert!(find(&file, &["Settings…"]).is_some(), "{:?}", titles(&file));
}
