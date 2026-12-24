"""Sind die Tests gut genug? Baut zufällige Fehler in eine Kopie des Codes ein; die Tests müssen jeden bemerken.

    python tools/mutants.py PAKET [ANZAHL] [STARTZAHL]        etwa: spider-engine 40 1

Gemeldet werden die Fehler, die niemand bemerkt hat. Nicht jeder davon ist eine Lücke: Manche Änderung bewirkt nichts.
"""
import concurrent.futures
import os
import queue
import random
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(ROOT, "target", "mutants")
LANES = 3
SWAPS = {" + ": " - ", " - ": " + ", " < ": " <= ", " <= ": " < ", " > ": " >= ", " >= ": " > ", " == ": " != ", " != ": " == ",
         " && ": " || ", " || ": " && ", " += ": " -= ", " -= ": " += ", "true": "false", "false": "true", ".min(": ".max(",
         ".max(": ".min(", " / ": " * ", " * ": " / ", "..=": ".."}
PATTERN = re.compile("|".join(re.escape(key) for key in sorted(SWAPS, key=len, reverse=True)) + r"|(?<![\w.])\d+(?![\w.])")


def places(package):
    found = []
    folder = os.path.join(ROOT, "crates", package, "src")
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if not name.endswith(".rs") or os.path.isdir(path):
            continue
        with open(path, encoding="utf-8") as file:
            text = file.read().split("#[cfg(test)]")[0]
        at = 0
        for line in text.splitlines(keepends=True):
            code = line.split("//")[0]
            if not code.lstrip().startswith(("#", "use ", "pub use ")):
                found += [(name, at + hit.start(), hit.group()) for hit in PATTERN.finditer(code)]
            at += len(line)
    return found


def main():
    package, count, seed = sys.argv[1], int((sys.argv + ["30"])[2]), int((sys.argv + ["30", "1"])[3])
    rng = random.Random(seed)
    chosen = rng.sample(places(package), count)
    lanes = queue.Queue()
    for lane in range(LANES):
        folder = os.path.join(WORK, str(lane))
        shutil.rmtree(folder, ignore_errors=True)
        ignore = shutil.ignore_patterns("target", "dist", ".git")
        shutil.copytree(ROOT, folder, ignore=ignore)
        lanes.put(folder)
    jobs = str(max(1, (os.cpu_count() or 4) // (LANES + 1)))

    def test(folder, timeout=150):
        env = dict(os.environ, CARGO_TARGET_DIR=folder + "_target", CARGO_BUILD_JOBS=jobs, CARGO_PROFILE_DEV_DEBUG="0")
        env.setdefault("RUST_TEST_THREADS", jobs)
        try:
            done = subprocess.run(["cargo", "test", "-q", "-p", package], cwd=folder, env=env, capture_output=True, timeout=timeout,
                                  text=True, encoding="utf-8", errors="replace")
        except subprocess.TimeoutExpired:
            return "bemerkt (hängt)"
        if done.returncode == 0:
            return "NICHT BEMERKT"
        return "übersetzt nicht" if "could not compile" in done.stderr else "bemerkt"

    def run(mutant):
        name, at, old = mutant
        folder = lanes.get()
        try:
            path = os.path.join(folder, "crates", package, "src", name)
            with open(path, encoding="utf-8", newline="") as file:
                text = file.read()
            new = SWAPS.get(old) or str(int(old) + 1)
            assert text[at:at + len(old)] == old
            line = text[:at].count("\n") + 1
            with open(path, "w", encoding="utf-8", newline="") as file:
                file.write(text[:at] + new + text[at + len(old):])
            result = test(folder)
            with open(path, "w", encoding="utf-8", newline="") as file:
                file.write(text)
            return result, "%s:%d: '%s' -> '%s'   %s" % (name, line, old, new, text.splitlines()[line - 1].strip()[:110])
        finally:
            lanes.put(folder)

    with concurrent.futures.ThreadPoolExecutor(LANES) as pool:
        folders = [lanes.get() for _ in range(LANES)]
        # der unveränderte Code muss bestehen; das erste Übersetzen dauert
        control = set(pool.map(lambda folder: test(folder, 900), folders))
        for folder in folders:
            lanes.put(folder)
        if control != {"NICHT BEMERKT"}:
            sys.exit("Schon der unveränderte Code besteht nicht: %s" % control)
        totals = {}
        for result, text in pool.map(run, chosen):
            totals[result] = totals.get(result, 0) + 1
            if result == "NICHT BEMERKT":
                print(result, text, flush=True)
    print(", ".join("%d %s" % (count, result) for result, count in sorted(totals.items())))
    shutil.rmtree(WORK, ignore_errors=True)


if __name__ == "__main__":
    main()
