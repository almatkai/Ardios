import { Favicon, Icon, TextInput } from "ardia/widgets";
import { maker } from "../runtime.ts";
import { SHOWN_CHOICES, chosenModel, currentChoice, effortLabel, matchingModels, offeredModels } from "../models.ts";
import { KINDS, isCli } from "../providers.ts";
import type { Provider } from "../providers.ts";
import { siteOf, tildePath } from "../targets.ts";
import { ProviderMark } from "./parts.tsx";

export type PageTab = { url: string; title: string; favicon?: string | null; incognito?: boolean; private?: boolean } | null;

export function selectedProvider(): Provider | null {
  return maker.view.providers.find((provider) => provider.id === maker.view.selected) ?? null;
}

function ContextChip(props: { tab: PageTab }) {
  const { tab } = props;
  const hidden = tab?.incognito === true || tab?.private === true;
  const site = tab && !hidden ? siteOf(tab.url) : null;
  const text = !tab ? "No tab is open" : hidden ? "Private window. The Agent can't see this tab" : !site ? "The Agent sees web pages only" : tab.title ? `${site} · ${tab.title}` : site;
  return (
    <div class="flex flex-row items-center gap-2 px-3 pt-3 min-w-0">
      {site && tab?.favicon ? <Favicon url={tab.url} favicon={tab.favicon} title={tab.title} size={14} class="shrink-0" /> : <Icon name={hidden ? "eye.slash" : "globe"} size={13} color="muted" />}
      <div class="flex-1 min-w-0 text-xs text-muted truncate">{text}</div>
    </div>
  );
}

function SendButton(props: { busy: boolean; ready: boolean; onSend: () => void; onStop?: () => void }) {
  const { busy, ready, onStop } = props;
  if (busy && !onStop) return null;
  if (busy) {
    return (
      <div class="flex items-center justify-center size-7 rounded-full bg-foreground cursor-pointer shrink-0 hover:opacity-80" onClick={() => onStop?.()}>
        <div class="size-[10px] rounded-xs bg-elevated" />
      </div>
    );
  }
  return (
    <div class={ready ? "flex items-center justify-center size-7 rounded-full bg-accent cursor-pointer shrink-0 hover:opacity-90" : "flex items-center justify-center size-7 rounded-full bg-surface-hover shrink-0"} onClick={() => props.onSend()}>
      <Icon name="arrow.up" size={13} color={ready ? "accent-foreground" : "muted"} />
    </div>
  );
}

export function Composer(props: {
  placeholder: string;
  value: string;
  onChange: (value: string) => void;
  onSend: (value: string) => void;
  minLines: number;
  busy: boolean;
  onStop?: () => void;
  tab?: PageTab;
  picker?: { open: boolean; toggle: () => void };
}) {
  const ready = !props.busy && props.value.trim() !== "";
  const provider = selectedProvider();
  const model = provider ? chosenModel(provider, maker.view.models[provider.id]) : "";
  const { picker } = props;
  return (
    <div class="flex flex-col rounded-2xl bg-surface border border-border shrink-0">
      {props.tab !== undefined ? <ContextChip tab={props.tab} /> : null}
      <TextInput class="border-0 px-3" multiline minLines={props.minLines} maxLines={8} placeholder={props.placeholder} value={props.value} onChange={props.onChange} onSubmit={props.onSend} />
      <div class="flex flex-row items-center justify-between gap-2 px-2 pb-2">
        {picker && provider ? (
          <div
            class={`flex flex-row items-center gap-2 px-2 h-7 min-w-0 rounded-full ${props.busy ? "opacity-60" : "cursor-pointer hover:bg-surface-hover"} ${picker.open ? "bg-surface-hover" : ""}`}
            onClick={() => {
              if (!props.busy) picker.toggle();
            }}
          >
            <ProviderMark kind={provider.kind} />
            <div class="min-w-0 text-xs font-medium truncate">{provider.name}</div>
            {model ? <div class="max-w-[120px] text-xs text-muted shrink-0 truncate">{model}</div> : null}
            {provider.effort ? <div class="text-xs text-muted shrink-0">{effortLabel(provider.effort)}</div> : null}
            <Icon name={picker.open ? "chevron.down" : "chevron.up"} size={9} color="muted" />
          </div>
        ) : (
          <div />
        )}
        <div class="flex flex-row items-center gap-2 shrink-0">
          {ready ? <div class="text-xs text-muted">⌘↩</div> : null}
          <SendButton busy={props.busy} ready={ready} onSend={() => props.onSend(props.value)} onStop={props.onStop} />
        </div>
      </div>
    </div>
  );
}

function PickerRow(props: { label: string; detail?: string; chosen: boolean; mark?: Provider["kind"]; onClick: () => void }) {
  return (
    <div class={`flex flex-row items-center gap-2 px-2 py-1 rounded-lg shrink-0 cursor-pointer hover:bg-surface-hover ${props.chosen ? "bg-surface-hover" : ""}`} onClick={() => props.onClick()}>
      {props.mark ? <ProviderMark kind={props.mark} /> : null}
      <div class="flex-1 min-w-0 text-xs truncate">{props.label}</div>
      {props.detail ? <div class="text-xs text-muted shrink-0">{props.detail}</div> : null}
      <div class="flex items-center justify-center size-4 shrink-0">{props.chosen ? <Icon name="checkmark" size={11} color="accent" /> : null}</div>
    </div>
  );
}

function providerDetail(provider: Provider): string {
  const state = maker.view.status[provider.id]?.state;
  if (state === "missing") return "Not installed";
  if (state === "error") return "Needs a check";
  if (provider.configDir) return tildePath(provider.configDir, maker.homeDir());
  return provider.kind === "claude" ? "Acts in Ardios" : "Chat only";
}

function EffortRow(props: { efforts: string[]; chosen: string; onChoose: (effort: string) => void }) {
  return (
    <div class="flex flex-col gap-1 px-2 pt-2 pb-2 border-t border-border shrink-0">
      <div class="px-2 text-xs font-semibold text-muted">Effort</div>
      <div class="flex flex-row flex-wrap gap-1 px-1">
        {["", ...props.efforts].map((effort) => (
          <div
            key={`effort-${effort}`}
            class={`px-2 py-1 rounded-lg text-xs cursor-pointer shrink-0 ${effort === props.chosen ? "bg-accent text-accent-foreground" : "text-muted hover:bg-surface-hover"}`}
            onClick={() => props.onChoose(effort)}
          >
            {effort ? effortLabel(effort) : "Default"}
          </div>
        ))}
      </div>
    </div>
  );
}

export function Picker(props: { query: string; setQuery: (query: string) => void; older: boolean; showOlder: () => void; close: () => void; manage: () => void }) {
  const provider = selectedProvider();
  if (!provider) return null;
  const list = maker.view.models[provider.id];
  const offered = offeredModels(provider, list);
  const typed = props.query.trim();
  const matches = matchingModels(offered, typed);
  const chosen = provider.model.trim() || KINDS[provider.kind].defaultModel;
  const older = typed || props.older ? 0 : matches.filter((choice) => choice.older && choice.id !== chosen).length;
  const shown = older ? matches.filter((choice) => !choice.older || choice.id === chosen) : matches;
  const efforts = currentChoice(provider, list)?.efforts ?? [];
  const choose = (model: string) => {
    void maker.setModel(provider.id, model);
    props.setQuery("");
    props.close();
  };
  const exact = offered.some((choice) => choice.id === typed);
  return (
    <div class="flex flex-col rounded-2xl bg-elevated border border-border shadow-lg shrink-0 overflow-hidden">
      <div class="flex flex-col gap-1 p-2 max-h-[400px] overflow-y-scroll">
        <div class="px-2 pt-1 text-xs font-semibold text-muted shrink-0">Provider</div>
        {maker.view.providers.map((each) => (
          <PickerRow
            key={`provider-${each.id}`}
            label={each.name}
            detail={providerDetail(each)}
            mark={each.kind}
            chosen={each.id === provider.id}
            onClick={() => {
              props.setQuery("");
              void maker.select(each.id);
              void maker.loadModels(each.id);
            }}
          />
        ))}
        <div class="px-2 pt-2 text-xs font-semibold text-muted shrink-0">Model</div>
        {provider.kind === "custom-cli" ? (
          <div class="px-2 pb-1 text-xs text-muted">Set the model in this provider's command.</div>
        ) : (
          <div class="flex flex-col gap-1 shrink-0">
            <div class="px-1 pb-1">
              <TextInput
                key={`model-${provider.id}`}
                class="rounded-lg text-xs"
                placeholder="Search or type a model name"
                value={props.query}
                onChange={(value: string) => props.setQuery(value)}
                onSubmit={(value: string) => {
                  const wanted = value.trim();
                  if (wanted) choose(offered.some((choice) => choice.id === wanted) || matches.length === 0 ? wanted : matches[0]!.id);
                }}
              />
            </div>
            {shown.slice(0, SHOWN_CHOICES).map((choice) => (
              <PickerRow key={`choice-${choice.id}`} label={choice.label} detail={choice.note} chosen={choice.id === chosen} onClick={() => choose(choice.id)} />
            ))}
            {typed && !exact ? <PickerRow key="typed" label={`Use “${typed}”`} chosen={false} onClick={() => choose(typed)} /> : null}
            {older ? (
              <div key="older" class="px-2 py-1 rounded-lg text-xs text-muted cursor-pointer shrink-0 hover:bg-surface-hover" onClick={() => props.showOlder()}>
                {`Show ${older} older ${older === 1 ? "model" : "models"}`}
              </div>
            ) : null}
            {shown.length > SHOWN_CHOICES ? <div class="px-2 text-xs text-muted">{`${shown.length - SHOWN_CHOICES} more. Type to narrow the list.`}</div> : null}
            {list?.state === "loading" ? <div class="px-2 text-xs text-muted">Loading models…</div> : null}
            {list?.state === "error" ? (
              <div class="flex flex-row items-center gap-2 px-2">
                <div class="flex-1 min-w-0 text-xs text-danger">{list.error}</div>
                <div class="text-xs text-muted cursor-pointer shrink-0 hover:opacity-80" onClick={() => void maker.loadModels(provider.id)}>
                  Try Again
                </div>
              </div>
            ) : null}
          </div>
        )}
      </div>
      {efforts.length ? <EffortRow efforts={efforts} chosen={provider.effort ?? ""} onChoose={(effort) => void maker.setEffort(provider.id, effort)} /> : null}
      <div class="flex flex-row items-center gap-2 px-4 py-2 border-t border-border cursor-pointer shrink-0 hover:bg-surface-hover" onClick={() => props.manage()}>
        <Icon name="slider.horizontal.3" size={12} color="muted" />
        <div class="text-xs">{isCli(provider.kind) ? "Add or edit providers" : "Add or edit providers and keys"}</div>
      </div>
    </div>
  );
}
