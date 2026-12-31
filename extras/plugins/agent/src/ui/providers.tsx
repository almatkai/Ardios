import { Icon, TextInput } from "ardia/widgets";
import { maker } from "../runtime.ts";
import type { ProviderDraft } from "../maker.ts";
import { tildePath } from "../targets.ts";
import { KINDS, KIND_ORDER, formatCommandLine, isCli, parseCommandLine } from "../providers.ts";
import type { Provider, ProviderKind } from "../providers.ts";
import { masked, maskedEdit } from "../mask.ts";
import { Button, Card, ProviderMark } from "./parts.tsx";
import type { Confirm } from "./parts.tsx";

export type Form = { draft: ProviderDraft; command: string; secret: string } | null;

function Field(props: { placeholder: string; value: string; onChange: (value: string) => void }) {
  return <TextInput class="rounded-lg" placeholder={props.placeholder} value={props.value} onChange={props.onChange} onSubmit={() => {}} />;
}

function SecretField(props: { placeholder: string; secret: string; onChange: (value: string) => void }) {
  return <Field placeholder={props.placeholder} value={masked(props.secret)} onChange={(shown: string) => props.onChange(maskedEdit(props.secret, shown))} />;
}

function statusLine(provider: Provider): { text: string; tone: string; dot: string } {
  const status = maker.view.status[provider.id];
  const hint = isCli(provider.kind) ? "" : (maker.view.keyHints[provider.id] ?? "");
  if (!status || status.state === "unknown") return { text: hint || (isCli(provider.kind) ? "Not checked yet" : "No key saved"), tone: "text-muted", dot: "bg-muted" };
  const text = hint ? `${hint} · ${status.text}` : status.text;
  if (status.state === "ok") return { text, tone: "text-muted", dot: "bg-success" };
  if (status.state === "checking") return { text, tone: "text-muted", dot: "bg-muted" };
  return { text, tone: "text-danger", dot: "bg-danger" };
}

function ProviderRow(props: { provider: Provider; onEdit: () => void; onRemove: () => void }) {
  const { provider } = props;
  const line = statusLine(provider);
  const model = provider.model || (isCli(provider.kind) ? "default model" : KINDS[provider.kind].defaultModel);
  const account = provider.configDir ? `${tildePath(provider.configDir, maker.homeDir())} · ` : "";
  const selected = maker.view.selected === provider.id;
  return (
    <Card tone={selected ? "accent" : "plain"}>
      <div class="flex flex-row items-center gap-3">
        <ProviderMark kind={provider.kind} large />
        <div class="flex flex-col flex-1 min-w-0">
          <div class="text-sm font-semibold truncate">{provider.name}</div>
          <div class="text-xs text-muted truncate">{provider.kind === "custom-cli" ? formatCommandLine(provider.command) : `${account}${model}`}</div>
        </div>
        {selected ? <div class="text-xs text-accent font-medium shrink-0">In use</div> : <Button label="Use" onClick={() => void maker.select(provider.id)} />}
      </div>
      <div class="flex flex-row items-start gap-2">
        <div class={`size-[6px] mt-[6px] rounded-full shrink-0 ${line.dot}`} />
        <div class={`flex-1 min-w-0 text-xs ${line.tone}`}>{line.text}</div>
      </div>
      <div class="flex flex-row flex-wrap gap-2">
        <Button label={isCli(provider.kind) ? "Check" : "Test Connection"} onClick={() => void maker.testProvider(provider.id)} />
        <Button label="Edit" onClick={() => props.onEdit()} />
        <Button label="Remove" danger onClick={() => props.onRemove()} />
      </div>
    </Card>
  );
}

function AccountField(props: { draft: ProviderDraft; onChange: (dir: string) => void }) {
  const { draft } = props;
  const home = maker.homeDir();
  const used = maker.view.providers.filter((each) => each.id !== draft.id).map((each) => tildePath(each.configDir ?? "", home));
  const free = maker.view.accountDirs.filter((dir) => !used.includes(dir) && dir !== draft.configDir);
  return (
    <div class="flex flex-col gap-2">
      <Field placeholder="Config folder, like ~/.claude-work" value={draft.configDir} onChange={props.onChange} />
      <div class="text-xs text-muted">Each Claude account keeps its sign-in in its own folder. Leave it empty for the usual one, ~/.claude.</div>
      {free.length ? (
        <div class="flex flex-row flex-wrap gap-2">
          {free.map((dir) => (
            <Button key={dir} label={dir} onClick={() => props.onChange(dir)} />
          ))}
        </div>
      ) : null}
    </div>
  );
}

function ProviderForm(props: { form: NonNullable<Form>; setForm: (form: Form) => void; hint: string | null }) {
  const { form, setForm } = props;
  const { draft } = form;
  const info = KINDS[draft.kind];
  const edit = (patch: Partial<ProviderDraft>) => setForm({ ...form, draft: { ...draft, ...patch } });
  const save = () => {
    let commandLine = draft.commandLine;
    if (draft.kind === "custom-cli") {
      try {
        commandLine = parseCommandLine(form.command);
      } catch (error) {
        maker.fail(error instanceof Error ? error.message : String(error));
        return;
      }
    }
    const next: ProviderDraft = { ...draft, commandLine, key: form.secret ? form.secret : null };
    void maker.saveProvider(next).then((saved) => {
      if (saved) setForm(null);
    });
  };
  return (
    <Card>
      <div class="flex flex-row items-center gap-3">
        <ProviderMark kind={draft.kind} large />
        <div class="flex-1 min-w-0 text-sm font-semibold truncate">{draft.id ? `Edit ${draft.name}` : `Add ${info.label}`}</div>
      </div>
      {info.via === "cli" ? (
        <div class="text-xs text-muted">
          {draft.kind === "custom-cli"
            ? info.install
            : `Uses the ${info.label} you're signed in to on this computer, so requests count against your own subscription. Agent never sees your password or tokens. ${info.install}`}
        </div>
      ) : (
        <div class="text-xs text-muted">
          {draft.kind === "custom-api"
            ? "Any server with an OpenAI-compatible /chat/completions endpoint, like Ollama or LM Studio. The key is optional."
            : `API usage is billed by ${info.label.replace(/ API$/, "")} to the key's account. The key stays in your system keychain.${info.keysUrl ? ` Get one at ${info.keysUrl}` : ""}`}
        </div>
      )}
      <Field placeholder="Name" value={draft.name} onChange={(value) => edit({ name: value })} />
      {draft.kind === "custom-cli" ? (
        <Field placeholder="Command, like my-ai --print" value={form.command} onChange={(value) => setForm({ ...form, command: value })} />
      ) : (
        <Field placeholder={info.modelHint} value={draft.model} onChange={(value) => edit({ model: value })} />
      )}
      {draft.kind === "claude" ? <AccountField draft={draft} onChange={(configDir) => edit({ configDir })} /> : null}
      {draft.kind === "custom-api" ? <Field placeholder="http://localhost:11434/v1" value={draft.baseUrl} onChange={(value) => edit({ baseUrl: value })} /> : null}
      {info.via === "api" ? (
        <div class="flex flex-col gap-1">
          <SecretField
            placeholder={draft.id ? "New API key (leave empty to keep the saved one)" : draft.kind === "custom-api" ? "API key (optional)" : "API key"}
            secret={form.secret}
            onChange={(value) => setForm({ ...form, secret: value })}
          />
          {draft.id && props.hint ? (
            <div class="flex flex-row items-center justify-between gap-2">
              <div class="min-w-0 text-xs text-muted truncate">{draft.removeKey ? "The saved key will be removed" : props.hint}</div>
              {props.hint !== "No key saved" ? <Button label={draft.removeKey ? "Keep Key" : "Remove Key"} muted onClick={() => edit({ removeKey: !draft.removeKey })} /> : null}
            </div>
          ) : null}
        </div>
      ) : null}
      <div class="flex flex-row gap-2 justify-end">
        <Button
          label="Cancel"
          onClick={() => {
            maker.dismiss();
            setForm(null);
          }}
        />
        <Button label="Save" primary onClick={save} />
      </div>
    </Card>
  );
}

function AddList(props: { title: string; note: string; kinds: readonly ProviderKind[]; start: (kind: ProviderKind) => void }) {
  return (
    <div class="flex flex-col gap-1 shrink-0">
      <div class="px-1 text-xs font-semibold">{props.title}</div>
      <div class="px-1 pb-1 text-xs text-muted">{props.note}</div>
      <div class="flex flex-col p-1 rounded-xl bg-surface border border-border">
        {props.kinds.map((kind) => (
          <div key={kind} class="flex flex-row items-center gap-2 px-2 py-2 rounded-lg cursor-pointer hover:bg-surface-hover" onClick={() => props.start(kind)}>
            <ProviderMark kind={kind} />
            <div class="flex-1 min-w-0 text-xs truncate">{KINDS[kind].label}</div>
            <Icon name="plus" size={11} color="muted" />
          </div>
        ))}
      </div>
    </div>
  );
}

export function Providers(props: { form: Form; setForm: (form: Form) => void; confirm: (confirm: Confirm) => void }) {
  const { form, setForm } = props;
  const adding = form !== null && form.draft.id === null;
  const providers = maker.view.providers;
  const open = (next: Form) => {
    maker.dismiss();
    if (next?.draft.kind === "claude") void maker.findAccounts();
    setForm(next);
  };
  const start = (kind: ProviderKind) => open({ draft: maker.draftFor(kind), command: "", secret: "" });
  return (
    <div class="flex flex-col gap-3">
      {form && adding ? <ProviderForm form={form} setForm={setForm} hint={null} /> : null}
      {providers.length === 0 && !form ? (
        <Card>
          <div class="text-sm font-semibold">No providers yet</div>
          <div class="text-xs text-muted">Let the Agent look for Claude Code, Codex, Gemini CLI and OpenCode on this computer, or add one below.</div>
        </Card>
      ) : null}
      {providers.map((provider) =>
        form && form.draft.id === provider.id ? (
          <ProviderForm key={provider.id} form={form} setForm={setForm} hint={maker.view.keyHints[provider.id] ?? null} />
        ) : (
          <ProviderRow
            key={provider.id}
            provider={provider}
            onEdit={() => {
              const draft = maker.draftOf(provider.id);
              if (draft) open({ draft, command: formatCommandLine(draft.commandLine), secret: "" });
            }}
            onRemove={() =>
              props.confirm({
                kind: "provider",
                id: provider.id,
                title: `Remove ${provider.name}?`,
                message: isCli(provider.kind) ? "Agent stops using it. Your sign-in stays with the tool." : "Agent stops using it and deletes its key from your keychain.",
                label: "Remove",
              })
            }
          />
        ),
      )}
      {!form ? (
        <div class="flex flex-col gap-4">
          <div class="flex flex-row">
            <Button label="Find Installed Tools" primary={providers.length === 0} onClick={() => void maker.detect()} />
          </div>
          <AddList
            title="Use a subscription you're signed in to"
            note="A Claude Pro or Max plan works only through Claude Code, a ChatGPT plan through Codex. Claude Code can also read pages and act in Ardios. Add it once for each Claude account you have."
            kinds={KIND_ORDER.filter((kind) => isCli(kind))}
            start={start}
          />
          <AddList title="Use an API key" note="Billed by the provider. These answer and make things, but can't act in Ardios." kinds={KIND_ORDER.filter((kind) => !isCli(kind))} start={start} />
        </div>
      ) : null}
    </div>
  );
}
