import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import "./lib/scratch-git.mjs";

const REPO = join(import.meta.dirname, "..");
const SCRIPT = join(REPO, "scripts/ardios-rename.py");
const run = (...args) => spawnSync("python3", ["-I", SCRIPT, ...args], { encoding: "utf8", env: { ...process.env, PATH: "/usr/bin:/bin" } });

function checkout(t, files) {
  const root = mkdtempSync(join(tmpdir(), "ardios-rename-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", ["-C", root, "-c", "user.name=t", "-c", "user.email=t@example.com", ...args], { encoding: "utf8" }).trim();
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  const commit = (message) => {
    git("add", "-A");
    git("commit", "-qm", message);
    return git("rev-parse", "HEAD");
  };
  git("init", "-q", "-b", "main");
  for (const [path, text] of Object.entries(files)) put(path, text);
  commit("start");
  return { root, git, put, commit, read: (path) => readFileSync(join(root, path), "utf8") };
}

test("no crate in this checkout has its old name: run scripts/ardios-rename.py", () => {
  const result = run("--check", "--root", REPO);
  assert.equal(result.status, 0, result.stdout.slice(0, 2000) + result.stderr);
});

test("folders, packages, modules and mangled names take the new name", (t) => {
  const { root, read } = checkout(t, {
    "crates/ardia-ui/src/lib.rs": 'use ardia_sync_link::Host;\nextern crate ardia_dev_dylib as _;\nlog::warn!(target: "ardia_ui::tabs", "x");\nlet a = "__ZN8ardia_ui4ROWS17h01E";\nlet b = "__ZN46_$LT$ardia_ui..Tab$GT$E";\nlet c = "a\\tardia_app::b /\\bardia-ui\\b/ /libardia_app\\.so/";\n',
    "crates/ardia-ui/Cargo.toml": '[package]\nname = "ardia-ui"\n[dependencies]\nardia-sync-core.workspace = true\nardia-sync.workspace = true\n',
    "scripts/x.sh": "cargo test -p ardia-app --config profile.test.package.ardia-state.opt-level=2 crates/ardia-app/src\n",
  });
  assert.equal(run("--root", root).status, 0);
  assert.equal(read("crates/ardios-ui/src/lib.rs"), 'use ardios_sync_link::Host;\nextern crate ardios_dev_dylib as _;\nlog::warn!(target: "ardios_ui::tabs", "x");\nlet a = "__ZN9ardios_ui4ROWS17h01E";\nlet b = "__ZN47_$LT$ardios_ui..Tab$GT$E";\nlet c = "a\\tardios_app::b /\\bardios-ui\\b/ /libardia_app\\.so/";\n');
  assert.equal(read("crates/ardios-ui/Cargo.toml"), '[package]\nname = "ardios-ui"\n[dependencies]\nardia-sync-core.workspace = true\nardios-sync.workspace = true\n');
  assert.equal(read("scripts/x.sh"), "cargo test -p ardios-app --config profile.test.package.ardios-state.opt-level=2 crates/ardios-app/src\n");
  assert.ok(!existsSync(join(root, "crates/ardia-ui")));
});

test("what an installed Ardios, a published engine or the telemetry reads keeps its name", (t) => {
  const kept = {
    "crates/x/src/lib.rs": [
      'const PURPOSE: &str = "ardia-sync-key/v1";', 'const ROOT: &str = "ardia-sync-v1.root.";', 'const LOCK: &str = "ardia-profile.lock";',
      'const LIB: &str = "libardia_app.so";', 'out.insert("service.name".into(), json!("ardia-app"));', 'out.insert("$lib".into(), json!("ardia-telemetry"));',
      'let switch = "--ardia-shell=webui";', "let status = ardia_engine_status(ardia_core::keys());", "",
    ].join("\n"),
    "engine/host.cc": 'const char kLibrary[] = "libardia_app.so";\nconst char kUi[] = "ardia-ui";\n',
    "packages/core-rs/crates/ardia-crypto/src/lib.rs": "pub use ardia_sync_core::keys;\n",
    "packages/phone/Work.kt": 'const val PERIODIC_WORK = "ardia-sync"\n',
    "scripts/linux/check.sh": "test ! -e /usr/lib/ardia/ardia-ui\n",
  };
  const { root, git } = checkout(t, kept);
  assert.equal(run("--root", root).status, 0);
  assert.equal(git("status", "--porcelain"), "");
});

test("--merge brings in a branch with the old names and leaves only real conflicts", (t) => {
  const line = (name, text) => `use ardia_${name}::thing;\n\nfn one() {}\n\nfn two() {}\n\nfn ${text}() {}\n`;
  const { root, git, put, commit, read } = checkout(t, { "crates/ardia-ui/src/lib.rs": line("state", "three"), "crates/ardia-ui/src/old.rs": line("state", "old") });
  git("switch", "-qc", "feature");
  put("crates/ardia-ui/src/lib.rs", line("state", "four"));
  put("crates/ardia-ui/src/fresh.rs", "use ardia_theme::Palette;\n");
  const feature = commit("feature");
  git("switch", "-q", "main");
  assert.equal(run("--root", root).status, 0);
  commit("rename");
  put("crates/ardios-ui/src/old.rs", `${read("crates/ardios-ui/src/old.rs")}\nfn ours() {}\n`);
  commit("ours");
  const merged = run("--root", root, "--merge", "feature");
  assert.equal(merged.status, 0, merged.stdout + merged.stderr);
  git("commit", "-qm", "merge");
  assert.equal(git("rev-parse", "HEAD^2"), feature);
  assert.match(read("crates/ardios-ui/src/lib.rs"), /use ardios_state::thing;[\s\S]*fn four/);
  assert.match(read("crates/ardios-ui/src/old.rs"), /fn ours/);
  assert.equal(read("crates/ardios-ui/src/fresh.rs"), "use ardios_theme::Palette;\n");
  assert.equal(run("--root", root, "--check").status, 0);
  assert.ok(!existsSync(join(root, "crates/ardia-ui")));
});

test("--merge refuses to start over uncommitted work", (t) => {
  const { root, put } = checkout(t, { "crates/ardia-ui/src/lib.rs": "\n" });
  put("crates/ardia-ui/src/lib.rs", "fn mine() {}\n");
  const refused = run("--root", root, "--merge", "main");
  assert.notEqual(refused.status, 0);
  assert.match(refused.stderr, /commit or stash/);
});
