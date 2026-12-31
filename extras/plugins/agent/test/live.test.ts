import { test } from "node:test";
import assert from "node:assert/strict";

import { liveText, replyReader } from "../src/streaming.ts";
import { newProvider } from "../src/providers.ts";
import type { ProviderKind } from "../src/providers.ts";
import { activityLabel, clock, doingLabel, stepIcon, stepsSummary } from "../src/agent/activity.ts";
import type { Step, Turn } from "../src/agent/agent.ts";
import { until } from "./fakes.ts";
import { agentWorld } from "./agent-world.ts";

const step = (label: string, state: Step["state"] = "done", said?: true): Step => ({ id: label, label, detail: "", state, ...(said ? { said } : {}) });
const SLOW_START_MS = 60_000;
const turn = (steps: Step[]): Turn => ({ role: "agent", text: "", steps, resultId: null, note: null });

test("the files of a bundle stay out of the text while they stream", () => {
  assert.deepEqual(liveText("Here it is."), { text: "Here it is.", making: false });
  assert.deepEqual(liveText("Here it is.\n\n```json\n"), { text: "Here it is.", making: false });
  assert.deepEqual(liveText('Here it is.\n\n```json\n{ "name": "x"'), { text: "Here it is.", making: true });
  assert.deepEqual(liveText("Run this:\n\n```sh\nls\n```\n\nDone"), { text: "Run this:\n\n```sh\nls\n```\n\nDone", making: false });
});

function streamed(kind: ProviderKind, pieces: string[]): string[] {
  const heard: string[] = [];
  const read = replyReader(newProvider(kind, "p"), (text) => heard.push(text));
  for (const piece of pieces) read(piece);
  return heard;
}

test("an answer is read as it arrives, even when a line is cut in half", () => {
  const event = (text: string) => `data: ${JSON.stringify({ choices: [{ delta: { content: text } }] })}\n\n`;
  const whole = event("Hel") + event("lo") + "data: [DONE]\n\n";
  assert.deepEqual(streamed("openai", [whole.slice(0, 20), whole.slice(20, 70), whole.slice(70)]).at(-1), "Hello");
  const anthropic = `event: x\ndata: ${JSON.stringify({ type: "content_block_delta", delta: { type: "text_delta", text: "Hi" } })}\n\n`;
  assert.deepEqual(streamed("anthropic", [anthropic]), ["Hi"]);
  const gemini = `data: ${JSON.stringify({ candidates: [{ content: { parts: [{ text: "Hey" }] } }] })}\n\n`;
  assert.deepEqual(streamed("gemini-api", [gemini]), ["Hey"]);
  assert.deepEqual(streamed("gemini", ["It is ", "a feed."]), ["It is ", "It is a feed."]);
  assert.deepEqual(streamed("openai", ["data: not json\n\n", ": ping\n"]), []);
});

test("the status line says what the agent is doing right now", () => {
  const startedAt = 0;
  const label = (phase: "starting" | "thinking" | "writing" | "making", steps: Step[] = []) => activityLabel({ activity: { phase, startedAt }, pending: null, turns: [turn(steps)] });
  assert.equal(label("starting"), "Starting");
  assert.equal(label("thinking"), "Thinking");
  assert.equal(label("writing"), "Writing");
  assert.equal(label("making"), "Making the files");
  assert.equal(label("thinking", [step("Read x.com/home"), step("Clicked “Reply”", "running")]), "Clicking “Reply”");
  assert.equal(activityLabel({ activity: null, pending: { requestId: "r", card: {} as never }, turns: [] }), "Waiting for your OK");
});

test("steps read as actions and fold into a count with their trouble", () => {
  assert.equal(doingLabel("Read x.com/home"), "Reading x.com/home");
  assert.equal(doingLabel("ardia browse foo"), "Running ardia browse foo");
  assert.equal(stepIcon("Opened x.com"), "globe");
  assert.equal(stepIcon("something new"), "terminal");
  assert.deepEqual(stepsSummary([step("Read x.com")]), { text: "1 step", trouble: "" });
  assert.deepEqual(stepsSummary([step("a"), step("I'll look.", "done", true), step("b", "denied"), step("c", "failed")]), { text: "3 steps", trouble: "1 not allowed, 1 failed" });
  assert.equal(clock(9400), "9 s");
  assert.equal(clock(75_000), "1 min 15 s");
});

test("words show up while Claude Code is still writing them", async () => {
  const world = await agentWorld({ steps: [{ think: true }, { deltas: ["It's ", "a feed", " of posts."] }, { hang: true }] });
  const sent = world.agent.send("what's here?");
  assert.equal(world.agent.view.activity?.phase, "starting");
  try {
    await until(() => world.agent.view.turns.at(-1)!.text.startsWith("It's "), SLOW_START_MS);
    await until(() => {
      world.timers.fire((ms) => ms < 1000);
      return world.agent.view.turns.at(-1)!.text === "It's a feed of posts.";
    }, SLOW_START_MS);
    assert.equal(world.agent.view.busy, true);
    assert.equal(world.agent.view.activity?.phase, "writing");
  } finally {
    world.agent.stop();
    await sent;
  }
  assert.equal(world.agent.view.activity, null);
  assert.equal(world.agent.view.turns.at(-1)!.text, "It's a feed of posts.");
  assert.equal(world.agent.view.turns.at(-1)!.note, "Stopped.");
});

test("what Claude says before a step stays above that step", async () => {
  const world = await agentWorld({ steps: [{ deltas: ["I'll read it."] }, { say: "I'll read it." }, { call: { command: "read", args: [] }, result: "page" }, { say: "It's a feed." }] });
  await world.agent.send("what's here?");
  const last = world.agent.view.turns.at(-1)!;
  assert.deepEqual(last.steps.map((each) => [each.label, each.said === true]), [["I'll read it.", true], ["Read x.com/home", false]]);
  assert.equal(last.text, "It's a feed.");
  assert.equal(last.by, "Claude Code");
  assert.equal(typeof last.took, "number");
  const id = world.agent.view.conversation!;
  world.agent.newConversation();
  await world.agent.reopen(id);
  assert.deepEqual(world.agent.view.turns.at(-1), last);
});

test("trying again asks the same thing once more in place of the failed turn", async () => {
  const world = await agentWorld({ runs: [{ end: { type: "result", subtype: "error_during_execution", is_error: true, errors: ["Overloaded"] } }, { steps: [{ say: "Here." }] }] });
  await world.agent.send("what's here?");
  assert.equal(world.agent.view.problem?.text, "Overloaded");
  await world.agent.again();
  assert.equal(world.agent.view.problem, null);
  assert.deepEqual(world.agent.view.turns.map((each) => each.text), ["what's here?", "Here."]);
});

test("another provider's answer streams too", async () => {
  const world = await agentWorld({}, { kind: "custom-cli", claude: [process.execPath, "-e", "process.stdout.write('It is '); setInterval(() => {}, 1000)"] });
  const sent = world.agent.send("what's this?");
  try {
    await until(() => world.agent.view.turns.at(-1)?.text === "It is ", SLOW_START_MS);
    assert.equal(world.agent.view.busy, true);
  } finally {
    world.agent.stop();
    await sent;
  }
  assert.equal(world.agent.view.busy, false);
});

test("an error Claude Code also says as an answer shows up once, on the card", async () => {
  const said = "Not logged in · Please run /login";
  const world = await agentWorld({
    runs: [
      { steps: [{ say: said }], end: { type: "result", subtype: "success", is_error: true, result: said } },
      { steps: [{ say: "It's a feed." }, { say: "Overloaded" }], end: { type: "result", subtype: "success", is_error: true, result: "Overloaded" } },
    ],
  });
  await world.agent.send("what's here?");
  assert.equal(world.agent.view.problem?.kind, "signed-out");
  assert.deepEqual(world.agent.view.turns.map((each) => each.role), ["you"]);
  await world.agent.again();
  assert.equal(world.agent.view.problem?.text, "Overloaded");
  assert.equal(world.agent.view.turns.at(-1)!.text, "It's a feed.");
});
