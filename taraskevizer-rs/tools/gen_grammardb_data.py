#!/usr/bin/env python3
"""Regenerate the GrammarDB-derived word sets used by the core crate.

Source of truth: the *verified* GrammarDB release referenced by
https://github.com/Belarus/GrammarDB/releases/tag/v1.11

    https://repo1.maven.org/maven2/io/github/belarus/linguistics.grammardb.data.assembly/1.11.0/linguistics.grammardb.data.assembly-1.11.0.zip

Two sets are extracted from ``spellchecker/slovy-2008-stress.txt`` (one stressed
word form per line, stress = U+0301 after the stressed vowel):

* words whose stress falls on the FIRST vowel (syllable) -> ``ня``/``бяз`` rule;
* words starting with ``і`` whose FIRST syllable (the ``і``) is stressed ->
  i-words (iotacization / ``йі``); the leading ``і`` is stripped because the
  matcher starts right after it.

Both are lowercased, de-stressed, deduplicated, sorted and front-coded before
being written to ``crates/core/src/dict/data/``.  See THIRD_PARTY_NOTICES.md:
the output is a derivative of GrammarDB, CC BY-SA 4.0.

Usage:
    python3 tools/gen_grammardb_data.py [--zip PATH] [--url URL]
"""

from __future__ import annotations

import argparse
import pathlib
import sys
import urllib.request
import zipfile

DEFAULT_URL = (
    "https://repo1.maven.org/maven2/io/github/belarus/"
    "linguistics.grammardb.data.assembly/1.11.0/"
    "linguistics.grammardb.data.assembly-1.11.0.zip"
)
SOURCE_FILE = "spellchecker/slovy-2008-stress.txt"
STRESS = "\u0301"
VOWELS = frozenset("ёуеыаоэяію")
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "crates/core/src/dict/data"

HEADER = (
    "# Derived from Belarus/GrammarDB v1.11.0 (RELEASE-202611),\n"
    "# file spellchecker/slovy-2008-stress.txt, licensed CC BY-SA 4.0.\n"
    "# Changes: kept only first-syllable-stressed forms, lowercased, de-stressed,\n# deduplicated, sorted, front-coded; i-word entries drop the leading `і`.\n"
    "# Regenerate: python3 tools/gen_grammardb_data.py\n"
    "# Each data line is: <shared char count with previous word><TAB><suffix>.\n"
)


def first_syllable_stressed(word: str) -> bool:
    """True when U+0301 follows the first vowel of ``word``."""
    idx = word.find(STRESS)
    return idx >= 0 and sum(1 for c in word[:idx] if c in VOWELS) == 1


def read_words(zip_path: pathlib.Path) -> tuple[set[str], set[str]]:
    first: set[str] = set()
    iwords: set[str] = set()
    with zipfile.ZipFile(zip_path) as zf:
        with zf.open(SOURCE_FILE) as raw:
            for line in raw:
                word = line.decode("utf-8").rstrip("\n\r")
                if not word:
                    continue
                # Lowercase BEFORE checking: the source also has capitalised
                # lemmas (`І́ста`, `Ё́дам`), whose uppercase vowel must count.
                word = word.lower()
                plain = word.replace(STRESS, "")
                stressed_first = first_syllable_stressed(word)
                if stressed_first:
                    first.add(plain)
                if stressed_first and plain.startswith("і") and plain != "і":
                    # `ji`/softening applies only when the initial `і` carries
                    # the stress (e.g. `ібіс`, `іхны`, `іншага`), not to every
                    # і-initial word (`імама`, `ігрушы`, `інфармацыя`). Store
                    # the part AFTER the leading `і`: the lookahead starts
                    # right after it. Bare `і` is the conjunction, excluded.
                    iwords.add(plain[1:])
    return first, iwords


def write_front_coded(path: pathlib.Path, words: set[str]) -> None:
    previous = ""
    with path.open("w", encoding="utf-8", newline="\n") as out:
        out.write(HEADER)
        for word in sorted(words):
            shared = 0
            for a, b in zip(previous, word):
                if a != b:
                    break
                shared += 1
            out.write(f"{shared}\t{word[shared:]}\n")
            previous = word
    print(f"{path.relative_to(ROOT)}: {len(words)} words, {path.stat().st_size} bytes")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--zip", type=pathlib.Path, help="local GrammarDB release ZIP")
    parser.add_argument("--url", default=DEFAULT_URL, help="ZIP URL when --zip is absent")
    parser.add_argument("--cache", type=pathlib.Path, default=pathlib.Path("/tmp/grammardb-release.zip"))
    args = parser.parse_args()

    if args.zip:
        zip_path = args.zip
    else:
        zip_path = args.cache
        if not zip_path.exists():
            zip_path.parent.mkdir(parents=True, exist_ok=True)
            print(f"Downloading {args.url} -> {zip_path}", file=sys.stderr)
            urllib.request.urlretrieve(args.url, zip_path)

    first, iwords = read_words(zip_path)
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    write_front_coded(OUT_DIR / "first_stressed.txt", first)
    write_front_coded(OUT_DIR / "iwords.txt", iwords)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
