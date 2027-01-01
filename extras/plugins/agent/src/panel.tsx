import type { Child, ViewContext } from "ardia/ui";
import { Icon, Markdown, Modal, NativeSlot, ScrollView } from "ardia/widgets";
import { active, activeChanged } from "ardia/tabs";
import { agent, maker, startRuntime } from "./runtime.ts";
import type { Summary } from "./agent/conversations.ts";
import { FOLLOWING, followNonce, followStamp, followViewport } from "./follow.ts";
import type { Follow, Viewport } from "./follow.ts";
import { siteOf } from "./targets.ts";
import { lacksModel } from "./models.ts";
import { clock } from "./agent/activity.ts";
import { Button, Card, ClickAway, Floating, IconButton, Pulse, when } from "./ui/parts.tsx";
import type { Confirm } from "./ui/parts.tsx";
import { ActivityLine, ConfirmCard, ProblemCard, TurnView } from "./ui/turns.tsx";
import { Composer, Picker, selectedProvider } from "./ui/composer.tsx";
import type { PageTab } from "./ui/composer.tsx";
import { Providers } from "./ui/providers.tsx";
import type { Form } from "./ui/providers.tsx";
import { Made, ResultCard } from "./ui/made.tsx";

type Page = "chat" | "conversations" | "providers" | "made";

const TITLES: Record<Exclude<Page, "chat">, string> = { conversations: "Chats", providers: "Providers", made: "Made Things" };

const MENU: readonly { page: Exclude<Page, "chat">; icon: string }[] = [
  { page: "providers", icon: "slider.horizontal.3" },
  { page: "made", icon: "wand.and.stars" },
];

function Status(props: { beat: boolean }) {
  const view = maker.view;
  if (!view.busy && !view.error && !view.notice) return null;
  return (
    <div class="flex flex-col gap-2 shrink-0">
      {view.busy ? (
        <div class="flex flex-row items-center gap-2 px-2">
          <Pulse on={props.beat}>
            <Icon name="sparkles" size={14} color="accent" />
          </Pulse>
          <div class="flex-1 min-w-0 text-xs truncate">{`${view.busy}${view.startedAt ? ` ${clock(Date.now() - view.startedAt)}` : ""}${view.progress ? ` · ${view.progress}` : ""}`}</div>
          {view.startedAt ? <Button label="Stop" danger onClick={() => maker.stop()} /> : null}
        </div>
      ) : null}
      {view.error ? (
        <Card tone="danger">
          <div class="flex flex-row items-start gap-2">
            <Icon name="exclamationmark.triangle" size={14} color="danger" />
            <div class="flex-1 min-w-0 text-xs">
              <Markdown source={view.error} />
            </div>
            <IconButton icon="xmark" onClick={() => maker.dismiss()} />
          </div>
        </Card>
      ) : null}
      {view.notice && !view.error ? (
        <div class="flex flex-row items-center gap-2 px-2">
          <Icon name="checkmark.circle" size={13} color="muted" />
          <div class="flex-1 min-w-0 text-xs text-muted">{view.notice}</div>
        </div>
      ) : null}
    </div>
  );
}

function Bar(props: { children: Child }) {
  return (
    <div class="flex flex-row items-center p-2 shrink-0">
      <div class="flex flex-row items-center gap-1 flex-1 min-w-0">{props.children}</div>
      <NativeSlot name="dock.controls" class="w-auto h-auto shrink-0" />
    </div>
  );
}

function Header(props: { page: Page; menu: boolean; setMenu: (open: boolean) => void; go: (page: Page) => void; fresh: () => void }) {
  const { page, go } = props;
  if (page !== "chat") {
    return (
      <Bar>
        <IconButton icon="chevron.left" onClick={() => go("chat")} />
        <div class="flex-1 min-w-0 text-sm font-semibold truncate">{TITLES[page]}</div>
      </Bar>
    );
  }
  return (
    <Bar>
      <div class="flex-1 min-w-0 pl-2 text-sm font-semibold truncate">{agent.view.title || "New chat"}</div>
      <IconButton icon="clock.arrow.circlepath" onClick={() => go("conversations")} />
      <IconButton icon="plus" off={agent.view.busy} onClick={() => props.fresh()} />
      <IconButton icon="ellipsis" on={props.menu} onClick={() => props.setMenu(!props.menu)} />
    </Bar>
  );
}

function PageMenu(props: { go: (page: Page) => void; close: () => void }) {
  return (
    <div class="absolute inset-0">
      <ClickAway onClick={props.close} />
      <Floating place="absolute top-[44px] right-2 w-[200px]">
        <div class="flex flex-col p-1">
          {MENU.map((item) => (
            <div key={item.page} class="flex flex-row items-center gap-2 px-2 py-2 rounded-xl cursor-pointer hover:bg-surface-hover" onClick={() => props.go(item.page)}>
              <Icon name={item.icon} size={13} color="muted" />
              <div class="flex-1 min-w-0 text-xs">{TITLES[item.page]}</div>
            </div>
          ))}
        </div>
      </Floating>
    </div>
  );
}

type Idea = { icon: string; text: string; label?: string; draft?: true };

function ideas(tab: PageTab): Idea[] {
  const site = tab && !tab.incognito && !tab.private ? siteOf(tab.url) : null;
  const list: Idea[] = [];
  if (site && selectedProvider()?.kind === "claude") list.push({ icon: "doc.text", text: "Summarize this page" }, { icon: "eye", text: "What can you do for me here?" });
  if (site) list.push({ icon: "paintbrush", label: "Give this site a dark theme", text: `Make a Boost that gives ${site} a dark theme` });
  list.push({ icon: "puzzlepiece.extension", label: "Make an extension that…", text: "Make an extension that ", draft: true });
  return list;
}

function Welcome(props: { tab: PageTab; send: (text: string) => void; setDraft: (text: string) => void; go: (page: Page) => void }) {
  const known = maker.view.providers.length > 0;
  return (
    <div class="flex flex-col gap-4 px-1 pt-6">
      <div class="flex flex-col gap-2">
        <Icon name="sparkles" size={22} color="accent" />
        <div class="text-lg font-semibold">{known ? "What should I do?" : "Bring your own AI"}</div>
        <div class="text-sm text-muted">
          {known ? "Ask about this page, tell the Agent what to do here, or have it make an extension, a Boost or a plugin." : "The Agent uses the AI you already pay for: a subscription through its command-line tool, or an API key."}
        </div>
      </div>
      {known ? (
        <div class="flex flex-col gap-1">
          {ideas(props.tab).map((idea) => (
            <div
              key={idea.text}
              class="flex flex-row items-center gap-3 px-3 py-2 rounded-xl bg-surface border border-border cursor-pointer hover:bg-surface-hover"
              onClick={() => (idea.draft ? props.setDraft(idea.text) : props.send(idea.text))}
            >
              <Icon name={idea.icon} size={14} color="muted" />
              <div class="flex-1 min-w-0 text-xs truncate">{idea.label ?? idea.text}</div>
            </div>
          ))}
        </div>
      ) : (
        <div class="flex flex-row flex-wrap gap-2">
          <Button label="Find Installed Tools" primary onClick={() => void maker.detect()} />
          <Button label="Add a Provider" onClick={() => props.go("providers")} />
        </div>
      )}
    </div>
  );
}

function Conversations(props: { confirm: (confirm: Confirm) => void; open: (id: string) => void }) {
  const list = agent.conversations();
  return (
    <div class="flex flex-col gap-1">
      {list.length === 0 ? <div class="px-1 text-sm text-muted">Your chats with the Agent show up here.</div> : null}
      {list.map((summary: Summary) => (
        <div key={summary.id} class="flex flex-row items-center gap-1">
          <div
            class={`flex flex-col flex-1 min-w-0 px-3 py-2 rounded-xl cursor-pointer hover:bg-surface-hover ${summary.id === agent.view.conversation ? "bg-surface-hover" : ""}`}
            onClick={() => props.open(summary.id)}
          >
            <div class="text-sm font-medium truncate">{summary.title || "Untitled chat"}</div>
            <div class="text-xs text-muted">{when(summary.updatedAt)}</div>
          </div>
          <IconButton
            icon="trash"
            onClick={() =>
              props.confirm({ kind: "conversation", id: summary.id, title: "Remove this chat?", message: "The Agent forgets this chat. Things it made stay where they are.", label: "Remove" })
            }
          />
        </div>
      ))}
    </div>
  );
}

export default function AgentPanel(_props: {}, cx: ViewContext<{}>) {
  const [, setVersion] = cx.useState<number>(0);
  const [beat, setBeat] = cx.useState<boolean>(false);
  const [tab, setTab] = cx.useState<PageTab>(() => active() as PageTab);
  const [draft, setDraft] = cx.useState<string>("");
  const [refine, setRefine] = cx.useState<string>("");
  const [open, setOpen] = cx.useState<string | null>(null);
  const [group, setGroup] = cx.useState<string | null>(null);
  const [form, setForm] = cx.useState<Form>(null);
  const [confirm, setConfirm] = cx.useState<Confirm>(null);
  const [page, setPage] = cx.useState<Page>("chat");
  const [menu, setMenu] = cx.useState<boolean>(false);
  const [picking, setPicking] = cx.useState<boolean>(false);
  const [query, setQuery] = cx.useState<string>("");
  const [older, setOlder] = cx.useState<boolean>(false);
  const lease = cx.useRef<number>(0);
  const agentLease = cx.useRef<number>(0);
  const follow = cx.useRef<Follow>(FOLLOWING);
  const nonce = cx.useRef<number>(0);
  const rerender = () => setVersion((version) => version + 1);
  if (!lease.current) {
    startRuntime();
    lease.current = maker.attach(rerender);
    agentLease.current = agent.attach(rerender);
    activeChanged.on((next: unknown) => setTab(next as PageTab));
    setInterval(() => {
      maker.beat(lease.current);
      agent.beat(agentLease.current);
      maker.readyModels();
      if (maker.view.busy || agent.view.busy) setBeat((on) => !on);
    }, 1000);
  }
  const view = agent.view;
  const result = maker.view.result;
  const go = (next: Page) => {
    maker.dismiss();
    setForm(null);
    setMenu(false);
    setPicking(false);
    setPage(next);
  };
  const toBottom = () => {
    follow.current = { ...follow.current, stuck: true };
  };
  const leaveChat = () => {
    if (maker.view.result && !maker.view.result.madeBy) maker.clearResult();
    setOpen(null);
    setGroup(null);
    toBottom();
  };
  const fresh = () => {
    if (agent.view.busy) return;
    leaveChat();
    agent.newConversation();
    go("chat");
  };
  const reopen = (id: string) => {
    if (id === agent.view.conversation) {
      go("chat");
      return;
    }
    void agent.reopen(id).then((opened) => {
      if (!opened) return;
      leaveChat();
      go("chat");
    });
  };
  const openPicker = () => {
    if (maker.view.selected) void maker.loadModels(maker.view.selected);
    setQuery("");
    setOlder(false);
    setPicking(true);
  };
  const readyToAsk = () => {
    const provider = selectedProvider();
    if (!provider) go("providers");
    else if (lacksModel(provider)) openPicker();
    else return true;
    return false;
  };
  const send = (text: string) => {
    if (agent.view.busy || !text.trim()) return;
    setPicking(false);
    setMenu(false);
    if (!readyToAsk()) return;
    maker.dismiss();
    setDraft("");
    toBottom();
    void agent.send(text);
  };
  const change = (text: string) => {
    if (agent.view.busy || maker.view.busy || !text.trim()) return;
    setPicking(false);
    setMenu(false);
    if (!readyToAsk()) return;
    maker.dismiss();
    setRefine("");
    toBottom();
    void agent.change(text);
  };
  const closePicker = () => setPicking(false);
  const togglePicker = () => (picking ? closePicker() : openPicker());
  const decide = (yes: boolean) => {
    const pending = confirm;
    setConfirm(null);
    if (!yes || !pending) return;
    if (pending.kind === "provider") void maker.removeProvider(pending.id);
    else if (pending.kind === "entry") void maker.removeEntry(pending.id);
    else void agent.forget(pending.id);
  };
  const watch = (next: Viewport) => {
    const before = follow.current;
    follow.current = followViewport(before, next);
    if (follow.current.bumps !== before.bumps) rerender();
  };
  if (follow.current.stuck || view.pending) nonce.current = followNonce(followStamp(view), follow.current);
  const choosing = picking && !view.busy;
  const card = result ? <ResultCard result={result} open={open} setOpen={setOpen} refine={refine} setRefine={setRefine} change={change} /> : null;
  const madeAt = result?.madeBy ? view.turns.map((turn) => turn.resultId).lastIndexOf(result.madeBy) : -1;
  return (
    <div class="relative flex flex-col size-full overflow-hidden bg-background text-foreground">
      <Header page={page} menu={menu} setMenu={setMenu} go={go} fresh={fresh} />
      {!maker.view.ready || !view.ready ? (
        <div class="flex-1 px-4 text-sm text-muted">Loading…</div>
      ) : page === "chat" ? (
        <div class="flex flex-col flex-1 min-h-0 gap-3 px-3 pb-3">
          <div class="relative flex flex-col flex-1 min-h-0">
            <ScrollView direction="vertical" class="flex-1 min-h-0" scrollTop={1e9} scrollNonce={nonce.current} onViewport={watch}>
              <div class="flex flex-col gap-4 pt-1 pb-1">
                {view.turns.length === 0 && !(result && !result.madeBy) ? <Welcome tab={tab} send={send} setDraft={setDraft} go={go} /> : null}
                {view.turns.map((turn, index) => (
                  <TurnView
                    key={`t${index}`}
                    turn={turn}
                    index={index}
                    live={view.busy && index === view.turns.length - 1}
                    open={open}
                    setOpen={setOpen}
                    group={group}
                    setGroup={setGroup}
                    result={index === madeAt ? card : null}
                  />
                ))}
                {result && !result.madeBy ? card : null}
                <ActivityLine beat={beat} />
                {view.pending ? <ConfirmCard pending={view.pending} /> : null}
                <ProblemCard />
                <Status beat={beat} />
              </div>
            </ScrollView>
            {choosing ? (
              <div class="absolute inset-0 flex flex-col justify-end">
                <ClickAway everywhere onClick={closePicker} />
                <Picker query={query} setQuery={setQuery} older={older} showOlder={() => setOlder(true)} close={closePicker} manage={() => go("providers")} />
              </div>
            ) : null}
          </div>
          <div class="relative flex flex-col shrink-0">
            <Composer
              placeholder={view.turns.length ? "Ask a follow-up…" : "Ask or tell the Agent…"}
              value={draft}
              onChange={(value: string) => setDraft(value)}
              onSend={send}
              minLines={2}
              busy={view.busy}
              onStop={() => agent.stop()}
              tab={tab}
              picker={{ open: choosing, toggle: togglePicker }}
            />
            {choosing ? <ClickAway onClick={closePicker} /> : null}
          </div>
        </div>
      ) : (
        <div class="flex flex-col flex-1 min-h-0 gap-3 px-3 pb-3 overflow-y-scroll">
          <Status beat={beat} />
          {page === "providers" ? <Providers form={form} setForm={setForm} confirm={setConfirm} /> : null}
          {page === "made" ? <Made confirm={setConfirm} toChat={() => go("chat")} /> : null}
          {page === "conversations" ? <Conversations confirm={setConfirm} open={reopen} /> : null}
        </div>
      )}
      {menu && page === "chat" ? <PageMenu go={go} close={() => setMenu(false)} /> : null}
      <Modal
        open={confirm !== null}
        title={confirm?.title ?? ""}
        message={confirm?.message ?? ""}
        confirmLabel={confirm?.label ?? "OK"}
        cancelLabel="Cancel"
        destructive
        onConfirm={() => decide(true)}
        onCancel={() => decide(false)}
        onDismiss={() => decide(false)}
      />
    </div>
  );
}
