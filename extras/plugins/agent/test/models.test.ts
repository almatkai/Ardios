import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { choiceLabel, chosenModel, effortLabel, keptEffort, lacksModel, matchingModels, modelsFromApi, modelsFromCli, offeredModels } from "../src/models.ts";
import { modelsRequest, newProvider, normalizeProviders, secretName } from "../src/providers.ts";
import { MODELS_FRESH_MS, MODELS_KEY, MODELS_RENEW_MS, Maker, PROVIDERS_KEY, SELECTED_KEY } from "../src/maker.ts";
import { fakeHost, fakeNet, until } from "./fakes.ts";
import type { Served } from "./fakes.ts";

async function makerWith(kind: string, model: string, served: Served) {
  const net = fakeNet(() => served);
  const world = fakeHost({ net: net.net });
  await world.kv.set(PROVIDERS_KEY, [{ id: "a", kind, name: "Mine", model, baseUrl: "", command: [] }]);
  await world.kv.set(SELECTED_KEY, "a");
  await world.secrets.set(secretName({ id: "a" }), "sk-secret-key-1234");
  const maker = new Maker(world.host);
  await maker.start();
  return { ...world, maker, requests: net.requests };
}

const LEVELS = ["low", "medium", "high", "xhigh", "max"];
const CLAUDE_MODELS = [
  { value: "default", resolvedModel: "claude-opus-5-6", displayName: "Default (recommended)", description: "Opus 5.6 · For complex work", supportedEffortLevels: LEVELS },
  { value: "opus", resolvedModel: "claude-opus-5-6", displayName: "Opus 5.6", description: "For complex work", supportedEffortLevels: LEVELS },
  { value: "haiku", resolvedModel: "claude-haiku-5-5", displayName: "Haiku", description: "Haiku 5.5 · Fastest" },
  { value: "claude-opus-4-6", resolvedModel: "claude-opus-4-6", displayName: "Opus 4.6", description: "For complex work", overflow: true, supportedEffortLevels: ["low", "medium", "high", "max", 7, "BAD; rm"] },
];
const claudeReply = (models: unknown) => `{"type":"system","subtype":"hook_started"}\nnot json\n${JSON.stringify({ type: "control_response", response: { subtype: "success", request_id: "models", response: { models } } })}\r\n`;

test("Claude Code's own list gives exact versions, what the default is, effort levels and older models", () => {
  const choices = modelsFromCli("claude", claudeReply(CLAUDE_MODELS));
  assert.deepEqual(choices, [
    { id: "", label: "Default", note: "Opus 5.6", efforts: LEVELS },
    { id: "opus", label: "Opus 5.6", efforts: LEVELS },
    { id: "haiku", label: "Haiku 5.5" },
    { id: "claude-opus-4-6", label: "Opus 4.6", efforts: ["low", "medium", "high", "max"], older: true },
  ]);
  const list = { state: "ready" as const, choices, error: "", at: 0 };
  const claude = newProvider("claude", "c");
  assert.equal(chosenModel(claude, list), "Opus 5.6");
  assert.equal(choiceLabel({ ...claude, model: "opus", effort: "xhigh" }, list), "Claude Code · Opus 5.6 · Extra High");
  assert.deepEqual(offeredModels(claude, list), choices);
  for (const broken of ["", "oops", claudeReply("x"), claudeReply([])]) assert.deepEqual(modelsFromCli("claude", broken), []);
});

test("an effort stays only with a model that takes it", () => {
  const list = { state: "ready" as const, choices: modelsFromCli("claude", claudeReply(CLAUDE_MODELS)), error: "", at: 0 };
  const claude = { ...newProvider("claude", "c"), model: "opus", effort: "xhigh" };
  assert.equal(keptEffort(claude, "", list), "xhigh");
  assert.equal(keptEffort(claude, "haiku", list), "");
  assert.equal(keptEffort(claude, "claude-opus-4-6", list), "");
  assert.equal(keptEffort(claude, "typed-name", list), "");
  assert.equal(effortLabel("medium"), "Medium");
  const stored = (kind: string, effort: unknown) => normalizeProviders([{ id: "a", kind, model: "m", effort }])[0]!.effort;
  assert.equal(stored("claude", "high"), "high");
  assert.equal(stored("codex", "ultra"), "ultra");
  assert.equal(stored("openai", "high"), undefined);
  for (const bad of ["--x", "a b", "", 3, null]) assert.equal(stored("claude", bad), undefined);
});

test("the maker asks Claude Code for its models, saves an effort, and drops it with the model", async () => {
  const dir = mkdtempSync(join(tmpdir(), "agent-models-"));
  try {
    const scenario = join(dir, "scenario.json");
    writeFileSync(scenario, JSON.stringify({ models: CLAUDE_MODELS }));
    const world = fakeHost();
    const command = [process.execPath, fileURLToPath(new URL("../mock/agent-mock.mjs", import.meta.url)), scenario];
    await world.kv.set(PROVIDERS_KEY, [{ id: "a", kind: "claude", name: "Mine", model: "opus", baseUrl: "", command }]);
    await world.kv.set(SELECTED_KEY, "a");
    const maker = new Maker(world.host);
    await maker.start();
    maker.readyModels();
    assert.equal(maker.view.models.a!.state, "loading");
    const spawned = world.node.spawned.length;
    maker.readyModels();
    assert.equal(world.node.spawned.length, spawned);
    assert.deepEqual(maker.view.models.a!.choices, []);
    await maker.setEffort("a", "high");
    assert.equal(maker.view.providers[0]!.effort, undefined);
    await until(() => maker.view.models.a!.state !== "loading");
    assert.equal(maker.view.models.a!.state, "ready");
    assert.equal(choiceLabel(maker.view.providers[0]!, maker.view.models.a), "Mine · Opus 5.6");
    await maker.setEffort("a", "ultra");
    assert.equal(maker.view.providers[0]!.effort, undefined);
    await maker.setEffort("a", "high");
    assert.equal((world.kv.data.get(PROVIDERS_KEY) as { effort?: string }[])[0]!.effort, "high");
    await maker.saveProvider({ ...maker.draftOf("a")!, name: "Renamed" });
    assert.equal(maker.view.providers[0]!.effort, "high");
    await maker.loadModels("a");
    await maker.setModel("a", "haiku");
    assert.equal(maker.view.providers[0]!.effort, undefined);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("no model names are made up when Claude Code can't list its models", async () => {
  const world = fakeHost();
  await world.kv.set(PROVIDERS_KEY, [{ id: "a", kind: "claude", name: "Mine", model: "opus", baseUrl: "", command: [process.execPath, "-e", "process.exit(3)", "--"] }]);
  const maker = new Maker(world.host);
  await maker.start();
  await maker.loadModels("a");
  assert.equal(maker.view.models.a!.state, "error");
  assert.deepEqual(maker.view.models.a!.choices, []);
  const spawned = world.node.spawned.length;
  maker.readyModels();
  assert.equal(world.node.spawned.length, spawned);
});

test("before the list arrives only the default and the chosen name are on offer", () => {
  const claude = newProvider("claude", "c");
  assert.deepEqual(offeredModels(claude, undefined).map((choice) => choice.id), [""]);
  assert.equal(choiceLabel(claude, undefined), "Claude Code");
  assert.equal(choiceLabel({ ...claude, model: "opus" }, undefined), "Claude Code · opus");
  assert.equal(choiceLabel({ ...claude, model: "claude-opus-4-1" }, undefined), "Claude Code · claude-opus-4-1");
  assert.ok(offeredModels({ ...claude, model: "claude-opus-4-1" }, undefined).some((choice) => choice.id === "claude-opus-4-1"));
});

test("Codex and OpenCode list their own models", () => {
  const listed = JSON.stringify({ models: [{ slug: "gpt-5", display_name: "GPT-5", visibility: "list", supported_reasoning_levels: [{ effort: "low" }, { effort: "high" }, {}] }, { slug: "gpt-5-deep", display_name: "GPT-5 Deep", supported_reasoning_levels: [{ effort: "high" }, { effort: "ultra" }] }, { slug: "internal", display_name: "x", visibility: "hide" }] });
  assert.deepEqual(modelsFromCli("codex", listed), [
    { id: "", label: "Default", efforts: ["high"] },
    { id: "gpt-5", label: "GPT-5", efforts: ["low", "high"] },
    { id: "gpt-5-deep", label: "GPT-5 Deep", efforts: ["high", "ultra"] },
  ]);
  assert.deepEqual(modelsFromCli("codex", JSON.stringify({ models: [{ slug: "old", display_name: "Old" }] })), [{ id: "old", label: "Old" }]);
  assert.deepEqual(modelsFromCli("codex", "oops"), []);
  assert.deepEqual(modelsFromCli("opencode", "INFO starting\nanthropic/claude-sonnet\r\nopenai/gpt-5\nopenai/gpt-5\n"), [
    { id: "anthropic/claude-sonnet", label: "anthropic/claude-sonnet" },
    { id: "openai/gpt-5", label: "openai/gpt-5" },
  ]);
});

test("API model lists are read and narrowed to chat models", () => {
  assert.deepEqual(modelsFromApi(newProvider("openai", "o"), 200, JSON.stringify({ data: [{ id: "gpt-5" }, { id: "text-embedding-3" }, { id: "whisper-1" }] })), [{ id: "gpt-5", label: "gpt-5" }]);
  assert.deepEqual(
    modelsFromApi(newProvider("gemini-api", "g"), 200, JSON.stringify({ models: [{ name: "models/gemini-pro", displayName: "Gemini Pro", supportedGenerationMethods: ["generateContent"] }, { name: "models/embed", supportedGenerationMethods: ["embedContent"] }] })),
    [{ id: "gemini-pro", label: "Gemini Pro" }],
  );
  assert.throws(() => modelsFromApi(newProvider("openai", "o"), 401, "{}"));
  assert.throws(() => modelsFromApi(newProvider("openai", "o"), 200, "<html>"));
  assert.ok(modelsRequest(newProvider("openrouter", "r"), "k").url.endsWith("/models"));
});

test("typing narrows the models by every word", () => {
  const choices = [{ id: "deepseek/deepseek-chat", label: "DeepSeek Chat" }, { id: "openai/gpt-5", label: "GPT-5" }];
  assert.deepEqual(matchingModels(choices, " deep chat ").map((choice) => choice.id), ["deepseek/deepseek-chat"]);
  assert.equal(matchingModels(choices, "").length, 2);
  assert.deepEqual(matchingModels(choices, "llama"), []);
});

test("the maker loads a provider's models once and keeps the chosen one", async () => {
  const world = await makerWith("openai", "", { status: 200, body: JSON.stringify({ data: [{ id: "gpt-5" }, { id: "gpt-5-mini" }] }) });
  await Promise.all([world.maker.loadModels("a"), world.maker.loadModels("a")]);
  await world.maker.loadModels("a");
  assert.equal(world.requests.length, 1);
  assert.equal(world.maker.view.models.a?.state, "ready");
  await world.maker.setModel("a", " gpt-5-mini\n");
  assert.equal(world.maker.view.providers[0]!.model, "gpt-5-mini");
  assert.equal((world.kv.data.get(PROVIDERS_KEY) as { model: string }[])[0]!.model, "gpt-5-mini");
  await world.maker.setModel("missing", "x");
  assert.equal(world.maker.view.providers.length, 1);
});

test("the list is asked for again once it is stale, and the last one is kept for next time", async () => {
  let served: Served = { status: 200, body: JSON.stringify({ data: [{ id: "first" }] }) };
  const net = fakeNet(() => served);
  let now = 1_000_000;
  const world = fakeHost({ net: net.net, now: () => now });
  await world.kv.set(PROVIDERS_KEY, [{ id: "a", kind: "anthropic", name: "Mine", model: "first", baseUrl: "", command: [] }]);
  await world.secrets.set(secretName({ id: "a" }), "sk-secret-key-1234");
  const maker = new Maker(world.host);
  await maker.start();
  await maker.loadModels("a");
  const ids = (each: Maker) => each.view.models.a?.choices.map((choice) => choice.id);
  assert.deepEqual(ids(maker), ["first"]);
  served = { status: 200, body: JSON.stringify({ data: [{ id: "second" }, { id: "first" }] }) };
  now += MODELS_FRESH_MS - 1;
  await maker.loadModels("a");
  assert.deepEqual(ids(maker), ["first"]);
  now += 1;
  const again = maker.loadModels("a");
  assert.equal(maker.view.models.a!.state, "ready");
  await again;
  assert.deepEqual(ids(maker), ["second", "first"]);
  served = { status: 500, body: "{}" };
  now += MODELS_FRESH_MS;
  await maker.loadModels("a");
  assert.equal(maker.view.models.a!.state, "error");
  assert.deepEqual(ids(maker), ["second", "first"]);
  const next = new Maker(world.host);
  await next.start();
  assert.deepEqual(ids(next), ["second", "first"]);
  await next.removeProvider("a");
  assert.deepEqual(world.kv.data.get(MODELS_KEY), {});
});

test("the tool in use is asked again every hour", async () => {
  let now = 1_000_000;
  const world = fakeHost({ now: () => now });
  await world.kv.set(PROVIDERS_KEY, [{ id: "a", kind: "claude", name: "Mine", model: "", baseUrl: "", command: [process.execPath, "-e", "process.exit(3)", "--"] }]);
  await world.kv.set(MODELS_KEY, { a: [{ id: "", label: "Anything", note: "Kept 9", efforts: ["low", "--bad"] }, { id: "kept-9", label: "Kept 9" }, 7], gone: [{ id: "x", label: "x" }] });
  const maker = new Maker(world.host);
  await maker.start();
  assert.deepEqual(maker.view.models, { a: { state: "ready", choices: [{ id: "", label: "Default", note: "Kept 9", efforts: ["low"] }, { id: "kept-9", label: "Kept 9" }], error: "", at: 0 } });
  now = MODELS_RENEW_MS;
  const spawned = () => world.node.spawned.length;
  const start = spawned();
  maker.readyModels();
  assert.equal(spawned(), start + 1);
  await until(() => maker.view.models.a!.state === "error");
  now += MODELS_RENEW_MS - 1;
  maker.readyModels();
  assert.equal(spawned(), start + 1);
  now += 1;
  maker.readyModels();
  assert.equal(spawned(), start + 2);
  await until(() => maker.view.models.a!.state === "error");
});

test("an API provider starts without a model and says so", () => {
  for (const kind of ["anthropic", "openai", "openrouter", "gemini-api"] as const) {
    const fresh = newProvider(kind, "x");
    assert.equal(fresh.model, "");
    assert.ok(lacksModel(fresh));
    assert.deepEqual(offeredModels(fresh, undefined), []);
  }
  assert.ok(!lacksModel(newProvider("claude", "c")));
});

test("a model list that fails says why without the key, and can be tried again", async () => {
  const world = await makerWith("openai", "", { status: 401, body: JSON.stringify({ error: { message: "Bad key sk-secret-key-1234" } }) });
  world.maker.readyModels();
  assert.equal(world.maker.view.models.a, undefined);
  await world.maker.loadModels("a");
  const list = world.maker.view.models.a!;
  assert.equal(list.state, "error");
  assert.ok(list.error);
  assert.ok(!list.error.includes("sk-secret-key-1234"), list.error);
  await world.maker.loadModels("a");
  assert.equal(world.requests.length, 2);
});
