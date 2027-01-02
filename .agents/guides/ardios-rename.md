# Renaming Ardia to Ardios in the code

The crates in `crates/` are `ardios-*` here and `ardia-*` upstream. `scripts/ardios-rename.py` did the rename and is
the only way to repeat it: never rename a crate by hand or with find and replace.

| You have | Run |
| --- | --- |
| A branch from before the rename | `scripts/ardios-rename.py --merge <branch>` from the open release branch or a branch off it |
| An upstream sync | `scripts/ardios-rename.py --merge upstream/main` on the sync branch |
| A new file with an old crate name | `scripts/ardios-rename.py`, then `cargo fmt --all` |
| A question whether any old name is left | `scripts/ardios-rename.py --check`; `scripts/ardios-rename.test.mjs` runs it too |

`--merge` renames and formats copies of the shared commit and of theirs, then merges those, so the crates' new names
add no conflicts. It stops before committing: resolve what is left, `git add`, then `git commit`, which records a
normal merge commit with their commit as the second parent. A plain `git merge` instead conflicts in almost every file
both sides touched. A new upstream crate gets its Ardios name by adding it to `CRATES` in the script.

## The command and the variables

Both names work, and the old one stays for good.

- `ardios` and `ardia` are one command (`spec/cli.md`).
- The app reads `ARDIA_<NAME>`, and takes `ARDIOS_<NAME>` for it at the start of a launch: `main` on a Mac
  (`crates/ardios-app/src/env_names.rs`) and `scripts/linux/ardia-launch` on Linux. When both are set, `ARDIA_` wins, so
  a test launch that names its scratch folder never opens another one. Read and document variables as `ARDIA_`.
- On Windows only `ARDIA_` works. The engine there reads `ARDIA_DATA_DIR` before the app starts, so taking the new name
  only in the app would give the app and the engine different profiles.
- The command itself and the scripts read only `ARDIA_`.

## Names that stay

- **What the engine is built from**: `engine/`, `scripts/windows/engine/` and `packages/core-rs` (the crates
  `ardia-crypto`, `ardia-sync-core`, `ardia-ffi` and the rest of that folder). Their files are the engine key
  (`engine/engine-key.sh`), and Ardios uses the engines upstream publishes under those keys. One changed byte leaves the
  Mac, Linux and Windows apps with no engine to ship. After any change near them, `engine/engine-key.sh --platform
  macos`, `linux` and `win` must print what they print on the release branch. They can be renamed once Ardios builds
  its own engines.
- **Names between the app and the engine**: `libardia_app.so`, every `ardia_*` and `ARDIA_*` symbol in
  `ardia_engine_api.h`, and the `--ardia-*` switches.
- **Saved and shared data**: the sync key's purpose `ardia-sync-key/v1`, the Drive names `ardia-sync-v1.*`, the lock files
  `ardia-profile.lock` and `ardia-engine.lock`, Android's `ardia-sync` work, and the bundle id, data folders and keychain
  items in `AGENTS.md`. A new name there loses a user's data or signs them out.
- **Telemetry sources**: `ardia-app` and `ardia-telemetry`, which the queries filter on.
- **The app's program `ardia`** in the bundle: Sparkle, the updater and the signature checks look for it by that name.
