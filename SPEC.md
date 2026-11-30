# JackiOh — Master Game Specification

The specification now lives in [`spec/`](spec/README.md), as one note per section and one per ruling (v0.3.0, #306, #133). This file is a pointer, so that links to it still land somewhere.

Every id is unchanged, so every citation of the old file still holds:

- `SPEC §N` and `SPEC §N.M` are the `## N.` and `### N.M` headings of `spec/NN-<slug>.md`: §2 is [`spec/02-core-systems.md`](spec/02-core-systems.md). A long section (§6, §8, §9, §10) is a folder of one note a subsection beside its opening: §6.3 is [`spec/06-keywords/6.3-actions-and-verbs.md`](spec/06-keywords/6.3-actions-and-verbs.md), §10.8 [`spec/10-engine-guide/10.8-viewfor.md`](spec/10-engine-guide/10.8-viewfor.md). [`spec/README.md`](spec/README.md) maps every section to its note.
- `R<n>`, a row of the old §11 table, is the note `spec/rulings/R<nnnn>.md`, zero-padded to four digits at least: R113 is [`spec/rulings/R0113.md`](spec/rulings/R0113.md). Its front matter names the tests that prove it (`proven_in`).
- Where each block of rulings came from: [`spec/11-rulings.md`](spec/11-rulings.md)'s prose for the early rulings, and since then `spec/history/<issue>.md`, a line for each fold naming the issue, the day and its rulings (R5325000); the paragraphs merged since the last daily fold are in `spec/pending/`.

To find a ruling, open `spec/rulings/R<nnnn>.md`. To find the rulings on a point, a section or a card, or one entry of a long note without reading the note, follow [`spec/README.md`, Looking things up](spec/README.md#looking-things-up); [`spec/INDEX.md`](spec/INDEX.md) is every ruling on one line (id, title, note and what it touches, rewritten daily).

To add a ruling, follow [`spec/README.md`](spec/README.md#adding-a-ruling) (CLAUDE.md rule 3): a new note with the lowest number free in its issue's block (issue N owns R(N×1000) to R(N×1000+999)), a test named after it, its §11 paragraph in `spec/pending/<issue>.md`, then `cargo jackioh spec check`.

The rules of precedence are unchanged: the spec is the only source of rules, cards and engine design, and a doc that disagrees with it is the bug.
