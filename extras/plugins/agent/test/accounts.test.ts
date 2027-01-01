import { test } from "node:test";
import assert from "node:assert/strict";

import { Maker, PROVIDERS_KEY } from "../src/maker.ts";
import { FRESH_SESSION } from "../src/agent/agent.ts";
import { accountDir, accountOf, normalizeProviders, signInFix } from "../src/providers.ts";
import { until } from "./fakes.ts";
import { agentWorld } from "./agent-world.ts";
import type { Scenario } from "./agent-fixtures.ts";

const WORK = "/home/me/.claude-work";
const claude = { id: "a", kind: "claude", name: "Claude", model: "", baseUrl: "", command: [] };

async function twoAccounts(content: Scenario) {
  const world = await agentWorld(content);
  world.fs.dirs.add(WORK);
  assert.ok(await world.maker.saveProvider({ ...world.maker.draftFor("claude"), name: "Work", configDir: "~/.claude-work/", commandLine: world.mock.command }));
  const work = world.maker.view.providers.at(-1)!;
  return { ...world, work };
}

test("a config folder becomes the exact path Claude Code signs in under", () => {
  assert.equal(accountDir("", "/home/me"), "");
  assert.equal(accountDir(" ~/.claude-work/ ", "/home/me"), WORK);
  assert.equal(accountDir("~/.claude", "/home/me"), "");
  assert.equal(accountDir("/home/me/.claude/", "/home/me"), "");
  assert.equal(accountDir("~\\.claude-work", "C:\\Users\\me"), "C:\\Users\\me\\.claude-work");
  assert.equal(accountDir("D:\\claude", "C:\\Users\\me"), "D:\\claude");
  assert.throws(() => accountDir(".claude-work", "/home/me"), /full path/);
  assert.throws(() => accountDir("~other/.claude", "/home/me"), /full path/);
  assert.throws(() => accountDir("~/.claude-work", null), /home folder/);
});

test("only Claude Code keeps a config folder, and a bad stored one is dropped", () => {
  assert.equal(normalizeProviders([{ ...claude, configDir: WORK }])[0]!.configDir, WORK);
  assert.deepEqual(normalizeProviders([{ ...claude, configDir: "work" }, { ...claude, id: "b", kind: "codex", configDir: WORK }]).map((each) => "configDir" in each), [false, false]);
});

test("the sign-in line names the account's folder", () => {
  const at = (configDir?: string) => signInFix({ ...claude, kind: "claude", configDir });
  assert.equal(at(), "Run claude once in Terminal to sign in.");
  assert.match(at("/home/me/my claude"), /^Run CLAUDE_CONFIG_DIR='\/home\/me\/my claude' claude once in Terminal/);
  assert.match(at("C:\\Users\\me\\.c2"), /^Run \$env:CLAUDE_CONFIG_DIR='C:\\Users\\me\\\.c2'; claude once in PowerShell/);
});

test("who is signed in comes from Claude Code's own answer", () => {
  assert.deepEqual(accountOf('{"loggedIn":true,"email":"me@example.com","subscriptionType":"max"}'), { signedIn: true, who: "me@example.com · Max" });
  assert.deepEqual(accountOf('{"loggedIn":false}'), { signedIn: false, who: "" });
  assert.equal(accountOf("error: unknown command 'auth'"), null);
});

test("each account runs Claude Code in its own folder and the usual one is left alone", async () => {
  const world = await twoAccounts({ auth: { loggedIn: true, email: "me@example.com", subscriptionType: "pro" }, steps: [{ say: "Hi." }] });
  assert.equal(world.work.configDir, WORK);
  await until(() => world.maker.view.status[world.work.id]?.state === "ok");
  assert.match(world.maker.view.status[world.work.id]!.text, /^me@example\.com · Pro · Found 2\.1/);
  const ran = async (id: string) => {
    await world.maker.select(id);
    world.node.spawned.length = 0;
    await world.agent.send("hello");
    return world.node.spawned.filter((each) => each.command === process.execPath).map((each) => each.env?.CLAUDE_CONFIG_DIR);
  };
  assert.deepEqual(await ran(world.work.id), [WORK, WORK]);
  world.agent.newConversation();
  assert.deepEqual(await ran("c"), [undefined, undefined]);
  assert.deepEqual(world.node.spawned.filter((each) => each.command !== process.execPath).map((each) => each.env), [undefined, undefined]);
});

test("an account can be changed, is kept, and a wrong folder isn't saved", async () => {
  const world = await twoAccounts({ steps: [] });
  const draft = world.maker.draftOf(world.work.id)!;
  assert.equal(draft.configDir, "~/.claude-work");
  assert.equal(await world.maker.saveProvider({ ...draft, configDir: "nowhere" }), false);
  assert.match(world.maker.view.error ?? "", /full path/);
  assert.ok(await world.maker.saveProvider({ ...draft, configDir: "~/.claude-2" }));
  const again = new Maker(world.host);
  await again.start();
  assert.equal(again.view.providers.at(-1)!.configDir, "/home/me/.claude-2");
  assert.ok(await world.maker.saveProvider({ ...draft, configDir: "" }));
  assert.equal("configDir" in ((await world.kv.get(PROVIDERS_KEY)) as object[]).at(-1)!, false);
});

test("a signed-out account says so when it's checked and when it's asked", async () => {
  const world = await twoAccounts({ auth: { loggedIn: false }, steps: [], end: { type: "result", is_error: true, result: "Not logged in · Please run /login", session_id: "x" } });
  await until(() => world.maker.view.status[world.work.id]?.state === "error");
  assert.match(world.maker.view.status[world.work.id]!.text, /^Not signed in\. Run CLAUDE_CONFIG_DIR=\/home\/me\/\.claude-work claude/);
  await world.maker.select(world.work.id);
  await world.agent.send("hello");
  assert.equal(world.agent.view.problem?.text, "Work isn't signed in.");
  assert.match(world.agent.view.problem!.fix, /\.claude-work/);
});

test("checking a folder that isn't there doesn't start Claude Code in it, which would create it", async () => {
  const world = await twoAccounts({ steps: [] });
  assert.ok(await world.maker.saveProvider({ ...world.maker.draftOf(world.work.id)!, configDir: "~/.claude-typo" }));
  await until(() => world.maker.view.status[world.work.id]?.state === "error");
  assert.match(world.maker.view.status[world.work.id]!.text, /^Not signed in\./);
  assert.deepEqual(world.node.spawned.filter((each) => each.args.includes("auth") && each.env?.CLAUDE_CONFIG_DIR?.endsWith("typo")), []);
});

test("Claude folders on this computer are offered, other folders aren't", async () => {
  const world = await agentWorld({ steps: [] });
  for (const name of [".claude", ".claude-2", ".claude-old", "Documents"]) world.fs.dirs.add(`/home/me/${name}`);
  for (const name of [".claude", ".claude-2", "Documents"]) world.fs.files.set(`/home/me/${name}/.claude.json`, "{}");
  await world.maker.findAccounts();
  assert.deepEqual(world.maker.view.accountDirs, ["~/.claude-2"]);
});

test("after a limit, Try Again on another account carries the chat over", async () => {
  const world = await twoAccounts({
    runs: [
      { steps: [{ say: "The feed is about cats." }] },
      { steps: [], end: { type: "result", is_error: true, result: "You've hit your limit · resets 3pm", session_id: "x" } },
      { resumeFails: "No conversation found with session ID: x" },
      { steps: [{ say: "Cats, as I said." }] },
    ],
  });
  await world.agent.send("what's here?");
  await world.agent.send("say it again");
  assert.equal(world.agent.view.problem?.kind, "limit");
  await world.maker.select(world.work.id);
  await world.agent.again();
  assert.equal(world.agent.view.problem, null);
  assert.deepEqual(world.agent.view.turns.map((turn) => turn.text), ["what's here?", "The feed is about cats.", "say it again", "Cats, as I said."]);
  assert.equal(world.agent.view.turns.at(-1)!.note, FRESH_SESSION);
  assert.match(world.mock.log().at(-1)!, /Owner: what's here\?.*You: The feed is about cats\..*say it again/);
});
