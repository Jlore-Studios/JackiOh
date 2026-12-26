# JackiOh — Review File

Two audits, run by an agent that does not fix anything, only reports. **Part A** audits `SPEC.md` against the source documents and against itself. **Part B** audits the implementation against `SPEC.md`. Run A before any build work and again whenever SPEC.md changes. Run B before a set ships (a `tier:major` pull request, CLAUDE.md rule 8) and before release.

## 0. Rules for the reviewer

- You are the reviewer. Do not edit code or the spec. Produce findings and a verdict.
- Every finding needs evidence: a file path with line numbers, or a SPEC section number plus a quoted phrase of at most 15 words, or a test name and its output.
- Severity: **BLOCKER** = a rule, card, or invariant is wrong or missing; **MAJOR** = a required test, ruling, or acceptance item is absent, or a spec statement is ambiguous enough that two implementers would diverge; **MINOR** = wording, numbering, cross-reference.
- Verdict: any BLOCKER → **FAIL**. Any MAJOR with no BLOCKER → **FAIL-MAJOR** (work may continue, but the set does not ship until each MAJOR is fixed). Otherwise **PASS**.
- Do not accept "it works when I play it" as evidence for a rule; a named passing test is evidence, a manual trace against a fixture state is evidence, a claim is not.
- Report format at the end of this file. Findings are numbered A-1…, B-1….

---

## Part A — Spec audit (SPEC.md against the sources and itself)

Inputs: `SPEC.md`, `JackiOh_Mechanics.md`, `JackiOh_Core_Cards.md`, `JackiOh_Classic_Cards.md` (the designer's Classic and Classic+ list, patch v0.2.0), `JackiOh_Meditative_Cards.md` (the designer's Meditative list of 2026-10-08, issue #496), `JackiOh_MeditativePlus_Cards.md` (the designer's Meditative+ list of 2026-10-18, issue #1173), `JackiOh_Stinkyscape_Cards.md` (the designer's Stinkyscape list, issue #1836, shipped by #1884, R1857000), `JackiOh_TrainingGrounds_Cards.md` (the designer's Training Grounds list of 2026-10-28, tracker #2193, shipped by #2204, R2194000), `JackiOh_StinkyscapePlus_Cards.md` (the designer's Stinkyscape+ list, tracker #3533, shipped by #3573, R3535000), `JackiOh_FelinorsVsHumans_Cards.md` (the designer's Felinors vs Humans list, tracker #5220, shipped by #5222, R5222000), `JackiOh_StinkyscapePlusPlus_Cards.md` (the designer's Stinkyscape++ list, tracker #5676, shipped by #5677, R5677000), `ARCHITECTURE-CCG.md`. The design briefs `docs/classic-sets.md` (Classic/Classic+), `docs/meditative-set.md` (Meditative), `docs/meditative-plus-set.md` (Meditative+), `docs/stinkyscape-set.md` (Stinkyscape), `docs/training-grounds-set.md` (Training Grounds), `docs/felinors-vs-humans-set.md` (Felinors vs Humans) and `docs/stinkyscape-plus-plus-set.md` (Stinkyscape++) read their lists card by card; where SPEC follows the brief's default over an ambiguous source line, §11's rows (R380–R439 for v0.2.0; the Meditative rulings §8.8 cites, R1420 among them) say so, and that difference is intended.

### A1 Completeness against the sources

| Check | Method | Acceptance condition |
| --- | --- | --- |
| A1.1 Keywords | List every keyword and term under "Keywords" in `JackiOh_Mechanics.md` (Card Type, Classifiers, Tokens, Piles, Units, Spell, Field Spell, Backrow, Trap, Taunt, Armor, Heal, Rush, Charge, First Strike, Poisonous, Discover, Lifesteal, Reborn, Divine Shield, Stack, Plague Token, Cry, Death, Aura, Flicker, Destroy, Recruit, Exile, Trample, Discard, Counter, Permanent, Indestructible, Immutable, Transform, Summon, Radiant, Cleave, Bounce, Mana, Lock, Tribute, Sacrifice, Lucky, Cast on draw, Targets chosen randomly, Quickdraw, Start of turn, End of turn, Combo, Echo, Vanilla, Embiggen, Fatigue, Fuse, Steal, and since patch v0.2.0 Animated, Degrade, Upgrade, Activate, Brittle X), plus every row of the §6.1 keyword table and the §6.2 trigger table and every verb of the §6.3 table as printed today (Windfury, Temporary, Deft, Untributable, Equip, Ranged, Flying, Cloaked, Crater, Flashback, Lucky X, Luck X, Start of Game, Once per Turn, Trigger multiplier, Replacement, Attack summon, Craft among them — the §6.1 'Combat keyword' row is a pool label, not a keyword, per its own row text, and is skipped). For each term, row and verb, find it in SPEC §3–§7. | Every listed term, every §6.1 and §6.2 row and every §6.3 verb is defined with engine semantics, or its absence is stated deliberately in SPEC. Flicker and Counter have §6.3 rows since v0.2.0 (C #14, C #10). |
| A1.2 Systems | For each bullet under "Systems", "Deckbuilding", "Combat", "Zones", "Notes" in the mechanics sheet, find the sentence in SPEC §2–§4 that encodes it. | Each bullet maps to a sentence with the same numbers (1 mana per turn to 5 (the sheet's 4, raised by R9280000), draw 1, 60-turn cap (the designer's "double turn limit", R389), auto-skip, draw offers, P1 draws 3 / P2 draws 4 (R2368000), mulligan, 25 cards no duplicates (the sheet's 20, raised by R1705000), 30 health, heal above 30 for heroes only, attack once or switch, summoned in Attack, no attack on summon turn but may switch, 5 unit zones, 5 backrow, lanes, the self-copy exclusion for Discover and random generation (by id, R387), patch history (R388), the AI's sweep leaning toward at-risk cards (R390), a Tribute paying for its own zone (R391)). Any missing or changed number is a BLOCKER. |
| A1.3 Cards | Parse `JackiOh_Core_Cards.md` headers with the pattern `**(Cost) Name … #Index**` and stat lines `A/H`, splitting at `~~~` (or `~~`). Build a table of index, name, cost, type, tags, rarity, base stats, radiant stats, base text, radiant text. Diff it against SPEC §8 rows. Do the same for `JackiOh_Classic_Cards.md` against §8.6 and §8.7 (set, number, and each token after its card). Do the same for `JackiOh_Meditative_Cards.md` against §8.8 (set, number, and each token after its card). Do the same for `JackiOh_MeditativePlus_Cards.md` against §8.9 (set, number, and each token after its card). Do the same for `JackiOh_TrainingGrounds_Cards.md` against §8.11 (set, number, the token #39.1 after #39, and the twenty snapshots #41–#60 against the Core rows they copy). Do the same for `JackiOh_StinkyscapePlus_Cards.md` against §8.12 (set, number, each token after its card, and the second card on each reused number at #161–#166). | All 100 indices and the tokens 51.1, 65.1, 90.1, 93.1, 95.1 appear once each in §8; cost and stats match exactly; type and tags match except where §5.3 lists a correction; rarity differs only in the way §8's rarity paragraph states (source grouping superseded; Classic and Classic+ keep the designer's but for R739's twelve moves); every functional clause in the source text (each number, each "choose one" option, each keyword) is represented in the Base or Radiant column. For Classic and Classic+, all 90 and 78 numbers and the 28 N.k tokens appear once each (§8.7's renumbering and §5.3's second table are the intended differences), and a Radiant face the source left missing, identical or clause-dropping is the one §8 prints with the audit's reason. For Meditative, all 102 numbers and the 30 N.k tokens appear once each — the count §8.8's census states (`spec/08-catalog/8.8-meditative.md:1-3`) — with §8.8's renumbering paragraph (doubled #28/#93, the unnumbered stub at #62, #97.1–#97.9, #98–#102) as the intended difference, and a Radiant face the source left missing, identical or clause-dropping is the one §8 prints with the audit's reason. For Meditative+, all 26 numbers and the 4 N.k tokens (#1.1, #1.2, #16.1, #20.1) appear once each, with §8.9's decisions (#17 Dogpile, #24 a Unit, #26 Mythic, R1178002) and #1220's Radiant numbers set at double (#9 Spell Damage +4 and #17 4 damage, the source's 5) as the intended difference. For Training Grounds, all 60 numbers and the token #39.1 appear once each in §8.11, with §8.11's decisions (#28 and #29 Units, the designer's casing and hyphens, the snapshots at their Core rarities, R2194002) and `docs/training-grounds-set.md` TG6's readings as the intended difference. Do the same for `JackiOh_FelinorsVsHumans_Cards.md` against §8.14: all 197 numbers (#116–#197 the Plagiarized reprints, each the Infinite Assault card it copies) and the 35 tokens (the 22 sub-numbered ones after their cards, and Jilliax Deluxe's 13 modules #112.1–#112.13) appear once each, with `docs/felinors-vs-humans-set.md` FV0's owner's calls and FV2's readings as the intended difference. Do the same for `JackiOh_StinkyscapePlusPlus_Cards.md` against §8.15: all 43 numbers and the 2 tokens (Water and Heavy Water, after #18) appear once each, with `docs/stinkyscape-plus-plus-set.md` SPP0's owner's calls (5 Year Plan's Year 1 on the turn after it is cast; Water and Heavy Water as (0) Spell Resource tokens) and SPP2's readings as the intended difference. A missing clause, a wrong number, or a wrong stat is a BLOCKER. |
| A1.4 Tokens | Every token the source names (Rush Token, Sheep Token, Felinor Token, the X/X token of #18, KY's Empty Notebook, Spikey Pillow, Super-Virus, Combo-Fodder, Chaos Golem, Lava Golem as a card not a token; and the Classic+ tokens and the ten AI generated cards, and the Meditative thirty (§7's Meditative list, each row repeated in §8.8), and the Meditative+ six (§7's Meditative+ table, each row repeated in §8.9, its four AI generated cards among them), and the Stinkyscape fifty-two (§7's Stinkyscape table, each row repeated in §8.10, its ten AI generated cards S T-AI-1 to S T-AI-10 among them), the Training Grounds one (§7's Training Grounds table, its row repeated in §8.11), and the Stinkyscape+ thirty-nine (§7's Stinkyscape+ table, each row repeated in §8.12, its seven AI generated cards S+ T-AI-1 to S+ T-AI-7 among them), and the Felinors vs Humans thirty-five (§7's Felinors vs Humans table, each row repeated in §8.14), and the Stinkyscape++ two (§7's Stinkyscape++ table, each row repeated in §8.15)) is in §7 with cost, stats, text and the generating cards. | 216 rows (11 Core, 1 Classic, 38 Classic+, 30 Meditative, 7 Meditative+, 52 Stinkyscape, 1 Training Grounds, 39 Stinkyscape+, 35 Felinors vs Humans, 2 Stinkyscape++ — the census §7's intro states); "Generated by" lists match a grep of §8 for the token name. |
| A1.5 Architecture | For each section of `ARCHITECTURE-CCG.md` (trust model, server-side match, turn timers/actor, action log, engine requirements, reconnect, invite gate, codes, trusted devices, collection, catalog versioning, loadouts L1–L6, validate at save and queue, freeze decks, shared validator, matchmaking, tiny population, abandonment, topology, abuse surface, build order, out of scope), find what SPEC §9 decides on its subject. The notes are background, not a requirement: SPEC §9 and its rulings decide the architecture. | SPEC §9 decides each subject, by the notes' design or by another it states; a departure that §9 or a ruling states is no finding, however far it is from the notes. A finding is a subject §9 leaves undecided, or a departure that breaks one of §9's own guarantees (the server decides every outcome, a client never receives hidden information, a finished match replays from its log). The loadout rules carry JackiOh's numbers (25 cards, `DECK_SIZE`, R1705000; 1 copy); trusted devices may be omitted. |

### A2 Internal consistency of SPEC.md

| Check | Acceptance condition |
| --- | --- |
| A2.1 Cross-references | Every "§n", "section n", "(n.n)" and "R<n>" mentioned in SPEC resolves to an existing heading or row. |
| A2.2 Counts | §1's counts of cards, set by set and in all, and of tokens equal the census `cargo jackioh catalog check` prints (`crates/cards/src/census.rs`); §7 has as many token rows as §1 states; §8 has as many non-token rows as §1 states, set by set (§8.1–§8.5 Core, §8.6 Classic, §8.7 Classic+, §8.8 Meditative, §8.9 Meditative+, §8.10 Stinkyscape, §8.11 Training Grounds, §8.12 Stinkyscape+, §8.14 Felinors vs Humans, §8.15 Stinkyscape++); each set's rarity sentence in §8 sums to its card count and equals the count of each rarity value in that set's tables (recount them). |
| A2.3 Rulings | Every "(ruling)" or "Ruling:" in §2–§10 has a matching row in §11, and every §11 row's "Cards affected" indices exist in §8. Rows marked "decide" are exactly the ones §11's intro lists. |
| A2.4 Pipeline order | The damage order in §4.4 (steps 0–10, and 4a) is the order every other mention uses (§6.1 Armor/Divine Shield/Poisonous/Lifesteal/Trample/Cleave rows, §8 True Strike, Anti-oneshot Armor, Fed Fauci). |
| A2.5 Pools | Compute from §8 across the ten sets (pools reach every set unless a card names one, R380, R1420): KY-tagged non-token cards (Core #31, #51, #82, C+ #41, #42, #62, M #34, #38, #45, #79, #87, M+ #20, #25, S #25, FvH #3, #4, #39, #91, #92, #107; +#57 itself); (1) Cost Trap and Field Trap cards; Legendary-rarity non-token cards per the rarity columns; Fruit cards plus the five Grapes (R382). Check the pool statements in §8 (#57, #67, #83, and every §8.6/§8.7/§8.8/§8.9 card that names a pool) and in §11 match these computed sets. If the rarity columns changed the Legendary set, the Transmogulate pool statement must reflect it; otherwise BLOCKER. |
| A2.6 Token rules | §3.2, §6.3 and §7 agree on what happens to unit tokens and spell tokens leaving the field, hand and library. |
| A2.7 Radiant rules | §5.2's bullets are not contradicted by any §8 Engine cell (search "radiant" in §8 Engine column). |
| A2.8 Cry rule | R1 is stated once in §6.2 and every §8 row that summons copies, recruits or reborn units is consistent with it (Duplicating Felinors, Carnivorous Cube, Call to Arms, Right-house defender, Radiant Saintess). |
| A2.9 Turn structure | The order start-of-turn triggers → draw → main → end-of-turn triggers → trap window → cleanup appears identically in §2.2, §6.2 and §10.3. |

### A3 Implementability

| Check | Acceptance condition |
| --- | --- |
| A3.1 Primitives | Every verb used in a §8 Base or Radiant cell (destroy, summon, exile, bounce, steal, transform, discover, recruit, fuse, lock, heal, deal damage, draw, add to hand, shuffle into, discard, make radiant, gain mana, …) has a row in §6.3 or a stat/keyword helper in §10.4. |
| A3.2 Prompts | Every choice a card makes maps to a prompt kind listed in §10.6 (`discover, target, mode, mulligan, hand, zone, tribute, direction, x, embiggen, number, answer, cell, reward, pick, craft, market`). List any card needing a kind not listed: MAJOR. |
| A3.3 Randomness | Every random effect in §8 states its pool and exclusions (tokens, self) or points to §5.1's `catalog.query`; every chance-based effect states the probability and whether Lucky applies. |
| A3.4 Timing | Every trigger in §8 names its moment (start of turn, end of turn, on play, after play, on death, on damage, on draw, on summon) and whose turn it fires on when it can fire on the opponent's turn (traps, Bread and Butter, Intern Stimmy, Corpse Eater, Moths to the Flame). |
| A3.5 State | Every card that remembers something (Carnivorous Cube, Combo-Index, Heroic Power, Fed Fauci, KY's Math Equation, K-Pop Fanatic, Recycling Initiative, Twinspell, Professor Curvature, Ceaseless Void) names where in §10.1 it is stored. |
| A3.6 Unbounded loops | Every self-recursive or self-copying effect has a terminator stated (Call to Chaos cap, Super-Virus via cap and fatigue, Duplicating Felinors via R1 and board size, Right-house defender via non-radiant copy). The engine's loop cap (`RESOLUTION_EVENT_CAP`, §10.3, R3925000) is the backstop for every loop: a terminator is still good design, but a loop that reaches the cap is no longer a crash. |

### A4 Procedure

1. Read SPEC.md fully. Read every source file the Part A inputs paragraph names fully.
2. Run A1.3 mechanically: write a throwaway script that parses the source card list and prints one line per card; compare by eye against §8 row by row, base and radiant. Record every discrepancy with the card index.
3. Walk A1.1, A1.2, A1.4, A1.5 as checklists.
4. Walk A2 and A3 as checklists; for A2.5 actually recount from the tables, do not trust the sentence.
5. Fill the report.

---

## Part B — Implementation audit (code against SPEC.md)

Inputs: the repository, `SPEC.md`, and `BUILD.md` §2 (constants), §4 (tests) and §5 (definition of done). Run everything from a clean checkout.

### B0 Setup

Run the checks `CLAUDE.md`, Commands gives for the Rust, web and e2e code (its `classify` and `mutants.sh` lines read a pull request's own diff and are not part of this audit), then the two this file also names: `cargo jackioh golden check` (B1.2, B8) and `cargo jackioh fuzz` at its default 1,000 seeds, plain and with `--handicap` (B8).

Record the exit code and summary of each. Any non-zero exit is a BLOCKER on its own, but continue the audit; so is any output from `git status --porcelain -- apps/web/src/wire` after the workspace tests (the generated TypeScript differs from what is committed). The e2e run needs the client and the E2E server up first (CLAUDE.md, E2E). Line coverage is measured by the daily super run's `coverage` job (`super.yml`: `cargo llvm-cov` over engine, cards and ai against `.github/coverage-floor.txt`): record its last run's result and date from the repository's Actions page.

### B1 Architecture invariants (SPEC §9.3, §10)

| Check | Method | Acceptance condition |
| --- | --- | --- |
| B1.1 Reducer purity | The B1.1 commands below; read the `[dependencies]` of the five crates' `Cargo.toml` | The five `clippy.toml` are identical and ban the clock, file, environment, thread and process calls and `HashMap`, `HashSet`, `Mutex`, `RwLock`, `RefCell` (CLAUDE.md rule 4); the dependencies are `serde`, `serde_json`, `indexmap`, each other (`jackioh-shared` is taken by none of the others) and (a `ts` feature, the engine's, `jackioh-run`'s or `jackioh-shared`'s) `ts-rs` only; B0's clippy run is clean; every `expect` of a `clippy::disallowed_*` lint is in test or build code and says why in its `reason`. |
| B1.2 Seeded RNG | Read `crates/engine/src/rng.rs`; check `rng_cursor` lives in `GameState`, every random helper advances it, and `reduce` rebuilds the rng from `(state.seed, state.rng_cursor)`. | `cargo jackioh fuzz` folds every game to its live hash; `cargo jackioh golden check` folds the hotseat fixture to its hash. |
| B1.3 Prompts are state | The B1.3 command below; read `crates/engine/src/work.rs` | No async code in the pure crates; what `state.work` holds is plain data (`Resume` records, no closures), so a paused state survives a JSON round trip (a test that round-trips a paused state through JSON exists and passes). |
| B1.4 Nonce dedupe | A test of a replayed nonce exists and passes. | Replayed nonce returns the original result. |
| B1.5 Illegal actions | `reduce` returns `error` and an unchanged state for every kind of illegal action (each has a test); no client-side legality logic beyond calling `legalActions` (`grep -rn "canAttack\|isLegal" apps/web/src` should only find calls into the engine). | Zero client-side rule logic. |
| B1.6 Hidden information | The hidden-information tests exist and pass; additionally serialize a mid-game `viewFor(state, P1)` from a fixture with face-down P2 traps and search the JSON for every P2 hand and library `defId`. | Zero leaks. The server's per-player view tests (B6) pass. |
| B1.7 Effects only | The B1.7 command below: each card script, above its tests | Zero hits; scripts only return `Vec<Effect>`. |

```
# B1.1
diff crates/engine/clippy.toml crates/cards/clippy.toml && diff crates/engine/clippy.toml crates/ai/clippy.toml && diff crates/engine/clippy.toml crates/run/clippy.toml && diff crates/engine/clippy.toml crates/shared/clippy.toml
grep -rn "clippy::disallowed" crates/engine crates/cards crates/ai crates/run crates/shared
# B1.3
grep -rnwE "async|await" crates/engine/src crates/cards/src crates/ai/src crates/run/src crates/shared/src
# B1.7
for f in crates/cards/src/scripts/*/*.rs; do awk '/#\[cfg\(test\)\]/{exit} /\.players\[|\.hand\.push|\.library\.(push|insert|remove)|\.graveyard\.push|&mut GameState/{print FILENAME": "FNR": "$0}' "$f"; done
```

### B2 Rules conformance (SPEC §2–§7)

For each row, name the test(s) that prove it, or trace a fixture state through the code by hand and record the trace.

| Spec | Checks | Acceptance |
| --- | --- | --- |
| §2.1 Setup | Opening draw 3/4 (R2368000); Quickdraw replaces draws; mulligan order R9; start-of-game hooks | Tests present and green |
| §2.2 Turn loop | Phase order; start-of-turn triggers before draw; cleanup expiry; Twinspell survives | Tests present and green |
| §2.3 Mana | Refresh formula; temp mana over 5; Hinder floor; X and embiggen storage; cost floors at 0 | Tests present and green; `effectiveCost` unit tests for override + mod + player modifiers |
| §2.4 Draw | Cast on draw chain; fatigue N; hand cap burn; Infinite Reserves hook | Tests present and green |
| §2.5 End | Loss, simultaneous draw, concede, offer/decline block, cap after the 60th player-turn (R389), auto end | Tests present and green |
| §2.6 Deckbuilding | `createGame` and validator reject size ≠ 25 (R1705000), duplicates, tokens | Tests present and green |
| §3 Zones | Adjacency, ring, locks, stack dormancy, tokens vanish, ownership vs control | Tests present and green; R11–R15 tests |
| §4.1–4.2 | Exertion, positions, sickness, 0-attack, Taunt filter, forced attacks | Tests present and green; R6, R7, R20, R49, R53 |
| §4.4 Pipeline | One ordered test per step (0–10, and 4a) | One test per step, in order |
| §4.5 State check | Simultaneous deaths, Death order, Reborn, Indestructible would-destroy | Tests present and green; R8, R46, R47 |
| §5 Catalog | `crates/cards/tests/cross/catalog.rs` diffs against §8 including rarity counts per set: Core 32/40/16/7/5, Classic 35/26/18/10/1, Classic+ 13/24/25/13/3, Meditative 29/29/22/16/6, Meditative+ 5/9/9/1/2 and Stinkyscape 41/51/43/31/12 (42/50/43/29/12 until #2521), Training Grounds 26/19/11/3/1, Stinkyscape+ 36/47/43/28/12, Felinors vs Humans 54/54/49/28/12 and Stinkyscape++ 11/12/9/10/1, shipped (R2194000, R3535000, R5222000, R5677000; as `cargo jackioh catalog check` prints them) and §5.3 corrections | Green |
| §5.2 Radiant | On-field conversion keeps damage and buffs, no Cry re-fire, copies inherit flag | R22, R57 tests |
| §6 Keywords | Every state-changing §6.3 verb is exported from the effects module; keyword set computation per §10.4 | Tests present and green; `grep -h "^pub fn" crates/engine/src/effects/*.rs` against §6.3's verb list — files are grouped by family, so check the functions and not the file names |
| §6.2 Triggers | Ordering (active player, lanes, backrow), traps first, opponent-turn prompts pause the action | Tests present and green |
| §7 Tokens | Only created by name; stat overrides; fill-board; spell tokens in GY | Token tests present and green |

### B3 Card conformance (SPEC §8)

1. `cargo build -p jackioh-cards` succeeds: `crates/cards/build.rs` refuses a catalog id with no script file and a script whose `ID` the catalog lacks.
2. Count script files: one per catalog entry of the shipped sets, as many as `cargo jackioh catalog check` counts (`ls crates/cards/src/scripts/*/*.rs | wc -l`, and each set's folder against its line of that output). Each holds its tests in a `#[cfg(test)] mod tests`; `grep -L "mod tests" crates/cards/src/scripts/*/*.rs` lists the files without one, and each listed token must be tested in the file of the card that makes it.
3. For every card of the sets under audit (every set, in an audit of the whole catalog), open its script file and confirm each functional clause of its §8 row is a distinct `#[test]` in its `mod tests`, base and radiant both present (a clause naming only printed cost, stats, type or tags is proved by `crates/cards/tests/cross/catalog.rs` instead). A card whose tests skip a clause is MAJOR; a card whose implementation contradicts its §8 row is BLOCKER.
4. Deep-read 15 scripts against their §8 rows: the fixed set #3, #9, #12, #18, #22, #31, #41, #52, #60, #85, #92, #93, #95, #96, #98, plus 5 more chosen with `seed % 100` from the current commit hash. Record for each: hook used, primitives used, prompt kinds declared, any behavior not in the spec.
5. Subsystems: `fuse`, `rotation`, `scorer`, `ai_policy`, `hero_power`, `combo_index`, `call_to_chaos`, `lethal` (`crates/engine/src/subsystems/`) each have a test module in `crates/engine/tests/rules/`.

### B4 Rulings (SPEC §11)

`cargo jackioh spec check` must print `ok`: every SPEC §11 row is a note in `spec/rulings/` whose `proven_in` files hold a test named after it, and every `R<n>` cited in `crates/`, `apps/web/src/` or `e2e/` has a note (CLAUDE.md rule 3). Open five notes at random and confirm the named test asserts what the ruling says, not merely carries its name. Each "decide" row (R1, R4, R5, R14, R26, R39; R2's cap is still a constant, R389) is a named constant in `crates/engine/src/config.rs` with the spec's value. Any ruling found in a code comment but not in §11 is MAJOR.

### B5 Client and animations (SPEC §10.8, §10.10)

- `animations.test.ts` passes and every `GameEvent["type"]` has a row.
- Every prompt kind has a component test that submits the correct `answer`.
- The client never enforces rules: see B1.5.
- Reduced-motion drains a full game's events synchronously.
- Hotseat route exposes `window.__jackioh` only outside production builds (`grep` the build output for `__jackioh`).

### B6 Server (SPEC §9)

- Invite redemption: each of the six transaction steps has a test; failure responses identical in body and within 5 ms; a test that failures spread over many addresses pause nothing (R4131000).
- Collection: no client-writable path; grants and collection written atomically.
- Validator: single module imported by web and server; unique index enforced at SQL level.
- Match actor: crash-and-fold test; nonce dedupe; per-player view; decks frozen into the ticket; clock, grace, reaper, results for every terminal reason.

### B7 End-to-end

Every spec under `e2e/cypress/e2e/` passes headless, with the assertions its header comment lists (`e2e/README.md`). `grep -rn "cy.wait([0-9]" e2e/` returns nothing.

### B8 Determinism and fuzz

- `cargo jackioh fuzz` green: it reports 1,000 seeds, 0 panics, 0 replay mismatches, 0 invariant violations, 0 games over the action bound; `cargo jackioh fuzz --handicap` the same.
- `cargo jackioh golden check` green: the hotseat fixture folds to `HOTSEAT_HASH` (the 240 TypeScript traces were retired in #2578).
- Pick 3 recorded logs (the `e2e/artifacts/*.json` an e2e run writes, and `crates/engine/tests/golden/01-hotseat-full-game.json`, which folds to `a05ca2c7`), fold each in a fresh process with `target/release/jackioh replay < <log>.json`, and confirm the hashes.

---

## Report format

```
# JackiOh review — <date> — <commit or SPEC revision>
Scope: Part A | Part B (the set under audit, or all)
Verdict: PASS | FAIL-MAJOR | FAIL

## Findings
| ID | Severity | Location (file:line or SPEC §) | Expected (SPEC §) | Observed | Evidence |
| A-1 | BLOCKER | SPEC §8 #31 | Fib(cost+1) | table says Fib(cost) | quoted cell |
…

## Coverage of checks
| Check | Result | Evidence |
| A1.1 | pass | … |
…

## Not verified
List anything you could not run or read, and why.
```

---

## Appendix — invoking the audit

```
Run REVIEW.md: Part A against SPEC.md and the source files its Part A inputs name, then Part B against the repository at the current commit, for <the set that ships>.
Report in the format at the end of REVIEW.md, ending with the verdict and the BLOCKER ids.
```
