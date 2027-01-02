#!/usr/bin/env python3
"""Renames Ardia's crates to Ardios' names across a checkout, and nothing else.

  scripts/ardios-rename.py            rename the crates in this checkout: folders, packages, modules, mentions
  scripts/ardios-rename.py --check    list what still uses an old name, and exit 1 if anything does
  scripts/ardios-rename.py --merge <ref>
                                      merge a branch or an upstream commit that still has the old names: both
                                      sides get the new ones first, so only real conflicts are left

Running it again changes nothing (.agents/guides/ardios-rename.md). It leaves alone what an installed Ardios or a published engine reads:
every engine-key input, packages/core-rs, and the values in KEPT_FILES and KEPT_LINES.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

CRATES = (
    "app app-host app-proofs browsing-core content-rules dev-dylib doctor engine engine-ipc engine-stub "
    "flight-recorder fs hotpatch import-readers memory-proofs mobile mobile-store mobile-sync mobile-ux motion "
    "omnibox platform profile shell state storage sync sync-link sync-merge sync-protocol telemetry "
    "test-features theme transition-proofs ui uniffi-bindgen units web-demo webkit"
).split()

OWN_FILES = {"scripts/ardios-rename.py", "scripts/ardios-rename.test.mjs", ".agents/guides/ardios-rename.md"}
ENGINE_TREES = ("engine/", "scripts/windows/engine/", "packages/core-rs/")

KEPT_FILES = (
    "apps/android/app/src/", "apps/dashboard/", "apps/site/src/data/", "packages/phone/", ".agents/skills/stats/",
    "scripts/fps-drops", "scripts/agent/release-", "scripts/agent/kill-while-deleting",
)
RETIRED_WEB_UI = ("scripts/linux/", "scripts/windows/")
KEPT_LINES = re.compile(
    r"""service\.name|\$lib"|\.name\(|thread_name|Lane::new|start_utility|later_under|utility_under|sleep_under"""
)

PREFIXES = {
    "scripts/gpui-invariants.test.mjs": (
        (r"/^crates\/ardia-(?:ui|theme)\//", r"/^crates\/ardios-(?:ui|theme)\//"),
        (r"matchAll(/^(ardia-[\w-]+)", r"matchAll(/^(ardi(?:a|os)-[\w-]+)"),
    ),
    "scripts/lib/tripwire-list.mjs": (
        (r"(ardia_\w+|gpui\w*)", r"(ardi(?:a|os)_\w+|gpui\w*)"),
        (r"/^(ardia|libardia_app.*)$/", r"/^(ardia|libardi(?:a|os)_app.*)$/"),
        (r"/^<?ardia_/", r"/^<?ardi(?:a|os)_/"),
    ),
    "scripts/lib/tripwire.mjs": ((r"libardia_app[^/]*", r"libardi(?:a|os)_app[^/]*"),),
    "scripts/telemetry-emitters.mjs": (("`crates/ardia-${name}/", "`crates/ardios-${name}/"),),
    "scripts/telemetry-schema-check.test.mjs": (("`crates/ardia-${path}`", "`crates/ardios-${path}`"),),
    "crates/ardios-web-demo/prepare.py": (('"crates/ardia-"', '"crates/ardios-"'),),
}

KEBAB = "|".join(sorted(CRATES, key=len, reverse=True))
SNAKE = "|".join(sorted((name.replace("-", "_") for name in CRATES), key=len, reverse=True))
FOLDER = re.compile(rf"(?<![\w-])crates/ardia-({KEBAB})(?![\w-])")
ESCAPED = r"(?<=\\[bnrt])"
PACKAGE = re.compile(
    rf"(?:(?<![\w$-])(?<![^\w]\.)(?<!lib/ardia/)|{ESCAPED})ardia-({KEBAB})(?![\w-]|\.(?:lock|log|sock)\b)"
)
SHIPPED_LIBRARY = r"\.so\b(?<=ardia_app\.so)|\\\.so\b(?<=ardia_app\\\.so)"
MODULE = re.compile(rf"(?:(?<![A-Za-z0-9_])|{ESCAPED})((?:lib)?)ardia_({SNAKE})(?![A-Za-z0-9_]|{SHIPPED_LIBRARY})")
MANGLED = re.compile(rf"(?<=[A-Z_])(\d+)ardia_({SNAKE})(?=[0-9A-Z])")
MANGLED_IMPL = re.compile(rf"(?<=ZN)(\d+)(?=_\$LT\$ardia_(?:{SNAKE})\.\.)")
BINDINGS = re.compile(r"(?<![A-Za-z0-9_])ardia_mobileFFI(?![A-Za-z0-9_])")


def mangled(found):
    name = f"ardia_{found[2]}"
    if not found[1].endswith(str(len(name))):
        return found[0]
    return f"{found[1][: -len(str(len(name)))]}{len(name) + 1}ardios_{found[2]}"


def renamed_text(path, text):
    if "ardia" not in text:
        return text
    for before, after in PREFIXES.get(renamed_path(path), ()):
        text = text.replace(before, after)
    text = FOLDER.sub(r"crates/ardios-\1", text)
    if path.startswith(ENGINE_TREES):
        return text
    text = MANGLED_IMPL.sub(lambda length: str(int(length[1]) + 1), text)
    text = MODULE.sub(r"\1ardios_\2", text)
    text = MANGLED.sub(mangled, text)
    text = BINDINGS.sub("ardios_mobileFFI", text)
    if path.startswith(KEPT_FILES):
        return text

    def package(found):
        if found[1] == "ui" and path.startswith(RETIRED_WEB_UI) and "crates" not in found.string[:found.start()][-8:]:
            return found[0]
        return f"ardios-{found[1]}"

    if not path.endswith(".rs"):
        return PACKAGE.sub(package, text)
    return "\n".join(line if KEPT_LINES.search(line) else PACKAGE.sub(package, line) for line in text.split("\n"))


def renamed_path(path):
    if path.startswith(ENGINE_TREES):
        return path
    return "/".join(
        re.sub(rf"(?<![\w-])ardia_({SNAKE})(?![a-z0-9_])", r"ardios_\1",
               re.sub(rf"(?<![\w-])ardia-({KEBAB})(?![\w-])", r"ardios-\1", part))
        for part in path.split("/")
    )


def tracked(root):
    listing = subprocess.run(["git", "-C", root, "ls-files", "-z"], check=True, capture_output=True).stdout
    return [name for name in listing.decode().split("\0") if name and name not in OWN_FILES]


def text_of(file):
    try:
        return file.read_bytes().decode()
    except UnicodeDecodeError:
        return None


def sorted_lock(text):
    head, *packages = text.rstrip("\n").split("\n\n[[package]]\n")

    def ordered(package):
        opening, found, rest = package.partition("dependencies = [\n")
        if not found:
            return package
        listed, closing, after = rest.partition("\n]")
        return opening + found + "\n".join(sorted(listed.split("\n"), key=lambda line: line.strip(' ",'))) + closing + after

    def name_and_version(package):
        fields = dict(re.findall(r'^(name|version) = "(.*)"$', package, re.M))
        numbers = re.match(r"(\d+)\.(\d+)\.(\d+)(.*)", fields["version"])
        return fields["name"], tuple(map(int, numbers.groups()[:3])), not numbers[4].startswith("-"), numbers[4]

    packages = sorted(map(ordered, packages), key=name_and_version)
    return "\n\n[[package]]\n".join([head, *packages]) + "\n"


def sorted_list(text):
    return "".join(f"{line}\n" for line in sorted(text.splitlines()))


def in_order(name, text):
    if name == "Cargo.lock":
        return sorted_lock(text)
    return sorted_list(text) if name.startswith("scripts/tripwire/baseline-") else text


def rename(root, check=False):
    left = []
    moves = []
    for name in tracked(root):
        file = root / name
        target = renamed_path(name)
        if target != name:
            left.append(name)
            moves.append((name, target))
        if file.is_symlink():
            link = os.readlink(file)
            if renamed_path(link) != link:
                left.append(f"{name} -> {link}")
                if not check:
                    file.unlink()
                    file.symlink_to(renamed_path(link))
            continue
        text = text_of(file) if file.is_file() else None
        if text is None:
            continue
        new = renamed_text(name, text)
        if new == text:
            continue
        for number, (before, after) in enumerate(zip(text.split("\n"), new.split("\n")), 1):
            if before != after:
                left.append(f"{name}:{number}: {before.strip()[:160]}")
        if not check:
            file.write_bytes(in_order(name, new).encode())
    if not check:
        for name, target in moves:
            (root / target).parent.mkdir(parents=True, exist_ok=True)
            os.replace(root / name, root / target)
            for folder in (root / name).parents:
                if folder == root or any(folder.iterdir()):
                    break
                folder.rmdir()
    return left


def git(root, *arguments, **options):
    ran = subprocess.run(["git", "-C", root, *arguments], check=True, capture_output=True, text=True, **options)
    return ran.stdout.strip()


def renamed_tree(root, commit, folder):
    git(root, "worktree", "add", "-q", "--detach", folder, commit)
    try:
        rename(folder)
        if (folder / "Cargo.toml").is_file() and shutil.which("cargo"):
            subprocess.run(["cargo", "fmt", "--all"], cwd=folder, check=True)
        git(folder, "add", "-A")
        return git(folder, "write-tree")
    finally:
        git(root, "worktree", "remove", "--force", folder)


def merge(root, ref):
    if git(root, "status", "--porcelain", "--untracked-files=no"):
        sys.exit("ardios-rename: commit or stash your changes first")
    theirs = git(root, "rev-parse", "--verify", f"{ref}^{{commit}}")
    base = git(root, "merge-base", "HEAD", theirs)
    if base == theirs:
        sys.exit(f"ardios-rename: {ref} is already merged")
    with tempfile.TemporaryDirectory(prefix="ardios-rename-") as scratch:
        trees = [renamed_tree(root, commit, Path(scratch) / name) for name, commit in (("base", base), ("theirs", theirs))]
    renamed_base = git(root, "commit-tree", trees[0], "-p", base, "-m", "the shared commit under Ardios' crate names")
    renamed_theirs = git(root, "commit-tree", trees[1], "-p", renamed_base, "-m", f"{ref} under Ardios' crate names")
    picked = subprocess.run(["git", "-C", root, "cherry-pick", "--no-commit", "--allow-empty", renamed_theirs])
    Path(git(root, "rev-parse", "--path-format=absolute", "--git-path", "MERGE_HEAD")).write_text(theirs + "\n")
    Path(git(root, "rev-parse", "--path-format=absolute", "--git-path", "MERGE_MSG")).write_text(
        f"Merge {ref} under Ardios' crate names\n"
    )
    if picked.returncode:
        print("Resolve the conflicts, git add them, then git commit: it records the merge.", file=sys.stderr)
    else:
        print("Merged with no conflicts. Check it, then git commit: it records the merge.")
    return picked.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--check", action="store_true", help="change nothing; exit 1 if an old name is left")
    action.add_argument("--merge", metavar="REF", help="merge a branch or an upstream commit that has the old names")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    options = parser.parse_args()
    if options.merge:
        return merge(options.root, options.merge)
    left = rename(options.root, options.check)
    if options.check:
        print("\n".join(left))
        if left:
            print(f"{len(left)} old crate names left: run scripts/ardios-rename.py", file=sys.stderr)
        return 1 if left else 0
    print(f"renamed {len(left)} paths and lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
