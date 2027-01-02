use ardios_state::ids::ContainerId;
use ardios_state::profiles::ColorChoice;
use ardios_state::{Action, TabId};
use gpui::TestAppContext;

use super::support::Browser;
use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, find, titles};
use crate::popovers::menu_items::{sidebar_menu, tab_or_selection};

fn tab_profile(browser: &Browser, tab: &TabId) -> ardios_state::ProfileId {
    let state = browser.state();
    state.tab(tab.as_str()).expect("tab").profile_id.clone()
}

fn create(browser: &Browser, cx: &mut TestAppContext, tab: &TabId, name: &str) -> ContainerId {
    let profile = tab_profile(browser, tab);
    browser.act(
        cx,
        Action::CreateContainer {
            profile: profile.clone(),
            name: name.to_owned(),
            color: ColorChoice::default(),
            icon: None,
        },
    );
    let state = browser.state();
    state
        .profile(profile.as_str())
        .expect("profile")
        .containers
        .iter()
        .find(|container| container.name == name)
        .expect("created container")
        .id
        .clone()
}

fn tab_menu(browser: &Browser, tab: &TabId) -> Vec<MenuEntry> {
    let state = browser.state();
    let window = state
        .window(browser.window.as_str())
        .map(|w| w.as_ref().clone())
        .expect("window");
    tab_or_selection(&state, &window, tab)
}

fn put_in(browser: &Browser, cx: &mut TestAppContext, tab: &TabId, container: &ContainerId) {
    browser.act(
        cx,
        Action::MoveTabToContainer {
            tab: tab.clone(),
            container: Some(container.clone()),
        },
    );
}

#[gpui::test]
fn no_menu_opens_or_moves_a_tab_into_a_container(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    create(&browser, cx, &tab, "Bank");
    let state = browser.state();
    let window = state
        .window(browser.window.as_str())
        .map(|w| w.as_ref().clone())
        .expect("window");
    for menu in [tab_menu(&browser, &tab), sidebar_menu(&state, &window)] {
        let shown = titles(&menu);
        assert!(
            shown.iter().all(|title| !title.contains("Container")),
            "{shown:?}"
        );
    }
}

#[gpui::test]
fn a_tab_already_in_a_container_can_only_move_out(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    let bank = create(&browser, cx, &tab, "Bank");
    put_in(&browser, cx, &tab, &bank);
    let menu = tab_menu(&browser, &tab);
    let msgs = match find(&menu, &["Move Out of Container"]) {
        Some(MenuEntry::Item(item)) => item.msgs.clone(),
        other => panic!("move out entry: {other:?}"),
    };
    let [Msg::Store(leave)] = msgs.as_slice() else {
        panic!("one store action: {msgs:?}");
    };
    browser.act(cx, leave.clone());
    let state = browser.state();
    assert_eq!(state.tab(tab.as_str()).expect("tab").container_id, None);
    assert!(find(&tab_menu(&browser, &tab), &["Move Out of Container"]).is_none());
}

#[gpui::test]
fn the_indicator_shows_only_for_tabs_with_a_container(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let plain = browser.active();
    let boxed = browser.new_tab(cx, "https://example.com/");
    let bank = create(&browser, cx, &boxed, "Bank");
    browser.act(
        cx,
        Action::MoveTabToContainer {
            tab: boxed.clone(),
            container: Some(bank),
        },
    );
    browser.settle_rows(cx);

    let state = browser.state();
    let mark = |id: &TabId| {
        let tab = state.tab(id.as_str()).expect("tab");
        crate::sidebar::row_look::container_mark(&state, tab)
    };
    assert!(mark(&plain).is_none());
    assert!(mark(&boxed).is_some());

    let mut wash = |id: &TabId| {
        let selector: &'static str = Box::leak(format!("tab-container:{id}").into_boxed_str());
        browser.bounds(cx, selector)
    };
    assert!(wash(&plain).is_none());
    assert!(wash(&boxed).is_some());
}

#[gpui::test]
fn the_selected_strip_tab_wears_its_container_on_its_own_surface(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.set_tab_layout(cx, ardios_state::model::TabLayout::Top);
    let boxed = browser.new_tab(cx, "https://example.com/");
    let resting = browser.new_tab(cx, "https://example.org/");
    let bank = create(&browser, cx, &boxed, "Bank");
    for tab in [&boxed, &resting] {
        browser.act(
            cx,
            Action::MoveTabToContainer {
                tab: tab.clone(),
                container: Some(bank.clone()),
            },
        );
    }
    browser.activate_tab(cx, &boxed);
    let leak = |prefix: &str, id: &TabId| -> &'static str {
        Box::leak(format!("{prefix}:{id}").into_boxed_str())
    };
    for style in ["tint", "glossy", "lines"] {
        browser.patch(
            cx,
            ardios_state::settings::SettingsPatch::new()
                .set("containerIndicator", serde_json::json!(style)),
        );
        browser.redraw(cx);
        assert!(
            browser
                .bounds(cx, leak("strip-container", &boxed))
                .is_none(),
            "{style}: the selected chip draws no second wash over its surface"
        );
        let body = browser.drawn(cx, "strip-selected-body");
        let wash = browser.bounds(cx, "strip-selected-container");
        match style {
            "tint" => assert!(wash.is_none(), "tint rides in the surface fills"),
            "glossy" => assert_eq!(wash, Some(body), "glossy fills the surface exactly"),
            _ => {
                let line = wash.expect("the selected chip's line");
                assert_eq!(
                    line.left(),
                    body.left(),
                    "the line starts on the surface edge"
                );
                assert!(line.top() > body.top() && line.bottom() < body.bottom());
            }
        }
        let chip = browser.drawn(cx, leak("strip-tab", &resting));
        let resting_wash = browser.drawn(cx, leak("strip-container", &resting));
        assert_eq!(
            resting_wash.left(),
            chip.left(),
            "{style}: the wash starts on the chip"
        );
        if style != "lines" {
            assert_eq!(
                resting_wash.size.width, chip.size.width,
                "{style}: the wash spans the hover pill"
            );
            assert!(resting_wash.top() > chip.top() && resting_wash.bottom() < chip.bottom());
        }
    }
}
