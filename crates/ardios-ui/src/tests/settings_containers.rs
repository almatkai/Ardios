use std::sync::Arc;

use ardios_state::Action;
use ardios_state::windows::WindowKind;
use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};

use super::support::settings_window;
use super::support::{OpenWindow, bounds};
use crate::mock::MockUiHost;
use crate::settings::SettingsWindowView;
use crate::{UiHost, bind_global_keybindings};

fn click(v: &mut VisualTestContext, sel: &str) {
    let pos = bounds(v, sel).center();
    v.simulate_click(pos, Modifiers::none());
    v.run_until_parked();
}

fn settings(
    cx: &mut TestAppContext,
) -> (
    Arc<MockUiHost>,
    WindowHandle<SettingsWindowView>,
    VisualTestContext,
) {
    cx.update(bind_global_keybindings);
    let host = MockUiHost::fresh();
    host.open_window(WindowKind::Main, Some("https://example.com"))
        .expect("main");
    let shared: Arc<dyn UiHost> = host.clone();
    let handle = settings_window(cx, shared);
    cx.run_until_parked();
    let mut v = VisualTestContext::from_window(handle.into(), cx);
    click(&mut v, "settings-pane:Profiles");
    (host, handle, v)
}

#[gpui::test]
fn the_profiles_page_shows_no_container_settings(cx: &mut TestAppContext) {
    let (host, handle, mut v) = settings(cx);
    let profile = host.store().snapshot().profile_order[0].clone();
    host.dispatch(Action::CreateContainer {
        profile,
        name: "Bank".into(),
        color: Default::default(),
        icon: None,
    });
    cx.run_until_parked();
    for row in [
        "setting:profiles.containers",
        "setting:profiles.containerIndicator",
    ] {
        assert!(v.update(|w, _| w.debug_bounds(row)).is_none(), "{row}");
    }
    click(&mut v, "settings-search");
    cx.simulate_input(handle.into(), "container");
    cx.run_until_parked();
    let hits: Vec<&'static str> = handle.read_view(cx, |view, _| {
        crate::settings::panes::result_rows(view)
            .iter()
            .map(|row| row.id)
            .collect()
    });
    assert!(
        hits.iter().all(|id| !id.starts_with("profiles.container")),
        "{hits:?}"
    );
}
