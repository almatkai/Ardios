use std::cell::RefCell;
use std::rc::Rc;

use ardios_shell::press;
use gpui::{
    AnyElement, App, Bounds, Element, GlobalElementId, InspectorElementId, LayoutId, MouseButton,
    ParentElement, Pixels, Styled, Window, div, prelude::*,
};

use crate::chrome_slots::{DOCK_CONTROLS, DockPanel, Portal};
use crate::look::Palette;
use crate::primitives::controls::IconButton;
use crate::primitives::tokens::space;
use crate::scale::px;

pub const STRIP: f32 = 44.0;
const BUTTON: f32 = 28.0;
const BUTTON_RADIUS: f32 = 8.0;
const GLYPH: f32 = 14.0;
const GAP: f32 = space::XS;
const INSET: f32 = (STRIP - BUTTON) / 2.0;

pub fn plain(button: IconButton, p: &Palette) -> IconButton {
    button
        .square(BUTTON, BUTTON_RADIUS)
        .glyph(GLYPH)
        .color(p.text_secondary)
        .fills(p.row_hover, p.toolbar_pressed)
}

type Shared = Rc<RefCell<Option<AnyElement>>>;

struct FirstPlaced {
    shared: Shared,
    child: Option<AnyElement>,
}

impl Element for FirstPlaced {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self
            .shared
            .take()
            .unwrap_or_else(|| div().into_any_element());
        let layout = child.request_layout(window, cx);
        self.child = Some(child);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if let Some(child) = self.child.as_mut() {
            child.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = self.child.as_mut() {
            child.paint(window, cx);
        }
    }
}

pub fn body(
    panel: &DockPanel,
    controls: impl IntoIterator<Item = AnyElement>,
    grip: Option<AnyElement>,
) -> AnyElement {
    let controls = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(GAP))
        .pl(px(GAP))
        .children(controls)
        .into_any_element();
    let shared: Shared = Rc::new(RefCell::new(Some(controls)));
    let first_placed = |shared: &Shared| FirstPlaced {
        shared: Rc::clone(shared),
        child: None,
    };
    let view = Portal::new(panel.view.clone().built_with_parent())
        .named(DOCK_CONTROLS, first_placed(&shared));
    div()
        .relative()
        .size_full()
        .capture_any_mouse_down(|_, _, cx| {
            press::forget();
            cx.defer(|_| press::forget());
        })
        .children(grip.map(|grip| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(STRIP))
                .capture_any_mouse_down(|_, _, _| press::lands_on_handle())
                .child(grip)
        }))
        .child(
            div()
                .size_full()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    if press::claimed() {
                        cx.stop_propagation();
                    }
                })
                .child(view),
        )
        .child(
            div()
                .absolute()
                .top(px(INSET))
                .right(px(INSET))
                .child(first_placed(&shared)),
        )
        .into_any_element()
}
