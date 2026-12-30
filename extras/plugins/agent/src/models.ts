import { KINDS, ProviderError, isCli, statusProblem } from "./providers.ts";
import type { Provider, ProviderKind } from "./providers.ts";

export type ModelChoice = { id: string; label: string };
export type ModelList = { state: "loading" | "ready" | "error"; choices: ModelChoice[]; error: string };

export const MAX_CHOICES = 1000;
export const SHOWN_CHOICES = 40;
export const DEFAULT_CHOICE: ModelChoice = { id: "", label: "Default" };

const CLAUDE_ALIASES: readonly ModelChoice[] = [
  { id: "fable", label: "Fable" },
  { id: "opus", label: "Opus" },
  { id: "sonnet", label: "Sonnet" },
  { id: "haiku", label: "Haiku" },
];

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
    out.push({ id: choice.id, label: choice.label || choice.id });
    if (out.length >= MAX_CHOICES) break;
  }
  return out;
}

export function fixedModels(kind: ProviderKind): ModelChoice[] | null {
  if (kind === "claude") return [...CLAUDE_ALIASES];
  if (kind === "gemini" || kind === "custom-cli") return [];
  return null;
}

export function modelsPlan(kind: ProviderKind): { command: string; args: string[] } | null {
  if (kind === "codex") return { command: "codex", args: ["debug", "models"] };
  if (kind === "opencode") return { command: "opencode", args: ["models"] };
  return null;
}

export function modelsFromCli(kind: ProviderKind, stdout: string): ModelChoice[] {
  if (kind === "codex") {
    let parsed: unknown = null;
    try {
      parsed = JSON.parse(stdout);
    } catch {
      return [];
    }
    const models = fields(parsed).models;
    if (!Array.isArray(models)) return [];
    return unique(
      models
        .map(fields)
        .filter((model) => model.visibility === undefined || model.visibility === "list")
        .map((model) => ({ id: word(model.slug), label: word(model.display_name) })),
    );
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
  const known = list?.choices ?? fixedModels(provider.kind) ?? [];
  const usual = isCli(provider.kind) ? DEFAULT_CHOICE : { id: KINDS[provider.kind].defaultModel, label: KINDS[provider.kind].defaultModel };
  const head = usual.id === "" && !isCli(provider.kind) ? [] : known.some((choice) => choice.id === usual.id) ? [] : [usual];
  const chosen = provider.model.trim();
  const own = chosen && ![...head, ...known].some((choice) => choice.id === chosen) ? [{ id: chosen, label: chosen }] : [];
  return [...head, ...own, ...known];
}

export function matchingModels(choices: ModelChoice[], query: string): ModelChoice[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return choices;
  return choices.filter((choice) => {
    const text = `${choice.label} ${choice.id}`.toLowerCase();
    return words.every((each) => text.includes(each));
  });
}

export function modelLabel(provider: Provider, list: ModelList | undefined): string {
  if (provider.kind === "custom-cli") return "";
  const id = provider.model.trim() || KINDS[provider.kind].defaultModel;
  return offeredModels(provider, list).find((choice) => choice.id === id)?.label ?? id;
}

export function chosenModel(provider: Provider, list: ModelList | undefined): string {
  const model = modelLabel(provider, list);
  return model === DEFAULT_CHOICE.label ? "" : model;
}

export function choiceLabel(provider: Provider, list: ModelList | undefined): string {
  const model = chosenModel(provider, list);
  return model ? `${provider.name} · ${model}` : provider.name;
}
