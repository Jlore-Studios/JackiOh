# Stinkyscape++: the build brief

2026-12-02 · written from the designer's list of the same day (`JackiOh_StinkyscapePlusPlus_Cards.md`), tracker #5676

> **Stinkyscape++ shipped in v0.8.0.** `spec/` is the source of its rules: its cards are the rows of [[§8.15]] and its
> decisions are ruling notes in `spec/rulings/`. Where this brief and the spec disagree, the spec wins. The
> brief below is the build's record, kept for the item numbers code cites and for REVIEW Part A.
>
> **As written for the build.** This
> file reads the designer's list against the engine on `main`, freezes the engine surface the new cards
> code against, gives the reading the build takes wherever the list is silent or ambiguous, and splits the
> work into the three waves the owner asked for:
>
> 1. **Wave 1 (#5677):** the engine's new verbs and every card. The set ships, players can play it, and
>    the AI deals itself none of it (R1390's soft gate). Its release turns the set's row `Shipped` and puts
>    the set in `AI_DECK_GATED_SETS`, with the 11 card intros.
> 2. **Wave 2 (#5678):** the AI deals itself at least 80% of the set: a sweep of record bans at most 1/5 of
>    its 43 non-token cards (8).
> 3. **Wave 3 (#5679):** the AI deals itself the whole set: no S++ card in `SHADOW_BAN` or any AI exclusion.
>
> Each wave is built in a Claude session with the fullsend skill and subagents (the owner's call of
> 2026-12-02), lands on `main` in one pull request, and is promoted to staging by the session. A part that
> builds a card or a verb may change a reading here; it records its choice as a ruling note in its own
> issue's block (CLAUDE.md rule 3), and the ruling is what binds. `docs/felinors-vs-humans-set.md` is the
> model.
>
> Wave 1's release (#5677, R5677000) ships the set: `SHIPPED_SETS` lists it and `AI_DECK_GATED_SETS` holds it
> alone until wave 2.

## Contents

- [SPP0. What the designer asked for, and the owner's calls](#spp0-what-the-designer-asked-for-and-the-owners-calls)
- [SPP1. The set in numbers, and its ids](#spp1-the-set-in-numbers-and-its-ids)
- [SPP2. Readings](#spp2-readings)
- [SPP3. The engine surface (frozen)](#spp3-the-engine-surface-frozen)
- [SPP4. What changes for cards that already ship](#spp4-what-changes-for-cards-that-already-ship)
- [SPP5. The parts](#spp5-the-parts)
- [SPP6. The road to staging](#spp6-the-road-to-staging)

---

## SPP0. What the designer asked for, and the owner's calls

- **A new set, Stinkyscape++ (S++):** 43 numbered cards and two tokens the Ice Miners make, Water and
  Heavy Water.
- **Supplementary balance change:** Stinkyscape #62–#66 Miner mk1–mk5 gain the **Miner** tag, which the
  set's six new Miners (#13–#18) carry too.
- The "Mechanics" and "Misc Changes" (`aa`) sections are placeholders and ask for nothing. Every keyword
  the list prints already exists.

**The owner's calls of 2026-12-02** (in the session that opened #5676):

1. A Claude session builds every wave in-session with fullsend and subagents; the issues are labelled
   `human` so no bot takes them. Once a wave's pull request has every required check green, the session
   turns on auto-merge and dispatches `promote staging` itself.
2. After wave 1 the set **ships** and players can use it on staging, while the AI deals itself none of it
   until wave 2 lifts the gate (the Stinkyscape+ and Felinors vs Humans precedent).
3. #42 5 Year Plan does nothing as it is cast: Year 1 happens at the start of its caster's next turn,
   Year 2 at the start of the turn after, and so on to Year 5.
4. Water and Heavy Water are **(0) Spell, Resource, Token**, printed Rare, like every other Resource (the
   list prints them as Units).

## SPP1. The set in numbers, and its ids

| | Count | Notes |
| --- | ---: | --- |
| Numbered cards | 43 | #1 to #43: 11 Common, 12 Rare, 9 Epic, 10 Legendary, 1 Mythic |
| Shared tokens | 2 | T-water Water, T-heavy-water Heavy Water (both Ice Miners make them) |
| **Catalog entries** | **45** | the shadow ban's ceiling is 8 (1/5 of 43) |

**Ids.** `SetName::StinkyscapePlusPlus`, written `"Stinkyscape++"`, segment `stinkyscapeplusplus`,
abbreviation `S++`, `shadow_ban_share` `(1, 5)` as Stinkyscape's and Stinkyscape+'s. Cards are
`stinkyscapeplusplus-NNN`; the tokens are `stinkyscapeplusplus-t-water` (index `"T-water"`) and
`stinkyscapeplusplus-t-heavy-water` (index `"T-heavy-water"`), shared tokens as Stinkyscape's Resources are.
Scripts live in `crates/cards/src/scripts/stinkyscape_plus_plus/cNNN_slug.rs` (the tokens `t_water.rs` and
`t_heavy_water.rs`). The set's row goes at the end of `set_table!` as `stage: Held` and ships when the
release turns it to `Shipped`. Its §8 note is `spec/08-catalog/8.15-stinkyscape-plus-plus.md`.

**Tags.** One new tag, **Miner** (`Tag::Miner`), on #13–#18 and on S #62–#66. Every other tag the list
names exists: Weapon (#1–#6), Mindustrial (#5), Fruit (#7), Jelly Bean (#25), Terminus and Wincon (#39),
CN (#42, #43), Quickdraw (#42), Resource and Token (the two tokens).

**Types the build fixes** (the list's own words otherwise stand):

- Water and Heavy Water: Spell, Resource, Token (SPP0 call 4).
- #26 Infiltrator and #43 CN C35 Fighter: **Field Spells with stats**. "Animated on your turn" is a backrow
  keyword (§6.1): a Field Spell or Trap with stats that is a Unit on its controller's turn. A Unit cannot
  carry it, so the list's "Unit" is read as the stat'd Field Spell the keyword needs (as Meditative #66
  Fiery Waraxe).
- #25 Jelly Bean Crumb: a **Spell**, as every Jelly Bean is (Core #26–#29, TG #27, TG #50, S+ #69). The list
  prints "Field Spell", which would leave a spent Crumb on the board each time #24 Jelly Bean Jar casts one.
- #15, #16 Strip Miner mk4 and mk5 print **Unlucky 1** on both faces (the list's note: "should have
  Unlucky 1 where it rolls twice and picks the worse outcome"), so their rolls are lower quality by the
  keyword (R5236020), visible on the card.

## SPP2. Readings

Each is the build's reading, written as a ruling note by the part that builds it. Hearthstone semantics fill
anything not listed (CLAUDE.md rule 3).

| # | Reading |
| --- | --- |
| 1–3 | Activate (once a turn): a declared enemy Unit; a random non-token Unit of the shipped sets that prints Starship Piece, costs exactly (1) (mk5: (2)) and is not tagged Weapon is summoned into its controller's leftmost open unit zone (R64), mk3's granted Fragile, then makes a forced attack on the declared Unit at once (`forced_attacks`, summoning sickness ignored). Radiant: the piece Radiant. Not activatable with no open unit zone or no enemy Unit. A piece that dies fuses into its owner's Dormant Starship as any piece does (R1852000). |
| 4 | Activate: cast Axnit (S T-axnit) at a declared enemy, hero or Unit; a cast pays no Credits. Radiant: a Radiant Axnit. |
| 5 | Activate: a random Mineral (the Mineral tag, S+ #44–#50) is cast aimed at a declared ally Unit where the Mineral takes a target (aim Help); one that takes none is cast plainly. Radiant: a Radiant Mineral. |
| 6 | Activate: a declared enemy Unit; a Spacemine (S #49) is summoned (R64) and makes a forced attack on it. Radiant: Activate 2, a Radiant Spacemine. |
| 7 | Three random Other-Origins cards from the pool S #21 Moonberry reads, added to the hand (R4). Radiant: Radiant, each at (1) less. |
| 8 | Three random non-token Catalyst Units of the shipped sets summoned (R64), one at a time, and each one's Cry triggered as it stands (`trigger_cry`); one with no Cry is only summoned. Radiant: Radiant ones. |
| 9 | Every Unit and every face-up non-Unit permanent on the field (base: both sides; Radiant: the enemy's) goes Dormant for 3 turns (`dormant_all`, as `dormant_target` does to one Unit, R3556000). Face-down cards are passed by. |
| 10 | Death: summon a Wax Rager (Radiant: a Radiant one) where it died (R64). The chain is held by a loop guard modelled on TG #25 Trigor's (R2197004), so a board that kills each new Wax Rager as it lands cannot loop forever. |
| 12 | Cost (1), Embiggen +1 (`CardCost::Embiggen`, base 1, embiggen 2). Give Brittle 3 (Radiant 2) to every Unit on the field; Embiggened, only the enemy's. "Give Brittle N" sets the count (§6.1). |
| 13, 14 | Activate (mk5: Activate 2): Discover a Stinkyscape Resource: three different options, each drawn by R1840002's rarity odds, never one already offered (`discover_resource`); the pick is gained into the hand (`gain_resources` with a one-id pool), so a full hand burns it and the Marketplace sees the gain. Radiant: the pick Radiant. Water and Heavy Water are never offered (SPP3, `rolls: false`). |
| 15, 16 | Unlucky 1 (SPP1). Activate (mk5: Activate 2): gain 4 (mk5: 3) Stinkyscape Resources, each rolled at net luck (Lucky − Unlucky, −1 bare), the worse of two rolls (`gain_lucky_resources`). Radiant: Radiant ones. |
| 17, 18 | Activate 2: gain Water (75%) or Heavy Water (25%) from `ICE_MINER_ODDS`, rolled at the card's net luck plus its controller's Luck; a positive net keeps the better (Heavy Water). mk5 prints Lucky 1. Radiant: Radiant ones. |
| T-water | A (0) Spell, Resource, Token, printed Rare, Credits 7 (Radiant 14): its `resource` sells and buys at 7 (14). Bounce a declared Unit, either side, to its owner's hand. Radiant: the Unit and the Units beside it (`adjacent_to_aimed`). |
| T-heavy-water | As Water, Credits 11 (Radiant 22). Bounce a declared permanent, either side (a Unit or a face-up backrow card); it costs (1) more, but a raise never lifts its price past (4) (`cost_mod_up_to: 4`): a card at (4) or more takes none. Radiant: the permanent and those beside it in its row, each (1) more with no cap. |
| 19 | Activate (Radiant Activate 2), choose one: Freeze a Unit, either side; or Allure a Frozen enemy Unit (`allure_unit`). "A permanent" reads as a Unit, as FvH #10's did (R3557002): Freeze and Allure reach Units only. |
| 20, 21 | Flying, Can't attack. Start of your turn: add a Spice (S #89; Hydrax three) at (0) (`cost_override`). Radiant: Radiant Spice. |
| 22 | Two Activates, each once a turn: add a Scanning Probe mk1 (S #166), or a Scanning Probe mk2 (S #167). Durability 4 is one counter the two share (R5236000). Radiant: Radiant probes. |
| 23 | Cost X. Cast a Scanning Probe mk1 (S #166), then Echo X−1 (`echo_x`, floor 0): X casts in all, each copy Echo one fewer. Radiant: Radiant probes. |
| 24 | Start of your turn: cast a random non-token Jelly Bean of the shipped sets, its targets helpful by each one's declared aim (`targetEnemies`, R656); never itself (R387). Radiant: a Radiant one. |
| 25 | A Spell (SPP1): make a declared card in your hand whose cost is (1) or less (Radiant: (2) or less) Radiant, as Core #26 Glowy Jelly Bean targets. |
| 26, 43 | Stat'd Field Spells with Animated on your turn (SPP1). #43 also Evasive, Rush, Flying and Ranged, and the Radiant face Divine Shield. |
| 27–35 | Keywords and stats only: catalog data, an empty script. |
| 36 | Overload 4 is paid as it is played (a standalone Overload line on a Unit, folded into its Cry, R4353021); a summon pays nothing, nor does a Starship launch that runs the fused piece's Cry, which is no play. Activate: summon Radi (S+ #60) and trigger its Cry. Radiant: a Radiant Radi. |
| 37 | When Launched (`when_launched`): summon a fresh Splicing Matrix (Radiant: two Radiant ones), not a copy of the Starship. |
| 38 | When Launched: roll a d12 at the Starship's net luck plus its controller's Luck, keeping the highest face (`roll_die_highest`); the Starship gains +X/+X (Radiant +2X/+2X). Lucky 1 (Radiant Lucky 2). |
| 39 | Cry: exile every card in its controller's backrow. Death: if its controller's hand, deck and field are empty (a Dormant card counts, it is on the field) as the Death resolves, they win. Radiant: also Activate: destroy this (a Tribute of itself, `sacrifice`), which fires the Death. |
| 40 | Aura: your Units have the stance's keyword. The stances: Immune to Spells, Armor 10, Indestructible, Evasive. Base: starts at Immune to Spells; at the start of your turn it switches to a random different stance. Radiant: as it is played its player chooses the stance (Immune to Spells when it reaches the field without a play); at the start of your turn they choose a different one. |
| 41 | Cast on draw. Summon a Claude's Datacenter (C+ #78, a Field Spell) that arrives with GIGA and Crater (`SummonArgs.giga`, `arrives_with`), so its Crater locks as it lands (R4693000). Base: Overload (2). Radiant: a Radiant Datacenter, no Overload. |
| 42 | Quickdraw. Overload (2). As cast it schedules five delays at the start of its caster's turn, 1 to 5 turns on (SPP0 call 3): Year 1 add The Coin; Year 2 add 3 random Fruit; Year 3 summon a Mana Well (Core #6); Year 4 add a random Radiant card fused from a random (1)-cost and a random (2)-cost Unit (`fuse_generated`); Year 5 summon a CN C35 Fighter (#43). Radiant: each made Radiant, and Year 4 fuses a (2) and a (3). |

**Pools.** Every random pool reads the shipped sets (R380), so no S++ card reaches a pool until the release,
and once it ships the set's cards join every pool their type, tags and keywords put them in (its Starship
Pieces the random-piece pools, #25 to S #7 The Greatest Heist's Jelly Beans, #39 to S #154 Dice of Doom's Terminus
cards).

## SPP3. The engine surface (frozen)

The names, argument shapes and fields below are what every card script codes against. A part may add private
helpers; it may not rename these.

### F, the foundation (#5680)

- `set_table!` row: `StinkyscapePlusPlus = "Stinkyscape++" { stage: Held, segment: "stinkyscapeplusplus",
  abbreviation: Some("S++"), shadow_ban_share: Some((1, 5)) }`.
- `Tag::Miner = "Miner"`, with what a tag takes everywhere (`Tag::ALL`, the Chinese term, the deck builder's
  filter, the generated `Tag.ts`; no server migration, since `seed-catalog` checks tags against `Tag::ALL`,
  R5435000).
- `ResourceDef.rolls: Option<bool>` (catalog `"rolls": false`), absent = it rolls.
- `query::miners()` reads `tags: [Tag::Miner]` (supersedes R3869002's name match, which "Mineral Launcher"
  would have joined); S #62–#66 carry the tag, so no pool that ships today changes until S++ ships.
- Every entry in `catalog.json`, the census, the fixture rows, `spec/08-catalog/8.15-stinkyscape-plus-plus.md`
  and a stub script per entry.

### E1, the engine's verbs (#5681)

- `effects::statuses::dormant_all(DormantAllArgs { #[serde(flatten)] scope: BoardScope, turns: i32 }) -> Effect`:
  every Unit and face-up non-Unit permanent in scope, with `dormant_target`'s guards.
- `effects::choose::discover_resource(DiscoverResourceArgs { step: String, count: Option<i32>, prompt:
  Option<String>, data: StepData }) -> Effect`: `count` (default 3) different Resources that roll, each by
  R1840002's rarity odds (no repeats); the pick read back with `discovered_card(ctx)`.
- `BounceArgs.cost_mod_up_to: Option<i32>`: a raise by `cost_mod` lifts the price to at most this.
- `resources::resource_def_ids()` and the rolls skip a Resource with `rolls: Some(false)`; an explicit pool
  that names one still gains it.
- `SummonArgs.giga: Option<bool>` and `SummonArgs.arrives_with: Option<Vec<Keyword>>`, carried by
  `SummonPlacement`, granted before the card lands so Crater locks on arrival.
- `effects::coins::roll_die_highest(ctx: &mut EffectContext<'_>, sides: i32, lucky: i32) -> RollResult`:
  a d`sides`, `lucky` extra rolls keeping the highest (below 0, the lowest), reported as a roll.
- `config::ICE_MINER_ODDS: &[RollOdds]`: Water 75, Heavy Water 25, worst to best.

## SPP4. What changes for cards that already ship

- S #62–#66 Miner mk1–mk5 print the Miner tag (catalog data; the fragment claims them).
- S #78 Ozark, #79 Orca and #80 Galaxy read the Miner pool by tag; until S++ ships it is the same five
  cards, and with the release the six new Miners join it (`--plays` on the release's fragment).
- No other shipped card changes.

## SPP5. The parts

**Wave 1, stage A** (built side by side, then one green pass, pushed before stage B): F #5680, E1 #5681.

**Wave 1, stage B** (fullsend: card slices built blind against the landed engine, spec-testers writing the
tests from this plan alone, then contact, reconcile, green and cull):

| Part | Issue | Cards |
| --- | --- | --- |
| S01 | #5682 | the launchers and assemblers: #1–#6 |
| S02 | #5683 | the Miners and the Waters: #13–#18, T-water, T-heavy-water |
| S03 | #5684 | the spells: #7, #8, #9, #12, #23, #41, #42 |
| S04 | #5685 | the Field Spells and the animated cards: #19, #22, #24, #25, #26, #40, #43 |
| S05 | #5686 | units on printed keywords: #10, #11, #20, #21, #27–#35 |
| S06 | #5687 | the launch cards and Coda Aeterna: #36–#39 |
| P1 | #5688 | every entry's card text, voice lines, Chinese, audio entry and radiant-audit row |
| P2 | #5689 | every entry's art and FX, the set mark, and the 11 Legendary and Mythic intros |

The release (the set ships, gated from the AI's own decks; ruling in #5677's block) closes wave 1.

**Waves 2 and 3** are cut once the sweep of record names the flagged cards: one slice per family.

## SPP6. The road to staging

Each wave lands on `main` through one pull request with every required check green (`rust`, `web`,
`e2e smoke`, `db`, `bot selftest`; CLAUDE.md rule 12); the session turns on auto-merge, and once it merges
dispatches `promote staging`. A wave is on staging when its merge commit is an ancestor of `_staging` and
staging.jackioh.com's `/api/catalog` reports that commit. The tracker #5676 records each step.
