# Agent

A manifest 3 Ardia plugin: a chat panel on the right that works with the AI you already pay for. It
knows which tab you're on, and with Claude Code it reads pages and acts in Ardios for you:

- **Ask about the page.** "Summarize this", "what does this form want", "find the pricing".
- **Tell it what to do.** It opens pages, clicks, fills in fields and searches, and shows every step
  it took. It asks first before anything that can't be undone.
- **Make things.** Chrome extensions (installed unpacked from `~/Ardia Extensions`), Boosts for the
  site you're on (CSS, plus JavaScript that stays off until you turn it on), and Ardia plugins
  (saved to `~/.config/ardia/plugins` and left off until you turn them on).

This plugin is where AI lives in Ardia: the browser itself has none, and nothing here runs until you
turn the plugin on.

## Opening it

The Agent starts hidden. Open it with the **Ask AI** toolbar button, its shortcut, or by typing `ai` in the
command bar and picking **Ask AI: Show or Hide the Agent**. Or move the pointer to the right edge of the
window and click the thin line that shows there. Hiding it hides only its panel; a chat in flight keeps
going, and **Agent: Stop** ends it.

The clock at the top lists every chat (newest first, up to 50; open one to carry on where you left
off, or remove it) and **+** starts a fresh one. The ⋯ menu holds **Providers** and **Made Things**
(everything it installed, applied or saved, with a way to remove it).

## Choosing a provider and a model

The button at the bottom left of the message box shows who answers next, like **Claude Code**, **Sonnet 5.6** and **High**.
Click it to switch to another provider or model; the choice is kept for later. Claude Code is
asked which models the account has (its stream-json `initialize` request, which sends no message and
spends no tokens), and Codex and OpenCode are asked for theirs (`codex debug models`, `opencode models`).
An API key's list comes from the provider. Any other name can be typed. A custom command picks its
model in the command itself. Claude Code's earlier versions sit behind **Show older models**.

The Agent has no model names of its own. It asks again each time the list is opened (at most once a minute)
and once an hour for the command-line tool in use, so new models show up as soon as the provider offers them. The last list
is kept, and stays on offer if the provider can't be reached. The Gemini CLI can't list its models, so type a
name there. With an API key you pick the model yourself; until then sending opens the list.

**Effort** sets how long the model thinks. It lists the levels the chosen Claude Code or Codex model takes;
the default Codex model shows the levels all its models share. **Default** leaves it to the tool. Changing to
a model without that level goes back to **Default**.

## Several Claude accounts

Claude Code keeps each account's sign-in in its own config folder. Under **Providers**, add **Claude Code**
once for each account and give it a **Config folder**, like `~/.claude-work`; empty is the usual
`~/.claude`. Folders on this computer that already hold a Claude account are offered as buttons. The Agent
starts that provider's Claude Code with `CLAUDE_CONFIG_DIR` set to the folder's full path (Claude Code
ties the sign-in to the exact path, so `~` is written out and a slash at the end is dropped). To sign in to a
new account, run `CLAUDE_CONFIG_DIR=<folder> claude` once in Terminal. **Check** shows who is signed in,
from `claude auth status`.

When an account reaches its limit, the panel says so. Pick another account in the message box and press
**Try Again**. A Claude session belongs to one account, so the other one starts a fresh session and gets
the chat's text (up to 16,000 characters) with your message.

## Watching it work

While a turn runs, a line under it says what is happening (Thinking, Writing, Making the files,
Reading x.com, Waiting for your OK) and for how long, each step shows up as it starts, and the answer
appears word by word. Codex and some custom commands print their answer only at the end. The chat
scrolls along until you scroll up. When the turn is done its steps fold into one line: click it to see
them, and click a step for its details. Below the answer is who wrote it and how long it took. If a
turn fails, **Try Again** asks the same thing once more.

## Acting in the browser

Only **Claude Code** can act. Each message runs one Claude Code process in stream-json mode with the
Agent's own instructions and one tool, `browser_act`, served by `ardia mcp` for this copy of Ardios:

```
claude -p --verbose --input-format stream-json --output-format stream-json \
  --include-partial-messages --tools "" \
  --mcp-config '{"mcpServers":{"ardia":{"command":"ardia","args":["mcp","--data-dir","<data dir>"]}}}' \
  --strict-mcp-config --disallowed-tools mcp__ardia__browser_repl \
  --permission-prompt-tool stdio --permission-mode manual --setting-sources= \
  --disable-slash-commands --system-prompt <rules> [--model M] [--effort E] (--session-id <id> | --resume <id>)
```

It uses your own Claude Code sign-in and doesn't load your Claude Code settings, hooks or other MCP
servers. A chat resumes the same Claude session; if Claude no longer has it, the Agent starts a new
one and says so.

It needs the `ardia` command: install **Command Line** and turn on **Let programs control Ardia** in
Settings › Plugins. When something is missing (Claude Code, its sign-in, the `ardia` command, control,
or the MCP connection) the panel says which, and how to fix it.

### What it may do without asking

Every tool call goes through the Agent's gate before it runs. The gate looks only at the command and
the page elements earlier results showed, never at what the model or the page says.

- **Allowed:** reading and looking (`read`, `snapshot`, `here`, `get`, `wait`, screenshots to the
  chat), opening and moving between pages, scrolling, hovering, focusing, typing and filling, choosing
  options, ticking boxes, listing and opening tabs, and Enter in a search field.
- **Asks first:** a click on anything whose name reads like sending, posting, replying, sharing,
  buying, paying, ordering, subscribing, deleting, confirming or submitting (Post, Send, Pay,
  Delete, Подтвердить and the like), a click on an
  element it can't name, Enter outside a search field, `find`, uploads, downloads, accepting a
  dialog, closing a tab, opening a window, and anything touching cookies, storage, the clipboard or
  sign-in. The card shows the site, the element, the text it would send and why it asks. **Don't
  Allow** tells the model not to try another way.
- **Never:** running JavaScript in the page, init scripts, saving files to disk, the REPL, and any
  command the gate doesn't know.

Private windows stay out of reach: the Agent can't see a private tab or act in it.

### Other providers

Codex, Gemini CLI, OpenCode, a custom command and the API keys answer and make things, but can't act
in the browser or remember the chat yet. They see the active tab's address and title, not its text. A made thing's
files are sent with every request from its card.

## Providers

Add as many as you like, rename them, and pick one for each request.

| Provider | How it connects |
| --- | --- |
| Claude Code | The stream-json agent above; for making things alone, `claude -p --output-format text --no-session-persistence --strict-mcp-config --disable-slash-commands [--model M] [--effort E] --append-system-prompt <rules> --tools ""`, request on stdin |
| OpenAI Codex (ChatGPT) | `codex exec --skip-git-repo-check --ephemeral --sandbox read-only --color never -o <file> [-m M] [-c model_reasoning_effort=E] -`, request on stdin, answer read from the file |
| Gemini CLI | `gemini [-m M] -p <request>` |
| OpenCode | `opencode run --format json [-m M] <request>` |
| Custom command | Your program and arguments, with the request added as the last argument; the answer is its output |
| Anthropic API | `POST https://api.anthropic.com/v1/messages` with `x-api-key` and `anthropic-version: 2023-06-01` |
| OpenAI API | `POST https://api.openai.com/v1/chat/completions` |
| OpenRouter | `POST https://openrouter.ai/api/v1/chat/completions` |
| Google Gemini API | `POST https://generativelanguage.googleapis.com/v1beta/models/<model>:streamGenerateContent?alt=sse` with `x-goog-api-key` |
| Custom OpenAI-compatible server | `POST <base URL>/chat/completions` (Ollama, LM Studio and others); the key is optional |

API answers stream, so **Stop** ends a request at once. Every model name can be changed.
**Test Connection** lists models (or checks the key on OpenRouter), so it spends no tokens.

### Subscriptions and keys

- **Subscriptions go through the official command-line tool you're signed in to.** Agent runs it
  on your login `PATH` and never asks for, sees or stores your password or tokens; the tool keeps its
  own sign-in. Sign in once in Terminal (`claude`, `codex login`, `gemini`, `opencode auth login`).
  **Find Installed Tools** adds every one it finds by running `--version`.
- A Claude Pro or Max plan can only be used through Claude Code. A ChatGPT plan works through Codex.
- **API keys are billed by the provider** to the key's account. They're kept only in the system
  keychain (`ardia/secrets`), shown masked, and scrubbed from error messages. Provider settings
  without keys are kept in plugin storage. A key is only ever sent to a custom server over https,
  unless the server is on this computer.

## How making works

The model is told to answer with one JSON object in a ```json fence:

```json
{ "name": "Short Name", "summary": "What it does.", "files": [{ "path": "manifest.json", "content": "…" }] }
```

Agent treats the answer as untrusted. It reads the first fenced bundle (or the first balanced
`{…}` holding a `files` list) and checks it before showing anything:

- Paths are relative, use `/`, and have no `..`, hidden parts, backslashes or control characters.
  Each target allows only its own file types.
- At most 50 files, 512 KB each, 2 MB in all.
- A Chrome extension needs a `manifest.json` with `manifest_version` 3, a name and a version, no
  `update_url`, and every file it names. Its permissions, sites and sensitive permissions are listed
  before you press **Install**.
- A plugin needs a `plugin.json` with `"manifest": 3`, an id that isn't one of Ardia's own plugins
  (or Agent), every file it names, and the capabilities its docks and shortcuts need. What it asks
  for is listed before you press **Save**.
- A Boost is `boost.css` and `boost.js` only, each under 256 KB.

**Ask for a change…** on a made thing's card is part of the chat: your message, the answer and any problem
show up there like any other turn. The Agent sends the current files along, so any provider can change
something another one made. If the answer has new files, the card moves under it with the new version, and
installing it updates the same extension, Boost or plugin. A question gets a plain answer and the card stays.

Agent never runs the code it gets. Extensions load unpacked through Ardia's engine
(`ac_extensions_install` with the folder's absolute path), plugins stay off until you turn them on
in Settings › Plugins, and a Boost's JavaScript stays off until you turn on **Run JavaScript**.
Boosts are read and applied through Ardia's `boosts.get` and `boosts.set`; removing one puts back the CSS, JavaScript and on/off state the site had before, and keeps colors, fonts and hidden elements you set in the Boost panel.

When the bundle is a Boost, it's for the site the Agent was on when it finished.

## Where files go

| What | Where |
| --- | --- |
| Extensions | `~/Ardia Extensions/<name>/` |
| Plugins | `~/.config/ardia/plugins/<id>/` |
| Provider settings, chats, made things and their files | the Agent's plugin storage |
| Claude Code's working folder | `work/` in the Agent's plugin storage |
| API keys | The system keychain |

Agent only writes and deletes inside those two folders, and only deletes files it wrote. When you add or
edit Claude Code it also lists the `.claude…` folders in your home folder and checks which hold a
`.claude.json`; it never opens what's inside.

## Commands

| Command | Shortcut | What it does |
| --- | --- | --- |
| Ask AI: Show or Hide the Agent | ⌘⌥A | Shows or hides the panel |
| Agent: Stop | | Stops the chat turn or request in flight, and answers **Don't Allow** to a waiting card |

## Trying it without spending anything

Two mocks stand in for real models, and the tests use them:

- `mock/agent-mock.mjs` speaks Claude Code's stream-json from a scenario file
  (`node mock/agent-mock.mjs <scenario.json>`): it says text, calls `browser_act`, waits for the
  gate's answer, and logs what it heard next to the scenario.
- `mock/maker-mock.sh` answers every request with a fixed extension, Boost or plugin. Add it as a
  **Custom command** provider to try making things.
- `mock/ardia-mock.sh ok|off|broken` stands in for the `ardia` command.

## Install

Copy this folder to `~/.config/ardia/plugins/agent`, then turn it on in
Settings › Plugins after reviewing what it asks for. Ardios also lists it in Settings › Plugins, off
until you turn it on.

## Test

```sh
node --test extras/plugins/agent/test/*.test.ts
```
