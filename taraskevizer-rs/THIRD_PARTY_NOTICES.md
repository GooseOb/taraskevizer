# Third-party data notices

## GrammarDB (CC BY-SA 4.0)

The following files in this repository are derived from the Belarusian
grammar database [Belarus/GrammarDB](https://github.com/Belarus/GrammarDB):

- `crates/core/src/dict/data/first_stressed.txt`
- `crates/core/src/dict/data/iwords.txt`

**Source:** verified release
[v1.11.0 / RELEASE-202611](https://github.com/Belarus/GrammarDB/releases/tag/v1.11),
specifically
`linguistics.grammardb.data.assembly-1.11.0.zip`,
file `spellchecker/slovy-2008-stress.txt` (one stressed word form per line,
with U+0301 after the stressed vowel). The upstream repository is maintained
by the Belarus language community (see its contributor list).

**Licence:** [Creative Commons Attribution-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-sa/4.0/).
A copy of the upstream licence text is included at
`THIRD_PARTY_LICENSES/GrammarDB-CC-BY-SA-4.0.txt`.

**Changes made to the data:**

- selected word forms whose stress falls on the first vowel (syllable) — the
  source list provides exact stress placement, replacing the former heuristic
  word lists for `ня`/`бяз`;
- selected word forms beginning with `і` **whose first syllable (the initial
  `і`) is stressed** — the i-word list used by the ` і(?=iwords)` iotacization
  and softening rules; the leading `і` is stripped because the matcher starts
  after it, and the bare conjunction `і` is excluded;
- lowercased, removed stress marks, deduplicated and sorted both sets;
- front-coded each set (shared character count with the previous word plus a
  suffix) to keep the embedded data small.

**Regeneration:** `python3 tools/gen_grammardb_data.py` (optionally with
`--zip PATH` to use a local release archive). The generated files carry a
provenance header and are checked into the repository so builds remain
offline and reproducible.

The derived data sets above remain under CC BY-SA 4.0. The Rust source code
of `taraskevizer` itself stays under the repository's MIT licence; the two
licences apply to their respective parts of the distribution.
