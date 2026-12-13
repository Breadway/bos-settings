#!/usr/bin/env python3
"""Measure control-level coverage of the Slint port against the Svelte views.

Every labelled control in a Svelte view (and the views it embeds) is matched
against the labels, hints, titles, actions and options the Slint binary
reports for that page (`--dump-page`). This is a coverage proxy, not a
behaviour test: a matching label can still be wired differently, so the
differential tests remain the evidence for behaviour.

    python3 scripts/control_parity.py [--slint path] [--threshold 90]
"""

import argparse
import difflib
import json
import pathlib
import re
import subprocess
import sys
from html.parser import HTMLParser

ROOT = pathlib.Path(__file__).resolve().parent.parent
VIEWS = ROOT / "frontend/src/lib/views"
REGISTRY = VIEWS / "registry.ts"

COMPONENTS = r"SwitchField|SelectField|SliderField|NumberField|ChipPickerField|TextField|Row|Group"
IMPORT = re.compile(r"import\s+\w+\s+from\s+\"\./([\w-]+)\.svelte\"")
LABELLED = {"SwitchField", "SelectField", "SliderField", "NumberField",
            "ChipPickerField", "TextField", "Row", "Group"}


class Controls(HTMLParser):
    """Collects human-visible control labels from a Svelte template."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.labels = []
        self.capture = None
        self.text = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag in LABELLED:
            label = attrs.get("label") or attrs.get("title")
            if label:
                self.labels.append(label)
        if tag in {"input", "select", "Switch"}:
            label = attrs.get("aria-label") or attrs.get("ariaLabel") or attrs.get("placeholder")
            if label:
                self.labels.append(label)
        if tag in {"button", "summary"}:
            if attrs.get("aria-label"):
                self.labels.append(attrs["aria-label"])
            self.capture = tag
            self.text = []

    def handle_endtag(self, tag):
        if tag == self.capture:
            self.labels.append(" ".join(self.text))
            self.capture = None

    def handle_data(self, data):
        if self.capture:
            # Drop expressions, including a fragment left after an
            # unmatched brace inside a template literal.
            data = re.sub(r"\{[^{}]*\}", " ", data)
            data = data.split("{", 1)[0]
            self.text.append(data)


def normalize(text: str) -> str:
    text = re.sub(r"\{[^{}]*\}", " ", text)
    text = re.sub(r"<[^>]+>", " ", text)
    text = text.replace("&amp;", "&").replace("&nbsp;", " ")
    return " ".join(re.findall(r"[a-z0-9]+", text.lower()))


def registry_views() -> dict[str, pathlib.Path]:
    text = REGISTRY.read_text()
    imports = dict(re.findall(r"import\s+(\w+)\s+from\s+\"\./([\w-]+)\.svelte\"", text))
    body = text.split("VIEWS", 1)[1]
    found = {}
    for key, component in re.findall(r"\"?([\w-]+)\"?\s*:\s*(\w+)", body):
        if component in imports:
            found[key] = VIEWS / f"{imports[component]}.svelte"
    return found


def strip_expressions(text: str) -> str:
    """Removes balanced Svelte expressions, keeping the markup around them."""
    out = []
    depth = 0
    quote = ""
    index = 0
    while index < len(text):
        char = text[index]
        if depth:
            if quote:
                if char == "\\" and index + 1 < len(text):
                    index += 2
                    continue
                if char == quote:
                    quote = ""
            elif char in "'\"`":
                quote = char
            elif char == "{":
                depth += 1
            elif char == "}":
                depth -= 1
        elif char == "{":
            depth = 1
            quote = ""
        else:
            out.append(char)
        index += 1
    return "".join(out)


def gather(path: pathlib.Path, seen: set[pathlib.Path]) -> str:
    if path in seen or not path.is_file():
        return ""
    seen.add(path)
    text = path.read_text()
    for name in IMPORT.findall(text):
        text += "\n" + gather(path.parent / f"{name}.svelte", seen)
    return text


def svelte_controls(views: dict[str, pathlib.Path]) -> dict[str, list[str]]:
    controls = {}
    for view, entry in views.items():
        parser = Controls()
        parser.feed(strip_expressions(gather(entry, set())))
        cleaned = []
        for label in parser.labels:
            normalized = normalize(label)
            if normalized and normalized not in cleaned:
                cleaned.append(normalized)
        controls[view] = cleaned
    return controls


def slint_pages(binary: pathlib.Path, views: list[str]) -> dict[str, str]:
    pages = {}
    for view in views:
        out = subprocess.run(
            [str(binary), "--dump-page", view],
            capture_output=True,
            text=True,
            check=True,
            timeout=120,
        ).stdout
        data = json.loads(out)
        page = next(iter(data.values()))
        parts = []

        def walk(value):
            if isinstance(value, dict):
                for key, item in value.items():
                    if key in {
                        "label",
                        "hint",
                        "title",
                        "action",
                        "value",
                        "detail",
                        "tag",
                        "avatar",
                        "status",
                        "lede",
                    } and isinstance(item, str):
                        parts.append(item)
                    elif key == "options" and isinstance(item, list):
                        parts.extend(str(option) for option in item)
                    else:
                        walk(item)
            elif isinstance(value, list):
                for item in value:
                    walk(item)

        walk(page)
        pages[view] = normalize(" ".join(parts))
    return pages


def matches(control: str, corpus: str) -> bool:
    if control in corpus:
        return True
    words = corpus.split()
    joined = " ".join(words)
    if len(control) >= 6 and control in joined:
        return True
    # Compare against each label-sized window so one long page corpus does
    # not dilute a real near-match.
    for size in range(max(1, len(control.split()) - 1), len(control.split()) + 3):
        for start in range(0, max(1, len(words) - size + 1)):
            candidate = " ".join(words[start : start + size])
            if difflib.SequenceMatcher(None, control, candidate).ratio() >= 0.85:
                return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--slint",
        type=pathlib.Path,
        default=ROOT / "slint-prototype/target/debug/bos-settings-slint",
    )
    parser.add_argument("--threshold", type=float, default=90.0)
    parser.add_argument("--show", type=int, default=5)
    args = parser.parse_args()

    views = registry_views()
    controls = svelte_controls(views)
    pages = slint_pages(args.slint, list(views))
    total = matched_total = 0
    below = []
    for view, labels in controls.items():
        matched = [label for label in labels if matches(label, pages[view])]
        missing = [label for label in labels if label not in matched]
        total += len(labels)
        matched_total += len(matched)
        percent = 100.0 * len(matched) / len(labels) if labels else 100.0
        flag = "" if percent >= args.threshold else "  BELOW"
        print(f"{view:16} {len(matched):3}/{len(labels):3} {percent:5.1f}%{flag}")
        if percent < args.threshold:
            below.append(view)
            for label in missing[: args.show]:
                print(f"    missing: {label}")
    overall = 100.0 * matched_total / total if total else 100.0
    print(
        f"\noverall {matched_total}/{total} {overall:.1f}% "
        f"({len(views) - len(below)}/{len(views)} views at or above {args.threshold:g}%)"
    )
    return 1 if below else 0


if __name__ == "__main__":
    sys.exit(main())
