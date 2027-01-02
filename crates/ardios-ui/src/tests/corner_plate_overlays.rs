use ardios_state::model::Orientation;
use ardios_state::settings::SettingsPatch;
use ardios_state::shortcuts::Platform;
use ardios_state::tabs::FindState;
use ardios_state::{Action, TabId};
use gpui::{Bounds, Pixels, TestAppContext, WindowButton, WindowButtonLayout};

use super::support::Browser;
use crate::content::find_bar::{FIND_RIGHT, FIND_TOP};
use crate::window::caption_buttons::{draw_as, lay_out_as};

pub(super) struct Drawn;

impl Drawn {
    pub(super) fn on(platform: Platform, buttons: Option<WindowButtonLayout>) -> Drawn {
        draw_as(Some(platform));
        lay_out_as(Some(buttons));
        Drawn
    }
}

impl Drop for Drawn {
    fn drop(&mut self) {
        draw_as(None);
        lay_out_as(None);
        crate::sidebar::motion_clock::run_freely();
    }
}

const NO_BUTTONS: [Option<WindowButton>; 3] = [None, None, None];

pub(super) fn desktops() -> [(&'static str, Platform, Option<WindowButtonLayout>); 5] {
    use WindowButton::{Close, Maximize, Minimize};
    [
        ("Windows", Platform::Windows, None),
        (
            "Linux, buttons on the right",
            Platform::Linux,
            Some(WindowButtonLayout {
                left: NO_BUTTONS,
                right: [Some(Minimize), Some(Maximize), Some(Close)],
            }),
        ),
        (
            "Linux, close on the left, minimize and maximize on the right",
            Platform::Linux,
            Some(WindowButtonLayout {
                left: [Some(Close), None, None],
                right: [Some(Minimize), Some(Maximize), None],
            }),
        ),
        (
            "Linux, close alone on the right",
            Platform::Linux,
            Some(WindowButtonLayout {
                left: NO_BUTTONS,
                right: [Some(Close), None, None],
            }),
        ),
        (
            "Linux, buttons on the left",
            Platform::Linux,
            Some(WindowButtonLayout {
                left: [Some(Close), Some(Minimize), Some(Maximize)],
                right: NO_BUTTONS,
            }),
        ),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panes {
    One,
    SideBySide,
    Stacked,
}

impl Panes {
    fn count(self) -> usize {
        if self == Panes::One { 1 } else { 2 }
    }
}

fn set(browser: &Browser, cx: &mut TestAppContext, key: &str, value: &str) {
    browser.patch(cx, SettingsPatch::new().set(key, value));
    browser.redraw(cx);
}

fn leaked(prefix: &str, tab: &TabId) -> &'static str {
    Box::leak(format!("{prefix}:{tab}").into_boxed_str())
}

fn points(bounds: Bounds<Pixels>) -> [f32; 4] {
    [
        f32::from(bounds.left()),
        f32::from(bounds.top()),
        f32::from(bounds.right()),
        f32::from(bounds.bottom()),
    ]
}

struct Scene {
    browser: Browser,
    tabs: Vec<TabId>,
}

impl Scene {
    fn open(
        cx: &mut TestAppContext,
        panes: Panes,
        address_bar: &str,
        sidebar_hidden: bool,
    ) -> Scene {
        let browser = Browser::open(cx);
        cx.update(|cx| cx.set_reduce_motion(true));
        set(&browser, cx, "windowButtons", "native");
        set(&browser, cx, "addressBar", address_bar);
        let first = browser.active();
        let tabs = if panes == Panes::One {
            vec![first]
        } else {
            let second = browser.new_tab(cx, "https://second.example/");
            browser.split_tabs(
                cx,
                vec![first.clone(), second.clone()],
                if panes == Panes::SideBySide {
                    Orientation::Horizontal
                } else {
                    Orientation::Vertical
                },
            );
            browser.activate_tab(cx, &first);
            vec![first, second]
        };
        if sidebar_hidden {
            browser.update(cx, |view, window, cx| {
                view.handle(crate::msg::Msg::command("toggleSidebar"), window, cx);
                view.snap_dock(0.0);
            });
        }
        for tab in &tabs {
            browser.act(
                cx,
                Action::SetFind {
                    tab: tab.clone(),
                    find: FindState {
                        open: true,
                        query: "corner".into(),
                        ..Default::default()
                    },
                },
            );
        }
        browser.redraw(cx);
        Scene { browser, tabs }
    }

    fn plate(&self, cx: &mut TestAppContext) -> Option<Bounds<Pixels>> {
        self.browser.bounds(cx, "caption-corner-plate")
    }

    fn page(&self, cx: &mut TestAppContext) -> Bounds<Pixels> {
        let page = self
            .browser
            .view(cx, |view| view.layout.map(|layout| layout.page()))
            .expect("the window is laid out");
        Bounds::new(
            gpui::point(gpui::px(page.x), gpui::px(page.y)),
            gpui::size(gpui::px(page.w), gpui::px(page.h)),
        )
    }

    fn bars(&self, cx: &mut TestAppContext) -> Vec<(Bounds<Pixels>, Bounds<Pixels>)> {
        let active = self.browser.active();
        let page = self.page(cx);
        self.tabs
            .iter()
            .map(|tab| {
                let selector = if *tab == active {
                    "find-bar"
                } else {
                    "find-bar-pane"
                };
                let bar = self
                    .browser
                    .bounds(cx, selector)
                    .unwrap_or_else(|| panic!("{tab}: {selector} is drawn"));
                let pane = if self.tabs.len() == 1 {
                    page
                } else {
                    self.browser
                        .bounds(cx, leaked("pane", tab))
                        .unwrap_or_else(|| panic!("{tab}: its pane is drawn"))
                };
                (bar, pane)
            })
            .collect()
    }
}

fn cleared_of(
    case: &str,
    bar: Bounds<Pixels>,
    pane: Bounds<Pixels>,
    plate: Option<Bounds<Pixels>>,
) -> bool {
    let [bar_left, bar_top, bar_right, bar_bottom] = points(bar);
    let [_, pane_top, pane_right, _] = points(pane);
    let side = pane_right - bar_right;
    assert!(
        (side - FIND_RIGHT).abs() < 0.5,
        "{case}: the bar keeps to its pane's right edge: {bar:?} in {pane:?}"
    );
    let beside = plate.filter(|plate| {
        let [left, _, right, bottom] = points(*plate);
        bar_left < right && bar_right > left && pane_top < bottom
    });
    let Some(plate) = beside else {
        assert!(
            (bar_top - pane_top - side).abs() < 0.5,
            "{case}: the bar's top gap matches its side gap {side}: {bar:?} in {pane:?}"
        );
        assert!(
            (bar_top - pane_top - FIND_TOP).abs() < 0.5,
            "{case}: a bar clear of the plate stays {FIND_TOP} pt under its pane's top: {bar:?} in {pane:?}"
        );
        return false;
    };
    let [left, top, right, bottom] = points(plate);
    let wide = bar_right.min(right) - bar_left.max(left);
    let tall = bar_bottom.min(bottom) - bar_top.max(top);
    assert!(
        wide <= 0.0 || tall <= 0.0,
        "{case}: the find bar {bar:?} overlaps the window buttons' corner plate {plate:?} by {wide:.1} x {tall:.1} pt"
    );
    assert!(
        (bar_top - bottom - FIND_TOP).abs() < 0.5,
        "{case}: the bar sits {FIND_TOP} pt under the plate at {bottom}: {bar:?}"
    );
    assert!(
        (bar_top - bottom - side).abs() < 0.5,
        "{case}: the gap under the plate matches the side gap {side}: {bar:?}"
    );
    true
}

#[gpui::test]
fn with_the_sidebar_hidden_no_window_button_covers_the_page_or_moves_the_find_bar(
    cx: &mut TestAppContext,
) {
    for (desktop, platform, buttons) in desktops() {
        let _drawn = Drawn::on(platform, buttons);
        for panes in [Panes::One, Panes::SideBySide, Panes::Stacked] {
            let scene = Scene::open(cx, panes, "sidebar", true);
            let case = format!("{desktop}, {panes:?}");
            assert_eq!(scene.plate(cx), None, "{case}: no plate over the page");
            assert_eq!(
                scene.browser.bounds(cx, "caption-corner"),
                None,
                "{case}: no window buttons over the page"
            );
            let bars = scene.bars(cx);
            assert_eq!(bars.len(), panes.count(), "{case}");
            for (index, (bar, pane)) in bars.into_iter().enumerate() {
                assert!(
                    !cleared_of(&format!("{case}, pane {index}"), bar, pane, None),
                    "{case}: nothing to clear"
                );
            }
        }
    }
}

#[gpui::test]
fn the_find_bar_keeps_the_page_corner_where_no_corner_plate_is_drawn(cx: &mut TestAppContext) {
    for (case, platform, address_bar, sidebar_hidden) in [
        ("macOS, sidebar hidden", Platform::Mac, "sidebar", true),
        (
            "Windows, address bar in the toolbar",
            Platform::Windows,
            "toolbar",
            true,
        ),
        (
            "Windows, sidebar docked",
            Platform::Windows,
            "sidebar",
            false,
        ),
        ("Linux, sidebar docked", Platform::Linux, "sidebar", false),
    ] {
        let _drawn = Drawn::on(platform, None);
        let scene = Scene::open(cx, Panes::One, address_bar, sidebar_hidden);
        assert_eq!(scene.plate(cx), None, "{case}: no corner plate");
        for (index, (bar, pane)) in scene.bars(cx).into_iter().enumerate() {
            assert!(
                !cleared_of(&format!("{case}, pane {index}"), bar, pane, None),
                "{case}: nothing to clear"
            );
        }
    }
}

#[gpui::test]
fn with_the_sidebar_hidden_the_cast_picker_and_handoff_card_keep_the_page_corner(
    cx: &mut TestAppContext,
) {
    use crate::host_data::{CastDevice, CastPanel};
    use crate::window::page_overlays::{HandoffCard, PageOverlay};
    use ardios_theme::layout::panel::POPOVER_MARGIN;
    use ardios_theme::tokens::space;
    let [windows, linux, ..] = desktops();
    for (desktop, platform, buttons) in [windows, linux, ("macOS", Platform::Mac, None)] {
        let _drawn = Drawn::on(platform, buttons);
        let browser = Browser::open(cx);
        cx.update(|cx| cx.set_reduce_motion(true));
        set(&browser, cx, "windowButtons", "native");
        set(&browser, cx, "addressBar", "sidebar");
        browser.update(cx, |view, window, cx| {
            view.handle(crate::msg::Msg::command("toggleSidebar"), window, cx);
            view.snap_dock(0.0);
        });
        let tab = browser.active();
        browser.host.set_cast_panel(
            tab.clone(),
            Some(CastPanel {
                tab: Some(tab.clone()),
                dialog_id: 7,
                header: String::new(),
                devices: vec![CastDevice {
                    id: "tv".into(),
                    name: "TV".into(),
                    modes: 2,
                    ..CastDevice::default()
                }],
                permission_rejected: false,
                screen: false,
            }),
        );
        browser.set_popover(
            cx,
            Some(ardios_state::windows::Popover::Cast(tab.clone(), 7)),
        );
        browser.host.set_page_overlay(
            tab,
            PageOverlay {
                handoff: Some(HandoffCard {
                    id: "corner".into(),
                    site: "bank.example".into(),
                    reason: "Solve the CAPTCHA".into(),
                    hint: None,
                    collapsed: false,
                }),
                ..Default::default()
            },
        );
        browser.redraw(cx);
        assert_eq!(browser.bounds(cx, "caption-corner"), None, "{desktop}");
        assert_eq!(
            browser.bounds(cx, "caption-corner-plate"),
            None,
            "{desktop}"
        );
        let page_top = browser
            .view(cx, |view| view.layout.map(|layout| layout.page().y))
            .expect("the window is laid out");
        let page_right = browser
            .view(cx, |view| view.layout.map(|layout| layout.page().right()))
            .expect("the window is laid out");
        for (selector, margin) in [("cast-popover", POPOVER_MARGIN), ("handoff-card", space::L)] {
            let drawn = browser
                .bounds(cx, selector)
                .unwrap_or_else(|| panic!("{desktop}: {selector} is drawn"));
            let [_, top, right, _] = points(drawn);
            assert!(
                (top - page_top - margin).abs() < 0.5,
                "{desktop}: {selector} sits {margin} pt under {page_top}: {drawn:?}"
            );
            assert!(
                (page_right - right - margin).abs() < 0.5,
                "{desktop}: {selector} keeps the same {margin} pt from the side: {drawn:?}"
            );
        }
    }
}

fn bare_layout(width: f32) -> crate::window::layout::ChromeLayout {
    crate::window::layout::chrome_layout(crate::window::layout::LayoutInput {
        width,
        height: 800.0,
        layout: ardios_state::model::EffectiveLayout::ArcSidebar,
        inset: 9.0,
        sidebar_width: 236.0,
        trailing: false,
        dock: 0.0,
        peek: 0.0,
        compact: false,
        full_screen: false,
        titled_by_desktop: false,
        page_full_screen: false,
        has_sidebar: true,
        address: crate::window::layout::AddressChrome::Field,
        window_radius: crate::window::layout::WINDOW_CORNER_RADIUS,
        window_edge_radius: crate::window::layout::WINDOW_CORNER_RADIUS,
    })
}

#[test]
fn an_extension_popup_without_a_button_opens_under_the_page_top_and_ends_inside_the_window() {
    use crate::popovers::extensions::{
        POPUP_EDGE, POPUP_MIN, fallback_anchor, fitted_height, popup_origin,
    };
    let margin = ardios_theme::layout::panel::POPOVER_MARGIN;
    for (desktop, platform, buttons) in desktops() {
        let _drawn = Drawn::on(platform, buttons);
        let mut layout = bare_layout(900.0);
        layout.height = 370.0;
        let page = layout.page();
        let (width, height) = (320.0, 360.0);
        let anchor = fallback_anchor(&layout, page, width, layout.width);
        let (left, top) = popup_origin(anchor, width, layout.width);
        assert!((top - page.y - margin).abs() < 0.01, "{desktop}: {top}");
        assert!(
            (page.right() - (left + width) - margin).abs() < 0.01,
            "{desktop}: {left}"
        );
        let fitted = fitted_height(height, top, layout.height);
        assert!(top + height > layout.height - POPUP_EDGE, "{desktop}");
        assert!(
            top + fitted <= layout.height - POPUP_EDGE + 0.01,
            "{desktop}: the popup ends inside the window: top {top}, height {fitted}"
        );
        assert_eq!(fitted_height(height, 17.0, 800.0), height);
        assert_eq!(fitted_height(height, 395.0, 400.0), POPUP_MIN.1);
    }
}
