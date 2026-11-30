"""Compact self-time list from a perf.data, one short line per symbol.

Usage: perf-flat.py PERF_DATA [TOP] [MIN_PERCENT]   (defaults: 60, 0.3)
       perf-flat.py PERF_DATA --callers PATTERN [MIN_PERCENT]   (default: 1)

--callers reads perf report's folded call chains with a frame containing PATTERN (a substring of the demangled name, e.g.
evaluator::collect) and sums them by the nearest System::method above that
frame, then by call chain.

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
        if via not in short.replace(">", ""):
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
        # perf adds empty "-" columns after the symbol with -g none.
        percent, dso, symbol = parts[0], parts[1], parts[2]
        symbol = re.sub(r"^\[[.k]\]\s*", "", symbol)
        rows.append((percent, dso.rsplit("/", 1)[-1], shorten(symbol)))
    rows = merge_unnamed(rows)
    width = max((len(dso) for _, dso, _ in rows[:top]), default=4)
    for percent, dso, symbol in rows[:top]:
        print(f"{percent:>7}  {dso:<{width}}  {symbol}"[:220])


def merge_unnamed(rows):
    """Fold bare 0x… addresses (no symbols for that library) into one row per library."""
    named, unnamed = [], {}
    for percent, dso, symbol in rows:
        if re.fullmatch(r"0x[0-9a-f]+", symbol):
            unnamed[dso] = unnamed.get(dso, 0.0) + float(percent.rstrip("%"))
        else:
            named.append((percent, dso, symbol))
    for dso, total in unnamed.items():
        named.append((f"{total:.2f}%", dso, "(unnamed addresses, summed)"))
    return sorted(named, key=lambda row: -float(row[0].rstrip("%")))


SYSTEM = re.compile(r"\b(\w+(?:System|Pass|Backend|State))>?::(\w+)")


def samples(data):
    """Yield (percent, [symbol, ...]) per call chain, leaf first.

    perf script drops the frames of the main threads' samples on some perf
    builds, so this reads perf report's folded call graph instead.
    """
    report = subprocess.run(
        ["perf", "report", "-i", data, "--no-children", "--sort", "symbol", "--stdio",
         "-g", "folded,0,caller,function,percent", "--percent-limit", "0.05",
         # Inline expansion runs addr2line per frame; it is slow and fails on
         # a stale build-id cache, which leaves no chains at all.
         "--no-inline"],
        capture_output=True, text=True, check=True).stdout
    for line in report.splitlines():
        m = re.match(r"^\s*([\d.]+)%\s+(.*)$", line)
        if not m or re.match(r"\[[.k]\]", m.group(2)):
            continue  # Not a stack line, or a top-level "[.] symbol" entry.
        yield float(m.group(1)), list(reversed(m.group(2).split(";")))


def callers(data, pattern, min_percent=1.0, depth=8):
    """Who calls the symbols containing PATTERN: by nearest System::method, then by chain."""
    total, matched = 100.0, 0
    by_system, by_chain = {}, {}
    stacks = 0
    for period, frames in samples(data):
        stacks += 1
        hit = next((i for i, f in enumerate(frames) if pattern in f), None)
        if hit is None:
            continue
        matched += period
        chain = []
        for frame in frames[hit:]:
            name = shorten(re.sub(r"\+0x[0-9a-f]+$", "", frame))
            if not chain or chain[-1] != name:  # fold recursion
                chain.append(name)
        system = next((f"{m.group(1)}::{m.group(2)}" for name in chain[1:]
                       for m in [SYSTEM.search(name)] if m), "(no System frame)")
        by_system[system] = by_system.get(system, 0) + period
        key = " <- ".join(chain[:depth])
        by_chain[key] = by_chain.get(key, 0) + period
    if not stacks:
        sys.exit("perf report printed no call chains (was it recorded with --call-graph?)")
    print(f"{100 * matched / total:.2f}% of samples include '{pattern}'\n")
    print("Nearest System::method above it:")
    for name, value in sorted(by_system.items(), key=lambda kv: -kv[1]):
        if 100 * value / total >= min_percent / 4:
            print(f"{100 * value / total:7.2f}%  {name}")
    print(f"\nCall chains (first {depth} frames, recursion folded):")
    for name, value in sorted(by_chain.items(), key=lambda kv: -kv[1]):
        if 100 * value / total >= min_percent:
            print(f"{100 * value / total:7.2f}%  {name}"[:400])


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    if len(sys.argv) > 3 and sys.argv[2] == "--callers":
        callers(sys.argv[1], sys.argv[3], *(float(sys.argv[4]),) if len(sys.argv) > 4 else ())
        sys.exit()
    main(sys.argv[1], *(int(sys.argv[2]),) if len(sys.argv) > 2 else (),
         *(float(sys.argv[3]),) if len(sys.argv) > 3 else ())
