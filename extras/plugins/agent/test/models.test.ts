import { test } from "node:test";
import assert from "node:assert/strict";

import { choiceLabel, matchingModels, modelsFromApi, modelsFromCli, offeredModels } from "../src/models.ts";
import { modelsRequest, newProvider, secretName } from "../src/providers.ts";
import { Maker, PROVIDERS_KEY, SELECTED_KEY } from "../src/maker.ts";
import { fakeHost, fakeNet } from "./fakes.ts";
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

test("Claude Code offers its default and the names it knows", () => {
  const claude = newProvider("claude", "c");
  assert.deepEqual(offeredModels(claude, undefined).map((choice) => choice.id), ["", "fable", "opus", "sonnet", "haiku"]);
  assert.equal(choiceLabel(claude, undefined), "Claude Code");
  assert.equal(choiceLabel({ ...claude, model: "opus" }, undefined), "Claude Code · Opus");
  assert.equal(choiceLabel({ ...claude, model: "claude-opus-4-1" }, undefined), "Claude Code · claude-opus-4-1");
  assert.ok(offeredModels({ ...claude, model: "claude-opus-4-1" }, undefined).some((choice) => choice.id === "claude-opus-4-1"));
});

test("Codex and OpenCode list their own models", () => {
  const listed = JSON.stringify({ models: [{ slug: "gpt-5", display_name: "GPT-5", visibility: "list" }, { slug: "internal", display_name: "x", visibility: "hide" }] });
  assert.deepEqual(modelsFromCli("codex", listed), [{ id: "gpt-5", label: "GPT-5" }]);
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

test("a model list that fails says why without the key, and can be tried again", async () => {
  const world = await makerWith("openai", "", { status: 401, body: JSON.stringify({ error: { message: "Bad key sk-secret-key-1234" } }) });
  await world.maker.loadModels("a");
  const list = world.maker.view.models.a!;
  assert.equal(list.state, "error");
  assert.ok(list.error);
  assert.ok(!list.error.includes("sk-secret-key-1234"), list.error);
  await world.maker.loadModels("a");
  assert.equal(world.requests.length, 2);
});
