import { test } from "node:test";
import assert from "node:assert/strict";

import { NOT_AN_AGENT } from "../src/agent/agent.ts";
import { agentWorld } from "./agent-world.ts";

const manifest = (name: string) => JSON.stringify({ manifest_version: 3, name, version: "1.0.0" });
const bundle = (name: string, extra: object = { target: "extension" }) => ({ ...extra, name, summary: "Filters posts.", files: [{ path: "manifest.json", content: manifest(name) }] });
const fenced = (value: object) => `\`\`\`json\n${JSON.stringify(value)}\n\`\`\``;
const made = { steps: [{ say: `Here it is.\n\n${fenced(bundle("Mood"))}` }] };

async function withCard(second: object) {
  const world = await agentWorld({ runs: [made, second] });
  await world.agent.send("make a mood filter");
  assert.equal(world.maker.view.result?.checked.bundle.name, "Mood");
  return world;
}

async function use(world: Awaited<ReturnType<typeof agentWorld>>, script: string) {
  assert.ok(await world.maker.saveProvider({ ...world.maker.draftFor("custom-cli"), name: "Other", commandLine: ["sh", "-c", script] }));
  await world.maker.select(world.maker.view.providers.at(-1)!.id);
}

test("a question asked in the card is answered in the chat and the card stays", async () => {
  const world = await withCard({ steps: [{ say: "It hides sad posts." }] });
  const before = world.maker.view.result;
  await world.agent.change("what does it do?");
  assert.deepEqual(world.agent.view.turns.map((turn) => [turn.role, turn.text]), [
    ["you", "make a mood filter"],
    ["agent", "Here it is."],
    ["you", "what does it do?"],
    ["agent", "It hides sad posts."],
  ]);
  assert.equal(world.maker.view.result, before);
  assert.equal(world.agent.view.changing, false);
});

test("a change asked in the card moves the new version under its answer and still updates the installed one", async () => {
  const world = await withCard({ steps: [{ say: `Only happy posts now.\n\n${fenced(bundle("Mood", {}))}` }] });
  await world.maker.commit();
  const entry = world.maker.view.history[0]!;
  await world.agent.change("only happy posts");
  const last = world.agent.view.turns.at(-1)!;
  assert.equal(last.text, "Only happy posts now.");
  assert.equal(last.resultId, world.maker.view.result?.madeBy);
  assert.equal(world.maker.view.result?.entryId, entry.id);
  assert.equal(world.maker.view.result?.destination, entry.location);
  await world.maker.commit();
  assert.equal(world.maker.view.history.length, 1);
});

test("the AI gets the current files, whichever provider answers", async () => {
  const world = await withCard({ steps: [] });
  await use(world, 'printf "%s" "$1" | grep -c "manifest_version"; echo "Which moods?"; :');
  world.maker.view.providers.at(-1)!.command.push("sh");
  await world.agent.change("fewer posts");
  const last = world.agent.view.turns.at(-1)!;
  assert.match(last.text, /^[1-9]\d*\nWhich moods\?$/);
  assert.notEqual(last.note, NOT_AN_AGENT);
});

test("an answer with only files still says something", async () => {
  const world = await withCard({ steps: [{ say: JSON.stringify(bundle("Mood Two")) }] });
  await world.agent.change("rename it");
  assert.equal(world.agent.view.turns.at(-1)!.text, "Changed Mood Two.");
});

test("broken files are a problem in the chat, the card stays, and Try Again asks for the change again", async () => {
  const world = await withCard({ steps: [{ say: '```json\n{"files": [oops}\n```' }] });
  const before = world.maker.view.result;
  await world.agent.change("rename it");
  assert.match(world.agent.view.problem?.text ?? "", /doesn't parse/);
  assert.equal(world.maker.view.result, before);
  await world.agent.again();
  assert.equal(world.agent.view.turns.filter((turn) => turn.change).length, 1);
  assert.match(world.mock.log().at(-1)!, /manifest_version/);
});

test("a limit is shown in the provider's own words with a way on", async () => {
  const world = await withCard({ steps: [] });
  await use(world, "echo \"You've hit your limit · resets 3pm\"; exit 1");
  await world.agent.change("rename it");
  assert.equal(world.agent.view.problem?.kind, "limit");
  assert.match(world.agent.view.problem!.text, /hit your limit · resets 3pm/);
  assert.match(world.agent.view.problem!.fix, /another account/);
  assert.equal(world.agent.view.turns.at(-1)!.text, "rename it");
});

test("a made thing opened from the list is talked about in the chat, below its card", async () => {
  const world = await withCard({ steps: [{ say: "It hides sad posts." }] });
  await world.maker.commit();
  await world.maker.openEntry(world.maker.view.history[0]!.id);
  world.agent.newConversation();
  await world.agent.change("what does it do?");
  const [card, you, reply] = world.agent.view.turns;
  assert.equal(card!.resultId, world.maker.view.result?.madeBy);
  assert.deepEqual([you!.text, reply!.text], ["what does it do?", "It hides sad posts."]);
  assert.equal(world.agent.view.title, "what does it do?");
  const id = world.agent.view.conversation!;
  world.agent.newConversation();
  await world.agent.reopen(id);
  assert.equal(world.agent.view.turns.length, 2);
});

test("a change of a Boost keeps its site", async () => {
  const boost = (css: string) => fenced({ target: "boost", name: "Red", summary: "Red.", files: [{ path: "boost.css", content: css }] });
  const world = await agentWorld({ runs: [{ steps: [{ say: boost("a{color:red}") }] }, { steps: [{ say: boost("a{color:blue}") }] }] });
  await world.agent.send("red links");
  assert.equal(world.maker.view.result?.site, "x.com");
  world.tab.current = { url: "https://other.example/", title: "Other" };
  await world.agent.change("blue");
  assert.equal(world.maker.view.result?.site, "x.com");
});
