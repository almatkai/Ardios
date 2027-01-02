import { ProviderError, isCli, isEffort, programOf, statusProblem } from "./providers.ts";
import type { Provider, ProviderKind } from "./providers.ts";

export type ModelChoice = { id: string; label: string; note?: string; efforts?: string[]; older?: boolean };
export type ModelList = { state: "loading" | "ready" | "error"; choices: ModelChoice[]; error: string; at: number };

export const MAX_CHOICES = 1000;
export const SHOWN_CHOICES = 40;
export const DEFAULT_CHOICE: ModelChoice = { id: "", label: "Default" };

const NOT_CHAT = /embed|whisper|tts|dall-e|moderation|image|audio|realtime|transcribe|sora|babbage|davinci/i;

type Fields = { [key: string]: unknown };

function fields(value: unknown): Fields {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Fields) : {};
}

function word(value: unknown): string {
  return typeof value === "string" ? value.replace(/[\u0000-\u001f\u007f]+/g, " ").trim().slice(0, 200) : "";
}

function unique(choices: ModelChoice[]): ModelChoice[] {
  const seen = new Set<string>();
  const out: ModelChoice[] = [];
  for (const choice of choices) {
    if (!choice.id || seen.has(choice.id)) continue;
    seen.add(choice.id);
    out.push({ ...choice, label: choice.label || choice.id });
    if (out.length >= MAX_CHOICES) break;
  }
  return out;
}

export function listsModels(kind: ProviderKind): boolean {
  return kind !== "gemini" && kind !== "custom-cli";
}

export function lacksModel(provider: Provider): boolean {
  return !isCli(provider.kind) && provider.model.trim() === "";
}

export function storedModels(stored: unknown, providers: Provider[]): Record<string, ModelList> {
  const out: Record<string, ModelList> = {};
  for (const { id, kind } of providers) {
    const kept = fields(stored)[id];
    if (!Array.isArray(kept) || !listsModels(kind)) continue;
    const read = kept.slice(0, MAX_CHOICES).map(fields).map((choice) => ({
      id: word(choice.id),
      label: word(choice.label),
      ...(word(choice.note) ? { note: word(choice.note) } : {}),
      ...effortsOf(Array.isArray(choice.efforts) ? choice.efforts : []),
      ...(choice.older === true ? { older: true } : {}),
    }));
    const usual = isCli(kind) ? read.find((choice) => choice.id === "") : undefined;
    const choices = [...(usual ? [{ ...usual, label: DEFAULT_CHOICE.label }] : []), ...unique(read)];
    if (choices.length) out[id] = { state: "ready", choices, error: "", at: 0 };
  }
  return out;
}

const CLAUDE_LIST_REQUEST = `${JSON.stringify({ type: "control_request", request_id: "models", request: { subtype: "initialize" } })}\n`;

export function modelsPlan(provider: Provider): { command: string; args: string[]; stdin: string | null } | null {
  if (provider.kind === "claude") {
    const [command = "claude", ...prefix] = programOf(provider);
    return {
      command,
      args: [
        ...prefix,
        "-p",
        "--verbose",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--no-session-persistence",
        "--strict-mcp-config",
        "--setting-sources=",
        "--disable-slash-commands",
        "--tools",
        "",
      ],
      stdin: CLAUDE_LIST_REQUEST,
    };
  }
  if (provider.kind === "codex") return { command: "codex", args: ["debug", "models"], stdin: null };
  if (provider.kind === "opencode") return { command: "opencode", args: ["models"], stdin: null };
  return null;
}

function effortsOf(levels: unknown[]): { efforts?: string[] } {
  const efforts = [...new Set(levels.filter(isEffort))];
  return efforts.length ? { efforts } : {};
}

function versionedName(model: Fields): string {
  const name = word(model.displayName);
  if (/\d/.test(name)) return name;
  const described = word(model.description).split(" · ")[0]!.trim();
  return /^[A-Z][a-z]+ \d+(\.\d+)*$/.test(described) ? described : name;
}

function claudeModels(stdout: string): ModelChoice[] {
  for (const line of stdout.split(/\r?\n/)) {
    let message: Fields;
    try {
      message = fields(JSON.parse(line));
    } catch {
      continue;
    }
    const models = fields(fields(message.response).response).models;
    if (message.type !== "control_response" || !Array.isArray(models)) continue;
    const listed = models.map(fields).map((model) => ({ model, id: word(model.value), name: versionedName(model) }));
    const usual = listed.find((each) => each.id === "default");
    const same = usual && listed.find((each) => each !== usual && word(each.model.resolvedModel) !== "" && each.model.resolvedModel === usual.model.resolvedModel);
    const note = same?.name ?? (usual && /\d/.test(usual.name) ? usual.name : "");
    const efforts = (model: Fields) => effortsOf(Array.isArray(model.supportedEffortLevels) ? model.supportedEffortLevels : []);
    const named = unique(
      listed.filter((each) => each !== usual).map((each) => ({ id: each.id, label: each.name, ...efforts(each.model), ...(each.model.overflow === true ? { older: true } : {}) })),
    );
    return usual && named.length ? [{ ...DEFAULT_CHOICE, ...(note ? { note } : {}), ...efforts(usual.model) }, ...named] : named;
  }
  return [];
}

export function modelsFromCli(kind: ProviderKind, stdout: string): ModelChoice[] {
  if (kind === "claude") return claudeModels(stdout);
  if (kind === "codex") {
    let parsed: unknown = null;
    try {
      parsed = JSON.parse(stdout);
    } catch {
      return [];
    }
    const models = fields(parsed).models;
    if (!Array.isArray(models)) return [];
    const named = unique(
      models
        .map(fields)
        .filter((model) => model.visibility === undefined || model.visibility === "list")
        .map((model) => ({
          id: word(model.slug),
          label: word(model.display_name),
          ...effortsOf(Array.isArray(model.supported_reasoning_levels) ? model.supported_reasoning_levels.map((level) => fields(level).effort) : []),
        })),
    );
    const shared = named[0]?.efforts?.filter((effort) => named.every((each) => each.efforts?.includes(effort))) ?? [];
    return shared.length ? [{ ...DEFAULT_CHOICE, efforts: shared }, ...named] : named;
  }
  return unique(
    stdout
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => /^[\w.@-]+\/\S+$/.test(line))
      .map((line) => ({ id: line, label: line })),
  );
}

export function modelsFromApi(provider: Provider, status: number, body: string): ModelChoice[] {
  const problem = statusProblem(provider, status, body);
  if (problem) throw new ProviderError(problem);
  let parsed: Fields;
  try {
    parsed = fields(JSON.parse(body));
  } catch {
    throw new ProviderError(`${provider.name} sent a model list Agent couldn't read.`);
  }
  if (provider.kind === "gemini-api") {
    const models = Array.isArray(parsed.models) ? parsed.models.map(fields) : [];
    return unique(
      models
        .filter((model) => !Array.isArray(model.supportedGenerationMethods) || model.supportedGenerationMethods.includes("generateContent"))
        .map((model) => ({ id: word(model.name).replace(/^models\//, ""), label: word(model.displayName) })),
    );
  }
  const models = Array.isArray(parsed.data) ? parsed.data.map(fields) : [];
  return unique(
    models
      .map((model) => ({ id: word(model.id), label: word(model.display_name) || word(model.name) }))
      .filter((choice) => provider.kind !== "openai" || !NOT_CHAT.test(choice.id)),
  );
}

export function offeredModels(provider: Provider, list: ModelList | undefined): ModelChoice[] {
  const known = list?.choices ?? [];
  const head = isCli(provider.kind) && !known.some((choice) => choice.id === "") ? [DEFAULT_CHOICE] : [];
  const chosen = provider.model.trim();
  const own = chosen && ![...head, ...known].some((choice) => choice.id === chosen) ? [{ id: chosen, label: chosen }] : [];
  return [...head, ...own, ...known];
}

export function matchingModels(choices: ModelChoice[], query: string): ModelChoice[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return choices;
  return choices.filter((choice) => {
    const text = `${choice.label} ${choice.id} ${choice.note ?? ""}`.toLowerCase();
    return words.every((each) => text.includes(each));
  });
}

export function currentChoice(provider: Provider, list: ModelList | undefined): ModelChoice | null {
  const id = provider.model.trim();
  return offeredModels(provider, list).find((choice) => choice.id === id) ?? null;
}

export function modelLabel(provider: Provider, list: ModelList | undefined): string {
  if (provider.kind === "custom-cli") return "";
  const choice = currentChoice(provider, list);
  return choice?.note ?? choice?.label ?? provider.model.trim();
}

const EFFORT_LABELS: Record<string, string> = { xhigh: "Extra High" };

export function effortLabel(effort: string): string {
  return EFFORT_LABELS[effort] ?? effort.charAt(0).toUpperCase() + effort.slice(1);
}

export function keptEffort(provider: Provider, model: string, list: ModelList | undefined): string {
  const effort = provider.effort ?? "";
  return currentChoice({ ...provider, model }, list)?.efforts?.includes(effort) ? effort : "";
}

export function chosenModel(provider: Provider, list: ModelList | undefined): string {
  const model = modelLabel(provider, list);
  return model === DEFAULT_CHOICE.label ? "" : model;
}

export function choiceLabel(provider: Provider, list: ModelList | undefined): string {
  const model = chosenModel(provider, list);
  return [provider.name, model, provider.effort ? effortLabel(provider.effort) : ""].filter(Boolean).join(" · ");
}
