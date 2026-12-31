use super::*;

fn settle_strip_peek(browser: &Browser, cx: &mut TestAppContext) {
    use crate::sidebar::motion_clock;
    crate::sidebar::tab_strip::with_peek(&browser.window, |peek| {
        peek.out = true;
        peek.from = 0.0;
        peek.leave_at = None;
        peek.moved_at = Some(motion_clock::now());
    });
    motion_clock::advance(std::time::Duration::from_millis(400));
    browser.redraw(cx);
}

fn lights_inside(row: &Row<'_>, cx: &mut TestAppContext, holder: &'static str) {
    let holder = row.at(cx, holder);
    for light in LIGHTS {
        let drawn = row.at(cx, light);
        assert!(
            holder.contains(&drawn.center()),
            "{}: {light} {drawn:?} in {holder:?}",
            row.case
        );
    }
}

#[gpui::test]
fn a_hidden_sidebar_takes_the_lights_with_it_and_its_peek_brings_them_back(
    cx: &mut TestAppContext,
) {
    let _windows = DrawnAsWindows::on();
    for (address, minimal) in [("sidebar", false), ("sidebar", true), ("toolbar", true)] {
        let browser = Browser::open(cx);
        browser.new_tab(cx, "https://example.com/");
        set(&browser, cx, "addressBar", address);
        browser.patch(cx, SettingsPatch::new().set("minimalismMode", minimal));
        hide_sidebar(&browser, cx, true);
        let row = Row {
            browser: &browser,
            case: format!("address in the {address}, minimalism {minimal}"),
        };
        row.absent(cx, &LIGHTS);
        row.absent(cx, &["caption-corner", "caption-corner-plate"]);
        browser.update(cx, |view, _, _| view.peek.snap(1.0));
        browser.redraw(cx);
        lights_inside(&row, cx, "peek-sidebar");
        row.absent(cx, &["caption-corner"]);
    }
}

#[gpui::test]
fn lights_never_sit_on_the_page_in_any_layout(cx: &mut TestAppContext) {
    let _windows = DrawnAsWindows::on();
    let browser = Browser::open(cx);
    browser.new_tab(cx, "https://example.com/");
    with_a_native_page(&browser);
    for (tabs, address) in [
        ("sidebar", "sidebar"),
        ("sidebar", "toolbar"),
        ("top", "toolbar"),
    ] {
        set(&browser, cx, "tabLayout", tabs);
        set(&browser, cx, "addressBar", address);
        for minimal in [false, true] {
            browser.patch(cx, SettingsPatch::new().set("minimalismMode", minimal));
            for side in ["left", "right"] {
                set(&browser, cx, "sidebarSide", side);
                for dock in SLIDING_DOCK {
                    dock_sidebar_at(&browser, cx, dock < 1.0, dock);
                    let case = format!(
                        "{tabs} tabs, address in the {address}, minimalism {minimal}, \
                         sidebar on the {side}, dock {dock}"
                    );
                    assert_off_the_page(&browser, cx, &case);
                }
            }
        }
    }
}

#[gpui::test]
fn lights_leave_the_page_with_an_auto_hiding_toolbar(cx: &mut TestAppContext) {
    use crate::content::auto_hide::GLIDE;
    use crate::sidebar::motion_clock;
    let _windows = DrawnAsWindows::on();
    let _clock = super::super::support::SteppedClock::start();
    for (tabs, holder) in [("sidebar", "peek-sidebar"), ("top", "strip-peek")] {
        let browser = Browser::open(cx);
        let tab = browser.active();
        browser.patch(
            cx,
            SettingsPatch::new()
                .set("addressBar", "toolbar")
                .set("tabLayout", tabs)
                .set("hideToolbarWhileScrolling", true),
        );
        hide_sidebar(&browser, cx, true);
        let row = Row {
            browser: &browser,
            case: format!("{tabs} tabs, auto-hiding toolbar"),
        };
        let toolbar = row.at(cx, "toolbar");
        let corner = row.at(cx, "caption-corner");
        assert!(inside(corner, toolbar), "{}: {corner:?}", row.case);
        browser.host.scroll_toolbar_down(&tab);
        browser.redraw(cx);
        for step in 1..=8 {
            motion_clock::advance(GLIDE / 8);
            browser.redraw(cx);
            assert_off_the_page(&browser, cx, &format!("{}, step {step}/8", row.case));
        }
        row.absent(cx, &["toolbar", "caption-corner"]);
        row.absent(cx, &LIGHTS);
        if tabs == "top" {
            settle_strip_peek(&browser, cx);
        } else {
            browser.update(cx, |view, _, _| view.peek.snap(1.0));
            browser.redraw(cx);
        }
        lights_inside(&row, cx, holder);
        crate::sidebar::tab_strip::reset_peek(&browser.window);
    }
}
