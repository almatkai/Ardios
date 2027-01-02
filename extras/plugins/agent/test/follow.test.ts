import { test } from "node:test";
import assert from "node:assert/strict";

import { FOLLOWING, followNonce, followStamp, followViewport } from "../src/follow.ts";
import type { AgentView, Turn } from "../src/agent/agent.ts";

const you = (text: string): Turn => ({ role: "you", text, steps: [], resultId: null, note: null });
const reply = (text: string, steps = 0): Turn => ({
  role: "agent",
  text,
  steps: Array.from({ length: steps }, (_, n) => ({ id: `s${n}`, label: "Read the page", detail: "", state: "done" as const })),
  resultId: null,
  note: null,
});
const view = (turns: Turn[], extra: Partial<AgentView> = {}): AgentView => ({
  ready: true,
  conversation: "c1",
  title: "",
  conversations: [],
  turns,
  pending: null,
  busy: false,
  activity: null,
  problem: null,
  provider: null,
  ...extra,
});

test("the chat follows a new message, step, question, problem and finished answer", () => {
  const asked = followStamp(view([you("hi")]));
  const working = followStamp(view([you("hi"), reply("")], { busy: true }));
  const stepped = followStamp(view([you("hi"), reply("", 1)], { busy: true }));
  const carded = followStamp(view([you("hi"), reply("", 1)], { busy: true, pending: { requestId: "r1", card: {} as never } }));
  const failed = followStamp(view([you("hi"), reply("", 1)], { problem: { text: "x", fix: "" } as never }));
  const done = followStamp(view([you("hi"), reply("Here it is.", 1)]));
  const stamps = [asked, working, stepped, carded, failed, done];
  assert.equal(new Set(stamps).size, stamps.length, String(stamps));
});

test("the chat holds still while an answer streams, so it can be read", () => {
  const start = followStamp(view([you("hi"), reply("Here", 1)], { busy: true }));
  const more = followStamp(view([you("hi"), reply("Here it is, and more words", 1)], { busy: true }));
  assert.equal(more, start);
});

test("the chat follows a newer question after an earlier one", () => {
  const first = followStamp(view([you("hi"), reply("", 1)], { busy: true, pending: { requestId: "r1", card: {} as never } }));
  const second = followStamp(view([you("hi"), reply("", 1)], { busy: true, pending: { requestId: "r2", card: {} as never } }));
  assert.notEqual(second, first);
});

test("a growing answer is followed until the reader scrolls up, and again once they return", () => {
  const at = (scrollTop: number, contentHeight: number) => ({ scrollTop, contentHeight, viewportHeight: 100 });
  const bottom = followViewport(FOLLOWING, at(100, 200));
  const grown = followViewport(bottom, at(100, 260));
  assert.equal(grown.stuck, true);
  assert.notEqual(followNonce(7, grown), followNonce(7, bottom));
  const settled = followViewport(grown, at(160, 260));
  assert.equal(followNonce(7, settled), followNonce(7, grown));
  const away = followViewport(settled, at(40, 260));
  assert.equal(away.stuck, false);
  const growing = followViewport(away, at(40, 400));
  assert.equal(growing.stuck, false);
  assert.equal(followNonce(7, growing), followNonce(7, settled));
  assert.equal(followViewport(growing, at(300, 400)).stuck, true);
});

test("an answer that grows by a single line is followed too", () => {
  const at = (scrollTop: number, contentHeight: number) => ({ scrollTop, contentHeight, viewportHeight: 100 });
  const bottom = followViewport(FOLLOWING, at(100, 200));
  const line = followViewport(bottom, at(100, 222));
  assert.notEqual(followNonce(7, line), followNonce(7, bottom));
  const settled = followViewport(line, at(122, 222));
  assert.equal(followNonce(7, settled), followNonce(7, line));
});
