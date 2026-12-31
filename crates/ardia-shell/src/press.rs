use std::cell::Cell;

use gpui::{InteractiveElement, MouseButton};

thread_local! {
    static CLAIMED: Cell<bool> = const { Cell::new(false) };
    static ON_HANDLE: Cell<bool> = const { Cell::new(false) };
}

pub fn forget() {
    CLAIMED.set(false);
    ON_HANDLE.set(false);
}

pub fn lands_on_handle() {
    ON_HANDLE.set(true);
}

pub fn moves_panel() -> bool {
    ON_HANDLE.get() && !CLAIMED.get()
}

pub fn claimed() -> bool {
    CLAIMED.get()
}

pub fn claims<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, _, _| CLAIMED.set(true))
}
