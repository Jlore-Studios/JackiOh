//! The economy's decisions over plain records (`src/economy/open.rs`): the opening a store writes, held to
//! its rolls, and the JSON boundary (`src/economy/boundary.rs`).

use indexmap::IndexMap;
use jackioh_engine::config::MAX_COPIES;
use jackioh_engine::wire::PrintedRarity;
use jackioh_shared::config::{
    CARD_TOKEN_BAR_SIZE, CHASE_SHARD_PACKS, PACK_FLOOR_RARITY, PACK_FLOORED_SLOT, PACK_SLOTS,
    PITY_MYTHIC_PACKS,
};
use jackioh_shared::cosmetics::{OwnedCosmetics, registry};
use jackioh_shared::economy::boundary::{EconomyAnswer, EconomyCall, apply};
use jackioh_shared::economy::cosmetic_pack::{CosmeticHoldings, CosmeticSlotGrant, roll_cosmetic_pack};
use jackioh_shared::economy::ledger::{Cause, Counter, InventoryItem, LedgerGrant};
use jackioh_shared::economy::math::PityCounters;
use jackioh_shared::economy::open::{
    CosmeticPackInputs, EconomyRefusal, PackInputs, PackRecords, RefusalReason, open_card_pack,
    open_cosmetic_pack,
};
use jackioh_shared::economy::roll::{Holdings, PackKind, PoolCard, SlotGrant, roll_opening};
use serde_json::{Value, json};

const NOW: i64 = 1_700_000_000_000;
const SEED: &str = "economy-test-seed";

fn pool_of(count: usize) -> Vec<PoolCard> {
    (0..count)
        .map(|at| PoolCard {
            id: format!("card-{at}"),
            rarity: PrintedRarity::ALL[at % PrintedRarity::ALL.len()],
        })
        .collect()
}

fn inputs(pool: Vec<PoolCard>) -> PackInputs {
    PackInputs { pack: PackKind::Global, pool, registry: registry().to_vec(), catalog: "v-test".to_string() }
}

fn records(held: i64) -> PackRecords {
    PackRecords { held, ..PackRecords::default() }
}

fn refusal(result: Result<impl std::fmt::Debug, EconomyRefusal>) -> EconomyRefusal {
    result.expect_err("a refusal")
}

/// R1301003, R1339002: an opening is `roll_opening` over the records' holdings and seed; its log replays it.
#[test]
fn r1301003_r1339002_an_opening_is_the_roll_over_the_records_and_its_log_replays_it() {
    let pool = pool_of(40);
    let mut owned = IndexMap::new();
    owned.insert("card-3".to_string(), i64::from(MAX_COPIES));
    let records = PackRecords { held: 2, owned: owned.clone(), ..PackRecords::default() };
    let inputs = inputs(pool.clone());
    let opening = open_card_pack(&records, &inputs, SEED, NOW).expect("an opening");
    let holdings = Holdings { owned, ..Holdings::default() };
    let rolled = roll_opening(&pool, &holdings, &inputs.registry, SEED).expect("a roll");
    assert_eq!(opening.slots, rolled.slots);
    assert_eq!(opening.pity, rolled.pity);
    assert_eq!(opening.log.draws, rolled.draws);
    assert_eq!((opening.at, opening.pack.as_str()), (NOW, "global"));
    let replay = roll_opening(&pool, &holdings, &opening.log.cosmetics, &opening.log.seed).expect("a replay");
    assert_eq!(replay.slots, opening.log.slots);
    let again = open_card_pack(&records, &inputs, SEED, NOW + 5).expect("an opening");
    assert_eq!((again.grants.clone(), again.slots.clone()), (opening.grants.clone(), opening.slots.clone()));
    assert_eq!(again.at, NOW + 5);
}

/// R1305000, R1999000: writes in store order: pack, cards, cosmetics, pity, bars; cards carry the held count.
#[test]
fn r1305000_the_grants_come_in_the_order_the_store_writes_them() {
    let opening = open_card_pack(&records(1), &inputs(pool_of(60)), SEED, NOW).expect("an opening");
    let rank = |grant: &LedgerGrant| match grant {
        LedgerGrant::Inventory { cause: Cause::PackOpen, .. } => 0,
        LedgerGrant::Cards { .. } => 1,
        LedgerGrant::Cosmetic { .. } => 2,
        LedgerGrant::Counter { counter, cause: Cause::PackOpen, .. } if counter.is_pity() => 3,
        _ => 4,
    };
    let ranks: Vec<u8> = opening.grants.iter().map(rank).collect();
    assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{ranks:?}");
    assert_eq!(
        opening.grants[0],
        LedgerGrant::Inventory {
            item: InventoryItem::GlobalPack,
            key: String::new(),
            delta: -1,
            cause: Cause::PackOpen,
            reference: None,
        }
    );
    let new_cards = opening.slots.iter().filter(|slot| slot.grant == SlotGrant::Card).count();
    let Some(LedgerGrant::Cards { cards }) = opening.grants.get(1) else {
        panic!("cards second: {:?}", opening.grants);
    };
    assert_eq!(cards.iter().map(|card| card.delta).sum::<i64>(), new_cards as i64);
    assert!(cards.iter().all(|card| card.quantity == card.delta));
    assert!(opening.grants.iter().all(|grant| !matches!(grant, LedgerGrant::Counter { delta: 0, .. })));
    assert_eq!(opening.bars.slot_points.len(), PACK_SLOTS);
}

/// R1298000, R1339001: pity moves by the counter's change; a counter that does not move writes nothing.
#[test]
fn r1298000_r1339001_a_pity_counter_writes_its_change_and_a_still_one_writes_nothing() {
    let mut records = records(1);
    records.counters.pity = PityCounters { epic: 2, legendary: 3, mythic: PITY_MYTHIC_PACKS - 1 };
    let opening = open_card_pack(&records, &inputs(pool_of(60)), SEED, NOW).expect("an opening");
    assert!(opening.slots.iter().any(|slot| slot.rarity == PrintedRarity::Mythic));
    assert_eq!(opening.pity.mythic, 0);
    let pity: Vec<(Counter, i64)> = opening
        .grants
        .iter()
        .filter_map(|grant| match grant {
            LedgerGrant::Counter { counter, delta, .. } if counter.is_pity() => Some((*counter, *delta)),
            _ => None,
        })
        .collect();
    assert!(pity.contains(&(Counter::PityMythic, -(PITY_MYTHIC_PACKS as i64 - 1))), "{pity:?}");
}

/// R1301003: no pack held is a refusal that writes nothing; a pool of no card is another.
#[test]
fn r1301003_an_empty_hand_and_an_empty_pool_are_refusals() {
    let none = refusal(open_card_pack(&records(0), &inputs(pool_of(10)), SEED, NOW));
    assert_eq!(none.reason, RefusalReason::NoPackHeld);
    assert_eq!(none.message, "no unopened pack of that kind");
    let empty = refusal(open_card_pack(&records(1), &inputs(Vec::new()), SEED, NOW));
    assert_eq!(empty.reason, RefusalReason::EmptyPool);
    assert_eq!(empty.message, "the global pack's pool holds no card");
    let cosmetic = CosmeticPackInputs {
        pool: pool_of(10),
        registry: registry().to_vec(),
        catalog: "v-test".to_string(),
    };
    let none = refusal(open_cosmetic_pack(&records(0), &cosmetic, SEED, NOW));
    assert_eq!(none.message, "no unopened cosmetic pack");
}

/// R1306000, R1306002, R1306003: `roll_cosmetic_pack`; the Chase Shard bar gains one, a full bar holds.
#[test]
fn r1306002_a_cosmetic_pack_gains_one_shard_and_a_full_bar_holds() {
    let inputs = CosmeticPackInputs {
        pool: pool_of(40),
        registry: registry().to_vec(),
        catalog: "v-test".to_string(),
    };
    let opening = open_cosmetic_pack(&records(1), &inputs, SEED, NOW).expect("an opening");
    let rolled = roll_cosmetic_pack(
        &inputs.pool,
        &CosmeticHoldings::of(IndexMap::new(), &OwnedCosmetics::default()),
        &inputs.registry,
        SEED,
    );
    assert_eq!(opening.slots, rolled.slots);
    assert_eq!(opening.log.draws, rolled.draws);
    assert_eq!((opening.shard_before, opening.shard_bar.points), (0, 1));
    assert_eq!(opening.shard_bar.size, CHASE_SHARD_PACKS);
    assert!(opening.grants.contains(&LedgerGrant::Counter {
        counter: Counter::ChaseShardBar,
        delta: 1,
        cause: Cause::PackOpen,
    }));
    assert_eq!(
        opening.grants[0],
        LedgerGrant::Inventory {
            item: InventoryItem::CosmeticPack,
            key: String::new(),
            delta: -1,
            cause: Cause::PackOpen,
            reference: None,
        }
    );
    let mut full = records(1);
    full.counters.chase_shard = CHASE_SHARD_PACKS;
    let opening = open_cosmetic_pack(&full, &inputs, SEED, NOW).expect("an opening");
    assert_eq!(opening.shard_bar.points, CHASE_SHARD_PACKS);
    assert!(
        !opening
            .grants
            .iter()
            .any(|grant| matches!(grant, LedgerGrant::Counter { counter: Counter::ChaseShardBar, .. }))
    );
}

/// R1339000: the floored slot draws PACK_FLOOR_RARITY or rarer, and only that slot.
#[test]
fn r1339000_only_the_floored_slot_draws_at_least_the_floor() {
    let pool = pool_of(60);
    let rarity_of = |id: &str| {
        pool.iter()
            .find(|card| card.id == id)
            .map(|card| card.rarity)
            .unwrap_or_else(|| panic!("{id} is in the pool"))
    };
    let mut another_common = false;
    for k in 0..300 {
        let opening =
            roll_opening(&pool, &Holdings::default(), registry(), &format!("floor-{k}")).expect("an opening");
        for (at, slot) in opening.slots.iter().enumerate() {
            let rarity = rarity_of(&slot.card_id);
            if at == PACK_FLOORED_SLOT {
                assert!(rarity >= PACK_FLOOR_RARITY, "seed {k}: {rarity:?}");
            } else {
                another_common |= rarity == PrintedRarity::Common;
            }
        }
    }
    assert!(another_common, "another slot draws a Common");
}

/// R1661001, R3015003: a card pack's duplicate is owned as its cosmetic on the card its slot drew, lower
/// levels of an out-of-order pull first; the global roll's account cosmetic goes on no card. All cards are at
/// MAX_COPIES.
#[test]
fn r1661001_a_duplicates_cosmetic_is_owned_on_its_card_and_an_account_one_on_none() {
    let inputs = inputs(pool_of(60));
    let full = PackRecords {
        held: 1,
        owned: inputs.pool.iter().map(|card| (card.id.clone(), i64::from(MAX_COPIES))).collect(),
        ..PackRecords::default()
    };
    let (mut on_cards, mut on_the_account) = (0, 0);
    for k in 0..400 {
        let opening = open_card_pack(&full, &inputs, &format!("duplicates-{k}"), NOW).expect("an opening");
        let mut expected: Vec<(Option<String>, String)> = Vec::new();
        for slot in &opening.slots {
            let SlotGrant::Cosmetic { cosmetic_id, below, .. } = &slot.grant else {
                continue;
            };
            let per_card = inputs
                .registry
                .iter()
                .find(|cosmetic| cosmetic.id == *cosmetic_id)
                .unwrap_or_else(|| panic!("{cosmetic_id} is registered"))
                .kind
                .is_per_card();
            if per_card {
                on_cards += 1;
            } else {
                on_the_account += 1;
            }
            for id in below.iter().chain([cosmetic_id]) {
                expected.push((per_card.then(|| slot.card_id.clone()), id.clone()));
            }
        }
        let owned: Vec<(Option<String>, String)> = opening
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Cosmetic { card_id, cosmetic_id } => {
                    Some((card_id.clone(), cosmetic_id.clone()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(owned, expected, "seed {k}");
    }
    assert!(on_cards > 0 && on_the_account > 0, "{on_cards} on cards, {on_the_account} on the account");
}

/// R1306000: a cosmetic for an unowned card grants the card too, one copy, in the opening's card row.
#[test]
fn r1306000_a_cosmetic_packs_cosmetic_on_an_unowned_card_grants_the_card() {
    let inputs = CosmeticPackInputs {
        pool: pool_of(40),
        registry: registry().to_vec(),
        catalog: "v-test".to_string(),
    };
    let mut granted_any = false;
    for k in 0..20 {
        let opening =
            open_cosmetic_pack(&records(1), &inputs, &format!("unowned-{k}"), NOW).expect("an opening");
        let mut granted: Vec<String> = opening
            .slots
            .iter()
            .filter_map(|slot| match &slot.grant {
                CosmeticSlotGrant::Cosmetic { card_id: Some(card_id), card_granted: true, .. } => {
                    Some(card_id.clone())
                }
                _ => None,
            })
            .collect();
        granted.sort();
        granted.dedup();
        granted_any |= !granted.is_empty();
        let mut rows: Vec<String> = opening
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Cards { cards } => Some(cards.iter().map(|copies| copies.card_id.clone())),
                _ => None,
            })
            .flatten()
            .collect();
        rows.sort();
        assert_eq!(rows, granted, "seed {k}");
    }
    assert!(granted_any, "some seed grants a card");
}

/// R1305000, R1305001: a bar the opening fills pays its token and keeps the overflow, in the grants.
#[test]
fn r1305000_a_full_card_bar_pays_a_token_inside_the_opening() {
    let mut records = records(1);
    records.counters.card_bar = CARD_TOKEN_BAR_SIZE - 1;
    let opening = open_card_pack(&records, &inputs(pool_of(60)), SEED, NOW).expect("an opening");
    assert_eq!(opening.bars.card.pays, 1);
    assert!(opening.grants.contains(&LedgerGrant::Inventory {
        item: InventoryItem::CardToken,
        key: String::new(),
        delta: 1,
        cause: Cause::TokenBar,
        reference: None,
    }));
    assert_eq!(opening.bars.card.after, opening.bars.slot_points.iter().sum::<i64>() - 1);
}

fn call(request: Value) -> Value {
    let request: EconomyCall = serde_json::from_value(request).expect("an EconomyCall");
    serde_json::to_value(apply(&request)).expect("an EconomyAnswer")
}

fn zero_records(held: i64) -> Value {
    json!({
        "held": held, "owned": {}, "cosmetics": { "cards": [], "account": [] },
        "counters": {
            "pity": { "epic": 0, "legendary": 0, "mythic": 0 },
            "cardBar": 0, "cosmeticBar": 0, "cosmeticCycle": 0, "chaseShard": 0,
        },
    })
}

/// `openCardPack` is `open_card_pack` over JSON: left-out inputs are the compiled-in ones; refusals answer.
#[test]
fn the_boundary_opens_a_pack_over_the_compiled_in_pool_and_registry() {
    let answer = call(json!({
        "call": "openCardPack", "records": zero_records(1), "pack": "global", "seed": SEED, "now": NOW,
    }));
    let opening = &answer["opened"];
    assert_eq!(opening["slots"].as_array().map(Vec::len), Some(PACK_SLOTS));
    assert_eq!(opening["log"]["catalog"], jackioh_cards::catalog_version());
    assert_eq!(opening["at"], NOW);
    let native = open_card_pack(
        &records(1),
        &PackInputs {
            pack: PackKind::Global,
            pool: jackioh_shared::economy::roll::pack_pool(
                jackioh_shared::cosmetics::shipped_defs(),
                PackKind::Global,
            ),
            registry: registry().to_vec(),
            catalog: jackioh_cards::catalog_version().to_string(),
        },
        SEED,
        NOW,
    )
    .expect("an opening");
    assert_eq!(*opening, serde_json::to_value(&native).expect("JSON"));
    let refused = call(json!({
        "call": "openCardPack", "records": zero_records(0), "pack": "global", "seed": SEED, "now": NOW,
    }));
    assert_eq!(refused["refused"]["reason"], "no_pack_held");
}

#[test]
fn the_boundary_opens_a_cosmetic_pack_fills_a_bar_and_reads_a_reward() {
    let opened = call(json!({
        "call": "openCosmeticPack", "records": zero_records(1), "seed": SEED, "now": NOW,
    }));
    assert_eq!(opened["cosmeticOpened"]["slots"].as_array().map(Vec::len), Some(5));
    assert_eq!(opened["cosmeticOpened"]["shardBar"]["points"], 1);
    let filled = call(json!({
        "call": "fillBar", "bar": "card", "counters": zero_records(0)["counters"],
    }));
    assert_eq!(filled["filled"]["pays"], 1);
    assert_eq!(filled["filled"]["grants"][0]["kind"], "inventory");
    assert_eq!(filled["filled"]["grants"][0]["item"], "card_token");
    assert_eq!(filled["filled"]["grants"][0]["cause"], "dev");
    let reward = call(json!({ "call": "levelReward", "level": 20 }));
    assert_eq!(reward["reward"], json!({ "jlore": 100, "setPacks": 1, "cardTokens": 1 }));
}

#[test]
fn the_boundary_refuses_a_call_that_does_not_parse() {
    for bad in [json!({}), json!({ "call": "nope" }), json!({ "call": "openCardPack", "seed": "s" })] {
        assert!(serde_json::from_value::<EconomyCall>(bad.clone()).is_err(), "{bad}");
    }
    let bad = json!({
        "call": "openCardPack", "records": zero_records(1), "pack": "no-such-set", "seed": "s", "now": 1,
    });
    let error = serde_json::from_value::<EconomyCall>(bad).expect_err("no such pack");
    assert!(error.to_string().contains("no card pack is named"), "{error}");
    let answer: EconomyAnswer = apply(&EconomyCall::LevelReward { level: 1 });
    assert!(matches!(answer, EconomyAnswer::Reward(_)));
}

/// `payGame` is `pay_game` over JSON: the game's pay and the writes out, in order; a bot's side pays nothing.
#[test]
fn the_boundary_pays_a_game_over_the_records() {
    let summary = json!({
        "mode": "ladder", "profileId": "profile-a", "player": "p1", "won": true, "actions": 10,
        "matchId": "match-1", "at": NOW, "bot": false, "tally": {
            "played": [], "trapsFired": 0, "attacks": 0, "positionSwitches": 0, "radiantUpgrades": 0 },
        "proficiency": [],
    });
    let records = json!({
        "paidToday": 0, "tracks": [], "quests": { "held": [], "nextDueAt": NOW + 1_000_000_000 },
    });
    let paid = call(json!({ "call": "payGame", "records": records, "summary": summary, "seed": SEED }));
    let paid = &paid["paid"];
    assert_eq!(paid["economy"]["jlore"], 20);
    assert_eq!(paid["economy"]["xp"], 800);
    assert_eq!(
        paid["grants"][0],
        json!({ "kind": "jlore", "delta": 20, "cause": "game", "reference": "match-1" })
    );
    assert_eq!(paid["grants"][1]["kind"], "track");
    assert_eq!(
        call(json!({ "call": "payGame", "records": records, "summary": summary, "seed": SEED }))["paid"],
        *paid
    );
    let mut bot = summary.clone();
    bot["bot"] = json!(true);
    let unpaid = call(json!({ "call": "payGame", "records": records, "summary": bot, "seed": SEED }));
    assert_eq!(unpaid["paid"]["grants"], json!([]));
    assert_eq!(unpaid["paid"]["economy"]["jlore"], 0);
}

/// The quest calls: top-up, replace, dev give and dev completion; the refusals are data.
#[test]
fn the_boundary_moves_the_quests() {
    let topped = call(json!({
        "call": "topUpQuests", "quests": { "held": [], "nextDueAt": null }, "seed": SEED, "now": NOW,
    }));
    assert_eq!(
        topped["toppedUp"]["grants"].as_array().map(Vec::len),
        Some(1),
        "a first visit starts the clock"
    );
    assert_eq!(topped["toppedUp"]["grants"][0]["kind"], "questDue");
    let quests = topped["toppedUp"]["book"].clone();
    let interval: i64 = 5 * 60 * 60 * 1000;
    let due = call(json!({
        "call": "topUpQuests", "quests": quests, "seed": SEED, "now": NOW + interval,
    }));
    let book = due["toppedUp"]["book"].clone();
    assert_eq!(book["held"].as_array().map(Vec::len), Some(1));
    let held = book["held"][0]["questId"].clone();
    let replaced = call(json!({
        "call": "replaceQuest", "quests": book, "removedToday": 0, "questId": held, "seed": SEED, "now": NOW + interval,
    }));
    assert_eq!(replaced["granted"][0]["change"], "removed");
    assert_eq!(replaced["granted"][1]["change"], "arrived");
    let spent = call(json!({
        "call": "replaceQuest", "quests": book, "removedToday": 1, "questId": held, "seed": SEED, "now": NOW,
    }));
    assert_eq!(spent["refused"]["reason"], "quest_spent");
    let given = call(json!({ "call": "giveQuest", "quests": book, "seed": SEED, "now": NOW }));
    assert_eq!(given["granted"][0]["cause"], "dev");
    let completed = call(json!({
        "call": "completeQuest", "quests": book, "tracks": [], "questId": held, "cause": "dev", "now": NOW,
    }));
    assert_eq!(completed["granted"][0]["change"], "completed");
    let not_held = call(json!({
        "call": "completeQuest", "quests": { "held": [], "nextDueAt": null }, "tracks": [], "questId": held,
        "cause": "dev", "now": NOW,
    }));
    assert_eq!(not_held["refused"]["reason"], "quest_not_held");
    let xp = call(json!({ "call": "payXp", "tracks": [], "xp": 0, "cause": "track", "reference": "m" }));
    assert_eq!(xp["granted"], json!([]));
    let starting = call(json!({ "call": "startingRewards", "tracks": [] }));
    assert_eq!(starting["granted"][0]["kind"], "track");
}

/// R7769020, R7769021: the engine's in-game card pack (VG #98 ICE) holds the economy's numbers: its slots, its
/// rarity table rarest first, its floored slot and floor, and its pity thresholds, Mythic first. The engine
/// cannot read these (CLAUDE.md rule 4), so this holds the two copies equal.
#[test]
fn r7769020_r7769021_the_engines_card_pack_holds_the_economys_numbers() {
    use jackioh_engine::config::{
        CARD_PACK_FLOOR_RARITY, CARD_PACK_FLOORED_SLOT, CARD_PACK_PITY_PACKS, CARD_PACK_SLOTS,
        CARD_PACK_TIER_TOTAL, CARD_PACK_TIER_WEIGHTS,
    };
    use jackioh_shared::config::{
        CARD_TIER_WEIGHTS, PITY_EPIC_PACKS, PITY_LEGENDARY_PACKS, TIER_WEIGHT_TOTAL,
    };
    use jackioh_shared::economy::tiers::card_set;

    assert_eq!(CARD_PACK_SLOTS, PACK_SLOTS);
    assert_eq!(CARD_PACK_FLOORED_SLOT, PACK_FLOORED_SLOT);
    assert_eq!(CARD_PACK_FLOOR_RARITY, PACK_FLOOR_RARITY);
    assert_eq!(i64::from(CARD_PACK_TIER_TOTAL), i64::from(TIER_WEIGHT_TOTAL));
    let economy: Vec<(PrintedRarity, i64)> =
        card_set(CARD_TIER_WEIGHTS).into_iter().map(|(rarity, weight)| (rarity, i64::from(weight))).collect();
    let engine: Vec<(PrintedRarity, i64)> =
        CARD_PACK_TIER_WEIGHTS.iter().map(|(rarity, weight)| (*rarity, i64::from(*weight))).collect();
    assert_eq!(engine, economy);
    let thresholds: Vec<(PrintedRarity, usize)> = CARD_PACK_PITY_PACKS
        .iter()
        .map(|(rarity, packs)| (*rarity, usize::try_from(*packs).expect("a count")))
        .collect();
    assert_eq!(
        thresholds,
        vec![
            (PrintedRarity::Mythic, PITY_MYTHIC_PACKS),
            (PrintedRarity::Legendary, PITY_LEGENDARY_PACKS),
            (PrintedRarity::Epic, PITY_EPIC_PACKS),
        ]
    );
}

/// R7769025, R7769026 (VG #98 ICE): a game's pack slots are credited as an opening credits its slots: a new card
/// unlocks a copy up to `MAX_COPIES`, a card held at `MAX_COPIES` grants no copy, every slot adds its rarity's bar points, and no
/// pack is spent nor pity counter moved, whatever the account's pity.
#[test]
fn r7769025_r7769026_a_games_pack_slots_are_credited_as_an_opening_without_pity_or_a_pack() {
    use jackioh_shared::economy::open::{GameSlot, credit_game_packs};

    let slot = |card: &str, rarity| GameSlot { card_id: card.to_string(), rarity };
    let known = vec![
        slot("card-0", PrintedRarity::Rare),
        slot("card-1", PrintedRarity::Common),
        slot("card-1", PrintedRarity::Common),
        slot("card-2", PrintedRarity::Epic),
    ];
    let mut owned = records(0);
    owned.owned.insert("card-2".to_string(), i64::from(MAX_COPIES));
    owned.counters.pity = PityCounters { epic: 9, legendary: 19, mythic: 29 };
    let credit = credit_game_packs(&owned, registry(), "match-1", &known, SEED).expect("a credit");
    assert_eq!(credit.slots.len(), known.len());
    let cards: Vec<(String, i64)> = credit
        .grants
        .iter()
        .filter_map(|grant| match grant {
            LedgerGrant::Cards { cards } => Some(cards.iter().map(|copy| (copy.card_id.clone(), copy.delta))),
            _ => None,
        })
        .flatten()
        .collect();
    // `MAX_COPIES` of card-1 unlock, its next is a duplicate; card-2 is held already.
    let max = i64::from(MAX_COPIES);
    assert_eq!(cards, vec![("card-0".to_string(), 1), ("card-1".to_string(), max.min(2))]);
    assert!(
        credit.grants.iter().all(|grant| !matches!(grant, LedgerGrant::Inventory { .. })),
        "no pack is spent"
    );
    assert!(
        credit.grants.iter().all(|grant| !matches!(
            grant,
            LedgerGrant::Counter {
                counter: Counter::PityEpic | Counter::PityLegendary | Counter::PityMythic,
                ..
            }
        )),
        "no pity counter moves"
    );
    assert!(
        credit
            .grants
            .iter()
            .any(|grant| matches!(grant, LedgerGrant::Counter { counter: Counter::CardTokenBar, .. })),
        "the slots' bar points"
    );
    assert_eq!(credit.log.match_id, "match-1");
    assert_eq!(credit.log.slots, known);
    // The same records and seed credit the same.
    assert_eq!(credit_game_packs(&owned, registry(), "match-1", &known, SEED), Some(credit));
    assert_eq!(credit_game_packs(&owned, registry(), "match-1", &[], SEED), None);
}
