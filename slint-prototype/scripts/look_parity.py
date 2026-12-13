#!/usr/bin/env python3
"""Structural similarity between the Svelte and Slint screenshots.

Pixel equality is dominated by different text rasterizers. SSIM compares
local luminance, contrast and structure, so a moved or missing control still
lowers the score while glyph antialiasing barely does.

    python3 slint-prototype/scripts/look_parity.py CAPTURE_DIR [--threshold 0.9]
"""

import argparse
import pathlib
import sys

import numpy as np
from PIL import Image, ImageFilter


def load(path: pathlib.Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("L"), dtype=np.float64)


def content_std(image: np.ndarray) -> float:
    # Exclude the 64px sidebar rail: a rendered page must vary in the content.
    return float(image[:, 64:].std())


def gaussian(radius: float) -> np.ndarray:
    sigma = radius
    half = max(1, int(round(3 * sigma)))
    x = np.arange(-half, half + 1, dtype=np.float64)
    kernel = np.exp(-(x * x) / (2 * sigma * sigma))
    return kernel / kernel.sum()


def window(image: np.ndarray, radius: float) -> np.ndarray:
    # A real float64 Gaussian, not a PIL round trip through uint8: casting a
    # squared luminance back to 8 bits wrapped it around and could report an
    # impossible SSIM above 1.
    kernel = gaussian(radius)
    half = len(kernel) // 2
    padded = np.pad(image, ((half, half), (half, half)), mode="reflect")
    rows = np.apply_along_axis(
        lambda line: np.convolve(line, kernel, mode="valid"), 1, padded
    )
    return np.apply_along_axis(
        lambda line: np.convolve(line, kernel, mode="valid"), 0, rows
    )


def ssim(a: np.ndarray, b: np.ndarray, radius: float = 1.5) -> float:
    if a.shape != b.shape:
        raise ValueError(f"size {a.shape[::-1]} != {b.shape[::-1]}")
    c1, c2 = (0.01 * 255) ** 2, (0.03 * 255) ** 2
    mu_a, mu_b = window(a, radius), window(b, radius)
    # Subtracting blurred means can leave tiny negative variances.
    var_a = np.maximum(window(a * a, radius) - mu_a**2, 0)
    var_b = np.maximum(window(b * b, radius) - mu_b**2, 0)
    covariance = window(a * b, radius) - mu_a * mu_b
    score = ((2 * mu_a * mu_b + c1) * (2 * covariance + c2)) / (
        (mu_a**2 + mu_b**2 + c1) * (var_a + var_b + c2)
    )
    return float(min(score.mean(), 1.0))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=pathlib.Path)
    parser.add_argument("--threshold", type=float, default=0.9)
    parser.add_argument("--views", type=pathlib.Path)
    args = parser.parse_args()
    refs, shots = args.capture / "svelte", args.capture / "slint"
    if args.views:
        views = sorted(set(args.views.read_text().split()))
    else:
        views = sorted({path.stem.rsplit("-", 1)[0] for path in shots.glob("*.png")})
    failed = False
    scores = []
    for view in views:
        pairs = sorted(shots.glob(f"{view}-*.png"))
        if not pairs:
            print(f"{view:16} MISSING")
            failed = True
            continue
        view_scores = []
        for shot in pairs:
            ref = refs / shot.name
            if not ref.is_file():
                print(f"{view:16} MISSING {ref.name}")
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
