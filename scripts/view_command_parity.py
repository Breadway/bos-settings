#!/usr/bin/env python3
"""Per-view command coverage: every backend command a Svelte view can reach.

A command counts when its name appears in the view's transitive frontend
source as an `invoke`/`runStreamed` argument, or as a literal string that names
a registered command (streaming jobs pass command names as strings). It is
covered when PORT_STATUS.md records a Slint implementation for it.

    python3 scripts/view_command_parity.py [--threshold 90]
"""

import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FRONTEND = ROOT / "frontend/src"
VIEWS = FRONTEND / "lib/views"
REGISTRY = VIEWS / "registry.ts"
STATUS = ROOT / "PORT_STATUS.md"
INVOKE = re.compile(r"(?:invoke|runStreamed)(?:<[^>]*>)?\(\s*\"([\w-]+)\"")
IMPORT = re.compile(r"import\s+(?:[\w*{}\s,]+)\s+from\s+\"([^\"]+)\"")


def resolve(base: pathlib.Path, specifier: str) -> pathlib.Path | None:
    if specifier.startswith("$lib/"):
        base = FRONTEND / "lib"
        specifier = specifier[len("$lib/") :]
    elif specifier.startswith("."):
        pass
    else:
        return None
    candidate = (base / specifier).resolve()
    for suffix in ("", ".svelte", ".ts", ".js", "/index.ts", "/index.js"):
        path = pathlib.Path(str(candidate) + suffix)
        if path.is_file():
            return path
    return None


def gather(path: pathlib.Path, seen: set[pathlib.Path]) -> str:
    if path in seen or not path.is_file():
        return ""
    seen.add(path)
    text = path.read_text()
    for specifier in IMPORT.findall(text):
        target = resolve(path.parent, specifier)
        if target and target.is_relative_to(FRONTEND):
            text += "\n" + gather(target, seen)
    return text


def registry() -> dict[str, pathlib.Path]:
    text = REGISTRY.read_text()
    imports = dict(re.findall(r"import\s+(\w+)\s+from\s+\"\./([\w-]+)\.svelte\"", text))
    body = text.split("VIEWS", 1)[1]
    return {
        key: VIEWS / f"{imports[component]}.svelte"
        for key, component in re.findall(r"\"?([\w-]+)\"?\s*:\s*(\w+)", body)
        if component in imports
    }


def status_commands() -> set[str]:
    commands = set()
    for line in STATUS.read_text().splitlines():
        match = re.match(r"- \[(x|~|-)\] command `([^`]+)`", line)
        if match and match.group(1) == "x":
            commands.add(match.group(2).split("::", 1)[1])
    return commands


def all_commands() -> set[str]:
    commands = set()
    for path in (ROOT / "src/src/commands").glob("*.rs"):
        commands.update(
            re.findall(
                r"^\s*pub\s+(?:async\s+)?fn\s+([A-Za-z0-9_]+)", path.read_text(), re.M
            )
        )
    return commands


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--threshold", type=float, default=90.0)
    parser.add_argument("--show", type=int, default=8)
    args = parser.parse_args()
    covered = status_commands()
    known = all_commands()
    views = registry()
    total = done = 0
    below = []
    for view, entry in views.items():
        text = gather(entry, set())
        used = set(INVOKE.findall(text))
        used |= {
            name for name in known if re.search(rf"[\"']{re.escape(name)}[\"']", text)
        }
        hit = used & covered
        total += len(used)
        done += len(hit)
        percent = 100.0 * len(hit) / len(used) if used else 100.0
        flag = "" if percent >= args.threshold else "  BELOW"
        print(f"{view:16} {len(hit):3}/{len(used):3} {percent:5.1f}%{flag}")
        if percent < args.threshold:
            below.append(view)
            for name in sorted(used - hit)[: args.show]:
                print(f"    missing: {name}")
    overall = 100.0 * done / total if total else 100.0
    print(
        f"\noverall {done}/{total} {overall:.1f}% ({len(views) - len(below)}/{len(views)} views "
        f"at or above {args.threshold:g}%)"
    )
    return 1 if below else 0


if __name__ == "__main__":
    sys.exit(main())
