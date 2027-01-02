use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*,
};

use super::link::spaced;
use super::{SyncSheet, ask, button, cmd, command, open, refresh, row as sync_row, sheet_title};
use crate::primitives::controls::{ButtonKind, Notice, NoticeTone};
use crate::primitives::sheets::{Dialog, dialog_actions};
use crate::primitives::text_input::{InputEvent, TextInput, multiline_text_field};
use crate::primitives::tokens::{SheetSize, space};
use crate::scale::px;
use crate::settings::SettingsWindowView;
use crate::sync_api::{PhraseText, SyncAction, SyncAnswer, phrase_problem_text};

const DIGITS_TEXT: f32 = 34.;

#[derive(Clone, Debug, Default)]
pub struct JoinSheet {
    pub busy: bool,
    pub digits: Option<String>,
    pub problem: Option<String>,
}

pub fn open_button(view: &SettingsWindowView, title: &'static str) -> AnyElement {
    button(
        view,
        "sync-join-open",
        title,
        ButtonKind::Plain,
        view.sync.turning_on,
        cmd("join:open"),
    )
}

pub fn row(view: &SettingsWindowView) -> AnyElement {
    sync_row(
        &view.look.p,
        None,
        Some("Your own server".into()),
        Some("Connect to your sync server, or to another computer that shares its sync.".into()),
        vec![open_button(view, "Connect…")],
    )
}

fn input(
    view: &mut SettingsWindowView,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) -> Entity<TextInput> {
    if let Some(input) = view.sync.join_input.clone() {
        return input;
    }
    let style = crate::primitives::text_input::text_field_style(&view.look);
    let input = cx.new(|cx| TextInput::new("Paste the code", cx).multiline());
    input.update(cx, |input, cx| input.set_style(style, cx));
    view.sync.join_watch = Some(cx.subscribe_in(
        &input,
        window,
        |view, _, event: &InputEvent, window, cx| match event {
            InputEvent::Changed { .. } => {
                if let Some(SyncSheet::Join(sheet)) = view.sync.sheet.as_mut() {
                    sheet.problem = None;
                }
                cx.notify();
            }
            InputEvent::Cancel => view.dismiss_top(window, cx),
            _ => {}
        },
    ));
    view.sync.join_input = Some(input.clone());
    input
}

fn clear(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    if let Some(input) = view.sync.join_input.clone() {
        input.update(cx, |input, cx| input.set_text("", false, cx));
    }
}

fn typed(view: &SettingsWindowView, cx: &gpui::App) -> String {
    view.sync
        .join_input
        .as_ref()
        .map(|input| input.read(cx).text().trim().to_owned())
        .unwrap_or_default()
}

pub fn run(
    view: &mut SettingsWindowView,
    id: &str,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) {
    match id {
        "open" => {
            view.sync.failure = None;
            let input = input(view, window, cx);
            clear(view, cx);
            open(view, SyncSheet::Join(JoinSheet::default()), window, cx);
            cx.defer_in(window, move |_, window, cx| {
                crate::primitives::text_input::focus_input(&input, window, cx)
            });
        }
        "connect" => connect(view, cx),
        _ => {}
    }
}

fn connect(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    let code = typed(view, cx);
    match view.sync.sheet.as_mut() {
        Some(SyncSheet::Join(sheet)) if !sheet.busy && !code.is_empty() => {
            sheet.busy = true;
            sheet.problem = None;
        }
        _ => return,
    }
    let generation = view.sync.sheet_generation;
    ask(
        view,
        SyncAction::JoinServer(PhraseText(code)),
        cx,
        move |view, answer, cx| {
            if view.sync.sheet_generation != generation
                || !matches!(view.sync.sheet, Some(SyncSheet::Join(_)))
            {
                ask(view, SyncAction::CancelJoining, cx, |_, _, _| {});
                return;
            }
            let Some(SyncSheet::Join(sheet)) = view.sync.sheet.as_mut() else {
                return;
            };
            match answer {
                SyncAnswer::Digits(digits) => {
                    sheet.digits = Some(digits);
                    finish(view, generation, cx);
                }
                SyncAnswer::Failed(problem) => {
                    sheet.busy = false;
                    sheet.problem = Some(problem);
                }
                _ => sheet.busy = false,
            }
        },
    );
}

fn finish(view: &mut SettingsWindowView, generation: u64, cx: &mut Context<SettingsWindowView>) {
    ask(
        view,
        SyncAction::FinishJoining,
        cx,
        move |view, answer, cx| {
            clear(view, cx);
            view.sync.seen = None;
            refresh(view, cx);
            let shown = view.sync.sheet_generation == generation;
            let problem = match answer {
                SyncAnswer::Path(_) => {
                    if shown {
                        view.sync.sheet = None;
                    }
                    return;
                }
                SyncAnswer::Phrase(Ok(())) => {
                    if shown {
                        view.sync.sheet = Some(SyncSheet::Joined);
                    }
                    return;
                }
                SyncAnswer::Phrase(Err(problem)) => {
                    phrase_problem_text(&problem, super::SECRET_STORE)
                }
                SyncAnswer::Failed(problem) => problem,
                _ => "The connection wasn’t finished. Make a new code to try again.".to_owned(),
            };
            if shown && let Some(SyncSheet::Join(sheet)) = view.sync.sheet.as_mut() {
                *sheet = JoinSheet {
                    problem: Some(problem),
                    ..JoinSheet::default()
                };
            }
        },
    );
}

pub fn closed(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    clear(view, cx);
    ask(view, SyncAction::CancelJoining, cx, |_, _, _| {});
}

pub fn sheet(view: &SettingsWindowView, sheet: &JoinSheet, cx: &gpui::App) -> AnyElement {
    let p = view.look.p;
    let dialog = Dialog::sheet("sync-join-sheet", SheetSize::M, &p)
        .on_dismiss(view.emit.dismiss(command("close")));
    let cancel = button(
        view,
        "sync-join-cancel",
        "Cancel",
        ButtonKind::Plain,
        false,
        cmd("close"),
    );
    if let Some(digits) = &sheet.digits {
        return dialog
            .child(sheet_title(
                "Do These Numbers Match?",
                Some(
                    "Compare this with the number the other side shows, then approve it there."
                        .into(),
                ),
                None,
                &p,
            ))
            .child(
                div()
                    .debug_selector(|| "sync-join-digits".into())
                    .my(px(space::XL))
                    .flex()
                    .justify_center()
                    .font_family(crate::look::mono_font())
                    .text_size(px(DIGITS_TEXT))
                    .text_color(p.text)
                    .child(SharedString::from(spaced(digits))),
            )
            .child(dialog_actions(None, None, [cancel], &p))
            .into_any_element();
    }
    let field = view.sync.join_input.clone().map(|input| {
        div()
            .debug_selector(|| "sync-join-field".into())
            .mt(px(space::L))
            .font_family(crate::look::mono_font())
            .child(multiline_text_field(&input, &p, sheet.problem.is_some()))
    });
    let problem = sheet.problem.clone().map(|problem| {
        div().mt(px(space::M)).child(Notice::new(
            "sync-join-problem",
            NoticeTone::Error,
            problem,
            &p,
        ))
    });
    dialog
        .child(sheet_title(
            "Connect to a Sync Server",
            Some("On your server, run “ardios-sync-server invite”. On another computer, click Connect a Device. Then paste the code here.".into()),
            None,
            &p,
        ))
        .children(field)
        .children(problem)
        .child(dialog_actions(
            None,
            None,
            [
                cancel,
                button(
                    view,
                    "sync-join-connect",
                    if sheet.busy { "Connecting…" } else { "Connect" },
                    ButtonKind::Primary,
                    sheet.busy || typed(view, cx).is_empty(),
                    cmd("join:connect"),
                ),
            ],
            &p,
        ))
        .into_any_element()
}
