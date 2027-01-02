use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ardios_state::docks::{DockEdge, DockOp, Docks};
use ardios_state::platform::{EdgeStripOverPages, PlatformProfile};
use ardios_theme::motion::duration;
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, MouseButton, MouseExitEvent, MouseMoveEvent,
    SharedString, Styled, Task, Window, WindowControlArea, canvas, div, prelude::*,
};

use crate::chrome_slots::{self, DockPanel};
use crate::look::Palette;
use crate::msg::{Emit, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::presence::inert;
use crate::scale::px;
use crate::sidebar::edge_peek::{
    EDGE_REACH, EdgeSource, SidebarEdgeEvent, SidebarEdgeSink, SidebarEdgeWatch,
    edge_strip_over_page, reveal_band,
};
use crate::sidebar::motion_clock;
use crate::window::browser_window::BrowserWindowView;
use crate::window::dock_rails::dispatch;
use crate::window::layout::{ChromeLayout, Rect};
use crate::window::motion::{Curve, Motion};
use crate::window::place_at::PlaceAt;

const EDGE: DockEdge = DockEdge::Right;
const WIDEST_BAND: f32 = 12.0;
const STAY_SLACK: f32 = 16.0;
const TARGET_HEIGHT: f32 = 64.0;
const FLOAT_REVEAL: f32 = 24.0;
const FLOAT_CLEAR_OF_EDGE: f32 = 56.0;
const FLOAT_WIDTH: f32 = 16.0;
const ROOM_FOR_LINE: f32 = 6.0;
const TAB_WIDTH: f32 = 8.0;
const LINE: f32 = 2.0;
const LINE_HEIGHT: f32 = 36.0;
const LINE_OPACITY: f32 = 0.45;
const LINE_OPACITY_HOVERED: f32 = 0.6;
const FOLLOW_REACH: f32 = 28.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct EdgePointer {
    strip: bool,
    native: bool,
    at: f32,
}

impl EdgePointer {
    fn over(self) -> bool {
        self.strip || self.native
    }

    fn see(&mut self, source: EdgeSource, at: Option<f32>) -> bool {
        let was = self.over();
        match source {
            EdgeSource::Strip => self.strip = at.is_some(),
            EdgeSource::Native => self.native = at.is_some(),
        }
        let before = self.at;
        if let Some(y) = at {
            self.at = if was {
                self.at.clamp(y - FOLLOW_REACH, y + FOLLOW_REACH)
            } else {
                y
            };
        }
        was != self.over() || before != self.at
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Zone {
    width: f32,
    top: f32,
    bottom: f32,
    column: f32,
}

impl Zone {
    fn over(&self, x: f32, y: f32) -> bool {
        y >= self.top
            && y < self.bottom
            && x >= self.width - self.column
            && x < self.width + EDGE_REACH
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    target: Rect,
    line_x: f32,
    tab: bool,
    radius: f32,
}

fn place(page: Rect, width: f32, at: f32, floats: bool) -> Placed {
    let gap = (width - page.right()).max(0.0);
    let h = TARGET_HEIGHT.min(page.h);
    let y = (at - h / 2.0).min(page.bottom() - h).max(page.y);
    if floats {
        let x = (width - FLOAT_CLEAR_OF_EDGE - FLOAT_WIDTH).max(page.x);
        return Placed {
            target: Rect::new(x, y, FLOAT_WIDTH, h),
            line_x: (FLOAT_WIDTH - LINE) / 2.0,
            tab: true,
            radius: FLOAT_WIDTH / 2.0,
        };
    }
    if gap < ROOM_FOR_LINE {
        return Placed {
            target: Rect::new(page.right() - TAB_WIDTH, y, TAB_WIDTH, h),
            line_x: (TAB_WIDTH - LINE) / 2.0,
            tab: true,
            radius: 0.0,
        };
    }
    Placed {
        target: Rect::new(page.right(), y, gap, h),
        line_x: (gap - LINE) / 2.0,
        tab: false,
        radius: 0.0,
    }
}

fn band(gap: f32, floats: bool) -> f32 {
    if floats {
        FLOAT_REVEAL
    } else {
        gap.clamp(reveal_band(false), WIDEST_BAND)
    }
}

fn column(gap: f32, floats: bool, shown: bool) -> f32 {
    match (shown, floats) {
        (false, _) => band(gap, floats),
        (true, true) => FLOAT_CLEAR_OF_EDGE + FLOAT_WIDTH + STAY_SLACK,
        (true, false) => gap + STAY_SLACK,
    }
}

fn over_pages() -> EdgeStripOverPages {
    PlatformProfile::for_os(crate::window::caption_buttons::platform())
        .input
        .edge_strip_over_pages
}

fn floats() -> bool {
    over_pages() == EdgeStripOverPages::LeftToPage
}

pub(crate) struct DockHandle {
    pointer: EdgePointer,
    motion: Motion,
    panel: Option<u64>,
    sent: Option<SidebarEdgeWatch>,
    sink: SidebarEdgeSink,
    _events: Task<()>,
}

pub(crate) struct Offered<'a> {
    pub docks: &'a Docks,
    pub private: bool,
    pub allowed: bool,
    pub showing: &'a [u64],
}

impl DockHandle {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<BrowserWindowView>) -> Self {
        let (sender, mut receiver) = mpsc::unbounded::<SidebarEdgeEvent>();
        let sink: SidebarEdgeSink = Arc::new(move |event| {
            let _ = sender.unbounded_send(event);
        });
        let events = cx.spawn_in(window, async move |view, cx| {
            let mut missed_one = false;
            while let Some(event) = receiver.next().await {
                if !crate::store_link::deliver(&view, cx, &mut missed_one, |view, window, cx| {
                    view.native_dock_edge(event, window, cx)
                }) {
                    break;
                }
            }
        });
        DockHandle {
            pointer: EdgePointer::default(),
            motion: Motion::rest(0.0),
            panel: None,
            sent: None,
            sink,
            _events: events,
        }
    }

    pub(crate) fn moving(&self, now: Instant) -> bool {
        self.motion.running(now)
    }

    fn shown(&self) -> bool {
        self.motion.target() > 0.5
    }
}

impl BrowserWindowView {
    pub(crate) fn dock_edge(
        &mut self,
        source: EdgeSource,
        at: Option<f32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.dock_handle.pointer.see(source, at) {
            return;
        }
        let over = self.dock_handle.pointer.over();
        let wanted = over && self.app_in_front() && !cx.has_active_drag();
        if wanted == self.dock_handle.shown() {
            window.refresh();
            cx.notify();
            return;
        }
        if wanted {
            ardios_telemetry::counts::count("dock_edge_handles_shown");
        }
        let time = if wanted || self.reduce_motion(cx) {
            Duration::ZERO
        } else {
            duration::FAST
        };
        let to = if wanted { 1.0 } else { 0.0 };
        self.dock_handle
            .motion
            .go(to, time, Curve::EaseOut, motion_clock::now());
        window.refresh();
        cx.notify();
    }

    fn native_dock_edge(
        &mut self,
        event: SidebarEdgeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(layout) = self.layout.filter(|_| self.dock_handle.sent.is_some()) else {
            return;
        };
        let scale = crate::scale::current();
        let [x, y] = event.point.map(|along| along / scale);
        let gap = layout.width - layout.page().right();
        let at_edge = x >= layout.width - band(gap, floats())
            && (x < layout.width || edge_strip_over_page(gap));
        let over = event.over && (self.dock_handle.shown() || at_edge);
        self.dock_edge(EdgeSource::Native, over.then_some(y), window, cx);
    }

    pub(crate) fn sync_dock_handle(
        &mut self,
        layout: &ChromeLayout,
        offered: Offered,
        window: &mut Window,
    ) -> Option<AnyElement> {
        let edge_is_free = !(layout.trailing && self.has_sidebar());
        let page_holds_pointer = self
            .visible_tabs()
            .iter()
            .any(|tab| self.host.page_holds_pointer(&tab.id));
        let found = (offered.allowed && edge_is_free && !page_holds_pointer)
            .then(|| chrome_slots::dock_panel_with_handle(offered.docks, EDGE, offered.private))
            .flatten()
            .filter(|(handle, _)| !offered.showing.contains(handle));
        let Some((handle, panel)) = found else {
            if self.dock_handle.sent.take().is_some() {
                self.host
                    .watch_dock_edge(window, self.window_id.clone(), None);
            }
            self.dock_handle.pointer = EdgePointer::default();
            self.dock_handle.motion.snap(0.0);
            self.dock_handle.panel = None;
            return None;
        };
        if self.dock_handle.panel.replace(handle) != Some(handle) {
            self.dock_handle.pointer = EdgePointer::default();
            self.dock_handle.motion.snap(0.0);
        }
        let page = layout.page();
        let gap = (layout.width - page.right()).max(0.0);
        let shown = self.dock_handle.shown();
        let over_pages = over_pages();
        let floats = floats();
        let zone = Zone {
            width: layout.width,
            top: page.y,
            bottom: page.bottom(),
            column: column(gap, floats, shown),
        };
        let strip_over_page = edge_strip_over_page(gap);
        let scale = crate::scale::current();
        let native = SidebarEdgeWatch {
            hold: if shown || strip_over_page || floats {
                zone.column * scale
            } else {
                0.0
            },
            top: zone.top * scale,
            trailing: true,
            while_pressed: shown,
        };
        if self.dock_handle.sent != Some(native) {
            self.dock_handle.sent = Some(native);
            self.host.watch_dock_edge(
                window,
                self.window_id.clone(),
                Some((native, Arc::clone(&self.dock_handle.sink))),
            );
        }
        let opacity = self.dock_handle.motion.value(motion_clock::now());
        let placed = place(page, layout.width, self.dock_handle.pointer.at, floats);
        let held = self
            .dock_handle
            .pointer
            .strip
            .then(|| (placed.target.y, placed.target.bottom()));
        let line = (opacity > 0.0).then(|| {
            let line = self.dock_handle_line(placed, &panel).opacity(opacity);
            if shown {
                line.into_any_element()
            } else {
                inert(line).into_any_element()
            }
        });
        let strip = Rect::new(
            zone.width - zone.column,
            zone.top,
            zone.column,
            (zone.bottom - zone.top).max(0.0),
        );
        let over_pages = if strip_over_page && !shown {
            over_pages
        } else {
            EdgeStripOverPages::LeftToPage
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .child(watch(&self.emit, zone, strip, held, over_pages))
                .children(line)
                .into_any_element(),
        )
    }

    fn dock_handle_line(&self, placed: Placed, panel: &DockPanel) -> gpui::Stateful<gpui::Div> {
        let p: &Palette = if placed.tab {
            &self.look.surface().p
        } else {
            &self.look.ink().p
        };
        let ink = p.text;
        let selector = format!("dock-handle-{}", panel.id);
        let group = SharedString::from(selector.clone());
        let (host, window) = (Arc::clone(&self.host), self.window_id.clone());
        let id = panel.id.to_string();
        div()
            .id(group.clone())
            .debug_selector(move || selector)
            .group(group.clone())
            .place_at(placed.target)
            .occlude()
            .window_control_area(WindowControlArea::Client)
            .cursor_pointer()
            .a11y_raw(Role::Button, panel.title.clone())
            .when(placed.tab, |this| {
                this.child(crate::content::web_slot::page_hole(placed.radius))
                    .rounded(px(placed.radius))
                    .bg(p.card)
            })
            .when(placed.radius > 0.0, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(placed.radius))
                        .border_1()
                        .border_color(p.card_edge),
                )
            })
            .child(
                div()
                    .debug_selector(|| "dock-handle-line".into())
                    .absolute()
                    .left(px(placed.line_x))
                    .top(px((placed.target.h - LINE_HEIGHT) / 2.0))
                    .w(px(LINE))
                    .h(px(LINE_HEIGHT))
                    .rounded(px(LINE / 2.0))
                    .bg(ink.opacity(LINE_OPACITY))
                    .group_hover(group, move |line| {
                        line.bg(ink.opacity(LINE_OPACITY_HOVERED))
                    }),
            )
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, _, _| {
                ardios_telemetry::counts::count("dock_edge_handle_opens");
                dispatch(
                    &host,
                    &window,
                    DockOp::SetVisible {
                        edge: EDGE,
                        panel: id.clone(),
                        visible: true,
                    },
                )
            })
    }
}

fn watch(
    emit: &Emit,
    zone: Zone,
    strip: Rect,
    held: Option<(f32, f32)>,
    over_pages: EdgeStripOverPages,
) -> AnyElement {
    let emit = emit.clone();
    let listener = canvas(
        move |_, window, _| {
            if over_pages == EdgeStripOverPages::InputRegion {
                let bounds = Bounds::new(
                    gpui::point(px(strip.x), px(strip.y)),
                    gpui::size(px(strip.w), px(strip.h)),
                );
                window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
            }
        },
        move |_, _, window, _| {
            let last = Rc::new(Cell::new(held.is_some()));
            let report = move |at: Option<f32>, window: &mut Window, cx: &mut App| {
                let entered_or_left = last.replace(at.is_some()) != at.is_some();
                let beside_the_line = at
                    .zip(held)
                    .is_some_and(|(y, (top, bottom))| y < top || y >= bottom);
                if entered_or_left || beside_the_line {
                    emit.send(Msg::DockEdge(at), window, cx);
                }
            };
            let moved = report.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.pressed_button.is_none() {
                    let (x, y) = crate::scale::logical_point(event.position);
                    moved(zone.over(x, y).then_some(y), window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.pressed_button.is_none() {
                    report(None, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0();
    if over_pages != EdgeStripOverPages::PageHole {
        return listener.into_any_element();
    }
    div()
        .place_at(strip)
        .child(crate::content::web_slot::page_hole(0.0))
        .child(listener)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Rect = Rect {
        x: 9.0,
        y: 52.0,
        w: 982.0,
        h: 640.0,
    };

    #[test]
    fn the_handle_meets_the_pointer_and_keeps_within_its_reach() {
        let mut pointer = EdgePointer::default();
        assert!(pointer.see(EdgeSource::Strip, Some(300.0)));
        assert!(!pointer.see(EdgeSource::Native, Some(310.0)));
        assert_eq!(pointer.at, 300.0);
        assert!(pointer.see(EdgeSource::Strip, Some(420.0)));
        assert_eq!(pointer.at, 420.0 - FOLLOW_REACH);
        assert!(!pointer.see(EdgeSource::Strip, None));
        assert!(pointer.see(EdgeSource::Native, None) && !pointer.over());
        assert!(pointer.see(EdgeSource::Native, Some(500.0)));
        assert_eq!(pointer.at, 500.0);
    }

    #[test]
    fn the_line_sits_in_the_window_frame_beside_the_page() {
        let framed = place(PAGE, 1000.0, 300.0, false);
        assert_eq!((framed.target.x, framed.target.w), (991.0, 9.0));
        assert_eq!(framed.target.y + framed.target.h / 2.0, 300.0);
        assert!(!framed.tab && framed.line_x == 3.5);
    }

    #[test]
    fn a_floating_line_stands_clear_of_the_edge_with_or_without_a_frame() {
        for page in [PAGE, Rect { w: 991.0, ..PAGE }] {
            let placed = place(page, 1000.0, 300.0, true);
            assert_eq!(1000.0 - placed.target.right(), FLOAT_CLEAR_OF_EDGE);
            assert!(placed.tab && placed.radius == placed.target.w / 2.0);
            assert_eq!(placed.line_x + LINE / 2.0, placed.target.w / 2.0);
            assert_eq!(placed.target.y + placed.target.h / 2.0, 300.0);
        }
        let narrow = Rect { w: 40.0, ..PAGE };
        assert_eq!(place(narrow, 50.0, 300.0, true).target.x, narrow.x);
    }

    #[test]
    fn a_floating_line_shows_near_the_edge_and_stays_until_the_pointer_passes_it() {
        let zone = |shown| Zone {
            width: 1000.0,
            top: PAGE.y,
            bottom: PAGE.bottom(),
            column: column(9.0, true, shown),
        };
        let line = place(PAGE, 1000.0, 300.0, true).target;
        assert!(zone(false).over(976.0, 300.0) && !zone(false).over(975.0, 300.0));
        assert!(!zone(false).over(line.right(), 300.0));
        for x in [999.0, 976.0, line.right(), line.x] {
            assert!(zone(true).over(x, 300.0), "{x}");
        }
        assert!(!zone(true).over(line.x - STAY_SLACK - 1.0, 300.0));
        assert_eq!(column(9.0, false, true), 9.0 + STAY_SLACK);
    }

    #[test]
    fn the_handle_keeps_beside_the_page_and_becomes_a_tab_without_a_frame() {
        assert_eq!(place(PAGE, 1000.0, 53.0, false).target.y, PAGE.y);
        assert_eq!(
            place(PAGE, 1000.0, 690.0, false).target.bottom(),
            PAGE.bottom()
        );
        let flush = place(PAGE, PAGE.right(), 300.0, false);
        assert!(flush.tab);
        assert_eq!(flush.target.right(), PAGE.right());
    }

    #[test]
    fn the_edge_is_the_frame_beside_the_page_or_three_points_without_one() {
        let band = |gap| band(gap, false);
        assert_eq!((band(0.0), band(9.0), band(40.0)), (3.0, 9.0, WIDEST_BAND));
        let zone = Zone {
            width: 1000.0,
            top: PAGE.y,
            bottom: PAGE.bottom(),
            column: band(9.0),
        };
        assert!(zone.over(991.0, 300.0) && zone.over(1010.0, 300.0));
        assert!(!zone.over(990.0, 300.0) && !zone.over(1024.0, 300.0));
        assert!(!zone.over(999.0, 51.0) && !zone.over(999.0, 692.0));
    }
}
