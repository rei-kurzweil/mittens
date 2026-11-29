"""Compact self-time list from a perf.data, one short line per symbol.

Usage: perf-flat.py PERF_DATA [TOP] [MIN_PERCENT]   (defaults: 60, 0.3)

Generic arguments collapse to <…> and module paths to their last two
segments. Iterator adapters and other generic helpers keep a "via" hint:
the first System::method::{closure} named inside their arguments, which is
usually the caller that matters. Identical code folded by the linker can
still carry an unrelated name.
"""
import re
import subprocess
import sys

PATH = re.compile(r"\b(?:[A-Za-z_]\w*::)+([A-Za-z_]\w*::[A-Za-z_]\w*)\b")
HINT = re.compile(r"([A-Z]\w*)>?::(\w+)::\{closure#\d+\}")


def collapse_generics(name):
    """Replace Ident<...> and ::<...> argument lists with <…>; keep <A as B> path heads."""
    out, i = [], 0
    while i < len(name):
        c = name[i]
        # After an identifier or `::` (turbofish) it is an argument list.
        if c == "<" and i > 0 and (name[i - 1].isalnum() or name[i - 1] in "_:"):
            depth = 0
            while i < len(name):
                depth += {"<": 1, ">": -1}.get(name[i], 0)
                i += 1
                if depth == 0:
                    break
            out.append("<…>")
            continue
        out.append(c)
        i += 1
    return "".join(out)


def shorten(symbol):
    hint = HINT.search(symbol)
    short = PATH.sub(r"\1", collapse_generics(symbol))
    if hint:
        via = f"{hint.group(1)}::{hint.group(2)}"
        if via not in short:
            short += f"  [via {via}]"
    return short


def main(data, top=60, min_percent=0.3):
    report = subprocess.run(
        ["perf", "report", "-i", data, "--no-children", "--sort", "dso,symbol", "-g", "none",
         "--percent-limit", str(min_percent), "--stdio", "-t", "|"],
        capture_output=True, text=True, check=True).stdout
    rows = []
    for line in report.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|")]
        if len(parts) < 3:
            continue
        percent, dso, symbol = parts[0], parts[1], "|".join(parts[2:])
        symbol = re.sub(r"^\[[.k]\]\s*", "", symbol)
        rows.append((percent, dso.rsplit("/", 1)[-1], shorten(symbol)))
    width = max((len(dso) for _, dso, _ in rows[:top]), default=4)
    for percent, dso, symbol in rows[:top]:
        print(f"{percent:>7}  {dso:<{width}}  {symbol}"[:200])


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1], *(int(sys.argv[2]),) if len(sys.argv) > 2 else (),
         *(float(sys.argv[3]),) if len(sys.argv) > 3 else ())
