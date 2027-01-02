use std::time::{Duration, Instant};

use gpui::{Context, Task, Window};

use crate::msg::MenuTarget;
use crate::sidebar::menu_bar::{ROW_HEIGHT, offered_on, title_pad, titles_width};
use crate::window::browser_window::BrowserWindowView;
use crate::window::layout::ChromeLayout;
use crate::window::motion::{Curve, Motion};

pub const REVEAL_DWELL: Duration = Duration::from_millis(80);
pub const CLOSE_DELAY: Duration = Duration::from_millis(250);
pub const SLIDE: Duration = Duration::from_millis(120);

pub(crate) struct MenuBarPeek {
    motion: Motion,
    timer: Option<Task<()>>,
}

impl Default for MenuBarPeek {
    fn default() -> Self {
        MenuBarPeek {
            motion: Motion::rest(0.0),
            timer: None,
        }
    }
}

impl MenuBarPeek {
    pub(crate) fn running(&self, now: Instant) -> bool {
        self.motion.running(now)
    }
}

impl BrowserWindowView {
    fn menu_bar_wanted(&self) -> bool {
        self.ui.menu_bar_hover
            || matches!(self.ui.menu, Some((MenuTarget::Bar(_), _)))
            || (self.menu_bar.motion.target() > 0.5
                && matches!(self.ui.menu, Some((MenuTarget::App, _))))
    }

    pub(crate) fn menu_bar_hover(
        &mut self,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ui.menu_bar_hover == hovered {
            return;
        }
        self.ui.menu_bar_hover = hovered;
        self.schedule_menu_bar(window, cx);
        cx.notify();
    }

    fn schedule_menu_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.menu_bar_wanted();
        if wanted == (self.menu_bar.motion.target() > 0.5) {
            self.menu_bar.timer = None;
            return;
        }
        let wait = if wanted { REVEAL_DWELL } else { CLOSE_DELAY };
        let at = crate::sidebar::motion_clock::now() + wait;
        self.menu_bar.timer = Some(cx.spawn_in(window, async move |view, cx| {
            crate::sidebar::motion_clock::sleep_until(cx.background_executor().clone(), at).await;
            let _ = view.update_in(cx, |view, _, cx| view.settle_menu_bar(cx));
        }));
    }

    fn settle_menu_bar(&mut self, cx: &mut Context<Self>) {
        self.menu_bar.timer = None;
        let wanted = self.menu_bar_wanted();
        if wanted == (self.menu_bar.motion.target() > 0.5) {
            return;
        }
        if wanted {
            ardios_telemetry::counts::count("menu_bar_reveals");
        }
        let slide = if self.reduce_motion(cx) {
            Duration::ZERO
        } else {
            SLIDE
        };
        self.menu_bar.motion.go(
            if wanted { 1.0 } else { 0.0 },
            slide,
            Curve::EaseOut,
            crate::sidebar::motion_clock::now(),
        );
        cx.notify();
    }

    pub(crate) fn lay_out_menu_bar(
        &mut self,
        layout: &mut ChromeLayout,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let in_sidebar = layout.sidebar.is_some() || layout.peek.is_some();
        if !in_sidebar || !offered_on(crate::window::caption_buttons::platform()) {
            self.menu_bar = MenuBarPeek::default();
            self.ui.menu_bar_hover = false;
            return;
        }
        if self.menu_bar.timer.is_none() {
            self.schedule_menu_bar(window, cx);
        }
        layout.open_menu_row(ROW_HEIGHT * self.menu_bar.motion.value(now));
        if layout.menu_row > 0.0 {
            self.ui.menu_bar_title_pad = title_pad(layout.sidebar_width, titles_width(window));
        }
        if self.menu_bar.running(now) {
            window.request_animation_frame();
        }
    }
}
