import { byteLength } from "./bytes.ts";
import { currentChoice, keptEffort, listsModels, modelsFromApi, modelsFromCli, modelsPlan, storedModels } from "./models.ts";
import type { ModelChoice, ModelList } from "./models.ts";
import { replyReader } from "./streaming.ts";
import { Cancel, Cancelled, Leases, Turns } from "./session.ts";
import { parseBundle } from "./protocol.ts";
import type { Bundle } from "./protocol.ts";
import { validateBundle } from "./validate.ts";
import type { Checked } from "./validate.ts";
import { systemPrompt, userPrompt } from "./prompts.ts";
import type { BoostContext, TabContext } from "./prompts.ts";
import {
  KINDS,
  ProviderError,
  accountDir,
  accountOf,
  apiAnswer,
  apiRequest,
  baseUrlProblem,
  cliAnswer,
  cliEnv,
  cliPlan,
  exitProblem,
  isCli,
  missingProblem,
  newId,
  newProvider,
  programOf,
  normalizeProviders,
  redact,
  secretName,
  signInFix,
  testAnswer,
  testRequest,
  modelsRequest,
  versionPlan,
} from "./providers.ts";
import type { Provider, ProviderKind } from "./providers.ts";
import { History } from "./history.ts";
import type { Entry, Files, Kv, PreviousBoost } from "./history.ts";
import {
  applyBoost,
  deleteFolder,
  extensionDestination,
  extensionsRoot,
  findExtension,
  installExtension,
  planChanges,
  pluginDestination,
  pluginsRoot,
  readBoost,
  reloadExtension,
  restoreBoost,
  uninstallExtension,
  writeBundle,
} from "./install.ts";
import type { BrowserApi, Change, Destination, EngineApi, FsApi } from "./install.ts";
import { fileUrl, joinPath, siteOf, tildePath, TARGETS } from "./targets.ts";
import type { Target } from "./targets.ts";
import { keyHint, sizeLabel } from "./mask.ts";
import type { ProcessHub } from "./cli.ts";
import type { NetHub } from "./http.ts";

export type Secrets = {
  get: (key: string) => Promise<string | null>;
  set: (key: string, value: string) => Promise<unknown>;
  remove: (key: string) => Promise<unknown>;
};

export type Timers = {
  setInterval: (callback: () => void, ms: number) => number;
  clearInterval: (id: number) => void;
  setTimeout: (callback: () => void, ms: number) => number;
};

export type Host = {
  kv: Kv;
  files: Files;
  secrets: Secrets;
  fs: FsApi;
  engine: EngineApi;
  browser: BrowserApi;
  activeTab: () => TabContext;
  openTab: (url: string) => Promise<unknown>;
  notify: (title: string, body: string) => void;
  processes: ProcessHub;
  net: NetHub;
  now: () => number;
  timers: Timers;
  random?: () => number;
};

export type Section = "make" | "providers" | "history";
export type StatusState = "unknown" | "checking" | "ok" | "missing" | "error";
export type ProviderStatus = { state: StatusState; text: string };

export type Result = {
  madeBy?: string;
  checked: Checked;
  entryId: string | null;
  changes: Change[];
  destination: string;
  blocked: string | null;
  applied: boolean;
  jsEnabled: boolean;
  site: string | null;
  providerName: string;
};

export type View = {
  ready: boolean;
  section: Section;
  target: Target;
  providers: Provider[];
  keyHints: Record<string, string>;
  status: Record<string, ProviderStatus>;
  models: Record<string, ModelList>;
  selected: string | null;
  busy: string | null;
  progress: string;
  startedAt: number | null;
  error: string | null;
  notice: string | null;
  result: Result | null;
  history: Entry[];
  accountDirs: string[];
};

export type ProviderDraft = {
  id: string | null;
  kind: ProviderKind;
  name: string;
  model: string;
  baseUrl: string;
  commandLine: string[];
  configDir: string;
  key: string | null;
  removeKey: boolean;
};

export const PROVIDERS_KEY = "providers";
export const SELECTED_KEY = "selected";
export const MODELS_KEY = "models";
export const MODELS_FRESH_MS = 60_000;
export const MODELS_RENEW_MS = 3_600_000;
export const MAKE_TIMEOUT_MS = 600_000;
export const TEST_TIMEOUT_MS = 20_000;
export const WATCH_MS = 2000;
const DETECTABLE: readonly ProviderKind[] = ["claude", "codex", "gemini", "opencode"];

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function firstLine(text: string): string {
  return text.trim().split("\n")[0]?.trim().slice(0, 120) ?? "";
}

function withEffort(provider: Provider, effort: string): Provider {
  const { effort: _, ...rest } = provider;
  return effort ? { ...rest, effort } : rest;
}

export class Maker {
  private host: Host;
  private turns = new Turns();
  private cancel: Cancel | null = null;
  private watch: number | null = null;
  private history: History;
  private listing = new Map<string, Cancel>();
  leases = new Leases();
  view: View = {
    ready: false,
    section: "make",
    target: "extension",
    providers: [],
    keyHints: {},
    status: {},
    models: {},
    selected: null,
    busy: null,
    progress: "",
    startedAt: null,
    error: null,
    notice: null,
    result: null,
    history: [],
    accountDirs: [],
  };
  private starting: Promise<void> | null = null;

  constructor(host: Host) {
    this.host = host;
    this.history = new History(host.kv, host.files);
  }

  private changed(patch: Partial<View> = {}): void {
    this.view = { ...this.view, ...patch };
    this.leases.notify(this.host.now());
  }

  attach(listener: () => void): number {
    return this.leases.attach(listener, this.host.now());
  }

  beat(lease: number): void {
    this.leases.beat(lease, this.host.now());
  }

  start(): Promise<void> {
    if (!this.starting) {
      this.starting = this.load().catch((error: unknown) => {
        this.changed({ ready: true, error: `Agent couldn't load its settings: ${messageOf(error)}` });
      });
    }
    return this.starting;
  }

  private async load(): Promise<void> {
    const providers = normalizeProviders(await this.host.kv.get(PROVIDERS_KEY));
    const stored = await this.host.kv.get(SELECTED_KEY);
    const selected = providers.find((provider) => provider.id === stored)?.id ?? providers[0]?.id ?? null;
    const history = await this.history.load();
    const models = storedModels(await this.host.kv.get(MODELS_KEY).catch(() => null), providers);
    const keyHints: Record<string, string> = {};
    for (const provider of providers) {
      if (!isCli(provider.kind)) keyHints[provider.id] = keyHint(await this.host.secrets.get(secretName(provider)).catch(() => null));
    }
    this.changed({ ready: true, providers, selected, history: [...history], keyHints, models });
    for (const provider of providers) {
      if (isCli(provider.kind)) void this.testProvider(provider.id);
    }
  }

  setSection(section: Section): void {
    this.changed({ section });
  }

  setTarget(target: Target): void {
    this.changed({ target, section: "make", error: null });
  }

  homeDir(): string | null {
    try {
      return this.host.fs.paths().homeDir;
    } catch {
      return null;
    }
  }

  fail(message: string): void {
    this.changed({ error: message, notice: null });
  }

  dismiss(): void {
    this.changed({ error: null, notice: null });
  }

  clearResult(): void {
    if (this.view.busy) return;
    this.changed({ result: null, error: null, notice: null });
  }

  async select(id: string): Promise<void> {
    if (!this.view.providers.some((provider) => provider.id === id)) return;
    this.changed({ selected: id });
    await this.host.kv.set(SELECTED_KEY, id);
  }

  async setModel(id: string, model: string): Promise<void> {
    const chosen = model.replace(/[\u0000-\u001f\u007f]+/g, "").trim().slice(0, 200);
    const provider = this.provider(id);
    if (!provider || provider.model === chosen) return;
    const effort = keptEffort(provider, chosen, this.view.models[id]);
    try {
      await this.persistProviders(this.view.providers.map((each) => (each.id === id ? withEffort({ ...each, model: chosen }, effort) : each)));
    } catch (error) {
      this.changed({ error: `Couldn't save the model: ${messageOf(error)}` });
    }
  }

  async setEffort(id: string, effort: string): Promise<void> {
    const provider = this.provider(id);
    if (!provider || (provider.effort ?? "") === effort) return;
    if (effort && !currentChoice(provider, this.view.models[id])?.efforts?.includes(effort)) return;
    try {
      await this.persistProviders(this.view.providers.map((each) => (each.id === id ? withEffort(each, effort) : each)));
    } catch (error) {
      this.changed({ error: `Couldn't save the effort: ${messageOf(error)}` });
    }
  }

  private setModels(id: string, list: ModelList): void {
    this.changed({ models: { ...this.view.models, [id]: list } });
  }

  private forgetModels(id: string): void {
    const models = { ...this.view.models };
    delete models[id];
    this.listing.get(id)?.cancel();
    this.listing.delete(id);
    this.changed({ models });
    this.keepModels();
  }

  private keepModels(): void {
    const kept = Object.entries(this.view.models).filter(([, list]) => list.choices.length);
    void this.host.kv.set(MODELS_KEY, Object.fromEntries(kept.map(([id, list]) => [id, list.choices]))).catch(() => {});
  }

  private modelsAge(id: string): number {
    const list = this.view.models[id];
    return list ? this.host.now() - list.at : Infinity;
  }

  readyModels(): void {
    const provider = this.provider(this.view.selected);
    if (this.view.ready && !this.view.busy && provider && isCli(provider.kind) && this.modelsAge(provider.id) >= MODELS_RENEW_MS) void this.loadModels(provider.id);
  }

  async loadModels(id: string): Promise<void> {
    const provider = this.provider(id);
    const known = this.view.models[id];
    if (!provider || this.listing.has(id) || (known && known.state !== "error" && this.modelsAge(id) < MODELS_FRESH_MS)) return;
    const at = this.host.now();
    if (!listsModels(provider.kind)) {
      this.setModels(id, { state: "ready", choices: [], error: "", at });
      return;
    }
    const choices = known?.choices ?? [];
    const cancel = new Cancel();
    this.listing.set(id, cancel);
    this.setModels(id, { state: choices.length ? "ready" : "loading", choices, error: "", at });
    this.timeout(cancel, TEST_TIMEOUT_MS, "It didn't answer within 20 seconds.");
    let list: ModelList;
    try {
      const fetched = await this.fetchModels(provider, cancel);
      list = fetched.length ? { state: "ready", choices: fetched, error: "", at } : { state: "error", choices, error: `${provider.name} didn't list any models.`, at };
    } catch (error) {
      list = { state: "error", choices, error: messageOf(error), at };
    } finally {
      cancel.cancel();
    }
    if (this.listing.get(id) !== cancel) return;
    this.listing.delete(id);
    this.setModels(id, list);
    if (list.state === "ready") this.keepModels();
  }

  private async fetchModels(provider: Provider, cancel: Cancel): Promise<ModelChoice[]> {
    const plan = modelsPlan(provider);
    if (plan) {
      try {
        const run = await this.host.processes.run({ ...plan, env: cliEnv(provider) }, cancel);
        if (run.code !== 0) throw new ProviderError(firstLine(run.stderr) || `${plan.command} couldn't list its models.`);
        return modelsFromCli(provider.kind, run.stdout);
      } catch (error) {
        throw new ProviderError(missingProblem(provider, messageOf(error)));
      }
    }
    const key = await this.host.secrets.get(secretName(provider));
    try {
      const reply = await this.host.net.request(modelsRequest(provider, key), TEST_TIMEOUT_MS, cancel);
      return modelsFromApi(provider, reply.status, reply.body);
    } catch (error) {
      throw new ProviderError(redact(messageOf(error), key));
    }
  }

  private provider(id: string | null): Provider | null {
    return this.view.providers.find((provider) => provider.id === id) ?? null;
  }

  private setStatus(id: string, status: ProviderStatus): void {
    this.changed({ status: { ...this.view.status, [id]: status } });
  }

  private async persistProviders(providers: Provider[]): Promise<void> {
    await this.host.kv.set(PROVIDERS_KEY, providers);
    const selected = providers.some((provider) => provider.id === this.view.selected) ? this.view.selected : providers[0]?.id ?? null;
    if (selected !== this.view.selected) await this.host.kv.set(SELECTED_KEY, selected);
    this.changed({ providers, selected });
  }

  draftFor(kind: ProviderKind): ProviderDraft {
    const fresh = newProvider(kind, "", this.view.providers);
    return { id: null, kind, name: fresh.name, model: fresh.model, baseUrl: fresh.baseUrl, commandLine: [], configDir: "", key: null, removeKey: false };
  }

  draftOf(id: string): ProviderDraft | null {
    const provider = this.provider(id);
    if (!provider) return null;
    return { id, kind: provider.kind, name: provider.name, model: provider.model, baseUrl: provider.baseUrl, commandLine: [...provider.command], configDir: tildePath(provider.configDir ?? "", this.homeDir()), key: null, removeKey: false };
  }

  async saveProvider(draft: ProviderDraft): Promise<boolean> {
    const name = draft.name.replace(/[\u0000-\u001f\u007f]+/g, " ").trim().slice(0, 60);
    if (!name) {
      this.changed({ error: "Give the provider a name." });
      return false;
    }
    const key = draft.key?.trim() ?? "";
    const storedKey = draft.id ? (await this.host.secrets.get(secretName({ id: draft.id })).catch(() => null)) ?? "" : "";
    const willHaveKey = key !== "" || (!draft.removeKey && storedKey !== "");
    if (draft.kind === "custom-api") {
      const problem = baseUrlProblem(draft.baseUrl, willHaveKey);
      if (problem) {
        this.changed({ error: problem });
        return false;
      }
      if (!draft.model.trim()) {
        this.changed({ error: "Enter the model name your server uses." });
        return false;
      }
    }
    if (draft.kind === "custom-cli" && draft.commandLine.length === 0) {
      this.changed({ error: "Enter the command to run, like my-ai --print." });
      return false;
    }
    if (!isCli(draft.kind) && KINDS[draft.kind].keyRequired && !willHaveKey) {
      this.changed({ error: `${KINDS[draft.kind].label} needs an API key.` });
      return false;
    }
    let configDir = "";
    try {
      if (draft.kind === "claude") configDir = accountDir(draft.configDir, this.homeDir());
    } catch (error) {
      this.changed({ error: messageOf(error) });
      return false;
    }
    const id = draft.id ?? newId(this.host.random);
    const before = this.provider(draft.id);
    const model = draft.model.replace(/[\u0000-\u001f\u007f]+/g, "").trim().slice(0, 200);
    const effort = before?.kind === draft.kind && before.model === model ? before.effort : "";
    const provider: Provider = {
      id,
      kind: draft.kind,
      name,
      model,
      ...(effort ? { effort } : {}),
      baseUrl: draft.kind === "custom-api" ? draft.baseUrl.trim() : KINDS[draft.kind].baseUrl,
      command: draft.kind === "custom-cli" || draft.kind === "claude" ? draft.commandLine.slice(0, 64) : [],
      ...(configDir ? { configDir } : {}),
    };
    try {
      if (!isCli(provider.kind)) {
        if (key) await this.host.secrets.set(secretName(provider), key);
        else if (draft.removeKey) await this.host.secrets.remove(secretName(provider));
      }
      const exists = this.view.providers.some((each) => each.id === id);
      const providers = exists ? this.view.providers.map((each) => (each.id === id ? provider : each)) : [...this.view.providers, provider];
      await this.persistProviders(providers);
      this.forgetModels(id);
      const keyHints = { ...this.view.keyHints };
      if (!isCli(provider.kind)) keyHints[id] = keyHint(key || (draft.removeKey ? null : storedKey || null));
      const selected = this.view.selected ?? id;
      this.changed({ keyHints, selected, error: null, notice: `Saved ${name}.` });
      if (selected === id) await this.host.kv.set(SELECTED_KEY, id);
      if (isCli(provider.kind)) void this.testProvider(id);
      return true;
    } catch (error) {
      this.changed({ error: `Couldn't save the provider: ${messageOf(error)}` });
      return false;
    }
  }

  async removeProvider(id: string): Promise<void> {
    const provider = this.provider(id);
    if (!provider) return;
    try {
      if (!isCli(provider.kind)) await this.host.secrets.remove(secretName(provider)).catch(() => {});
      await this.persistProviders(this.view.providers.filter((each) => each.id !== id));
      this.forgetModels(id);
      const keyHints = { ...this.view.keyHints };
      delete keyHints[id];
      const status = { ...this.view.status };
      delete status[id];
      this.changed({ keyHints, status, notice: `Removed ${provider.name}.` });
    } catch (error) {
      this.changed({ error: `Couldn't remove the provider: ${messageOf(error)}` });
    }
  }

  private timeout(cancel: Cancel, ms: number, reason: string): void {
    this.host.timers.setTimeout(() => cancel.cancel(reason), ms);
  }

  private async version(provider: Provider): Promise<ProviderStatus> {
    const cancel = new Cancel();
    this.timeout(cancel, TEST_TIMEOUT_MS, "It didn't answer within 20 seconds.");
    try {
      const plan = versionPlan(provider);
      const run = await this.host.processes.run({ command: plan.command, args: plan.args, stdin: null, env: cliEnv(provider) }, cancel);
      if (run.code === 0) return { state: "ok", text: `Found ${firstLine(run.stdout) || plan.command}` };
      return { state: "error", text: firstLine(run.stderr) || `${plan.command} --version exited with code ${run.code}` };
    } catch (error) {
      const message = missingProblem(provider, messageOf(error));
      return { state: message === messageOf(error) ? "error" : "missing", text: message };
    } finally {
      cancel.cancel();
    }
  }

  private async account(provider: Provider, found: ProviderStatus): Promise<ProviderStatus> {
    const signedOut: ProviderStatus = { state: "error", text: `Not signed in. ${signInFix(provider)}` };
    if (provider.configDir && !(await this.host.fs.exists(provider.configDir).catch(() => true))) return signedOut;
    const cancel = new Cancel();
    this.timeout(cancel, TEST_TIMEOUT_MS, "It didn't answer within 20 seconds.");
    try {
      const [command = "claude", ...prefix] = programOf(provider);
      const run = await this.host.processes.run({ command, args: [...prefix, "auth", "status"], stdin: null, env: cliEnv(provider) }, cancel);
      const account = accountOf(run.stdout);
      if (!account) return found;
      if (!account.signedIn) return signedOut;
      return account.who ? { state: "ok", text: `${account.who} · ${found.text}` } : found;
    } catch {
      return found;
    } finally {
      cancel.cancel();
    }
  }

  async findAccounts(): Promise<void> {
    const home = this.homeDir();
    if (!home) return;
    const entries = await this.host.fs.readDir(home).catch(() => []);
    const accountDirs: string[] = [];
    for (const { name } of [...entries].sort((a, b) => a.name.localeCompare(b.name))) {
      if (!/^\.claude.+/.test(name)) continue;
      const dir = joinPath(home, name);
      if (await this.host.fs.exists(joinPath(dir, ".claude.json")).catch(() => false)) accountDirs.push(tildePath(dir, home));
    }
    this.changed({ accountDirs });
  }

  async testProvider(id: string): Promise<void> {
    const provider = this.provider(id);
    if (!provider) return;
    this.setStatus(id, { state: "checking", text: isCli(provider.kind) ? "Looking for it…" : "Testing…" });
    if (isCli(provider.kind)) {
      const found = await this.version(provider);
      this.setStatus(id, provider.kind === "claude" && found.state === "ok" ? await this.account(provider, found) : found);
      return;
    }
    const cancel = new Cancel();
    this.timeout(cancel, TEST_TIMEOUT_MS, "It didn't answer within 20 seconds.");
    let key: string | null = null;
    try {
      key = await this.host.secrets.get(secretName(provider));
      const reply = await this.host.net.request(testRequest(provider, key), TEST_TIMEOUT_MS, cancel);
      this.setStatus(id, { state: "ok", text: testAnswer(provider, reply.status, reply.body) });
    } catch (error) {
      this.setStatus(id, { state: "error", text: redact(messageOf(error), key) });
    } finally {
      cancel.cancel();
    }
  }

  async detect(): Promise<void> {
    if (this.view.busy) return;
    this.changed({ busy: "Looking for installed AI tools…", error: null, notice: null });
    const found: Provider[] = [];
    let providers = this.view.providers;
    for (const kind of DETECTABLE) {
      if (providers.some((provider) => provider.kind === kind)) continue;
      const candidate = newProvider(kind, newId(this.host.random), providers);
      const status = await this.version(candidate);
      if (status.state === "ok") {
        found.push(candidate);
        providers = [...providers, candidate];
        this.view.status = { ...this.view.status, [candidate.id]: status };
      }
    }
    try {
      if (found.length) await this.persistProviders(providers);
      if (!this.view.selected && found[0]) await this.select(found[0].id);
      this.changed({
        busy: null,
        notice: found.length ? `Added ${found.map((provider) => provider.name).join(", ")}.` : "Didn't find Claude Code, Codex, Gemini CLI or OpenCode on your login PATH.",
      });
    } catch (error) {
      this.changed({ busy: null, error: `Couldn't save the providers: ${messageOf(error)}` });
    }
  }

  stop(reason = "Stopped."): boolean {
    const running = this.cancel !== null && !this.cancel.cancelled;
    this.turns.cancel();
    if (this.cancel) this.cancel.cancel(reason);
    this.cancel = null;
    this.stopWatch();
    if (running) this.changed({ busy: null, progress: "", startedAt: null, notice: reason });
    return running;
  }

  private stopWatch(): void {
    if (this.watch !== null) this.host.timers.clearInterval(this.watch);
    this.watch = null;
  }

  private startWatch(token: number): void {
    this.stopWatch();
    this.watch = this.host.timers.setInterval(() => {
      if (!this.turns.live(token)) {
        this.stopWatch();
        return;
      }
      if (this.leases.orphaned(this.host.now())) this.stop("Stopped because the Agent panel closed.");
    }, WATCH_MS);
  }

  private async ask(provider: Provider, system: string, prompt: string, cancel: Cancel, token: number, onText: (text: string) => void = () => {}): Promise<string> {
    const read = replyReader(provider, onText);
    const progress = (received: number, data: string) => {
      read(data);
      if (this.turns.live(token)) this.changed({ progress: `Receiving the answer… ${sizeLabel(received)}` });
    };
    if (isCli(provider.kind)) {
      const paths = this.host.fs.paths();
      const work = joinPath(paths.storageDir, "work");
      await this.host.fs.mkdir(work, { recursive: true });
      const answerFile = joinPath(work, `answer-${token}.txt`);
      const plan = cliPlan(provider, system, prompt, answerFile);
      let run;
      try {
        run = await this.host.processes.run(
          { command: plan.command, args: plan.args, stdin: plan.stdin, cwd: work, env: cliEnv(provider) },
          cancel,
          progress,
        );
      } catch (error) {
        if (plan.outputFile) await this.host.fs.remove(plan.outputFile, { recursive: false }).catch(() => {});
        if (error instanceof Cancelled) throw error;
        throw new ProviderError(missingProblem(provider, messageOf(error)));
      }
      try {
        let fileText: string | null = null;
        if (plan.outputFile && (await this.host.fs.exists(plan.outputFile))) {
          fileText = await this.host.fs.readText(plan.outputFile).catch(() => null);
        }
        const answer = cliAnswer(plan, run.stdout, fileText);
        const problem = exitProblem(provider.name, run, run.stderr, answer.trim() !== "", run.stdout);
        if (problem) throw new ProviderError(problem);
        return answer;
      } finally {
        if (plan.outputFile) await this.host.fs.remove(plan.outputFile, { recursive: false }).catch(() => {});
      }
    }
    const key = await this.host.secrets.get(secretName(provider));
    try {
      const reply = await this.host.net.request(apiRequest(provider, key, system, prompt), MAKE_TIMEOUT_MS, cancel, progress);
      return apiAnswer(provider, reply.status, reply.body);
    } catch (error) {
      if (error instanceof Cancelled) throw error;
      throw new ProviderError(redact(messageOf(error), key));
    }
  }

  private async destination(checked: Checked, entry: Entry | null): Promise<Destination> {
    if (checked.target === "extension") return extensionDestination(this.host.fs, checked, entry);
    return pluginDestination(this.host.fs, checked, entry);
  }

  private async preview(checked: Checked, entry: Entry | null, site: string | null): Promise<Pick<Result, "changes" | "destination" | "blocked">> {
    if (checked.target === "boost") {
      const live = site ? await readBoost(this.host.browser, site).catch(() => null) : null;
      const changes: Change[] = [];
      for (const [path, content, before] of [
        ["boost.css", checked.css, live?.css ?? ""],
        ["boost.js", checked.js, live?.js ?? ""],
      ] as const) {
        if (!content && !before) continue;
        const kind = !content ? "removed" : !before ? "new" : before === content ? "same" : "changed";
        changes.push({ path, size: byteLength(content), kind });
      }
      return { changes, destination: site ?? "", blocked: site ? null : "Open the website first." };
    }
    try {
      const target = await this.destination(checked, entry);
      const previous = entry ? entry.files.map((file) => file.path) : [];
      const changes = await planChanges(this.host.fs, target.dir, checked.bundle.files, previous);
      return { changes, destination: target.dir, blocked: null };
    } catch (error) {
      const changes = checked.bundle.files.map((file) => ({ path: file.path, size: byteLength(file.content), kind: "new" as const }));
      return { changes, destination: "", blocked: messageOf(error) };
    }
  }

  async answer(system: string, prompt: string, cancel: Cancel, onText: (text: string) => void = () => {}): Promise<string> {
    const provider = this.provider(this.view.selected);
    if (!provider) throw new ProviderError("Add a provider first, under Providers.");
    return this.ask(provider, system, prompt, cancel, -1, onText);
  }

  showIn(madeBy: string): void {
    if (this.view.result) this.changed({ result: { ...this.view.result, madeBy } });
  }

  async showResult(bundle: Bundle, target: Target, site: string | null, madeBy: string, base: Result | null = null): Promise<Result | null> {
    const provider = this.provider(this.view.selected);
    try {
      const entry = base?.entryId ? this.history.get(base.entryId) : null;
      const checked = validateBundle(bundle, target, { pluginId: base?.checked.pluginId ?? null });
      const preview = await this.preview(checked, entry, target === "boost" ? site : null);
      const result: Result = { madeBy, checked, entryId: entry?.id ?? null, ...preview, applied: false, jsEnabled: false, site: target === "boost" ? site : null, providerName: provider?.name ?? "" };
      this.changed({ result, error: null, notice: null });
      return result;
    } catch (error) {
      this.changed({ error: messageOf(error) });
      return null;
    }
  }

  make(description: string, includeTab: boolean): Promise<void> {
    return this.run(description, includeTab);
  }

  private async run(description: string, includeTab: boolean): Promise<void> {
    const text = description.trim();
    if (!text || this.view.busy) return;
    const provider = this.provider(this.view.selected);
    if (!provider) {
      this.changed({ error: "Add a provider first, under Providers.", section: "providers" });
      return;
    }
    const target = this.view.target;
    const tab = this.host.activeTab();
    const site = target === "boost" ? siteOf(tab?.url) : null;
    if (target === "boost" && !site) {
      this.changed({ error: "Open a website first. Boosts work on websites." });
      return;
    }
    const token = this.turns.begin();
    const cancel = new Cancel();
    this.cancel = cancel;
    const started = this.host.now();
    this.changed({ busy: `Asking ${provider.name}…`, progress: "", startedAt: started, error: null, notice: null, section: "make" });
    try {
      let boost: BoostContext = null;
      if (target === "boost" && site) {
        const live = await readBoost(this.host.browser, site).catch(() => null);
        boost = { site, css: live?.css ?? "", js: live?.js ?? "" };
      } else {
        await Promise.resolve();
      }
      if (!this.turns.live(token)) return;
      this.startWatch(token);
      const prompt = userPrompt({
        target,
        description: text,
        tab: target === "boost" || includeTab ? (tab ? { url: tab.url, title: tab.title } : null) : null,
        boost,
      });
      const answer = await this.ask(provider, systemPrompt(target), prompt, cancel, token);
      if (!this.turns.live(token)) return;
      this.changed({ progress: "Checking the files…" });
      const checked = validateBundle(parseBundle(answer), target, {});
      const preview = await this.preview(checked, null, site);
      if (!this.turns.live(token)) return;
      const result: Result = {
        checked,
        entryId: null,
        ...preview,
        applied: false,
        jsEnabled: false,
        site,
        providerName: provider.name,
      };
      this.changed({ result, busy: null, progress: "", startedAt: null });
    } catch (error) {
      if (!this.turns.live(token)) return;
      if (error instanceof Cancelled) {
        this.changed({ busy: null, progress: "", startedAt: null, notice: error.message });
        return;
      }
      this.changed({ busy: null, progress: "", startedAt: null, error: messageOf(error) });
    } finally {
      if (this.turns.live(token)) {
        this.cancel = null;
        this.stopWatch();
      }
    }
  }

  private newEntryId(): string {
    return newId(this.host.random).slice(1);
  }

  private entryFor(result: Result, location: string, existing: Entry | null, patch: Partial<Entry>): Entry {
    const now = this.host.now();
    const bundle = result.checked.bundle;
    return {
      id: existing?.id ?? this.newEntryId(),
      target: result.checked.target,
      name: bundle.name,
      summary: bundle.summary,
      providerName: result.providerName,
      createdAt: existing?.createdAt ?? now,
      updatedAt: now,
      location,
      files: bundle.files.map((file) => ({ path: file.path, size: byteLength(file.content) })),
      installed: existing?.installed ?? false,
      extensionId: existing?.extensionId ?? null,
      previousBoost: existing?.previousBoost,
      ...patch,
    };
  }

  async commit(): Promise<void> {
    const result = this.view.result;
    if (!result || this.view.busy || result.blocked) return;
    const target = result.checked.target;
    this.changed({ busy: target === "extension" ? "Installing…" : target === "boost" ? "Applying…" : "Saving…", error: null, notice: null });
    try {
      const saved = target === "boost" ? await this.commitBoost(result) : await this.commitFolder(result);
      await this.history.put(saved.entry, result.checked.bundle);
      const fresh = { ...result, entryId: saved.entry.id, applied: true, changes: result.changes.filter((change) => change.kind !== "removed").map((change) => ({ ...change, kind: "same" as const })) };
      this.changed({ busy: null, result: fresh, history: [...this.history.entries], notice: saved.notice });
    } catch (error) {
      this.changed({ busy: null, history: [...this.history.entries], error: messageOf(error) });
    }
  }

  private async commitFolder(result: Result): Promise<{ entry: Entry; notice: string }> {
    const checked = result.checked;
    const existing = result.entryId ? this.history.get(result.entryId) : null;
    const destination = await this.destination(checked, existing);
    const changes = await planChanges(this.host.fs, destination.dir, checked.bundle.files, existing ? existing.files.map((file) => file.path) : []);
    const removed = changes.filter((change) => change.kind === "removed").map((change) => change.path);
    await writeBundle(this.host.fs, destination, checked.bundle.files, removed);
    const home = this.host.fs.paths().homeDir;
    const shown = tildePath(destination.dir, home);
    if (checked.target === "plugin") {
      const entry = this.entryFor(result, destination.dir, existing, { installed: true });
      return { entry, notice: `Saved to ${shown}. Turn it on in Settings › Plugins after reviewing what it asks for.` };
    }
    let extensionId = existing?.extensionId ?? null;
    try {
      extensionId = (await installExtension(this.host.engine, destination.dir)) ?? extensionId ?? (await findExtension(this.host.engine, destination.dir));
    } catch (error) {
      const reloaded = extensionId ? await reloadExtension(this.host.engine, extensionId, destination.dir) : false;
      if (!reloaded) {
        await this.history.put(this.entryFor(result, destination.dir, existing, { installed: false, extensionId }), checked.bundle);
        throw error;
      }
    }
    const entry = this.entryFor(result, destination.dir, existing, { installed: true, extensionId });
    return { entry, notice: `Installed ${checked.bundle.name} from ${shown}.` };
  }

  private async commitBoost(result: Result): Promise<{ entry: Entry; notice: string }> {
    const site = result.site;
    if (!site) throw new Error("Open the website first.");
    const existing = (result.entryId ? this.history.get(result.entryId) : null) ?? this.history.entries.find((entry) => entry.target === "boost" && entry.location === site) ?? null;
    let previousBoost: PreviousBoost | undefined = existing?.previousBoost;
    if (previousBoost === undefined || !existing?.installed) {
      const live = await readBoost(this.host.browser, site);
      previousBoost = live ? { css: live.css, js: live.js, jsEnabled: live.jsEnabled, enabled: live.enabled } : null;
    }
    const jsEnabled = result.jsEnabled && result.checked.js.trim() !== "";
    await applyBoost(this.host.browser, site, result.checked.css, result.checked.js, jsEnabled);
    const entry = this.entryFor(result, site, existing, { installed: true, previousBoost });
    const note = result.checked.js.trim() && !jsEnabled ? " Its JavaScript is off until you turn on Run JavaScript." : "";
    return { entry, notice: `Applied the Boost to ${site}.${note}` };
  }

  async setJavaScript(enabled: boolean): Promise<void> {
    const result = this.view.result;
    if (!result || result.checked.target !== "boost" || !result.checked.js.trim() || this.view.busy) return;
    this.changed({ result: { ...result, jsEnabled: enabled } });
    if (!result.applied || !result.site) return;
    try {
      await applyBoost(this.host.browser, result.site, result.checked.css, result.checked.js, enabled);
      this.changed({ notice: enabled ? `JavaScript is on for ${result.site}. It runs from the next page load.` : `JavaScript is off for ${result.site}.` });
    } catch (error) {
      this.changed({ result: { ...result, jsEnabled: !enabled }, error: messageOf(error) });
    }
  }

  async openFolder(): Promise<void> {
    const result = this.view.result;
    const dir = result?.destination;
    if (!result || !dir || result.checked.target === "boost") return;
    try {
      if (!(await this.host.fs.exists(dir))) {
        this.changed({ error: `${TARGETS[result.checked.target].action} it first; the folder doesn't exist yet.` });
        return;
      }
      await this.host.openTab(fileUrl(dir));
    } catch (error) {
      this.changed({ error: `Couldn't open the folder: ${messageOf(error)}` });
    }
  }

  async openEntry(id: string): Promise<void> {
    if (this.view.busy) return;
    const entry = this.history.get(id);
    if (!entry) return;
    const bundle = await this.history.bundle(id);
    if (!bundle) {
      this.changed({ error: "Agent no longer has the files for this one." });
      return;
    }
    try {
      const pluginId = entry.target === "plugin" ? entry.location.slice(entry.location.lastIndexOf("/") + 1) : null;
      const checked = validateBundle(bundle, entry.target, { pluginId });
      const site = entry.target === "boost" ? entry.location : null;
      const preview = await this.preview(checked, entry, site);
      const live = site ? await readBoost(this.host.browser, site).catch(() => null) : null;
      this.changed({
        section: "make",
        target: entry.target,
        error: null,
        notice: null,
        result: {
          checked,
          entryId: entry.id,
          ...preview,
          applied: entry.installed && preview.changes.every((change) => change.kind === "same"),
          jsEnabled: live?.jsEnabled === true,
          site,
          providerName: entry.providerName,
        },
      });
    } catch (error) {
      this.changed({ error: messageOf(error) });
    }
  }

  async removeEntry(id: string): Promise<void> {
    if (this.view.busy) return;
    const entry = this.history.get(id);
    if (!entry) return;
    this.changed({ busy: `Removing ${entry.name}…`, error: null, notice: null });
    try {
      const paths = this.host.fs.paths();
      if (entry.target === "extension") {
        const extensionId = entry.extensionId ?? (await findExtension(this.host.engine, entry.location));
        if (extensionId) await uninstallExtension(this.host.engine, extensionId);
        await deleteFolder(this.host.fs, extensionsRoot(paths), entry.location);
      } else if (entry.target === "plugin") {
        await deleteFolder(this.host.fs, pluginsRoot(paths), entry.location);
      } else if (entry.installed) {
        await restoreBoost(this.host.browser, entry.location, entry.previousBoost);
      }
      await this.history.remove(id);
      const result = this.view.result?.entryId === id ? null : this.view.result;
      this.changed({ busy: null, result, history: [...this.history.entries], notice: `Removed ${entry.name}.` });
    } catch (error) {
      this.changed({ busy: null, error: messageOf(error) });
    }
  }

  async forgetEntry(id: string): Promise<void> {
    if (this.view.busy) return;
    await this.history.remove(id);
    const result = this.view.result?.entryId === id ? { ...this.view.result, entryId: null } : this.view.result;
    this.changed({ result, history: [...this.history.entries] });
  }
}
