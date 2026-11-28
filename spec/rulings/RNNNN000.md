---
id: RNNNN000
title: "A card's totals keep its CO_PLAYED_KEPT (64) co-played cards with the most games, so they grow with the cards and not with their pairs (pull request #NNNN; amends R1044000 and R4673001)"
cards: "§9.11; R1044000, R4673001, R654, issue #5360, issue #5367"
proven_in:
  - crates/engine/src/wire/stats.rs
---
**Why.** [[R1044000]] kept, for each card under each patch, source, mode and pilot, the games and wins with every card that ever shared its deck, and rejected keeping only the top ones "which a later game can overtake". Those counts grow with the square of the cards: about a thousand cards, each holding an entry for up to every other, under each key. Every fold read and rewrote them whole for each card its games touched, and every server boot loaded them all, only for the drill-down to list ten ([[R654]], `CARD_STATS_CO_PLAYED_TOP`). On 2026-11-28 the statistics' load ran the game server out of memory on both sites, and the gather lane's folds ran the organization's database egress past its plan. Issue #5367 named `co`'s growth with the cards' square, and planned a smaller encoding of it that would still grow so. The owner asked the same day for the co-played counts to grow at most as O(n log n) in the cards, accepting that the counts of seldom pairs are no longer exact. No exact count of every pair fits in that bound.

**The bound.** A card's totals keep at most `CO_PLAYED_KEPT` co-played cards: those with the most games, a tie in the order first met, the drill-down's own order. Each fold of a record and each sum of two totals keeps them so, and so does the server's load of a row folded before the bound. A face's counts ([[R4673001]]) keep only the co-played cards the card keeps. So a card's co-played counts are `O(CO_PLAYED_KEPT)`, a patch's are linear in its cards, and a fold's work is linear in its records.

**What it costs.** A kept card's games and wins are exact from the game it was first counted in, and stay exact while it stays kept. A card let go keeps nothing, and met again it counts from then, so its count is short of the truth. `CO_PLAYED_KEPT` is more than six times the ten the drill-down lists, so a card listed is one the card met most, all but always counted whole. Past the bound, [[R1044000]]'s "records folded in any order or in pieces make the same totals" no longer holds for the co-played counts. Every other figure it holds for is unchanged.

**Stored rows.** No migration rewrites `card_totals`: every migration runs on the server's boot, before it answers, and a rewrite of every row's `co` would hold that boot. A row shrinks to the bound when a fold next writes it. The patches no fold writes again shrink when #5368 rolls them up.
