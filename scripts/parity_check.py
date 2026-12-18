#!/usr/bin/env python3
"""Check the Slint port against every view and command in the original app.

A `[x]` has to be reachable, not just listed: the gate builds the prototype and
reads the compiler's `dead_code` warnings, so a function nothing calls cannot be
ticked off. `[~]` is a ported helper with no UI path yet and carries a note
saying what is missing; it is reported, not failed.

`[-]` is for legacy commands registered by Tauri but unused by Svelte. The gate
rejects this exception when the command appears in the frontend sources.

Known limit: reachability is matched by function name, so a ported command whose
Rust function is named differently from the Tauri command (`add_user` -> `add`)
is not checked by name. Views are checked for a listed evidence path only.
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
STATUS = ROOT / "PORT_STATUS.md"
CRATE = ROOT / "slint-prototype"


def original():
    views = sorted(p.stem for p in (ROOT / "frontend/src/lib/views").glob("*.svelte"))
    commands = set()
    for path in sorted((ROOT / "src/src/commands").glob("*.rs")):
        text = path.read_text()
        for match in re.finditer(
            r"^\s*pub\s+(?:async\s+)?fn\s+([A-Za-z0-9_]+)", text, re.M
        ):
            commands.add(f"{path.stem}::{match.group(1)}")
    return set(views), commands


def checklist():
    entries = {}
    for line in STATUS.read_text().splitlines():
        match = re.match(
            r"- \[( |x|~|-)\] (view|command) `([^`]+)`(?:\s+->\s+(\S+))?(.*)", line
        )
        if not match:
            continue
        mark, kind, name, evidence, note = match.groups()
        entries[(kind, name)] = (mark, evidence, note.strip())
    return entries


def dead_functions():
    """(file, function) pairs the compiler says nothing calls, from a real build."""
    try:
        build = subprocess.run(
            ["cargo", "build", "--locked", "--message-format=json"],
            cwd=CRATE,
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError as error:
        return set(), f"could not run cargo: {error}"
    names = set()
    for line in build.stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") != "compiler-message":
            continue
        diagnostic = message.get("message") or {}
        if diagnostic.get("level") != "warning":
            continue
        if (diagnostic.get("code") or {}).get("code") != "dead_code":
            continue
        text = diagnostic.get("message", "")
        found = re.search(r"`([A-Za-z0-9_]+)`", text)
        if not found:
            continue
        # The defining file keeps two same-named helpers apart: several pages
        # have their own `apply` or `status`.
        spans = diagnostic.get("spans") or []
        file_name = spans[0].get("file_name", "") if spans else ""
        names.add((file_name.replace("\\", "/"), found.group(1)))
    if build.returncode != 0:
        tail = " ".join(build.stderr.strip().splitlines()[-3:])
        return names, f"the prototype does not build: {tail}"
    return names, None


def main():
    views, commands = original()
    entries = checklist()
    dead, build_error = dead_functions()
    failures = []
    partials = []
    unused = []
    frontend = "\n".join(
        path.read_text()
        for path in (ROOT / "frontend/src").rglob("*")
        if path.suffix in {".ts", ".js", ".svelte"}
    )
    if build_error:
        failures.append(build_error)

    for view in sorted(views):
        if ("view", view) not in entries:
            failures.append(f"missing from PORT_STATUS.md: view {view}")
    for command in sorted(commands):
        if ("command", command) not in entries:
            failures.append(f"missing from PORT_STATUS.md: command {command}")

    def check(kind, name):
        mark, evidence, note = entries.get((kind, name), (" ", None, ""))
        if mark == " ":
            failures.append(f"{kind} {name}: todo")
            return
        if mark == "-":
            function = name.split("::")[-1]
            if (
                kind != "command"
                or not note
                or re.search(rf"\b{re.escape(function)}\b", frontend)
            ):
                failures.append(f"{kind} {name}: invalid unused-command exception")
            else:
                unused.append(name)
            return
        if evidence and not (ROOT / evidence).exists():
            failures.append(f"{kind} {name}: evidence path does not exist: {evidence}")
            return
        if mark == "x" and kind == "command":
            function = name.split("::", 1)[1]
            if evidence:
                where = evidence.removeprefix("slint-prototype/")
                unmatched = (where, function) in dead
            else:
                unmatched = any(entry[1] == function for entry in dead)
            if unmatched:
                failures.append(
                    f"command {name}: marked [x] but nothing calls it "
                    f"(the compiler reports `{function}` in {evidence or 'the crate'} as dead code)"
                )
        if mark == "~":
            if not note:
                failures.append(
                    f"{kind} {name}: [~] needs a note saying what is missing"
                )
            else:
                partials.append(f"{name} ({note.lstrip('- ').strip()})")

    for view in sorted(views):
        check("view", view)
    for command in sorted(commands):
        check("command", command)

    extra = set(entries) - (
        {("view", v) for v in views} | {("command", c) for c in commands}
    )
    for kind, name in sorted(extra):
        failures.append(f"not in the original app: {kind} {name}")

    if failures:
        print(
            f"{len(failures)} parity gap(s); {len(views)} views and {len(commands)} commands required"
        )
        for failure in failures:
            print(f"  {failure}")
        return 1
    print(
        f"inventory: {len(views)} views and {len(commands)} command functions tracked, "
        f"{len(dead)} dead functions in the crate, {len(partials)} partial, {len(unused)} unused by Svelte"
    )
    for partial in partials:
        print(f"  partial: {partial}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
