#!/usr/bin/env python3
import glob
import json
import math
import os
import sys

DEFAULT_TOKENIZER = "/home/george/agent-data-gen/work/ouro-base/tokenizer.json"


def nearest_rank(sorted_values, fraction):
    return sorted_values[max(0, math.ceil(fraction * len(sorted_values)) - 1)]


def main(argv):
    try:
        from tokenizers import Tokenizer
    except ImportError:
        sys.stderr.write("measure_view_tokens: missing python package; run: pip install tokenizers\n")
        return 1
    tokenizer_path = os.environ.get("OURO_TOKENIZER", DEFAULT_TOKENIZER)
    if not os.path.isfile(tokenizer_path):
        sys.stderr.write("measure_view_tokens: no tokenizer at %s; set OURO_TOKENIZER\n" % tokenizer_path)
        return 1
    tokenizer = Tokenizer.from_file(tokenizer_path)
    if argv[0] == "--text":
        print(json.dumps({"tokens": len(tokenizer.encode(argv[1]).ids)}))
        return 0
    counts = []
    for path in sorted(glob.glob(os.path.join(argv[0], "*.txt"))):
        with open(path, encoding="utf-8") as handle:
            counts.append(len(tokenizer.encode(handle.read()).ids))
    if not counts:
        sys.stderr.write("measure_view_tokens: no *.txt files in %s\n" % argv[0])
        return 1
    counts.sort()
    print(json.dumps({"view_files": len(counts), "view_tokens_p50": nearest_rank(counts, 0.5),
                      "view_tokens_p90": nearest_rank(counts, 0.9)}))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
