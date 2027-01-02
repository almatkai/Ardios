use ardios_state::BrowserState;
use ardios_state::commands::{Command, Scope};
use ardios_state::shortcuts::Platform;
use ardios_state::windows::BrowserWindow;
use ardios_theme::layout::sidebar;
use gpui::{
    AnyElement, DispatchPhase, IntoElement, MouseButton, MouseExitEvent, MouseMoveEvent,
    ParentElement, SharedString, Styled, canvas, div, prelude::*,
};
use std::cell::Cell;
use std::rc::Rc;

use crate::keybindings::hint;
use crate::msg::{MenuTarget, Msg};
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::popovers::menu_items::browser_layout_items;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::IconButton;
use crate::primitives::icons::Icon;
use crate::scale::px;
use crate::window::chrome::Chrome;

pub const ROW_HEIGHT: f32 = 30.0;
pub const REVEAL_BAND: f32 = 12.0;
pub const HOLD_SLACK: f32 = 8.0;
pub const MIN_TITLE_PAD: f32 = 3.0;
pub const MAX_TITLE_PAD: f32 = 7.0;
const ITEM_HEIGHT: f32 = 24.0;
const GEAR_GLYPH: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarMenu {
    File,
    Edit,
    View,
    Tabs,
    Help,
}

impl BarMenu {
    pub const ALL: [BarMenu; 5] = [
        BarMenu::File,
        BarMenu::Edit,
        BarMenu::View,
        BarMenu::Tabs,
        BarMenu::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            BarMenu::File => "File",
            BarMenu::Edit => "Edit",
            BarMenu::View => "View",
            BarMenu::Tabs => "Tabs",
            BarMenu::Help => "Help",
        }
    }

    pub fn selector(self) -> &'static str {
        match self {
            BarMenu::File => "menu-bar-file",
            BarMenu::Edit => "menu-bar-edit",
            BarMenu::View => "menu-bar-view",
            BarMenu::Tabs => "menu-bar-tabs",
            BarMenu::Help => "menu-bar-help",
        }
    }
}

pub fn offered_on(platform: Platform) -> bool {
    platform == Platform::Windows
}

fn item(state: &BrowserState, window: &BrowserWindow, command: Command) -> MenuEntry {
    let id = command.id();
    let has_page = state.active_tab(window.id.as_str()).is_some();
    MenuItem::new(id, command.title(None))
        .enabled(has_page || command.spec().scope != Scope::Page)
        .shortcut(hint(state, id))
        .msg(Msg::command(id))
        .entry()
}

pub fn entries(state: &BrowserState, window: &BrowserWindow, menu: BarMenu) -> Vec<MenuEntry> {
    use Command::*;
    let group = |commands: &[Command]| -> Vec<MenuEntry> {
        commands
            .iter()
            .map(|command| item(state, window, *command))
            .collect()
    };
    sections(match menu {
        BarMenu::File => vec![
            group(&[NewTab, NewWindow, NewIncognitoWindow]),
            group(&[OpenFile, ReopenClosedTab]),
            group(&[SavePage, Print]),
            group(&[CloseTab, CloseWindow]),
            group(&[OpenSettings]),
            group(&[Quit]),
        ],
        BarMenu::Edit => vec![
            group(&[CopyUrl, CopyUrlAsMarkdown]),
            group(&[FindInPage, FindAndReplace]),
        ],
        BarMenu::View => vec![
            group(&[Reload, ForceReload]),
            group(&[ZoomIn, ZoomOut, ZoomReset]),
            vec![MenuEntry::submenu(
                "browserLayout",
                "Browser Layout",
                None,
                browser_layout_items(state, window),
            )],
            group(&[ShowHistory, Downloads, ManageBookmarks, ManageExtensions]),
            group(&[DevTools, ViewSource]),
        ],
        BarMenu::Tabs => vec![
            group(&[NextTab, PreviousTab, SearchTabs]),
            group(&[TogglePin, DuplicateTab, RenameTab, ToggleMute]),
            group(&[BookmarkPage, CleanUpTabs]),
        ],
        BarMenu::Help => vec![group(&[KeyboardShortcuts, ReleaseNotes, ReportProblem])],
    })
}

pub fn title_pad(sidebar_width: f32, titles_width: f32) -> Option<f32> {
    let room = sidebar_width - 2.0 * sidebar::INSET - ITEM_HEIGHT - titles_width;
    let pad = room / (2.0 * BarMenu::ALL.len() as f32);
    (pad >= MIN_TITLE_PAD).then(|| pad.min(MAX_TITLE_PAD))
}

pub fn titles_width(window: &gpui::Window) -> f32 {
    BarMenu::ALL
        .iter()
        .map(|menu| {
            let text = SharedString::from(crate::i18n::t(menu.title()));
            let run = gpui::TextRun {
                len: text.len(),
                font: gpui::font(crate::look::ui_font()),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(
                text,
                px(crate::primitives::tokens::type_size::small()),
                &[run],
                None,
            );
            crate::scale::points(shaped.width)
        })
        .sum()
}

pub fn holds_pointer(open: bool, point: [f32; 2], header: [f32; 4]) -> bool {
    let [x, y] = point;
    let [left, top, right, bottom] = header;
    let reach = if open {
        bottom + HOLD_SLACK
    } else {
        top + REVEAL_BAND
    };
    x >= left && x < right && y >= 0.0 && y < reach
}

pub fn watch(c: &Chrome) -> Option<AnyElement> {
    if !offered_on(crate::window::caption_buttons::platform()) {
        return None;
    }
    let emit = c.emit.clone();
    let reported = c.ui.menu_bar_hover;
    let open = c.layout.menu_row > 0.0;
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let header = [
                    crate::scale::points(bounds.left()),
                    crate::scale::points(bounds.top()),
                    crate::scale::points(bounds.right()),
                    crate::scale::points(bounds.bottom()),
                ];
                let last = Rc::new(Cell::new(reported));
                let (moved, moved_emit) = (Rc::clone(&last), emit.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.pressed_button.is_some() {
                        return;
                    }
                    let (x, y) = crate::scale::logical_point(event.position);
                    let over = holds_pointer(open, [x, y], header);
                    if moved.replace(over) != over {
                        moved_emit.send(Msg::MenuBarHover(over), window, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && last.replace(false) {
                        emit.send(Msg::MenuBarHover(false), window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .into_any_element(),
    )
}

fn title(c: &Chrome, menu: BarMenu, pad: f32) -> AnyElement {
    let p = *c.p;
    let shown = match &c.ui.menu {
        Some((MenuTarget::Bar(shown), _)) => Some(*shown),
        _ => None,
    };
    let open = shown == Some(menu);
    let slides = shown.is_some() && !open;
    let anchor = Rc::new(Cell::new(gpui::Point::default()));
    let (measured, slide) = (Rc::clone(&anchor), c.emit.clone());
    let click = c.emit.clone();
    div()
        .id(menu.selector())
        .debug_selector(move || menu.selector().into())
        .a11y(Role::Button, crate::i18n::t(menu.title()))
        .relative()
        .flex_none()
        .h(px(ITEM_HEIGHT))
        .px(px(pad))
        .rounded(px(ardios_theme::tokens::radius::toolbar()))
        .flex()
        .items_center()
        .text_size(px(crate::primitives::tokens::type_size::small()))
        .text_color(p.text)
        .when(open, |this| this.bg(p.toolbar_pressed))
        .hover(move |style| style.bg(p.toolbar_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            click.send(
                Msg::Menu(Some((MenuTarget::Bar(menu), anchor.get()))),
                window,
                cx,
            )
        })
        .child(SharedString::from(crate::i18n::t(menu.title())))
        .child(
            canvas(
                move |bounds, _, _| measured.set(bounds.bottom_left()),
                move |bounds, _, window, _| {
                    if !slides {
                        return;
                    }
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && bounds.contains(&event.position) {
                            slide.send(
                                Msg::Menu(Some((MenuTarget::Bar(menu), bounds.bottom_left()))),
                                window,
                                cx,
                            );
                        }
                    });
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

fn menu_button(c: &Chrome) -> AnyElement {
    div()
        .debug_selector(|| "menu-bar-menu".into())
        .flex_none()
        .child(crate::sidebar::app_menu::button(
            c.emit,
            c.p,
            Icon::LineThree,
            ITEM_HEIGHT,
            ardios_theme::tokens::radius::toolbar(),
            GEAR_GLYPH,
            gpui::Point::default,
        ))
        .into_any_element()
}

pub fn row(c: &Chrome) -> Option<AnyElement> {
    let height = c.layout.menu_row;
    if height <= 0.0 {
        return None;
    }
    let pad = c.ui.menu_bar_title_pad;
    let settings = div()
        .debug_selector(|| "menu-bar-settings".into())
        .flex_none()
        .child(
            IconButton::new("menu-bar-settings", Icon::Gear, c.p)
                .square(ITEM_HEIGHT, ardios_theme::tokens::radius::toolbar())
                .glyph(GEAR_GLYPH)
                .tooltip(
                    crate::content::find_bar::with_shortcut(
                        "Settings",
                        hint(c.state, Command::OpenSettings.id()),
                    ),
                    c.p,
                )
                .on_click(c.emit.click(Msg::command(Command::OpenSettings.id()))),
        );
    let items = div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(ROW_HEIGHT))
        .px(px(sidebar::INSET))
        .flex()
        .items_center()
        .when_some(pad, |this, pad| {
            this.children(BarMenu::ALL.map(|menu| title(c, menu, pad)))
        })
        .when(pad.is_none(), |this| this.child(menu_button(c)))
        .child(div().flex_1())
        .child(settings);
    Some(
        div()
            .id("menu-bar")
            .debug_selector(|| "menu-bar".into())
            .absolute()
            .left_0()
            .right_0()
            .top(px(c.layout.header - height))
            .h(px(height))
            .overflow_hidden()
            .opacity((height / ROW_HEIGHT).clamp(0.0, 1.0))
            .child(items)
            .into_any_element(),
    )
}
