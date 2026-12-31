use std::cell::Cell;

use gpui::{InteractiveElement, MouseButton};

thread_local! {
    static CLAIMED: Cell<bool> = const { Cell::new(false) };
}

pub fn forget() {
    CLAIMED.set(false);
}

pub fn claimed() -> bool {
    CLAIMED.get()
}

pub fn claims<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, _, _| CLAIMED.set(true))
}
