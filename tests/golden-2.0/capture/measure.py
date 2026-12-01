"""Count Ouro tokens in a capture-mac.sh run: the deskref 2.0 view-size baseline (R1).

Usage: python3 measure.py CAPTURE_DIR TOKENIZER_JSON
Needs the `tokenizers` package. Prints one row per fixture and the p50 / p90 per variant.
The model reads the `lines` variant (data.lines joined by newlines), so that is the baseline.
"""

import json
import pathlib
import sys

from tokenizers import Tokenizer

VARIANTS = ("lines", "ic-lines", "default")


def view_text(path, variant):
    try:
        envelope = json.loads(path.read_text())
    except (OSError, ValueError):
        return None
    if not envelope.get("ok"):
        return None
    data = envelope.get("data", {})
    if variant == "default":
        return json.dumps(data, separators=(",", ":"))
    parts = list(data.get("contents", []) or []) + list(data.get("lines", []) or [])
    return "\n".join(parts)


def percentile(values, fraction):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(len(ordered) * fraction))]


def main():
    capture, tokenizer_path = pathlib.Path(sys.argv[1]), sys.argv[2]
    tokenizer = Tokenizer.from_file(tokenizer_path)
    fixtures = sorted({p.name.split(".")[0] for p in (capture / "raw").glob("*.json")})
    totals = {v: [] for v in VARIANTS}
    print("fixture\t" + "\t".join(VARIANTS))
    for fixture in fixtures:
        row = [fixture]
        for variant in VARIANTS:
            text = view_text(capture / "raw" / f"{fixture}.{variant}.json", variant)
            if text is None:
                row.append("err")
                continue
            count = len(tokenizer.encode(text).ids)
            totals[variant].append(count)
            row.append(str(count))
        print("\t".join(row))
    for variant, counts in totals.items():
        if counts:
            print(f"{variant}: n={len(counts)} p50={percentile(counts, 0.5)} p90={percentile(counts, 0.9)} max={max(counts)}")


if __name__ == "__main__":
    main()
