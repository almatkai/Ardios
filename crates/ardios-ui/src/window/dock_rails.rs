use std::sync::Arc;

use ardios_state::docks::{DockEdge, DockOp, Docks};
use ardios_state::{Action, WindowId};
use gpui::{
    AnyElement, App, Context, DragMoveEvent, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, prelude::*,
};

use crate::UiHost;
use crate::chrome_slots::{self, DockPanel, SlotId};
use crate::look::Palette;
use crate::primitives::controls::IconButton;
use crate::primitives::icons::Icon;
use crate::primitives::presence::inert;
use crate::primitives::tokens::typography::TextRole;
use crate::primitives::tokens::{THICK_HAIRLINE, space};
use crate::scale::px;
use crate::window::dock_header;
use crate::window::layout::{ChromeLayout, Rect};
use crate::window::place_at::PlaceAt;

pub const HEADER: f32 = 28.0;
const HEADER_RULE: f32 = THICK_HAIRLINE;
const TAB_INSET: f32 = space::XS;
const TAB_HEIGHT: f32 = HEADER - HEADER_RULE - 2.0 * TAB_INSET;
pub const SPLITTER: f32 = 6.0;

#[derive(Clone)]
pub struct RailPlan {
    pub edge: DockEdge,
    pub rect: Option<Rect>,
    pub rest: Option<Rect>,
    pub panels: Vec<DockPanel>,
    pub handles: Vec<u64>,
    pub active: usize,
    pub shown: f32,
    pub leaving: bool,
    pub vacant: bool,
}

impl RailPlan {
    pub fn lit(&self, highlighted: Option<u64>) -> Option<u64> {
        highlighted.filter(|handle| self.handles.contains(handle))
    }

    pub fn bare(&self) -> Option<&DockPanel> {
        match self.panels.as_slice() {
            [panel] if panel.own_header => Some(panel),
            _ => None,
        }
    }
}

pub fn plan(docks: &Docks, private: bool) -> Vec<RailPlan> {
    let any_entries = DockEdge::ALL
        .into_iter()
        .any(|edge| chrome_slots::contributed_in(SlotId::dock(edge), private));
    if !chrome_slots::has_dock_panels() && !any_entries {
        return Vec::new();
    }
    let shown = chrome_slots::shown_dock_handles_in(docks, private);
    DockEdge::ALL
        .into_iter()
        .filter_map(|edge| {
            let rail = docks.rail(edge);
            let slot = SlotId::dock(edge);
            if rail.collapsed || chrome_slots::muted(slot) {
                return None;
            }
            let here: Vec<(u64, &DockPanel)> = shown
                .iter()
                .filter(|(at, _, panel)| *at == edge && !docks.is_floating(&panel.id))
                .map(|(_, handle, panel)| (*handle, panel))
                .collect();
            if here.is_empty() && !chrome_slots::contributed_in(slot, private) {
                return None;
            }
            let ids: Vec<&str> = here.iter().map(|(_, panel)| panel.id.as_ref()).collect();
            let order = rail.ordered(&ids);
            let active_id = rail.active_of(&ids);
            let (handles, panels): (Vec<u64>, Vec<DockPanel>) = order
                .iter()
                .filter_map(|id| here.iter().find(|(_, panel)| panel.id.as_ref() == *id))
                .map(|(handle, panel)| (*handle, (*panel).clone()))
                .unzip();
            let active = panels
                .iter()
                .position(|panel| Some(panel.id.as_ref()) == active_id)
                .unwrap_or(0);
            Some(RailPlan {
                edge,
                rect: None,
                rest: None,
                panels,
                handles,
                active,
                shown: 1.0,
                leaving: false,
                vacant: false,
            })
        })
        .collect()
}

pub fn reserve(
    plans: &mut [RailPlan],
    docks: &Docks,
    layout: &mut ChromeLayout,
    side_room: f32,
) -> Option<Rect> {
    let mut sizes = [0.0; 4];
    for plan in plans.iter() {
        sizes[edge_slot(plan.edge)] = docks.rail(plan.edge).size_or(plan.edge) as f32;
    }
    let mut settled = *layout;
    let (rest, _) = settled.reserve_docks_and_side_panels(sizes, side_room);
    let gap = layout.frame.split_gap.max(0.0);
    let mut held = sizes;
    for plan in plans.iter_mut() {
        let slot = edge_slot(plan.edge);
        plan.rest = rest[slot];
        if plan.shown < 1.0 {
            let width = plan.rest.map_or(0.0, |rect| rect.w);
            sizes[slot] = ((width + gap) * plan.shown - gap).max(0.0);
            held[slot] = 0.0;
        }
    }
    let (rects, side) = layout.reserve_sliding_docks(sizes, held, side_room);
    for plan in plans.iter_mut() {
        plan.rect = rects[edge_slot(plan.edge)];
    }
    side
}

fn edge_slot(edge: DockEdge) -> usize {
    DockEdge::ALL
        .iter()
        .position(|known| *known == edge)
        .unwrap_or(0)
}

#[derive(Clone, Copy)]
struct DockDrag {
    edge: DockEdge,
}

struct DragGhost;

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub(crate) fn dispatch(host: &Arc<dyn UiHost>, window: &WindowId, op: DockOp) {
    host.dispatch(Action::Dock {
        window: window.clone(),
        op,
    });
}

fn dragged_size(edge: DockEdge, event: &DragMoveEvent<DockDrag>) -> f32 {
    let bounds = event.bounds;
    let at = event.event.position;
    let extent = match edge {
        DockEdge::Left => at.x - bounds.left(),
        DockEdge::Right => bounds.right() - at.x,
        DockEdge::Top => at.y - bounds.top(),
        DockEdge::Bottom => bounds.bottom() - at.y,
    };
    crate::scale::points(extent)
}

fn splitter(edge: DockEdge, p: &Palette) -> AnyElement {
    let thin = px(SPLITTER);
    let base = crate::primitives::shapes::Divider::resize_handle(
        SharedString::from(format!("dock-splitter-{}", edge.as_str())),
        p,
    )
    .debug_selector(move || format!("dock-splitter-{}", edge.as_str()))
    .absolute();
    let placed = match edge {
        DockEdge::Left => base
            .top_0()
            .bottom_0()
            .right(-thin / 2.0)
            .w(thin)
            .cursor_col_resize(),
        DockEdge::Right => base
            .top_0()
            .bottom_0()
            .left(-thin / 2.0)
            .w(thin)
            .cursor_col_resize(),
        DockEdge::Top => base
            .left_0()
            .right_0()
            .bottom(-thin / 2.0)
            .h(thin)
            .cursor_row_resize(),
        DockEdge::Bottom => base
            .left_0()
            .right_0()
            .top(-thin / 2.0)
            .h(thin)
            .cursor_row_resize(),
    };
    placed
        .on_drag(DockDrag { edge }, |_, _, _, cx| cx.new(|_| DragGhost))
        .into_any_element()
}

pub(crate) fn header_button(
    selector: String,
    icon: Icon,
    tip: &'static str,
    (host, window): (&Arc<dyn UiHost>, &WindowId),
    op: DockOp,
    p: &Palette,
    bare: bool,
) -> AnyElement {
    let (host, window) = (Arc::clone(host), window.clone());
    let button = IconButton::new(SharedString::from(selector.clone()), icon, p);
    let button = if bare {
        dock_header::plain(button, p)
    } else {
        button.size(ardios_theme::tokens::icon_button::XS)
    };
    div()
        .flex_none()
        .relative()
        .debug_selector(move || selector)
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            button
                .tooltip(tip, p)
                .on_click(move |_, _, _| dispatch(&host, &window, op.clone())),
        )
        .into_any_element()
}

pub(crate) fn close_button(
    edge: DockEdge,
    panel: &SharedString,
    to: (&Arc<dyn UiHost>, &WindowId),
    p: &Palette,
    bare: bool,
) -> AnyElement {
    let op = DockOp::SetVisible {
        edge,
        panel: panel.to_string(),
        visible: false,
    };
    header_button(
        format!("dock-close-{panel}"),
        Icon::XMark,
        "Close",
        to,
        op,
        p,
        bare,
    )
}

fn rail_buttons(
    plan: &RailPlan,
    host: &Arc<dyn UiHost>,
    window: &WindowId,
    p: &Palette,
) -> Option<[AnyElement; 2]> {
    let panel = plan.panels.get(plan.active)?;
    let bare = plan.bare().is_some();
    let state = host.store().snapshot();
    let docks = &state.window(window.as_str())?.docks;
    let float = DockOp::Float {
        panel: panel.id.to_string(),
        frame: crate::window::dock_floats::first_frame(docks, &panel.id, plan.edge, plan.rest?),
    };
    Some([
        header_button(
            format!("dock-float-out-{}", panel.id),
            Icon::PictureInPicture,
            "Float Over the Page",
            (host, window),
            float,
            p,
            bare,
        ),
        close_button(plan.edge, &panel.id, (host, window), p, bare),
    ])
}

fn header(plan: &RailPlan, host: &Arc<dyn UiHost>, window: &WindowId, p: &Palette) -> AnyElement {
    div()
        .flex_none()
        .h(px(HEADER))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(space::XXS))
        .px(px(TAB_INSET))
        .border_b(px(HEADER_RULE))
        .border_color(p.divider)
        .child(match plan.panels.as_slice() {
            [panel] => div()
                .flex_1()
                .min_w_0()
                .pl(px(space::S))
                .child(title(panel, p))
                .into_any_element(),
            _ => tabs(plan, host, window, p),
        })
        .children(rail_buttons(plan, host, window, p).into_iter().flatten())
        .into_any_element()
}

pub(crate) fn title(panel: &DockPanel, p: &Palette) -> AnyElement {
    let selector = format!("dock-title-{}", panel.id);
    TextRole::BodyEmphasis
        .apply(div())
        .debug_selector(move || selector)
        .truncate()
        .text_color(p.text)
        .child(panel.title.clone())
        .into_any_element()
}

fn tabs(plan: &RailPlan, host: &Arc<dyn UiHost>, window: &WindowId, p: &Palette) -> AnyElement {
    let edge = plan.edge;
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(space::XXS))
        .children(plan.panels.iter().enumerate().map(|(index, panel)| {
            let selected = index == plan.active;
            let host = Arc::clone(host);
            let window = window.clone();
            let id = panel.id.clone();
            let selector = format!("dock-tab-{}-{}", edge.as_str(), panel.id);
            crate::primitives::list::ListRow::compact_tab(
                SharedString::from(selector.clone()),
                panel.title.clone(),
                selected,
                p,
            )
            .debug_selector(move || selector)
            .h(px(TAB_HEIGHT))
            .py(px(0.0))
            .line_height(px(crate::primitives::tokens::line_height::small()))
            .on_click(move |_, _, _| {
                dispatch(
                    &host,
                    &window,
                    DockOp::Activate {
                        edge,
                        panel: id.to_string(),
                    },
                )
            })
        }))
        .into_any_element()
}

pub fn rail(
    plan: &RailPlan,
    host: &Arc<dyn UiHost>,
    window: &WindowId,
    p: &Palette,
    radius: f32,
) -> AnyElement {
    let edge = plan.edge;
    let resize_host = Arc::clone(host);
    let resize_window = window.clone();
    let bare = plan.bare().is_some();
    let body = plan
        .panels
        .get(plan.active)
        .filter(|_| !plan.vacant)
        .map(|panel| {
            if bare {
                let controls = rail_buttons(plan, host, window, p);
                dock_header::body(panel, controls.into_iter().flatten(), None)
            } else {
                chrome_slots::Portal::new(panel.view.clone()).into_any_element()
            }
        });
    let lit = plan.lit(crate::chrome_slots::highlighted());
    let element = div()
        .id(SharedString::from(format!("dock-rail-{}", edge.as_str())))
        .debug_selector(move || format!("dock-rail-{}", edge.as_str()))
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .bg(p.card)
        .rounded(px(radius))
        .border_1()
        .border_color(p.card_edge)
        .text_color(p.text)
        .on_drag_move(move |event: &DragMoveEvent<DockDrag>, _, cx: &mut App| {
            let drag = *event.drag(cx);
            if drag.edge != edge {
                return;
            }
            dispatch(
                &resize_host,
                &resize_window,
                DockOp::Resize {
                    edge,
                    size: dragged_size(edge, event),
                },
            );
        })
        .when(!bare, |rail| rail.child(header(plan, host, window, p)))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .rounded_b(px(radius))
                .when(bare, |body| body.rounded_t(px(radius)))
                .children(body),
        )
        .child(splitter(edge, p))
        .into_any_element();
    match lit {
        Some(handle) => crate::chrome_slots::outlined(handle, true, element),
        None => element,
    }
}

pub fn placed(plan: &RailPlan, element: AnyElement) -> Option<AnyElement> {
    let rect = plan.rect?;
    let Some(rest) = plan.rest.filter(|_| plan.shown < 1.0) else {
        return Some(div().place_at(rect).child(element).into_any_element());
    };
    let x = match plan.edge {
        DockEdge::Left => rect.w - rest.w,
        _ => 0.0,
    };
    let slid = div().place_at(rect).overflow_hidden().child(
        div()
            .place_at(Rect::new(x, 0.0, rest.w, rest.h))
            .child(element),
    );
    Some(if plan.leaving {
        inert(slid)
    } else {
        slid.into_any_element()
    })
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext, TestAppContext};

    use super::*;

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn hovering_a_dock_row_in_the_inspector_lights_up_its_live_rail(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let panel = DockPanel {
                id: "p.chat".into(),
                title: "Chat".into(),
                owner: "plugin:p".into(),
                view: cx.new(|_| Blank).into(),
                starts_hidden: false,
                own_header: false,
                edge_handle: false,
            };
            let handle = chrome_slots::register_dock_panel(DockEdge::Right, panel, cx);
            let row = chrome_slots::dock_panels(cx)[0].id;
            assert_eq!(
                row,
                handle.id(),
                "the Inspector row carries the dock handle"
            );
            let plans = plan(&Docks::default(), false);
            let rail = plans
                .iter()
                .find(|rail| rail.edge == DockEdge::Right)
                .expect("the right rail is planned");
            assert_eq!(rail.handles, vec![row]);
            assert_eq!(rail.lit(chrome_slots::highlighted()), None);
            assert!(chrome_slots::set_highlight(Some(row), cx));
            assert_eq!(rail.lit(chrome_slots::highlighted()), Some(row));
            assert_eq!(rail.lit(Some(row + 1)), None, "other rows leave it alone");
            assert!(chrome_slots::set_highlight(None, cx));
            assert!(handle.dispose(cx));
        });
    }
}
