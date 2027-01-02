use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use ardios_state::WindowId;
use ardios_state::docks::{DockEdge, DockOp, Docks, FloatFrame, MIN_FLOAT_HEIGHT, MIN_FLOAT_WIDTH};
use gpui::{
    AnyElement, App, DragMoveEvent, IntoElement, ParentElement, Pixels, Point, SharedString,
    Styled, Window, div, prelude::*,
};

use crate::UiHost;
use crate::chrome_slots::{self, DockPanel, Portal};
use crate::look::Palette;
use crate::primitives::appear::SHRUNK;
use crate::primitives::controls::{EmptyDrag, POPOVER_BORDER, panel_shadows};
use crate::primitives::icons::Icon;
use crate::primitives::presence::inert;
use crate::primitives::tokens::{THICK_HAIRLINE, space};
use crate::scale::px;
use crate::window::dock_header;
use crate::window::dock_rails::{HEADER, close_button, dispatch, header_button, title};
use crate::window::layout::{ChromeLayout, Rect};
use crate::window::place_at::PlaceAt;

const MARGIN: f32 = space::M;
const GRIP: f32 = 5.0;
const CORNER: f32 = 12.0;
const RISE: f32 = 10.0;
const WIDEST_AT_FIRST: f32 = 420.0;
const TALLEST_AT_FIRST: f32 = 640.0;
const FIRST_OFFSET: f32 = 24.0;

#[derive(Clone)]
pub struct FloatPlan {
    pub handle: u64,
    pub edge: DockEdge,
    pub panel: DockPanel,
    pub frame: Rect,
    pub shown: f32,
    pub leaving: bool,
}

pub fn plan(docks: &Docks, private: bool, area: Rect) -> Vec<FloatPlan> {
    if docks.floating.is_empty() {
        return Vec::new();
    }
    let shown = chrome_slots::shown_dock_handles_in(docks, private);
    docks
        .floating
        .iter()
        .filter(|float| !float.docked)
        .filter_map(|float| {
            let (edge, handle, panel) = shown
                .iter()
                .find(|(_, _, panel)| panel.id.as_ref() == float.panel)?;
            Some(FloatPlan {
                handle: *handle,
                edge: *edge,
                panel: panel.clone(),
                frame: fit(rect_of(float.frame), area),
                shown: 1.0,
                leaving: false,
            })
        })
        .collect()
}

pub fn area(layout: &ChromeLayout) -> Rect {
    let top = layout.page().y + MARGIN;
    Rect::new(
        MARGIN,
        top,
        (layout.width - 2.0 * MARGIN).max(0.0),
        (layout.height - top - MARGIN).max(0.0),
    )
}

fn rect_of(frame: FloatFrame) -> Rect {
    Rect::new(
        frame.x as f32,
        frame.y as f32,
        frame.width as f32,
        frame.height as f32,
    )
}

fn frame_of(rect: Rect) -> FloatFrame {
    FloatFrame {
        x: rect.x.round() as i32,
        y: rect.y.round() as i32,
        width: rect.w.round().max(0.0) as u32,
        height: rect.h.round().max(0.0) as u32,
    }
    .sane()
}

fn between(value: f32, least: f32, most: f32) -> f32 {
    value.min(most).max(least)
}

fn fit(frame: Rect, area: Rect) -> Rect {
    let w = between(frame.w, MIN_FLOAT_WIDTH as f32, area.w);
    let h = between(frame.h, MIN_FLOAT_HEIGHT as f32, area.h);
    Rect::new(
        between(frame.x, area.x, area.right() - w),
        between(frame.y, area.y, area.bottom() - h),
        w,
        h,
    )
}

pub fn first_frame(docks: &Docks, panel: &str, edge: DockEdge, rail: Rect) -> FloatFrame {
    docks.float_frame(panel).unwrap_or_else(|| {
        let w = between(rail.w, MIN_FLOAT_WIDTH as f32, WIDEST_AT_FIRST);
        let h = between(
            rail.h - 2.0 * FIRST_OFFSET,
            MIN_FLOAT_HEIGHT as f32,
            TALLEST_AT_FIRST,
        );
        let x = match edge {
            DockEdge::Left => rail.x + FIRST_OFFSET,
            _ => rail.right() - w - FIRST_OFFSET,
        };
        frame_of(Rect::new(x, rail.y + FIRST_OFFSET, w, h))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Whole,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Part {
    const EDGES: [Part; 8] = [
        Part::Left,
        Part::Right,
        Part::Top,
        Part::Bottom,
        Part::TopLeft,
        Part::TopRight,
        Part::BottomLeft,
        Part::BottomRight,
    ];

    const fn name(self) -> &'static str {
        match self {
            Part::Whole => "whole",
            Part::Left => "left",
            Part::Right => "right",
            Part::Top => "top",
            Part::Bottom => "bottom",
            Part::TopLeft => "top-left",
            Part::TopRight => "top-right",
            Part::BottomLeft => "bottom-left",
            Part::BottomRight => "bottom-right",
        }
    }
}

fn dragged(part: Part, from: Rect, (dx, dy): (f32, f32), area: Rect) -> Rect {
    if part == Part::Whole {
        return fit(Rect::new(from.x + dx, from.y + dy, from.w, from.h), area);
    }
    let (least_w, least_h) = (MIN_FLOAT_WIDTH as f32, MIN_FLOAT_HEIGHT as f32);
    let mut to = from;
    if matches!(part, Part::Left | Part::TopLeft | Part::BottomLeft) {
        to.x = between(from.x + dx, area.x, from.right() - least_w);
        to.w = from.right() - to.x;
    }
    if matches!(part, Part::Right | Part::TopRight | Part::BottomRight) {
        to.w = between(from.w + dx, least_w, area.right() - from.x);
    }
    if matches!(part, Part::Top | Part::TopLeft | Part::TopRight) {
        to.y = between(from.y + dy, area.y, from.bottom() - least_h);
        to.h = from.bottom() - to.y;
    }
    if matches!(part, Part::Bottom | Part::BottomLeft | Part::BottomRight) {
        to.h = between(from.h + dy, least_h, area.bottom() - from.y);
    }
    to
}

#[derive(Clone)]
struct FloatDrag {
    handle: u64,
    part: Part,
    from: Rect,
    grabbed: Rc<Cell<Option<Point<Pixels>>>>,
}

impl FloatDrag {
    fn new(plan: &FloatPlan, part: Part) -> Self {
        FloatDrag {
            handle: plan.handle,
            part,
            from: plan.frame,
            grabbed: Rc::default(),
        }
    }

    fn travel(&self, at: Point<Pixels>) -> (f32, f32) {
        let from = self.grabbed.get().unwrap_or(at);
        (
            crate::scale::points(at.x - from.x),
            crate::scale::points(at.y - from.y),
        )
    }
}

fn grip(plan: &FloatPlan, part: Part) -> AnyElement {
    let selector = format!("dock-float-{}-{}", part.name(), plan.panel.id);
    let base = div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .absolute();
    let (thin, corner) = (px(GRIP), px(CORNER));
    let placed = match part {
        Part::Whole => base.inset_0(),
        Part::Left => base.top_0().bottom_0().left_0().w(thin).cursor_ew_resize(),
        Part::Right => base.top_0().bottom_0().right_0().w(thin).cursor_ew_resize(),
        Part::Top => base.left_0().right_0().top_0().h(thin).cursor_ns_resize(),
        Part::TopLeft => base.left_0().top_0().size(corner).cursor_nwse_resize(),
        Part::TopRight => base.right_0().top_0().size(corner).cursor_nesw_resize(),
        Part::Bottom => base
            .left_0()
            .right_0()
            .bottom_0()
            .h(thin)
            .cursor_ns_resize(),
        Part::BottomLeft => base.left_0().bottom_0().size(corner).cursor_nesw_resize(),
        Part::BottomRight => base.right_0().bottom_0().size(corner).cursor_nwse_resize(),
    };
    placed
        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
            window.prevent_default()
        })
        .on_drag(FloatDrag::new(plan, part), |drag, _, window, cx| {
            drag.grabbed.set(Some(window.mouse_position()));
            cx.new(|_| EmptyDrag)
        })
        .into_any_element()
}

fn buttons(
    plan: &FloatPlan,
    host: &Arc<dyn UiHost>,
    window: &WindowId,
    p: &Palette,
) -> [AnyElement; 2] {
    let bare = plan.panel.own_header;
    let dock_icon = match plan.edge {
        DockEdge::Left => Icon::SidebarLeft,
        _ => Icon::SidebarRight,
    };
    let dock = DockOp::Dock {
        edge: plan.edge,
        panel: plan.panel.id.to_string(),
    };
    [
        header_button(
            format!("dock-dock-{}", plan.panel.id),
            dock_icon,
            "Open in Side Panel",
            (host, window),
            dock,
            p,
            bare,
        ),
        close_button(plan.edge, &plan.panel.id, (host, window), p, bare),
    ]
}

fn header(plan: &FloatPlan, host: &Arc<dyn UiHost>, window: &WindowId, p: &Palette) -> AnyElement {
    div()
        .flex_none()
        .relative()
        .h(px(HEADER))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(space::XXS))
        .pl(px(space::M))
        .pr(px(space::XS))
        .border_b(px(THICK_HAIRLINE))
        .border_color(p.divider)
        .child(grip(plan, Part::Whole))
        .child(div().flex_1().min_w_0().child(title(&plan.panel, p)))
        .children(buttons(plan, host, window, p))
        .into_any_element()
}

pub fn window(
    plan: &FloatPlan,
    front: bool,
    area: Rect,
    host: &Arc<dyn UiHost>,
    window: &WindowId,
    p: &Palette,
    radius: f32,
) -> AnyElement {
    let selector = format!("dock-float-{}", plan.panel.id);
    let handle = plan.handle;
    let bare = plan.panel.own_header;
    let panel = plan.panel.id.to_string();
    let (drag_host, drag_window) = (Arc::clone(host), window.clone());
    let raise = {
        let (host, window, panel) = (Arc::clone(host), window.clone(), panel.clone());
        let frame = frame_of(plan.frame);
        move |_: &gpui::MouseDownEvent, _: &mut Window, _: &mut App| {
            dispatch(
                &host,
                &window,
                DockOp::Float {
                    panel: panel.clone(),
                    frame,
                },
            )
        }
    };
    let card = div()
        .relative()
        .rounded(px(radius))
        .bg(p.theme_panel)
        .border(px(POPOVER_BORDER))
        .border_color(p.popover_border)
        .shadow(panel_shadows(p))
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .size_full()
        .occlude()
        .flex()
        .flex_col()
        .text_color(p.text)
        .child(crate::content::web_slot::page_hole(radius))
        .child(div().absolute().inset_0().rounded(px(radius)).bg(p.card))
        .on_drag_move(move |event: &DragMoveEvent<FloatDrag>, _, cx: &mut App| {
            let drag = event.drag(cx);
            if drag.handle != handle {
                return;
            }
            let frame = dragged(
                drag.part,
                drag.from,
                drag.travel(event.event.position),
                area,
            );
            dispatch(
                &drag_host,
                &drag_window,
                DockOp::Float {
                    panel: panel.clone(),
                    frame: frame_of(frame),
                },
            );
        })
        .when(!front, |this| this.capture_any_mouse_down(raise))
        .when(!bare, |card| card.child(header(plan, host, window, p)))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .rounded_b(px(radius))
                .when(bare, |body| body.rounded_t(px(radius)))
                .child(if bare {
                    dock_header::body(
                        &plan.panel,
                        buttons(plan, host, window, p),
                        Some(grip(plan, Part::Whole)),
                    )
                } else {
                    Portal::new(plan.panel.view.clone()).into_any_element()
                }),
        )
        .children(Part::EDGES.map(|part| grip(plan, part)))
        .into_any_element();
    let card = match chrome_slots::highlighted().filter(|lit| *lit == handle) {
        Some(lit) => chrome_slots::outlined(lit, true, card),
        None => card,
    };
    let sunk = Rect::new(
        plan.frame.x,
        plan.frame.y + RISE * (1.0 - plan.shown),
        plan.frame.w,
        plan.frame.h,
    );
    let placed = div()
        .place_at(sunk)
        .when(plan.shown < 1.0, |this| {
            this.opacity(plan.shown)
                .opacity_group()
                .scale(SHRUNK + (1.0 - SHRUNK) * plan.shown)
        })
        .child(card);
    if plan.leaving {
        inert(placed)
    } else {
        placed.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 10.0,
        y: 50.0,
        w: 980.0,
        h: 640.0,
    };

    #[test]
    fn a_dragged_window_stays_where_it_can_be_reached() {
        let from = Rect::new(400.0, 100.0, 360.0, 400.0);
        assert_eq!(
            dragged(Part::Whole, from, (-50.0, 30.0), AREA),
            Rect::new(350.0, 130.0, 360.0, 400.0)
        );
        assert_eq!(
            dragged(Part::Whole, from, (5000.0, 5000.0), AREA),
            Rect::new(630.0, 290.0, 360.0, 400.0)
        );
        assert_eq!(
            dragged(Part::Whole, from, (-5000.0, -5000.0), AREA),
            Rect::new(10.0, 50.0, 360.0, 400.0)
        );
    }

    #[test]
    fn each_edge_moves_only_its_own_side_and_keeps_a_usable_size() {
        let from = Rect::new(400.0, 100.0, 360.0, 400.0);
        let left = dragged(Part::Left, from, (-40.0, 90.0), AREA);
        assert_eq!(left, Rect::new(360.0, 100.0, 400.0, 400.0));
        let shut = dragged(Part::BottomLeft, from, (5000.0, -5000.0), AREA);
        assert_eq!(shut.right(), from.right());
        assert_eq!(
            (shut.w, shut.h),
            (MIN_FLOAT_WIDTH as f32, MIN_FLOAT_HEIGHT as f32)
        );
        let up = dragged(Part::TopRight, from, (20.0, -30.0), AREA);
        assert_eq!(up, Rect::new(400.0, 70.0, 380.0, 430.0));
        let wide = dragged(Part::BottomRight, from, (5000.0, 5000.0), AREA);
        assert_eq!((wide.x, wide.y), (from.x, from.y));
        assert_eq!((wide.right(), wide.bottom()), (AREA.right(), AREA.bottom()));
    }

    #[test]
    fn a_window_saved_on_a_bigger_screen_comes_back_into_view() {
        let shown = fit(Rect::new(2400.0, 1300.0, 500.0, 900.0), AREA);
        assert_eq!(shown, Rect::new(490.0, 50.0, 500.0, 640.0));
        let tiny = Rect::new(0.0, 0.0, 100.0, 80.0);
        let squeezed = fit(Rect::new(40.0, 40.0, 300.0, 300.0), tiny);
        assert!(squeezed.x == 0.0 && squeezed.y == 0.0);
    }

    #[test]
    fn a_panel_first_floats_inward_from_the_edge_it_left() {
        let docks = Docks::default();
        let rail = Rect::new(210.0, 50.0, 180.0, 640.0);
        let from_left = rect_of(first_frame(&docks, "agent", DockEdge::Left, rail));
        assert_eq!(from_left.x, rail.x + FIRST_OFFSET);
        let from_right = rect_of(first_frame(&docks, "agent", DockEdge::Right, rail));
        assert_eq!(from_right.right(), rail.right() - FIRST_OFFSET);
        assert_eq!(from_left.w, from_right.w);
    }
}
