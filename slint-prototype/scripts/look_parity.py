#!/usr/bin/env python3
"""Structural similarity between the Svelte and Slint screenshots.

Pixel equality is dominated by different text rasterizers. SSIM compares
local luminance, contrast and structure, so a moved or missing control still
lowers the score while glyph antialiasing barely does.

    python3 slint-prototype/scripts/look_parity.py CAPTURE_DIR [--threshold 0.9]

Every expected view at every expected width (default 1920, 960 and 860,
matching parity-capture.sh and pixel-diff.py) must have both screenshots;
a missing pair fails instead of silently dropping that size.
"""

import argparse
import pathlib
import sys

import numpy as np
from PIL import Image


def load(path: pathlib.Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("L"), dtype=np.float64)


def content_std(image: np.ndarray) -> float:
    # Exclude the 64px sidebar rail: a rendered page must vary in the content.
    return float(image[:, 64:].std())


def window(image: np.ndarray, radius: float) -> np.ndarray:
    if radius <= 0:
        return image
    half = int(np.ceil(3 * radius))
    offsets = np.arange(-half, half + 1)
    weights = np.exp(-0.5 * (offsets / radius) ** 2)
    weights /= weights.sum()
    filtered = image.astype(np.float64, copy=False)
    for axis in (0, 1):
        padding = [(0, 0), (0, 0)]
        padding[axis] = (half, half)
        padded = np.pad(filtered, padding, mode="edge")
        averaged = np.zeros_like(filtered)
        for i, weight in enumerate(weights):
            selection = [slice(None), slice(None)]
            selection[axis] = slice(i, i + filtered.shape[axis])
            averaged += weight * padded[tuple(selection)]
        filtered = averaged
    return filtered


def ssim(a: np.ndarray, b: np.ndarray, radius: float = 1.5) -> float:
    if a.shape != b.shape:
        raise ValueError(f"size {a.shape[::-1]} != {b.shape[::-1]}")
    c1, c2 = (0.01 * 255) ** 2, (0.03 * 255) ** 2
    mu_a, mu_b = window(a, radius), window(b, radius)
    var_a = np.maximum(0, window(a * a, radius) - mu_a**2)
    var_b = np.maximum(0, window(b * b, radius) - mu_b**2)
    covariance = window(a * b, radius) - mu_a * mu_b
    score = ((2 * mu_a * mu_b + c1) * (2 * covariance + c2)) / (
        (mu_a**2 + mu_b**2 + c1) * (var_a + var_b + c2)
    )
    return float(np.clip(score.mean(), -1, 1))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=pathlib.Path)
    parser.add_argument("--threshold", type=float, default=0.9)
    parser.add_argument("--views", type=pathlib.Path)
    parser.add_argument(
        "--widths",
        default="1920,960,860",
        help="expected capture widths, comma separated (default 1920,960,860)",
    )
    args = parser.parse_args()
    widths = [int(part) for part in args.widths.split(",") if part.strip()]
    refs, shots = args.capture / "svelte", args.capture / "slint"
    if args.views:
        views = sorted(set(args.views.read_text().split()))
    else:
        views = sorted(
            {
                path.stem.rsplit("-", 1)[0]
                for directory in (refs, shots)
                for path in directory.glob("*.png")
            }
        )
    failed = not views
    if not views:
        print("No screenshot pairs found.")
    scores = []
    for view in views:
        # The complete expected matrix: every width for this view, whether
        # or not the files happen to be present on either side.
        pairs = [f"{view}-{width}.png" for width in widths]
        view_scores = []
        for name in pairs:
            ref, shot = refs / name, shots / name
            missing = next(
                (image for image in (ref, shot) if not image.is_file()), None
            )
            if missing:
                print(f"{view:16} MISSING {missing.parent.name}/{name}")
                failed = True
                continue
            try:
                a, b = load(ref), load(shot)
            except ValueError as error:
                print(f"{view:16} {shot.stem:8} SIZE {error}")
                failed = True
                continue
            if min(content_std(a), content_std(b)) < 2:
                # SSIM would reward two nearly blank pages; a blank capture
                # is a failed render or a missed load, never parity.
                print(f"{view:16} {shot.stem.rsplit('-', 1)[-1]:>5} BLANK")
                failed = True
                continue
            score = ssim(a, b)
            view_scores.append(score)
            flag = "" if score >= args.threshold else "  below"
            print(f"{view:16} {shot.stem.rsplit('-', 1)[-1]:>5} {score:.4f}{flag}")
        if view_scores:
            worst = min(view_scores)
            scores.append(worst)
            if worst < args.threshold:
                failed = True
    if scores:
        passing = sum(score >= args.threshold for score in scores)
        print(
            f"\nworst per view at or above {args.threshold}: {passing}/{len(scores)} "
            f"({100 * passing / len(scores):.0f}%), mean worst {np.mean(scores):.4f}"
        )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
