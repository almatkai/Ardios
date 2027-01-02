use super::*;

const HEADED: &str = r#"
import { Icon, NativeSlot, TextInput } from "ardia/widgets";
export default function Headed(_props: any, cx: any) {
  const [side, setSide] = cx.useState(14);
  return (
    <div class="flex flex-col size-full">
      <div class="flex flex-row items-center px-2 py-2 shrink-0">
        <div class="flex flex-row items-center gap-1 flex-1 min-w-0">
          <div class="flex-1 min-w-0 truncate">{"A chat with a title that never fits ".repeat(8)}</div>
          <div class="flex items-center justify-center size-7 shrink-0" onClick={() => setSide((side: number) => side + 2)}>
            <Icon name="plus" size={side} />
          </div>
        </div>
        <NativeSlot name="dock.controls" class="w-auto h-auto shrink-0" />
      </div>
      <TextInput value="" onChange={(text: string) => setSide(20 + text.length)} />
    </div>
  );
}
"#;

struct Headed {
    runtime: ShellRuntime,
    shell: Entity<ShellView>,
    handle: chrome_slots::SlotHandle,
}

impl Headed {
    fn open(opened: &Opened, cx: &mut TestAppContext) -> Headed {
        let source = MemorySource::new();
        source.insert("headed.tsx", HEADED);
        let runtime =
            ShellRuntime::spawn(RuntimeConfig::memory(source).widgets(Arc::new(ardia_widgets())))
                .expect("the shell runtime starts");
        let spec = MountSpec::new("headed.tsx");
        let shell = cx.update(|cx| cx.new(|cx| ShellView::manual(runtime.clone(), spec, cx)));
        let handle = register(cx, "headed", shell.clone().into(), true);
        let headed = Headed {
            runtime,
            shell,
            handle,
        };
        headed.flush_until(opened, cx, |opened, cx| {
            opened.bounds(cx, "shell-icon").is_some()
        });
        headed
    }

    fn flush_until(
        &self,
        opened: &Opened,
        cx: &mut TestAppContext,
        done: impl Fn(&Opened, &mut TestAppContext) -> bool,
    ) {
        let deadline = Instant::now() + SHELL_TIMEOUT;
        loop {
            cx.update(|cx| {
                self.shell
                    .update(cx, |view, cx| view.flush(SHELL_TIMEOUT, cx))
            });
            opened.settle(cx);
            if done(opened, cx) {
                return;
            }
            let failure = cx.read(|cx| {
                self.shell
                    .read(cx)
                    .failure()
                    .map(|f| f.error.message.clone())
            });
            assert_eq!(failure, None);
            assert!(Instant::now() < deadline, "the panel never got there");
        }
    }

    fn close(self, cx: &mut TestAppContext) {
        cx.update(|cx| assert!(self.handle.dispose(cx)));
        assert!(self.runtime.shutdown(SHELL_TIMEOUT));
    }
}

fn register(
    cx: &mut TestAppContext,
    name: &'static str,
    view: gpui::AnyView,
    own_header: bool,
) -> chrome_slots::SlotHandle {
    cx.update(|cx| {
        chrome_slots::register_dock_panel(
            DockEdge::Right,
            DockPanel {
                id: name.into(),
                title: name.into(),
                owner: "dock-test".into(),
                view,
                starts_hidden: false,
                own_header,
                edge_handle: false,
            },
            cx,
        )
    })
}

fn one_row(opened: &Opened, cx: &mut TestAppContext, first: &str) {
    let icon = opened.drawn(cx, "shell-icon").center();
    let first = opened.drawn(cx, first);
    let close = opened.drawn(cx, "dock-close-headed");
    assert_eq!(first.size, close.size);
    assert_eq!(first.center().y, close.center().y);
    assert!((icon.y - close.center().y).abs() <= px(0.5));
    let steps = (
        first.center().x - icon.x,
        close.center().x - first.center().x,
    );
    assert!((steps.0 - steps.1).abs() <= px(0.5), "{steps:?}");
}

fn drag(opened: &Opened, cx: &mut TestAppContext, from: gpui::Point<Pixels>) -> bool {
    let mut visual = opened.visual(cx);
    visual.simulate_mouse_down(from, gpui::MouseButton::Left, Modifiers::none());
    let kept = visual.update(|window, _| window.default_prevented());
    for by in [10.0, 70.0] {
        visual.simulate_mouse_move(
            point(from.x - px(by), from.y + px(by / 2.0)),
            Some(gpui::MouseButton::Left),
            Modifiers::none(),
        );
    }
    visual.simulate_mouse_up(
        point(from.x - px(70.0), from.y + px(35.0)),
        gpui::MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();
    opened.settle(cx);
    kept
}

#[gpui::test]
fn a_panel_with_its_own_header_holds_the_docks_buttons_until_a_second_panel_brings_tabs(
    cx: &mut TestAppContext,
) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |_| {});
    let headed = Headed::open(&opened, cx);
    let rail = opened.drawn(cx, "dock-rail-right");
    assert!(opened.bounds(cx, "dock-title-headed").is_none());
    assert!(opened.bounds(cx, "dock-tab-right-headed").is_none());
    one_row(&opened, cx, "dock-float-out-headed");
    let close = opened.drawn(cx, "dock-close-headed");
    let alone = opened.drawn(cx, "shell-icon");
    assert!(rail.contains(&close.center()) && close.bottom() - rail.top() < px(44.));

    let (_, notes) = panel(cx, DockEdge::Right, "notes");
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-tab-right-notes").is_some());
    let icon = opened.drawn(cx, "shell-icon");
    let close = opened.drawn(cx, "dock-close-headed");
    assert!(close.bottom() < icon.top(), "{close:?} {icon:?}");
    assert!(
        rail.right() - icon.right() < px(24.),
        "no hole is left where the buttons were: {rail:?} {icon:?}"
    );
    cx.update(|cx| assert!(notes.dispose(cx)));
    opened.settle(cx);
    assert_eq!(opened.drawn(cx, "shell-icon"), alone);
    headed.close(cx);
}

#[gpui::test]
fn a_floating_panel_moves_by_its_own_header_and_not_by_the_buttons_in_it(cx: &mut TestAppContext) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |host| host.enable_page_slots());
    let headed = Headed::open(&opened, cx);
    click(&opened, cx, "dock-float-out-headed");
    opened.settle(cx);
    one_row(&opened, cx, "dock-dock-headed");
    let start = opened.drawn(cx, "dock-float-headed");

    let icon = opened.drawn(cx, "shell-icon");
    for held in [
        icon.center(),
        opened.drawn(cx, "dock-dock-headed").center(),
        opened.drawn(cx, "dock-close-headed").center(),
    ] {
        drag(&opened, cx, held);
        assert_eq!(opened.drawn(cx, "dock-float-headed"), start, "{held:?}");
    }
    let mut visual = opened.visual(cx);
    visual.simulate_click(icon.center(), Modifiers::none());
    headed.flush_until(&opened, cx, |opened, cx| {
        opened.drawn(cx, "shell-icon").size.width > icon.size.width
    });

    let title = point(start.left() + px(40.), start.top() + px(20.));
    assert!(
        drag(&opened, cx, title),
        "taking hold of the header leaves the keyboard where it was"
    );
    let moved = opened.drawn(cx, "dock-float-headed");
    assert!(
        moved.left() < start.left() && moved.top() > start.top() && moved.size == start.size,
        "{start:?} {moved:?}"
    );
    let field = opened.drawn(cx, "shell-text-input").center();
    drag(&opened, cx, field);
    assert_eq!(opened.drawn(cx, "dock-float-headed"), moved);

    opened.visual(cx).simulate_click(field, Modifiers::none());
    let title = point(moved.left() + px(40.), moved.top() + px(20.));
    drag(&opened, cx, title);
    assert_ne!(opened.drawn(cx, "dock-float-headed"), moved);
    opened.visual(cx).simulate_input("typed");
    headed.flush_until(&opened, cx, |opened, cx| {
        opened.drawn(cx, "shell-icon").size.width >= px(21.)
    });

    click(&opened, cx, "dock-dock-headed");
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-float-headed").is_none());
    one_row(&opened, cx, "dock-float-out-headed");
    headed.close(cx);
}

#[gpui::test]
fn a_panel_that_leaves_out_the_docks_buttons_still_gets_them(cx: &mut TestAppContext) {
    let _clock = crate::common::SteppedClock::start();
    let opened = Opened::open(cx, |_| {});
    let view = cx.update(|cx| {
        cx.new(|cx| Panel {
            name: "bare",
            kept: 0,
            focus: cx.focus_handle(),
        })
    });
    let handle = register(cx, "bare", view.into(), true);
    opened.settle(cx);
    let rail = opened.drawn(cx, "dock-rail-right");
    let body = opened.drawn(cx, "panel:bare");
    assert!(body.top() - rail.top() <= px(1.), "{rail:?} {body:?}");
    let close = opened.drawn(cx, "dock-close-bare");
    assert!(rail.right() - close.right() < px(12.) && close.top() - rail.top() < px(12.));
    click(&opened, cx, "dock-close-bare");
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-rail-right").is_none());
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn a_lone_panel_is_named_in_plain_text_and_a_second_one_brings_the_tabs(cx: &mut TestAppContext) {
    let opened = Opened::open(cx, |_| {});
    let (_, chat) = panel(cx, DockEdge::Right, "chat");
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-title-chat").is_some());
    assert!(opened.bounds(cx, "dock-tab-right-chat").is_none());
    let (_, notes) = panel(cx, DockEdge::Right, "notes");
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-title-chat").is_none());
    assert!(opened.bounds(cx, "dock-tab-right-chat").is_some());
    assert!(opened.bounds(cx, "dock-tab-right-notes").is_some());
    cx.update(|cx| {
        assert!(chat.dispose(cx));
        assert!(notes.dispose(cx));
    });
}
