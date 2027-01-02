use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Image, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*,
};

use super::{
    COMPUTER, SYNC_CODE_QUIET, SYNC_CODE_SIZE, SyncSheet, ask, button, cmd, command, info_of,
    keyed_row, open, row, sheet_title,
};
use crate::host::Confirmation;
use crate::primitives::controls::{ButtonKind, Notice, NoticeTone};
use crate::primitives::sheets::{Dialog, dialog_actions};
use crate::primitives::tokens::typography::TextRole;
use crate::primitives::tokens::{SheetSize, line_height, radius, space, type_size};
use crate::scale::px;
use crate::settings::SettingsWindowView;
use crate::sync_api::{LinkAction, LinkView, SyncAction, SyncAnswer, SyncState};

const LOOK_EVERY: Duration = Duration::from_secs(1);
const CODE_TEXT: f32 = 34.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkStep {
    #[default]
    Waiting,
    Starting,
    Approving,
    Added,
}

#[derive(Clone, Debug, Default)]
pub struct LinkSheet {
    pub qr: Option<Arc<Image>>,
    pub step: LinkStep,
    pub copied: bool,
    pub first_setup: bool,
    pub problem: Option<String>,
}

fn act(
    view: &mut SettingsWindowView,
    action: LinkAction,
    cx: &mut Context<SettingsWindowView>,
    then: impl FnOnce(&mut LinkSheet, &SyncAnswer) + 'static,
) {
    ask(
        view,
        SyncAction::Link(action),
        cx,
        move |view, answer, _| {
            if let SyncAnswer::Link(seen) = &answer {
                view.sync.link = seen.clone();
            }
            if let Some(SyncSheet::Link(sheet)) = view.sync.sheet.as_mut() {
                then(sheet, &answer);
            }
        },
    );
}

pub fn look(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    act(view, LinkAction::Look, cx, |_, _| {});
}

fn invite(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    let first_setup = match view.sync.sheet.as_mut() {
        Some(SyncSheet::Link(sheet)) => {
            *sheet = LinkSheet {
                step: LinkStep::Starting,
                first_setup: sheet.first_setup,
                ..LinkSheet::default()
            };
            sheet.first_setup
        }
        _ => return,
    };
    act(view, LinkAction::Invite, cx, move |sheet, answer| {
        sheet.step = LinkStep::Waiting;
        sheet.first_setup = first_setup;
        match answer {
            SyncAnswer::Image(Some(image)) => sheet.qr = Some(image.clone()),
            SyncAnswer::Failed(problem) => sheet.problem = Some(problem.clone()),
            _ => sheet.problem = Some("Ardia couldn’t make a code. Try again.".to_owned()),
        }
    });
}

fn follow(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    view.sync.link_watch = Some(cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(LOOK_EVERY).await;
            let open = this.update(cx, |view, cx| {
                let open = matches!(view.sync.sheet, Some(SyncSheet::Link(_)));
                if open {
                    look(view, cx);
                }
                open
            });
            if !open.unwrap_or(false) {
                break;
            }
        }
    }));
}

pub fn run(
    view: &mut SettingsWindowView,
    id: &str,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) {
    match id {
        "open" => {
            let sheet = LinkSheet {
                first_setup: !view.sync_status.enabled,
                ..LinkSheet::default()
            };
            view.sync.failure = None;
            open(view, SyncSheet::Link(sheet), window, cx);
            invite(view, cx);
            follow(view, cx);
        }
        "again" => invite(view, cx),
        "copy" => act(view, LinkAction::Copy, cx, |sheet, answer| {
            sheet.copied = matches!(answer, SyncAnswer::Flag(true));
        }),
        "approve" => {
            let Some(asking) = view.sync.link.asking.clone() else {
                return;
            };
            match view.sync.sheet.as_mut() {
                Some(SyncSheet::Link(sheet)) if sheet.step == LinkStep::Waiting => {
                    sheet.step = LinkStep::Approving;
                }
                _ => return,
            }
            act(
                view,
                LinkAction::Approve(asking.code),
                cx,
                |sheet, answer| {
                    sheet.step = LinkStep::Waiting;
                    match answer {
                        SyncAnswer::Flag(true) => {
                            sheet.step = LinkStep::Added;
                            sheet.problem = None;
                        }
                        SyncAnswer::Link(_) => {}
                        _ => {
                            sheet.qr = None;
                            sheet.problem =
                                Some("That device stopped waiting. Make a new code.".to_owned());
                        }
                    }
                },
            );
        }
        "decline" => act(view, LinkAction::Decline, cx, |sheet, _| {
            sheet.qr = None;
            sheet.problem = Some("Turned down. That device can’t sync.".to_owned());
        }),
        "off" => confirm(view, turn_off_question(), LinkAction::TurnOff, window, cx),
        other => {
            let device = other
                .strip_prefix("remove:")
                .and_then(|id| view.sync.link.devices.iter().find(|d| d.id == id))
                .cloned();
            if let Some(device) = device {
                confirm(
                    view,
                    remove_question(&device.name),
                    LinkAction::Remove(device.id),
                    window,
                    cx,
                );
            }
        }
    }
}

fn confirm(
    view: &mut SettingsWindowView,
    question: Confirmation,
    action: LinkAction,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) {
    let answer = view.host.confirm_attached(window, cx, question);
    cx.spawn(async move |this, cx| {
        if answer.await.unwrap_or(false) {
            let _ = this.update(cx, |view, cx| {
                ask(
                    view,
                    SyncAction::Link(action),
                    cx,
                    |view, answer, _| match answer {
                        SyncAnswer::Link(seen) => view.sync.link = seen,
                        SyncAnswer::Failed(problem) => view.sync.failure = Some(problem),
                        _ => {}
                    },
                );
            });
        }
    })
    .detach();
}

pub fn turn_off_question() -> Confirmation {
    Confirmation {
        title: format!("Stop Syncing Through This {}?", super::COMPUTER_TITLE),
        message: "Devices connected this way stop syncing at once and have to be connected again. Everything already on them stays.".to_owned(),
        confirm: "Stop".to_owned(),
        destructive: true,
    }
}

pub fn remove_question(name: &str) -> Confirmation {
    Confirmation {
        title: format!("Disconnect “{name}”?"),
        message: format!(
            "It’s cut off from this {COMPUTER} at once. Everything already on it stays. If you lost it, also stop syncing and set up Sync again to get a new recovery phrase."
        ),
        confirm: "Disconnect".to_owned(),
        destructive: true,
    }
}

pub fn detail(link: &LinkView) -> String {
    if let Some(problem) = &link.problem {
        return problem.clone();
    }
    match (link.on, link.devices.len()) {
        (false, _) => {
            "Sync directly and end-to-end encrypted. No account or cloud drive needed.".to_owned()
        }
        (true, 0) => "On. No devices connected yet.".to_owned(),
        (true, 1) => format!("1 device syncs while this {COMPUTER} is awake."),
        (true, count) => format!("{count} devices sync while this {COMPUTER} is awake."),
    }
}

pub fn rows(view: &SettingsWindowView) -> Vec<AnyElement> {
    let p = view.look.p;
    let link = &view.sync.link;
    let status = &view.sync_status;
    let online = info_of(status, &view.sync)
        .is_some_and(|info| crate::sync_api::is_online_location(&info.path));
    if online && !link.on {
        return Vec::new();
    }
    let blocked = status.enabled
        && (matches!(status.engine.state, SyncState::Locked | SyncState::Offline)
            || status.engine.reseeding
            || status.engine.data_missing);
    let mut buttons = Vec::new();
    if link.on {
        buttons.push(button(
            view,
            "sync-link-off",
            "Turn Off…",
            ButtonKind::Plain,
            false,
            cmd("link:off"),
        ));
    }
    buttons.push(button(
        view,
        "sync-link-open",
        "Connect a Device…",
        ButtonKind::Plain,
        blocked || view.sync.turning_on,
        cmd("link:open"),
    ));
    let mut rows = vec![row(
        &p,
        None,
        Some(format!("Through this {COMPUTER}")),
        Some(detail(link)),
        buttons,
    )];
    rows.extend(link.devices.iter().map(|device| {
        keyed_row(
            format!("sync-link-row:{}", device.id).into(),
            &p,
            None,
            Some(device.name.clone()),
            Some(format!("Connected through this {COMPUTER}")),
            vec![button(
                view,
                format!("sync-link-remove:{}", device.id),
                "Disconnect…",
                ButtonKind::Plain,
                false,
                cmd(&format!("link:remove:{}", device.id)),
            )],
        )
    }));
    rows
}

pub fn spaced(code: &str) -> String {
    let (left, right) = code.split_at_checked(code.len() / 2).unwrap_or((code, ""));
    format!("{left} {right}")
}

pub fn time_left(seconds: u64) -> String {
    format!("Works once, for {}:{:02}.", seconds / 60, seconds % 60)
}

fn note(view: &SettingsWindowView, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(type_size::small()))
        .line_height(px(line_height::body()))
        .text_color(view.look.p.text_secondary)
        .child(text.into())
}

fn code_box(view: &SettingsWindowView, sheet: &LinkSheet, usable: bool) -> AnyElement {
    let p = view.look.p;
    let shown = sheet.qr.clone().filter(|_| usable);
    div()
        .debug_selector(|| "sync-link-code".into())
        .flex_none()
        .size(px(SYNC_CODE_SIZE + SYNC_CODE_QUIET * 2.))
        .rounded(px(radius::control()))
        .border_1()
        .border_color(p.group_border)
        .bg(if shown.is_some() {
            crate::primitives::theme_bridge::hsla(ardios_theme::RgbaColor::WHITE)
        } else {
            p.group_fill
        })
        .flex()
        .items_center()
        .justify_center()
        .child(match shown {
            Some(image) => gpui::img(image).size(px(SYNC_CODE_SIZE)).into_any_element(),
            None => button(
                view,
                "sync-link-again",
                if sheet.step == LinkStep::Starting {
                    "Getting Ready…"
                } else {
                    "New Code"
                },
                ButtonKind::Plain,
                sheet.step == LinkStep::Starting,
                cmd("link:again"),
            ),
        })
        .into_any_element()
}

pub fn sheet(view: &SettingsWindowView, sheet: &LinkSheet) -> AnyElement {
    let p = view.look.p;
    let link = &view.sync.link;
    let problem = sheet.problem.clone().map(|problem| {
        div().mt(px(space::M)).child(Notice::new(
            "sync-link-problem",
            NoticeTone::Info,
            problem,
            &p,
        ))
    });
    let dialog = Dialog::sheet("sync-link-sheet", SheetSize::L, &p)
        .on_dismiss(view.emit.dismiss(command("close")));
    if sheet.step == LinkStep::Added {
        return dialog
            .child(sheet_title(
                "Connected",
                Some(
                    format!(
                        "It syncs by itself whenever this {COMPUTER} is on and awake, at home or away."
                    )
                    .into(),
                ),
                None,
                &p,
            ))
            .child(dialog_actions(
                None,
                None,
                [button(
                    view,
                    "sync-link-done",
                    "Done",
                    ButtonKind::Primary,
                    false,
                    cmd("close"),
                )],
                &p,
            ))
            .into_any_element();
    }
    if let Some(asking) = &link.asking {
        return dialog
            .child(sheet_title(
                "Do These Numbers Match?",
                Some(
                    format!(
                        "“{}” wants to sync. Approve only if it’s in your hands and shows this same number.",
                        asking.name
                    )
                    .into(),
                ),
                None,
                &p,
            ))
            .child(
                div()
                    .debug_selector(|| "sync-link-digits".into())
                    .my(px(space::XL))
                    .flex()
                    .justify_center()
                    .font_family(crate::look::mono_font())
                    .text_size(px(CODE_TEXT))
                    .text_color(p.text)
                    .child(SharedString::from(spaced(&asking.code))),
            )
            .child(note(
                view,
                "It gets your recovery phrase over the encrypted connection, so it can read everything you sync.",
            ))
            .children(problem)
            .child(dialog_actions(
                None,
                None,
                [
                    button(
                        view,
                        "sync-link-decline",
                        "Don’t Match",
                        ButtonKind::Plain,
                        sheet.step == LinkStep::Approving,
                        cmd("link:decline"),
                    ),
                button(
                    view,
                    "sync-link-approve",
                    if sheet.step == LinkStep::Approving {
                        "Approving…"
                    } else {
                        "Approve"
                    },
                    ButtonKind::Primary,
                    sheet.step == LinkStep::Approving,
                    cmd("link:approve"),
                )],
                &p,
            ))
            .into_any_element();
    }
    let usable = sheet.qr.is_some() && link.seconds_left.is_some();
    let steps = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(space::M))
        .child(note(
            view,
            "On your phone, open Ardia › Settings › Sync and scan this code. On another computer, click Copy Code, then paste it there in Settings › General › Sync, next to Your own server.",
        ))
        .children(
            link.seconds_left
                .filter(|_| usable)
                .map(|left| TextRole::Caption.apply(div()).child(time_left(left))),
        )
        .child(note(
            view,
            "Away from home, devices find each other through public relays. A relay sees only sealed traffic and internet addresses, never your data.",
        ))
        .children(problem);
    dialog
        .child(sheet_title(
            "Connect a Device",
            Some(format!("It syncs straight with this {COMPUTER}, end-to-end encrypted.").into()),
            None,
            &p,
        ))
        .child(
            div()
                .mt(px(space::XL))
                .flex()
                .items_center()
                .gap(px(space::XL))
                .child(code_box(view, sheet, usable))
                .child(steps),
        )
        .child(dialog_actions(
            Some(button(
                view,
                "sync-link-copy",
                if sheet.copied { "Copied" } else { "Copy Code" },
                ButtonKind::Plain,
                !usable,
                cmd("link:copy"),
            )),
            None,
            [button(
                view,
                "sync-link-cancel",
                "Cancel",
                ButtonKind::Plain,
                false,
                cmd("close"),
            )],
            &p,
        ))
        .into_any_element()
}

pub fn closed(
    view: &mut SettingsWindowView,
    sheet: &LinkSheet,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) {
    view.sync.link_watch = None;
    act(view, LinkAction::Withdraw, cx, |_, _| {});
    view.sync.seen = None;
    super::refresh(view, cx);
    if sheet.first_setup && (sheet.step == LinkStep::Added || sheet.qr.is_some()) {
        open(view, SyncSheet::recovery_kit(), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_api::LinkDevice;

    #[test]
    fn the_row_says_what_is_connected() {
        let mut link = LinkView::default();
        assert!(detail(&link).contains("end-to-end encrypted"));
        link.on = true;
        assert_eq!(detail(&link), "On. No devices connected yet.");
        let device = |id: &str| LinkDevice {
            id: id.into(),
            name: "Phone".into(),
        };
        link.devices = vec![device("a")];
        assert!(detail(&link).starts_with("1 device syncs while"));
        link.devices.push(device("b"));
        assert!(detail(&link).starts_with("2 devices sync while"));
        link.problem = Some("No network.".into());
        assert_eq!(detail(&link), "No network.");
    }

    #[test]
    fn the_number_and_the_clock_are_easy_to_compare() {
        assert_eq!(spaced("123456"), "123 456");
        assert_eq!(spaced(""), " ");
        assert_eq!(time_left(120), "Works once, for 2:00.");
        assert_eq!(time_left(9), "Works once, for 0:09.");
    }
}
