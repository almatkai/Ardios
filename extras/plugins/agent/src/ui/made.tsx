import { Icon, Markdown } from "ardia/widgets";
import { maker } from "../runtime.ts";
import type { Result } from "../maker.ts";
import type { Entry } from "../history.ts";
import { TARGETS, tildePath } from "../targets.ts";
import type { Target } from "../targets.ts";
import { sizeLabel } from "../mask.ts";
import { Button, Card, IconButton, preview, when } from "./parts.tsx";
import type { Confirm } from "./parts.tsx";
import { Composer } from "./composer.tsx";

const CHANGE_LABELS = { new: "new", changed: "changed", same: "unchanged", removed: "removed" };
const TARGET_ICONS: Record<Target, string> = { extension: "puzzlepiece.extension", boost: "paintbrush", plugin: "wand.and.stars" };

function TargetMark(props: { target: Target }) {
  return (
    <div class="flex items-center justify-center size-7 rounded-lg bg-surface-hover shrink-0">
      <Icon name={TARGET_ICONS[props.target]} size={14} color="accent" />
    </div>
  );
}

function Toggle(props: { on: boolean; label: string; onToggle: () => void }) {
  return (
    <div class="flex flex-row items-center gap-2 cursor-pointer" onClick={() => props.onToggle()}>
      <div class={props.on ? "w-8 h-4 rounded-full bg-accent shrink-0" : "w-8 h-4 rounded-full bg-surface-hover border border-border shrink-0"}>
        <div class={props.on ? "size-4 rounded-full bg-accent-foreground ml-4" : "size-4 rounded-full bg-muted"} />
      </div>
      <div class="text-xs">{props.label}</div>
    </div>
  );
}

export function ResultCard(props: { result: Result; open: string | null; setOpen: (path: string | null) => void; refine: string; setRefine: (text: string) => void }) {
  const { result } = props;
  const { checked } = result;
  const target = checked.target;
  const info = TARGETS[target];
  const home = maker.homeDir();
  const where = target === "boost" ? `For ${result.site ?? "this site"}` : result.destination ? tildePath(result.destination, home) : "";
  const busy = maker.view.busy !== null;
  const hasJs = target === "boost" && checked.js.trim() !== "";
  const pending = result.changes.some((change) => change.kind !== "same") || !result.applied;
  const submit = (text: string) => {
    const value = text.trim();
    if (!value || busy) return;
    props.setRefine("");
    void maker.refine(value);
  };
  return (
    <Card>
      <div class="flex flex-row items-start gap-3">
        <TargetMark target={target} />
        <div class="flex flex-col flex-1 min-w-0">
          <div class="text-sm font-semibold truncate">{checked.bundle.name}</div>
          <div class="text-xs text-muted">{`${info.noun} · ${result.providerName}`}</div>
          {where ? <div class="text-xs text-muted">{where}</div> : null}
        </div>
        <IconButton icon="xmark" off={busy} onClick={() => maker.clearResult()} />
      </div>
      {checked.bundle.summary ? (
        <div class="text-sm">
          <Markdown source={checked.bundle.summary} />
        </div>
      ) : null}
      {checked.access.length || checked.warnings.length ? (
        <div class="flex flex-col gap-1 p-2 rounded-lg bg-background">
          {checked.access.map((line, index) => (
            <div key={`a${index}`} class="text-xs">
              {line}
            </div>
          ))}
          {checked.warnings.map((line, index) => (
            <div key={`w${index}`} class="text-xs text-danger">
              {line}
            </div>
          ))}
        </div>
      ) : null}
      <div class="flex flex-col">
        {result.changes.map((change) => {
          const file = checked.bundle.files.find((each) => each.path === change.path);
          const expanded = props.open === change.path;
          return (
            <div key={change.path} class="flex flex-col gap-1">
              <div class="flex flex-row items-center gap-2 px-1 py-1 rounded-lg cursor-pointer hover:bg-surface-hover" onClick={() => props.setOpen(expanded ? null : change.path)}>
                <Icon name={expanded ? "chevron.down" : "chevron.right"} size={9} color="muted" />
                <div class="flex-1 min-w-0 text-xs truncate">{change.path}</div>
                <div class={change.kind === "removed" ? "text-xs text-danger shrink-0" : change.kind === "same" ? "text-xs text-muted shrink-0" : "text-xs text-success shrink-0"}>
                  {`${change.kind === "removed" ? "" : `${sizeLabel(change.size)} · `}${CHANGE_LABELS[change.kind]}`}
                </div>
              </div>
              {expanded && file ? (
                <div class="text-xs">
                  <Markdown source={preview(file.path, file.content)} />
                </div>
              ) : null}
            </div>
          );
        })}
      </div>
      {hasJs ? (
        <div class="flex flex-col gap-1">
          <Toggle on={result.jsEnabled} label="Run JavaScript on this site" onToggle={() => void maker.setJavaScript(!result.jsEnabled)} />
          <div class="text-xs text-muted">JavaScript stays off until you turn it on. Read boost.js first and turn it on only if you trust it.</div>
        </div>
      ) : null}
      {result.blocked ? <div class="text-xs text-danger">{result.blocked}</div> : null}
      {!busy ? (
        <div class="flex flex-row flex-wrap gap-2">
          {!result.blocked && pending ? <Button label={result.applied || result.entryId ? `${info.action} Changes` : info.action} primary onClick={() => void maker.commit()} /> : null}
          {result.applied && target !== "boost" ? <Button label="Open Folder" onClick={() => void maker.openFolder()} /> : null}
        </div>
      ) : null}
      {target === "extension" && !result.applied ? <div class="text-xs text-muted">Check what it asks for above. Install loads it unpacked from its folder.</div> : null}
      {target === "plugin" && !result.applied ? <div class="text-xs text-muted">Save writes it to your plugins folder. It stays off until you turn it on in Settings › Plugins.</div> : null}
      <Composer
        placeholder="Ask for a change, like “add a dark mode”"
        value={props.refine}
        onChange={(value: string) => props.setRefine(value)}
        onSend={submit}
        minLines={1}
        busy={busy}
        onStop={maker.view.startedAt ? () => maker.stop() : undefined}
      />
    </Card>
  );
}

function removal(entry: Entry, home: string | null): string {
  if (entry.target === "extension") return `This uninstalls the extension and deletes its folder ${tildePath(entry.location, home)}.`;
  if (entry.target === "plugin") return `This deletes the plugin folder ${tildePath(entry.location, home)}. Turn the plugin off first if it's running.`;
  if (!entry.installed) return "Agent forgets it. Nothing was applied.";
  return entry.previousBoost
    ? `This puts ${entry.location}'s Boost back to how it was before Agent changed it.`
    : `This clears the CSS and JavaScript Agent added to ${entry.location}'s Boost.`;
}

export function Made(props: { confirm: (confirm: Confirm) => void; toChat: () => void }) {
  const entries = maker.view.history;
  const home = maker.homeDir();
  const open = (entry: Entry) =>
    void maker.openEntry(entry.id).then(() => {
      if (maker.view.result?.entryId === entry.id && !maker.view.error) props.toChat();
    });
  return (
    <div class="flex flex-col gap-1">
      {entries.length === 0 ? <div class="px-1 text-sm text-muted">Things you install, apply or save show up here.</div> : null}
      {entries.map((entry) => (
        <div key={entry.id} class="flex flex-row items-center gap-1">
          <div class="flex flex-row items-center gap-3 flex-1 min-w-0 p-2 rounded-xl cursor-pointer hover:bg-surface-hover" onClick={() => open(entry)}>
            <TargetMark target={entry.target} />
            <div class="flex flex-col flex-1 min-w-0">
              <div class="text-sm font-medium truncate">{entry.name}</div>
              <div class="text-xs text-muted truncate">
                {`${TARGETS[entry.target].noun} · ${entry.target === "boost" ? entry.location : tildePath(entry.location, home)} · ${when(entry.updatedAt)}${entry.installed ? "" : " · not installed"}`}
              </div>
            </div>
          </div>
          <IconButton icon="trash" onClick={() => props.confirm({ kind: "entry", id: entry.id, title: `Remove ${entry.name}?`, message: removal(entry, home), label: "Remove" })} />
        </div>
      ))}
    </div>
  );
}
