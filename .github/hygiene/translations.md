<!-- marker -->
<!-- name --> (`<!-- tag -->`) is behind the game's English: **<!-- entries --> missing or outdated entries, <!-- words --> English words**, on `main` as [the weekly run](<!-- run -->) read it. Each reads in English until it is translated (R9599000).

**Wanted**

- Translate every entry `cargo jackioh translations --lang <!-- tag --> --out <file>` writes, following `docs/i18n.md` (Taking a batch, and its tables for this language). Run it yourself first: the list below is from the run, and `main` has moved since.
- Remove this language's leftover entries with `--prune`.
- Change no English, no other language and no rule. Turn no language on or off.

**Done when**

- On the branch, `cargo jackioh translations --lang <!-- tag -->` prints `<!-- tag -->: nothing missing or outdated`.
- `cargo test -p jackioh-tools --test export_card_text` and `pnpm --dir apps/web test src/i18n` pass, and the files they write are committed.

**The list**

<!-- list -->

---
_Kept by `.github/workflows/translations.yml`: while this waits, each weekly run rewrites it._
