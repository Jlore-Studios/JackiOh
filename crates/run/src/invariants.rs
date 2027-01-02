//! The run layer's invariant monitor (§15): every accepted step keeps these bounds and every refused action
//! leaves the state untouched. The whole-run walks (`walk_tests`) check the state side; the map fuzz test
//! (`map_fuzz_tests`) checks both on random-policy walks with illegal-action probes.

use super::*;
use crate::config::{
    RUN_ARTIFACT_LEVEL_MAX, RUN_BUFF_TICKETS, RUN_CAMPFIRE_MAX_HP, RUN_CAMPFIRE_REMOVE, RUN_CHEST_COINS,
    RUN_CHEST_TICKETS, RUN_COINS, RUN_DECK_MAX, RUN_LEVEL_TICKETS, RUN_RADIANT_TICKETS, RUN_REMOVE_PRICE,
    RUN_REWARD_PACKS, RUN_SHOP_ARTIFACTS, RUN_SHOP_CARDS, RUN_SHRINE_OFFERS, RUN_TICKETS, RUN_WIN_MAX_HP,
};

/// Every count a run holds in bounds (§15.2: no card the deck holds is dealt; §15.4: no artifact twice;
/// §15.7, §15.8; §15.10: the score terms; R2701000: the deck cap; R4067000: distinct curses). Each failure
/// names its field and has a hand-built failing state below.
pub(crate) fn check_run_invariants(state: &RunState, content: &RunContent) -> Result<(), String> {
    let max = run_max_hp(state, content);
    if matches!(state.phase, RunPhase::Dead) {
        // A lost fight leaves 0, an abandon keeps what the run had (`check_run_step` holds each to its own).
        if state.hp < 0 || state.hp > max {
            return Err(format!("walk: hp {} while dead, max {max}", state.hp));
        }
    } else if state.hp < 1 || state.hp > max {
        return Err(format!("walk: hp {} while alive, max {max}", state.hp));
    }
    if state.coins < 0 {
        return Err(format!("walk: coins {}", state.coins));
    }
    if state.tickets < 0 {
        return Err(format!("walk: tickets {}", state.tickets));
    }
    if state.deck.len() > RUN_DECK_MAX {
        return Err(format!(
            "walk: deck holds {} past {RUN_DECK_MAX}",
            state.deck.len()
        ));
    }
    for (i, card) in state.deck.iter().enumerate() {
        if state.deck[..i].iter().any(|other| other.id == card.id) {
            return Err(format!("walk: deck holds {} twice", card.id));
        }
    }
    for (i, artifact) in state.artifacts.iter().enumerate() {
        if state.artifacts[..i].iter().any(|other| other.id == artifact.id) {
            return Err(format!("walk: artifact {} twice", artifact.id));
        }
        if artifact.level < 1 || artifact.level > RUN_ARTIFACT_LEVEL_MAX {
            return Err(format!(
                "walk: artifact {} at level {}",
                artifact.id, artifact.level
            ));
        }
    }
    for (i, blessing) in state.blessings.iter().enumerate() {
        if state.blessings[..i].contains(blessing) {
            return Err(format!("walk: blessing {blessing} twice"));
        }
    }
    for (i, id) in state.curses.iter().enumerate() {
        if state.curses[..i].contains(id) {
            return Err(format!("walk: curse {id} twice"));
        }
    }
    let terms = run_score_terms(state);
    for (name, value) in [
        ("rows", terms.rows),
        ("wins", terms.wins),
        ("damage", terms.damage),
        ("healing", terms.healing),
        ("drawn", terms.drawn),
    ] {
        if value < 0 {
            return Err(format!("walk: score term {name} {value}"));
        }
    }
    Ok(())
}

/// What one accepted step must do beyond the state bounds (§15.6, §15.8): a lost fight ends the run at HP 0
/// and adds the prior HP and the report's four counters to the lifetime stats, nothing else moving,
/// a won fight holds the deterministic skeleton to what the fight reported (R3584000, §15.6-§15.7),
/// every other action has its own branch below (the match names each `RunAction`, none is waved through),
/// and an abandon changes nothing but the phase, which becomes `Dead` (the HP, deck, Coins, stats and rng
/// cursor stay as they were; the spec is silent on the HP, `tests.rs` pins it).
pub(crate) fn check_run_step(
    prior: &RunState,
    content: &RunContent,
    action: &RunAction,
    next: &RunState,
) -> Result<(), String> {
    match action {
        RunAction::FightOver { won: false, .. } => {
            if next.phase != RunPhase::Dead || next.hp != 0 {
                return Err(format!(
                    "walk: a lost fight left {:?} at hp {}",
                    next.phase, next.hp
                ));
            }
            check_lost_step(prior, action, next)?;
        }
        RunAction::FightOver { won: true, .. } => {
            check_won_step(prior, content, action, next)?;
        }
        RunAction::Abandon => {
            let expected = RunState {
                phase: RunPhase::Dead,
                ..prior.clone()
            };
            if *next != expected {
                return Err(format!(
                    "walk: an abandon changed more than the phase (now {:?}, hp {} from {}, coins {} from {})",
                    next.phase, next.hp, prior.hp, next.coins, prior.coins
                ));
            }
        }
        RunAction::Buy { index } => {
            check_shop_buy(prior, content, *index, next)?;
        }
        RunAction::TakeArtifact { take } => {
            check_take_artifact(prior, content, *take, next)?;
        }
        RunAction::RemoveCard { index } => {
            check_shop_removal(prior, content, *index, next)?;
        }
        RunAction::RemoveCards { indices } => {
            check_campfire_removal(prior, indices, next)?;
        }
        RunAction::MakeRadiant { index } => {
            check_make_radiant(prior, content, *index, next)?;
        }
        RunAction::Buff { index } => {
            check_buff(prior, content, *index, next)?;
        }
        RunAction::LevelArtifact { index } => {
            check_level_artifact(prior, content, *index, next)?;
        }
        RunAction::GainMaxHp => {
            check_campfire_rest(prior, content, next)?;
        }
        RunAction::Go { col } => {
            check_go_step(prior, content, *col, next)?;
        }
        RunAction::Leave => {
            check_leave(prior, next)?;
        }
        RunAction::OpenPack { index } => {
            check_open_pack(prior, content, *index, next)?;
        }
        RunAction::Keep { cards } => {
            check_keep(prior, content, cards, next)?;
        }
        RunAction::Extract { index } => {
            check_extract(prior, content, *index, next)?;
        }
        RunAction::Choose { index } => {
            check_choose(prior, content, *index, next)?;
        }
        RunAction::Bless { index } => {
            check_bless(prior, content, *index, next)?;
        }
    }
    Ok(())
}

/// What `apply`'s `with_max_hp` leaves HP at when a step changes only the max's inputs (the held
/// relics, the blessings, `max_hp_bonus`): healed by the max's rise, capped at the new max. A
/// bought, taken, leveled or found relic may itself raise the max (a `MaxHp` passive counts once
/// per level), so those branches recompute through `run_max_hp` instead of pinning HP still.
fn hp_after_max_change(prior: &RunState, content: &RunContent, next: &RunState) -> i32 {
    let before = run_max_hp(prior, content);
    let after = run_max_hp(next, content);
    (prior.hp + (after - before).max(0)).min(after)
}

/// A shop buy (§15.8): the discounted Coin price leaves the wallet and the stats, the bought good
/// joins the deck or the relics at level 1, only its row flips to `sold`, and nothing else moves.
/// The price is read through `discounted`, the same helper `apply` spends through, so a
/// `ShopDiscount` passive moves both together.
fn check_shop_buy(
    prior: &RunState,
    content: &RunContent,
    index: usize,
    next: &RunState,
) -> Result<(), String> {
    let stock = match &prior.phase {
        RunPhase::Shop { stock } => stock,
        _ => {
            return Err(format!(
                "walk: a shop buy starts in {:?}, not a shop",
                prior.phase
            ));
        }
    };
    let item = stock
        .get(index)
        .ok_or_else(|| format!("walk: a shop buy takes item {index} of {} in stock", stock.len()))?;
    if item.sold {
        return Err(format!("walk: a shop buy takes item {index}, already sold"));
    }
    if let RunShopGood::Card { id } = &item.good {
        if in_deck(prior, id) {
            return Err(format!("walk: a shop buy takes {id}, in the deck already"));
        }
        if deck_room(prior) == 0 {
            return Err(format!(
                "walk: a shop buy takes a card into a full deck of {RUN_DECK_MAX}"
            ));
        }
    }
    let price = discounted(prior, content, item.price);
    if next.coins != prior.coins - price || next.stats.coins_spent != prior.stats.coins_spent + price {
        return Err(format!(
            "walk: a shop buy paid {} coins from {} at a discounted price of {price}",
            next.coins, prior.coins
        ));
    }
    let mut sold = stock.clone();
    sold[index].sold = true;
    if next.phase != (RunPhase::Shop { stock: sold.clone() }) {
        return Err(format!(
            "walk: a shop buy leaves {:?} instead of its shop with row {index} sold",
            next.phase
        ));
    }
    let mut expected = prior.clone();
    expected.coins = prior.coins - price;
    expected.stats.coins_spent = prior.stats.coins_spent + price;
    expected.phase = RunPhase::Shop { stock: sold };
    match &item.good {
        RunShopGood::Card { id } => {
            if next.stats.cards_bought != prior.stats.cards_bought + 1 {
                return Err(format!(
                    "walk: a shop buy of {id} counted {} cards bought from {}",
                    next.stats.cards_bought, prior.stats.cards_bought
                ));
            }
            expected.deck.push(RunCard {
                id: id.clone(),
                radiant: false,
                buffs: 0,
            });
            expected.stats.cards_bought = prior.stats.cards_bought + 1;
        }
        RunShopGood::Artifact { id } => {
            if next.stats.artifacts_taken != prior.stats.artifacts_taken + 1 {
                return Err(format!(
                    "walk: a shop buy of {id} counted {} relics taken from {}",
                    next.stats.artifacts_taken, prior.stats.artifacts_taken
                ));
            }
            expected.artifacts.push(RunArtifact {
                id: id.clone(),
                level: 1,
            });
            expected.stats.artifacts_taken = prior.stats.artifacts_taken + 1;
            expected.hp = hp_after_max_change(prior, content, &expected);
        }
    }
    if next.hp != expected.hp {
        return Err(format!(
            "walk: a shop buy left hp {} off {}",
            next.hp, expected.hp
        ));
    }
    if *next != expected {
        return Err(format!(
            "walk: a shop buy changed more than its price, row and good (coins {} from {}, deck {} from {}, relics {} from {})",
            next.coins,
            prior.coins,
            next.deck.len(),
            prior.deck.len(),
            next.artifacts.len(),
            prior.artifacts.len()
        ));
    }
    Ok(())
}

/// A relic take (§15.7): the offer clears either way; taking it adds exactly the offered relic at
/// level 1 and counts it, leaving the deck, the currencies, the map and the rng cursor untouched.
/// HP follows the max's recompute: the taken relic may raise it.
fn check_take_artifact(
    prior: &RunState,
    content: &RunContent,
    take: bool,
    next: &RunState,
) -> Result<(), String> {
    let (id, packs) = match &prior.phase {
        RunPhase::Reward {
            artifact: Some(id),
            packs,
        } => (id.clone(), packs.clone()),
        _ => {
            return Err(format!(
                "walk: a relic take starts in {:?}, not a reward with a relic",
                prior.phase
            ));
        }
    };
    let cleared = RunPhase::Reward {
        artifact: None,
        packs,
    };
    if next.phase != cleared {
        return Err(format!(
            "walk: a relic take leaves {:?} instead of its reward with the relic cleared",
            next.phase
        ));
    }
    let mut expected = prior.clone();
    expected.phase = next.phase.clone();
    if take {
        if next.artifacts.len() != prior.artifacts.len() + 1
            || next.artifacts[..prior.artifacts.len()] != prior.artifacts[..]
            || next.artifacts[prior.artifacts.len()].id != id
            || next.artifacts[prior.artifacts.len()].level != 1
        {
            return Err(format!(
                "walk: taking the relic {id} left {} relics from {}",
                next.artifacts.len(),
                prior.artifacts.len()
            ));
        }
        if next.stats.artifacts_taken != prior.stats.artifacts_taken + 1 {
            return Err(format!(
                "walk: taking the relic {id} counted {} relics taken from {}",
                next.stats.artifacts_taken, prior.stats.artifacts_taken
            ));
        }
        expected.artifacts = next.artifacts.clone();
        expected.stats.artifacts_taken = prior.stats.artifacts_taken + 1;
        expected.hp = hp_after_max_change(prior, content, &expected);
    }
    if *next != expected {
        return Err(format!(
            "walk: a relic take of {id} changed more than the offer (coins {} from {}, deck {} from {})",
            next.coins,
            prior.coins,
            next.deck.len(),
            prior.deck.len()
        ));
    }
    Ok(())
}

/// A shop removal (§15.8): the discounted `RUN_REMOVE_PRICE` leaves the wallet and the stats, the
/// indexed card leaves the deck, and the shop stays open behind it.
fn check_shop_removal(
    prior: &RunState,
    content: &RunContent,
    index: usize,
    next: &RunState,
) -> Result<(), String> {
    if !matches!(prior.phase, RunPhase::Shop { .. }) {
        return Err(format!(
            "walk: a shop removal starts in {:?}, not a shop",
            prior.phase
        ));
    }
    if index >= prior.deck.len() || prior.deck.len() == 1 {
        return Err(format!(
            "walk: a shop removal takes card {index} of {}",
            prior.deck.len()
        ));
    }
    let price = discounted(prior, content, RUN_REMOVE_PRICE);
    if next.coins != prior.coins - price || next.stats.coins_spent != prior.stats.coins_spent + price {
        return Err(format!(
            "walk: a shop removal paid {} coins from {} at a discounted price of {price}",
            next.coins, prior.coins
        ));
    }
    let mut deck = prior.deck.clone();
    deck.remove(index);
    if next.deck != deck {
        return Err(format!(
            "walk: a shop removal left {} cards from {}",
            next.deck.len(),
            prior.deck.len()
        ));
    }
    if next.stats.cards_removed != prior.stats.cards_removed + 1 {
        return Err(format!(
            "walk: a shop removal counted {} cards removed from {}",
            next.stats.cards_removed, prior.stats.cards_removed
        ));
    }
    let mut expected = prior.clone();
    expected.coins = prior.coins - price;
    expected.stats.coins_spent = prior.stats.coins_spent + price;
    expected.deck = deck;
    expected.stats.cards_removed = prior.stats.cards_removed + 1;
    if *next != expected {
        return Err(format!(
            "walk: a shop removal changed more than its price and card (coins {} from {}, deck {} from {})",
            next.coins,
            prior.coins,
            next.deck.len(),
            prior.deck.len()
        ));
    }
    Ok(())
}

/// A campfire removal (§15.8): free, exactly `RUN_CAMPFIRE_REMOVE` different cards, leaving one,
/// counted by the stats, and the run walks on to the map.
fn check_campfire_removal(prior: &RunState, indices: &[usize], next: &RunState) -> Result<(), String> {
    if !matches!(prior.phase, RunPhase::Campfire) {
        return Err(format!(
            "walk: a campfire removal starts in {:?}, not at a campfire",
            prior.phase
        ));
    }
    let mut picked = indices.to_vec();
    picked.sort_unstable();
    picked.dedup();
    if indices.len() != RUN_CAMPFIRE_REMOVE || picked.len() != RUN_CAMPFIRE_REMOVE {
        return Err(format!(
            "walk: a campfire removal takes {} cards, not {RUN_CAMPFIRE_REMOVE}",
            indices.len()
        ));
    }
    if picked.iter().any(|i| *i >= prior.deck.len()) || prior.deck.len() <= RUN_CAMPFIRE_REMOVE {
        return Err(format!(
            "walk: a campfire removal takes {indices:?} of {} cards",
            prior.deck.len()
        ));
    }
    let mut deck = prior.deck.clone();
    for i in picked.iter().rev() {
        deck.remove(*i);
    }
    if next.deck != deck {
        return Err(format!(
            "walk: a campfire removal left {} cards from {}",
            next.deck.len(),
            prior.deck.len()
        ));
    }
    let removed = i32::try_from(RUN_CAMPFIRE_REMOVE).unwrap_or(0);
    if next.stats.cards_removed != prior.stats.cards_removed + removed {
        return Err(format!(
            "walk: a campfire removal counted {} cards removed from {}",
            next.stats.cards_removed, prior.stats.cards_removed
        ));
    }
    let mut expected = prior.clone();
    expected.deck = deck;
    expected.stats.cards_removed = prior.stats.cards_removed + removed;
    expected.phase = RunPhase::Map;
    if *next != expected {
        return Err(format!(
            "walk: a campfire removal changed more than its cards (coins {} from {}, tickets {} from {})",
            next.coins, prior.coins, next.tickets, prior.tickets
        ));
    }
    Ok(())
}

/// Making a card Radiant (§15.8): only its `radiant` flips, counted once. The shop charges
/// `RUN_RADIANT_TICKETS`; the campfire is free and walks on to the map.
fn check_make_radiant(
    prior: &RunState,
    _content: &RunContent,
    index: usize,
    next: &RunState,
) -> Result<(), String> {
    let free = match &prior.phase {
        RunPhase::Shop { .. } => false,
        RunPhase::Campfire => true,
        _ => {
            return Err(format!(
                "walk: making a card radiant starts in {:?}, not a shop or campfire",
                prior.phase
            ));
        }
    };
    let card = prior.deck.get(index).ok_or_else(|| {
        format!(
            "walk: making card {index} radiant of {} in the deck",
            prior.deck.len()
        )
    })?;
    if card.radiant {
        return Err(format!("walk: making {} radiant, already radiant", card.id));
    }
    if free {
        if next.tickets != prior.tickets || next.stats.tickets_spent != prior.stats.tickets_spent {
            return Err(format!(
                "walk: a free campfire radiant moved the tickets ({} from {})",
                next.tickets, prior.tickets
            ));
        }
    } else if next.tickets != prior.tickets - RUN_RADIANT_TICKETS
        || next.stats.tickets_spent != prior.stats.tickets_spent + RUN_RADIANT_TICKETS
    {
        return Err(format!(
            "walk: making a card radiant paid {} tickets from {} at a price of {RUN_RADIANT_TICKETS}",
            next.tickets, prior.tickets
        ));
    }
    let mut expected = prior.clone();
    if !free {
        expected.tickets = prior.tickets - RUN_RADIANT_TICKETS;
        expected.stats.tickets_spent = prior.stats.tickets_spent + RUN_RADIANT_TICKETS;
        expected.phase = prior.phase.clone();
    } else {
        expected.phase = RunPhase::Map;
    }
    expected.deck[index].radiant = true;
    expected.stats.cards_made_radiant = prior.stats.cards_made_radiant + 1;
    if next.deck != expected.deck {
        return Err(format!(
            "walk: making {} radiant moved the deck ({} cards from {})",
            card.id,
            next.deck.len(),
            prior.deck.len()
        ));
    }
    if *next != expected {
        return Err(format!(
            "walk: making a card radiant changed more than its card and price (tickets {} from {}, made radiant {} from {})",
            next.tickets, prior.tickets, next.stats.cards_made_radiant, prior.stats.cards_made_radiant
        ));
    }
    Ok(())
}

/// Buffing a card (§15.8): only its `buffs` rises by 1, counted once. The shop charges
/// `RUN_BUFF_TICKETS`; the campfire is free and walks on to the map. R9069000: never an Immutable face.
fn check_buff(prior: &RunState, content: &RunContent, index: usize, next: &RunState) -> Result<(), String> {
    let free = match &prior.phase {
        RunPhase::Shop { .. } => false,
        RunPhase::Campfire => true,
        _ => {
            return Err(format!(
                "walk: a buff starts in {:?}, not a shop or campfire",
                prior.phase
            ));
        }
    };
    let card = prior.deck.get(index).ok_or_else(|| {
        format!(
            "walk: a buff takes card {index} of {} in the deck",
            prior.deck.len()
        )
    })?;
    if no_buff_changes(content, card) {
        return Err(format!("walk: a buff of {}, whose face is Immutable", card.id));
    }
    if free {
        if next.tickets != prior.tickets || next.stats.tickets_spent != prior.stats.tickets_spent {
            return Err(format!(
                "walk: a free campfire buff moved the tickets ({} from {})",
                next.tickets, prior.tickets
            ));
        }
    } else if next.tickets != prior.tickets - RUN_BUFF_TICKETS
        || next.stats.tickets_spent != prior.stats.tickets_spent + RUN_BUFF_TICKETS
    {
        return Err(format!(
            "walk: a buff paid {} tickets from {} at a price of {RUN_BUFF_TICKETS}",
            next.tickets, prior.tickets
        ));
    }
    let mut expected = prior.clone();
    if !free {
        expected.tickets = prior.tickets - RUN_BUFF_TICKETS;
        expected.stats.tickets_spent = prior.stats.tickets_spent + RUN_BUFF_TICKETS;
        expected.phase = prior.phase.clone();
    } else {
        expected.phase = RunPhase::Map;
    }
    expected.deck[index].buffs = card.buffs + 1;
    expected.stats.cards_buffed = prior.stats.cards_buffed + 1;
    if next.deck != expected.deck {
        return Err(format!(
            "walk: a buff on {} moved the deck ({} cards from {})",
            card.id,
            next.deck.len(),
            prior.deck.len()
        ));
    }
    if *next != expected {
        return Err(format!(
            "walk: a buff changed more than its card and price (tickets {} from {}, buffed {} from {})",
            next.tickets, prior.tickets, next.stats.cards_buffed, prior.stats.cards_buffed
        ));
    }
    Ok(())
}

/// Leveling a relic (§15.8, §15.4): the shop charges `RUN_LEVEL_TICKETS` times the level it sits
/// at, the level rises by exactly 1, and HP follows the max's recompute: the relic's own `MaxHp`
/// counts once per level.
fn check_level_artifact(
    prior: &RunState,
    content: &RunContent,
    index: usize,
    next: &RunState,
) -> Result<(), String> {
    if !matches!(prior.phase, RunPhase::Shop { .. }) {
        return Err(format!(
            "walk: leveling a relic starts in {:?}, not a shop",
            prior.phase
        ));
    }
    let (id, level) = prior
        .artifacts
        .get(index)
        .map(|a| (a.id.clone(), a.level))
        .ok_or_else(|| format!("walk: leveling relic {index} of {} held", prior.artifacts.len()))?;
    if level >= RUN_ARTIFACT_LEVEL_MAX {
        return Err(format!(
            "walk: leveling {id} at its highest level {RUN_ARTIFACT_LEVEL_MAX}"
        ));
    }
    if level_changes_nothing(prior, content, index) {
        return Err(format!(
            "walk: leveling {id}, whose next level keeps no more cards"
        ));
    }
    let price = RUN_LEVEL_TICKETS * level;
    if next.tickets != prior.tickets - price || next.stats.tickets_spent != prior.stats.tickets_spent + price
    {
        return Err(format!(
            "walk: leveling {id} paid {} tickets from {} at a price of {price}",
            next.tickets, prior.tickets
        ));
    }
    let mut expected = prior.clone();
    expected.tickets = prior.tickets - price;
    expected.stats.tickets_spent = prior.stats.tickets_spent + price;
    expected.artifacts[index].level = level + 1;
    expected.stats.artifacts_leveled = prior.stats.artifacts_leveled + 1;
    expected.hp = hp_after_max_change(prior, content, &expected);
    if next.artifacts != expected.artifacts {
        return Err(format!(
            "walk: leveling {id} left level {} from {level}",
            next.artifacts.get(index).map_or(-1, |a| a.level)
        ));
    }
    if *next != expected {
        return Err(format!(
            "walk: leveling {id} changed more than its level and price (tickets {} from {}, leveled {} from {})",
            next.tickets, prior.tickets, next.stats.artifacts_leveled, prior.stats.artifacts_leveled
        ));
    }
    Ok(())
}

/// A campfire rest (§15.8): `RUN_CAMPFIRE_MAX_HP` more max HP for the rest of the run, HP healed by
/// the rise up to the new max, and the run walks on to the map.
fn check_campfire_rest(prior: &RunState, content: &RunContent, next: &RunState) -> Result<(), String> {
    if !matches!(prior.phase, RunPhase::Campfire) {
        return Err(format!(
            "walk: a campfire rest starts in {:?}, not at a campfire",
            prior.phase
        ));
    }
    let mut expected = prior.clone();
    expected.max_hp_bonus = prior.max_hp_bonus + RUN_CAMPFIRE_MAX_HP;
    expected.hp = hp_after_max_change(prior, content, &expected);
    expected.phase = RunPhase::Map;
    if next.max_hp_bonus != expected.max_hp_bonus {
        return Err(format!(
            "walk: a campfire rest left max_hp_bonus {} from {}",
            next.max_hp_bonus, prior.max_hp_bonus
        ));
    }
    if next.hp != expected.hp {
        return Err(format!(
            "walk: a campfire rest left hp {} under the new max {}",
            next.hp,
            run_max_hp(&expected, content)
        ));
    }
    if *next != expected {
        return Err(format!(
            "walk: a campfire rest changed more than its rest (coins {} from {}, deck {} from {})",
            next.coins,
            prior.coins,
            next.deck.len(),
            prior.deck.len()
        ));
    }
    Ok(())
}

/// Leaving the shop (§15.8): only the phase moves, back to the map.
fn check_leave(prior: &RunState, next: &RunState) -> Result<(), String> {
    if !matches!(prior.phase, RunPhase::Shop { .. }) {
        return Err(format!("walk: leaving starts in {:?}, not a shop", prior.phase));
    }
    let mut expected = prior.clone();
    expected.phase = RunPhase::Map;
    if *next != expected {
        return Err(format!(
            "walk: leaving the shop changed more than the phase (coins {} from {}, deck {} from {}, cursor {} from {})",
            next.coins,
            prior.coins,
            next.deck.len(),
            prior.deck.len(),
            next.rng_cursor,
            prior.rng_cursor
        ));
    }
    Ok(())
}

/// Opening a reward pack (§15.7): the pack replaces the reward phase, and nothing else but the rng
/// cursor moves (`open_pack` shuffles). What the shuffle deals stays shape-only (the doctrine of
/// `check_won_step`): distinct cards the deck does not hold, at most `RUN_PACK_SIZE` plus the
/// `PackSize` passives (a Boss pack of an enemy deck may deal fewer, even none), each a card the
/// pack's kind admits, never pinned by identity or order. The keep count is deterministic.
fn check_open_pack(
    prior: &RunState,
    content: &RunContent,
    index: usize,
    next: &RunState,
) -> Result<(), String> {
    let kind = match &prior.phase {
        RunPhase::Reward {
            artifact: None,
            packs,
        } => packs
            .get(index)
            .ok_or_else(|| format!("walk: opening pack {index} of {}", packs.len()))?,
        _ => {
            return Err(format!(
                "walk: opening a pack starts in {:?}, not a reward with its relic settled",
                prior.phase
            ));
        }
    };
    let (cards, keep) = match &next.phase {
        RunPhase::Pack { cards, keep } => (cards, *keep),
        other => {
            return Err(format!(
                "walk: opening a pack leaves {other:?} instead of the pack"
            ));
        }
    };
    let more = passive_total(prior, content, |e| match e {
        RunEffect::PackSize { n } => Some(n),
        _ => None,
    });
    let size = RUN_PACK_SIZE + usize::try_from(more).unwrap_or(0);
    if cards.len() > size {
        return Err(format!(
            "walk: a pack of {} cards, past its size of {size}",
            cards.len()
        ));
    }
    let enemy_deck = run_node(prior)
        .and_then(|n| n.enemy.as_ref())
        .map_or(&[][..], |e| &e.deck[..]);
    let opened = opened_kind(content, kind);
    for (i, id) in cards.iter().enumerate() {
        if cards[..i].contains(id) {
            return Err(format!("walk: a pack deals {id} twice"));
        }
        if in_deck(prior, id) {
            return Err(format!("walk: a pack deals {id}, in the deck already"));
        }
        let admitted = match opened {
            RunPackKind::Boss => enemy_deck.contains(id),
            _ => open_pool(content).any(|c| c.id == *id && pack_admits(opened, c)),
        };
        if !admitted {
            return Err(format!(
                "walk: a {kind:?} pack deals {id}, which it does not admit"
            ));
        }
    }
    let want = keep_count(prior, content, cards.len());
    if keep != want {
        return Err(format!(
            "walk: a pack of {} cards keeps {keep}, not {want}",
            cards.len()
        ));
    }
    let mut expected = prior.clone();
    expected.phase = next.phase.clone();
    expected.rng_cursor = next.rng_cursor;
    if *next != expected {
        return Err(format!(
            "walk: opening a pack changed more than the pack (coins {} from {}, deck {} from {})",
            next.coins,
            prior.coins,
            next.deck.len(),
            prior.deck.len()
        ));
    }
    Ok(())
}

/// Where a reward or an extraction walks on (§15.7), read from the node the run stands on: a
/// mini-boss asks for a card to extract, a boss for a relic, anything else is the map.
fn phase_after_rewards(state: &RunState) -> RunPhase {
    match run_node(state).map(|n| n.kind) {
        Some(RunNodeKind::MiniBoss) => RunPhase::ExtractCard,
        Some(RunNodeKind::Boss) => RunPhase::ExtractArtifact,
        _ => RunPhase::Map,
    }
}

/// Keeping pack cards (§15.7): the kept cards join the deck in the order given, plain (not Radiant,
/// unbuffed), and `cards_kept` counts them; or, with a `Skip` passive held and nothing kept, the
/// skip pays its coins and counts `packs_skipped`. Either way the pack is gone, the phase is where
/// `after_rewards` sends the node, and the rng cursor and HP stay.
fn check_keep(
    prior: &RunState,
    content: &RunContent,
    kept: &[String],
    next: &RunState,
) -> Result<(), String> {
    let (cards, keep) = match &prior.phase {
        RunPhase::Pack { cards, keep } => (cards, *keep),
        _ => {
            return Err(format!("walk: a keep starts in {:?}, not a pack", prior.phase));
        }
    };
    let skip = passive_total(prior, content, |e| match e {
        RunEffect::Skip { coins } => Some(coins),
        _ => None,
    });
    let mut expected = prior.clone();
    if kept.is_empty() && skip > 0 {
        expected.coins += skip;
        expected.stats.coins_earned += skip;
        expected.stats.packs_skipped += 1;
    } else {
        if kept.len() != keep {
            return Err(format!(
                "walk: a keep of {} cards from a pack that keeps {keep}",
                kept.len()
            ));
        }
        for (i, id) in kept.iter().enumerate() {
            if !cards.contains(id) || kept[..i].contains(id) {
                return Err(format!(
                    "walk: a keep takes {id}, not a distinct card of the pack"
                ));
            }
        }
        expected.deck.extend(kept.iter().map(|id| RunCard {
            id: id.clone(),
            radiant: false,
            buffs: 0,
        }));
        expected.stats.cards_kept += i32::try_from(kept.len()).unwrap_or(0);
    }
    expected.phase = phase_after_rewards(prior);
    if *next != expected {
        return Err(format!(
            "walk: a keep changed more than its cards or skip (now {:?} from {:?}, deck {} from {}, coins {} from {}, kept {} from {})",
            next.phase,
            expected.phase,
            next.deck.len(),
            expected.deck.len(),
            next.coins,
            expected.coins,
            next.stats.cards_kept,
            expected.stats.cards_kept
        ));
    }
    Ok(())
}

/// An extraction (§15.7): from the mini-boss's card extraction one deck card (never the last) leaves
/// for `extracted_cards` and the run walks on to the map; from the boss's relic extraction one relic
/// leaves for `extracted_artifacts` (HP follows the max's recompute) and the run is won. Declining
/// moves only the phase. Extractions count nowhere in the stats (`cards_removed` is the shops' and
/// campfires'), and nothing draws, so the rng cursor stays.
fn check_extract(
    prior: &RunState,
    content: &RunContent,
    index: Option<usize>,
    next: &RunState,
) -> Result<(), String> {
    let mut expected = prior.clone();
    match &prior.phase {
        RunPhase::ExtractCard => {
            if let Some(i) = index {
                if i >= prior.deck.len() || prior.deck.len() == 1 {
                    return Err(format!(
                        "walk: an extraction takes card {i} of {}",
                        prior.deck.len()
                    ));
                }
                let gone = expected.deck.remove(i);
                expected.extracted_cards.push(gone.id);
            }
            expected.phase = RunPhase::Map;
        }
        RunPhase::ExtractArtifact => {
            if let Some(i) = index {
                if i >= prior.artifacts.len() {
                    return Err(format!(
                        "walk: an extraction takes relic {i} of {}",
                        prior.artifacts.len()
                    ));
                }
                let id = prior.artifacts[i].id.clone();
                if passive_def(content, &id).is_some_and(|p| p.unobtainable) {
                    return Err(format!("walk: an extraction takes {id}, a boss's own"));
                }
                let gone = expected.artifacts.remove(i);
                expected.extracted_artifacts.push(gone.id);
                expected.hp = hp_after_max_change(prior, content, &expected);
            }
            expected.phase = RunPhase::Won;
        }
        _ => {
            return Err(format!(
                "walk: an extraction starts in {:?}, not an extract phase",
                prior.phase
            ));
        }
    }
    if *next != expected {
        return Err(format!(
            "walk: an extraction changed more than its card or relic (now {:?} from {:?}, deck {} from {}, relics {} from {}, extracted {}+{} from {}+{})",
            next.phase,
            expected.phase,
            next.deck.len(),
            expected.deck.len(),
            next.artifacts.len(),
            expected.artifacts.len(),
            next.extracted_cards.len(),
            next.extracted_artifacts.len(),
            expected.extracted_cards.len(),
            expected.extracted_artifacts.len()
        ));
    }
    Ok(())
}

/// An event's choice (§15.5): the option's max HP, Coins and Tickets land exactly (gains in the
/// `*_earned` stats, costs in the `*_spent` ones; HP follows the max, its fall or rise counted in
/// `damage_taken` or `healed` before any relic joins), and the run walks on to the map. What the
/// option draws stays shape-only: a card (one when the deck has room and the pool has an unheld
/// card, else none) not in the deck, plain; a relic (one when any is open, else none) unheld, at
/// level 1, counted in `artifacts_taken`. The rng cursor is pinned only when nothing is drawn.
fn check_choose(prior: &RunState, content: &RunContent, index: usize, next: &RunState) -> Result<(), String> {
    let id = match &prior.phase {
        RunPhase::Event { id } => id,
        _ => {
            return Err(format!(
                "walk: a choice starts in {:?}, not an event",
                prior.phase
            ));
        }
    };
    let option = content
        .events
        .iter()
        .find(|e| e.id == *id)
        .and_then(|e| e.options.get(index))
        .ok_or_else(|| format!("walk: a choice of option {index} of event {id}, which has none"))?;
    if run_max_hp(prior, content) + option.max_hp < 1 {
        return Err("walk: a choice leaves max HP below 1".into());
    }
    if prior.coins + option.coins < 0 || prior.tickets + option.tickets < 0 {
        return Err(format!(
            "walk: a choice spends what the wallet lacks (coins {} with {}, tickets {} with {})",
            prior.coins, option.coins, prior.tickets, option.tickets
        ));
    }
    let mut expected = prior.clone();
    expected.max_hp_bonus += option.max_hp;
    expected.hp = hp_after_max_change(prior, content, &expected);
    expected.stats.damage_taken += (prior.hp - expected.hp).max(0);
    expected.stats.healed += (expected.hp - prior.hp).max(0);
    expected.coins += option.coins;
    expected.tickets += option.tickets;
    expected.stats.coins_spent += (-option.coins).max(0);
    expected.stats.tickets_spent += (-option.tickets).max(0);
    expected.stats.coins_earned += option.coins.max(0);
    expected.stats.tickets_earned += option.tickets.max(0);
    expected.phase = RunPhase::Map;
    let after_max = expected.clone();
    let mut drew = false;
    if option.card {
        let open: Vec<&RunPoolCard> = open_pool(content).filter(|c| !in_deck(prior, &c.id)).collect();
        if deck_room(prior) > 0 && !open.is_empty() {
            drew = true;
            if next.deck.len() != prior.deck.len() + 1 || next.deck[..prior.deck.len()] != prior.deck[..] {
                return Err(format!(
                    "walk: a card choice left {} cards in the deck from {}",
                    next.deck.len(),
                    prior.deck.len()
                ));
            }
            let card = &next.deck[prior.deck.len()];
            if !open.iter().any(|c| c.id == card.id) || card.radiant || card.buffs != 0 {
                return Err(format!(
                    "walk: a card choice dealt {}, not a plain card of the open pool the deck lacks",
                    card.id
                ));
            }
            expected.deck = next.deck.clone();
        }
    }
    if option.artifact {
        let open = random_artifact(content, &held_ids(prior), None, &mut Rng::new("probe", 0)).is_some();
        if open {
            drew = true;
            if next.artifacts.len() != prior.artifacts.len() + 1
                || next.artifacts[..prior.artifacts.len()] != prior.artifacts[..]
                || next.artifacts[prior.artifacts.len()].level != 1
            {
                return Err(format!(
                    "walk: a relic choice left {} relics from {}",
                    next.artifacts.len(),
                    prior.artifacts.len()
                ));
            }
            expected.artifacts = next.artifacts.clone();
            expected.stats.artifacts_taken += 1;
            expected.hp = hp_after_max_change(&after_max, content, &expected);
        }
    }
    if drew {
        expected.rng_cursor = next.rng_cursor;
    }
    if *next != expected {
        return Err(format!(
            "walk: a choice changed more than its option (coins {} from {}, tickets {} from {}, hp {} from {}, max bonus {} from {}, deck {} from {}, relics {} from {})",
            next.coins,
            expected.coins,
            next.tickets,
            expected.tickets,
            next.hp,
            expected.hp,
            next.max_hp_bonus,
            expected.max_hp_bonus,
            next.deck.len(),
            expected.deck.len(),
            next.artifacts.len(),
            expected.artifacts.len()
        ));
    }
    Ok(())
}

/// A shrine's blessing (§15.8): the offered blessing joins `blessings` (a rise in the max heals as
/// `with_max_hp` does) and counts in `blessings_taken`; declining moves only the phase. Either way
/// the run walks on to the map, and nothing draws.
fn check_bless(
    prior: &RunState,
    content: &RunContent,
    index: Option<usize>,
    next: &RunState,
) -> Result<(), String> {
    let offers = match &prior.phase {
        RunPhase::Shrine { offers } => offers,
        _ => {
            return Err(format!(
                "walk: a blessing starts in {:?}, not a shrine",
                prior.phase
            ));
        }
    };
    let mut expected = prior.clone();
    if let Some(i) = index {
        let id = offers
            .get(i)
            .ok_or_else(|| format!("walk: a blessing takes offer {i} of {}", offers.len()))?;
        expected.blessings.push(id.clone());
        expected.stats.blessings_taken += 1;
        expected.hp = hp_after_max_change(prior, content, &expected);
    }
    expected.phase = RunPhase::Map;
    if *next != expected {
        return Err(format!(
            "walk: a blessing changed more than its offer (blessings {} from {}, taken {} from {}, now {:?})",
            next.blessings.len(),
            expected.blessings.len(),
            next.stats.blessings_taken,
            expected.stats.blessings_taken,
            next.phase
        ));
    }
    Ok(())
}

/// `Go` (§15.5): the row advances by one (onto row 0 from nowhere), the column is the action's on a
/// legal edge, and the entered node sets the phase. What the entry rolls stays shape-only
/// (CLAUDE.md rule 4): a shop's stock is bounded in size, all unsold, never a held good — never
/// pinned by identity; a chest may or may not hold its rolled relic; a shrine's offers are pinned
/// by count and membership, never by order. Everything the entry does deterministically — the
/// chest's coins, the shrine's and event's counts, `nodes_visited` — is pinned exactly, as is the
/// untouched rng cursor on the entries that draw nothing (fights, campfires, events).
fn check_go_step(prior: &RunState, content: &RunContent, col: usize, next: &RunState) -> Result<(), String> {
    if prior.phase != RunPhase::Map {
        return Err(format!(
            "walk: a go step starts in {:?}, not on the map",
            prior.phase
        ));
    }
    let row = prior.row.map_or(0, |r| r + 1);
    let width = prior.map.get(row).map_or(0, Vec::len);
    if col >= width {
        return Err(format!(
            "walk: a go step leaves the map: row {row} holds no node {col}"
        ));
    }
    if !run_next_cols(prior).contains(&col) {
        return Err(format!(
            "walk: a go step takes no path from row {:?} to row {row} col {col}",
            prior.row
        ));
    }
    if next.row != Some(row) || next.col != col {
        return Err(format!(
            "walk: a go step lands on row {:?} col {} instead of row {row} col {col}",
            next.row, next.col
        ));
    }
    if next.map != prior.map {
        return Err("walk: a go step moved the map".into());
    }
    if next.stats.nodes_visited != prior.stats.nodes_visited + 1 {
        return Err(format!(
            "walk: a go step counted {} nodes visited from {}",
            next.stats.nodes_visited, prior.stats.nodes_visited
        ));
    }
    let node = prior.map[row][col].clone();
    let mut expected = prior.clone();
    expected.row = Some(row);
    expected.col = col;
    expected.stats.nodes_visited = prior.stats.nodes_visited + 1;
    match node.kind {
        RunNodeKind::Fight
        | RunNodeKind::Elite
        | RunNodeKind::Ghost
        | RunNodeKind::MiniBoss
        | RunNodeKind::Boss => {
            if next.phase != RunPhase::Fight {
                return Err(format!(
                    "walk: a go step onto a {:?} leaves {:?} instead of its fight",
                    node.kind, next.phase
                ));
            }
            expected.phase = RunPhase::Fight;
            if next.rng_cursor != prior.rng_cursor {
                return Err(format!(
                    "walk: a go step onto a fight moved the rng cursor ({} from {})",
                    next.rng_cursor, prior.rng_cursor
                ));
            }
            if *next != expected {
                return Err(format!(
                    "walk: a go step onto a fight changed more than its step (coins {} from {}, deck {} from {})",
                    next.coins,
                    prior.coins,
                    next.deck.len(),
                    prior.deck.len()
                ));
            }
        }
        RunNodeKind::Shop => {
            let stock = match &next.phase {
                RunPhase::Shop { stock } => stock,
                _ => {
                    return Err(format!(
                        "walk: a go step onto a shop leaves {:?} instead of its stock",
                        next.phase
                    ));
                }
            };
            if stock.len() > RUN_SHOP_CARDS + RUN_SHOP_ARTIFACTS {
                return Err(format!(
                    "walk: a go step onto a shop stocks {} goods, over {}",
                    stock.len(),
                    RUN_SHOP_CARDS + RUN_SHOP_ARTIFACTS
                ));
            }
            for item in stock {
                if item.sold {
                    return Err("walk: a go step onto a shop stocks a sold good".into());
                }
                match &item.good {
                    RunShopGood::Card { id } if in_deck(prior, id) => {
                        return Err(format!(
                            "walk: a go step onto a shop stocks {id}, in the deck already"
                        ));
                    }
                    RunShopGood::Artifact { id } if held_ids(prior).contains(&id.as_str()) => {
                        return Err(format!("walk: a go step onto a shop stocks {id}, held already"));
                    }
                    _ => {}
                }
            }
            expected.phase = next.phase.clone();
            expected.rng_cursor = next.rng_cursor;
            if *next != expected {
                return Err(format!(
                    "walk: a go step onto a shop changed more than its step (coins {} from {}, deck {} from {})",
                    next.coins,
                    prior.coins,
                    next.deck.len(),
                    prior.deck.len()
                ));
            }
        }
        RunNodeKind::Campfire => {
            if next.phase != RunPhase::Campfire {
                return Err(format!(
                    "walk: a go step onto a campfire leaves {:?} instead of its campfire",
                    next.phase
                ));
            }
            expected.phase = RunPhase::Campfire;
            if next.rng_cursor != prior.rng_cursor {
                return Err(format!(
                    "walk: a go step onto a campfire moved the rng cursor ({} from {})",
                    next.rng_cursor, prior.rng_cursor
                ));
            }
            if *next != expected {
                return Err(format!(
                    "walk: a go step onto a campfire changed more than its step (coins {} from {}, deck {} from {})",
                    next.coins,
                    prior.coins,
                    next.deck.len(),
                    prior.deck.len()
                ));
            }
        }
        RunNodeKind::Event => {
            let id = node.event.clone().unwrap_or_default();
            if next.phase != (RunPhase::Event { id: id.clone() }) {
                return Err(format!(
                    "walk: a go step onto an event leaves {:?} instead of its event {id}",
                    next.phase
                ));
            }
            expected.phase = next.phase.clone();
            expected.stats.events_seen = prior.stats.events_seen + 1;
            if next.stats.events_seen != expected.stats.events_seen {
                return Err(format!(
                    "walk: a go step onto an event counted {} events seen from {}",
                    next.stats.events_seen, prior.stats.events_seen
                ));
            }
            if next.rng_cursor != prior.rng_cursor {
                return Err(format!(
                    "walk: a go step onto an event moved the rng cursor ({} from {})",
                    next.rng_cursor, prior.rng_cursor
                ));
            }
            if *next != expected {
                return Err(format!(
                    "walk: a go step onto an event changed more than its step (coins {} from {}, deck {} from {})",
                    next.coins,
                    prior.coins,
                    next.deck.len(),
                    prior.deck.len()
                ));
            }
        }
        RunNodeKind::Chest => {
            if next.phase != RunPhase::Map {
                return Err(format!(
                    "walk: a go step onto a chest leaves {:?} instead of the map",
                    next.phase
                ));
            }
            expected.phase = RunPhase::Map;
            expected.coins = prior.coins + RUN_CHEST_COINS;
            expected.tickets = prior.tickets + RUN_CHEST_TICKETS;
            expected.stats.coins_earned = prior.stats.coins_earned + RUN_CHEST_COINS;
            expected.stats.tickets_earned = prior.stats.tickets_earned + RUN_CHEST_TICKETS;
            expected.stats.chests_opened = prior.stats.chests_opened + 1;
            if next.coins != expected.coins
                || next.tickets != expected.tickets
                || next.stats.coins_earned != expected.stats.coins_earned
                || next.stats.tickets_earned != expected.stats.tickets_earned
                || next.stats.chests_opened != expected.stats.chests_opened
            {
                return Err(format!(
                    "walk: a go step onto a chest paid {} coins and {} tickets from {} and {}",
                    next.coins, next.tickets, prior.coins, prior.tickets
                ));
            }
            if next.artifacts == prior.artifacts {
                if next.stats.artifacts_taken != prior.stats.artifacts_taken {
                    return Err(format!(
                        "walk: a go step onto a chest with no relic counted {} relics taken from {}",
                        next.stats.artifacts_taken, prior.stats.artifacts_taken
                    ));
                }
            } else {
                if next.artifacts.len() != prior.artifacts.len() + 1
                    || next.artifacts[..prior.artifacts.len()] != prior.artifacts[..]
                    || next.artifacts[prior.artifacts.len()].level != 1
                    || held_ids(prior).contains(&next.artifacts[prior.artifacts.len()].id.as_str())
                {
                    return Err(format!(
                        "walk: a go step onto a chest left {} relics from {}",
                        next.artifacts.len(),
                        prior.artifacts.len()
                    ));
                }
                if next.stats.artifacts_taken != prior.stats.artifacts_taken + 1 {
                    return Err(format!(
                        "walk: a go step onto a chest counted {} relics taken from {}",
                        next.stats.artifacts_taken, prior.stats.artifacts_taken
                    ));
                }
                expected.artifacts = next.artifacts.clone();
                expected.stats.artifacts_taken = prior.stats.artifacts_taken + 1;
            }
            expected.hp = hp_after_max_change(prior, content, &expected);
            if next.hp != expected.hp {
                return Err(format!(
                    "walk: a go step onto a chest left hp {} off {}",
                    next.hp, expected.hp
                ));
            }
            if next.rng_cursor <= prior.rng_cursor {
                return Err(format!(
                    "walk: a go step onto a chest drew nothing (cursor {} from {})",
                    next.rng_cursor, prior.rng_cursor
                ));
            }
            expected.rng_cursor = next.rng_cursor;
            if *next != expected {
                return Err(format!(
                    "walk: a go step onto a chest changed more than its step (deck {} from {}, blessings {} from {})",
                    next.deck.len(),
                    prior.deck.len(),
                    next.blessings.len(),
                    prior.blessings.len()
                ));
            }
        }
        RunNodeKind::Shrine => {
            let open: Vec<String> = content
                .passives
                .iter()
                .filter(|p| p.kind == RunPassiveKind::Blessing && !prior.blessings.contains(&p.id))
                .map(|p| p.id.clone())
                .collect();
            if open.is_empty() {
                if next.phase != RunPhase::Map {
                    return Err(format!(
                        "walk: a go step onto a bare shrine leaves {:?} instead of the map",
                        next.phase
                    ));
                }
                expected.phase = RunPhase::Map;
            } else {
                let offers = match &next.phase {
                    RunPhase::Shrine { offers } => offers,
                    _ => {
                        return Err(format!(
                            "walk: a go step onto a shrine leaves {:?} instead of its offers",
                            next.phase
                        ));
                    }
                };
                if offers.len() != open.len().min(RUN_SHRINE_OFFERS) {
                    return Err(format!(
                        "walk: a go step onto a shrine offers {} blessings of {} unheld",
                        offers.len(),
                        open.len()
                    ));
                }
                let mut seen: Vec<&str> = Vec::new();
                for id in offers {
                    if !open.iter().any(|o| o == id) || seen.contains(&id.as_str()) {
                        return Err(format!(
                            "walk: a go step onto a shrine offers {id}, no open blessing"
                        ));
                    }
                    seen.push(id);
                }
                expected.phase = next.phase.clone();
            }
            expected.rng_cursor = next.rng_cursor;
            if *next != expected {
                return Err(format!(
                    "walk: a go step onto a shrine changed more than its step (coins {} from {}, deck {} from {})",
                    next.coins,
                    prior.coins,
                    next.deck.len(),
                    prior.deck.len()
                ));
            }
        }
    }
    Ok(())
}

/// A lost fight's whole transition: the run's HP before the fight lands in `damage_taken`, the report's
/// damage dealt, healing, cards drawn and turns add to their lifetime stats, and the phase becomes `Dead`
/// at HP 0. The deck, artifacts, blessings, curses, map position, Coins, Tickets and every other stat stay
/// as they were, the rng cursor too: a loss draws nothing.
fn check_lost_step(prior: &RunState, action: &RunAction, next: &RunState) -> Result<(), String> {
    let RunAction::FightOver {
        won: false,
        damage_dealt,
        healing_done,
        cards_drawn,
        turns,
        ..
    } = action
    else {
        return Err("walk: a lost fight step holds no lost report".into());
    };
    if *damage_dealt < 0 {
        return Err(format!(
            "walk: a fight deals no fewer than 0 damage, not {damage_dealt}"
        ));
    }
    if *healing_done < 0 {
        return Err(format!("walk: a fight heals no fewer than 0, not {healing_done}"));
    }
    if *cards_drawn < 0 {
        return Err(format!(
            "walk: a fight draws no fewer than 0 cards, not {cards_drawn}"
        ));
    }
    if *turns < 0 {
        return Err(format!("walk: a fight lasts no fewer than 0 turns, not {turns}"));
    }
    let (was, now) = (&prior.stats, &next.stats);
    for (name, got, had, delta) in [
        ("damage taken", now.damage_taken, was.damage_taken, prior.hp),
        ("damage dealt", now.damage_dealt, was.damage_dealt, *damage_dealt),
        ("healing done", now.healing_done, was.healing_done, *healing_done),
        ("cards drawn", now.cards_drawn, was.cards_drawn, *cards_drawn),
        ("turns", now.turns, was.turns, *turns),
    ] {
        if got != had + delta {
            return Err(format!(
                "walk: a lost fight counted {got} {name} from {had} on a report of {delta}"
            ));
        }
    }
    if next.deck != prior.deck {
        return Err(format!(
            "walk: a lost fight moved the deck ({} cards from {})",
            next.deck.len(),
            prior.deck.len()
        ));
    }
    if next.coins != prior.coins || next.tickets != prior.tickets {
        return Err(format!(
            "walk: a lost fight moved the wallet (coins {} from {}, tickets {} from {})",
            next.coins, prior.coins, next.tickets, prior.tickets
        ));
    }
    let mut expected = prior.clone();
    expected.stats.damage_taken += prior.hp;
    expected.stats.damage_dealt += damage_dealt;
    expected.stats.healing_done += healing_done;
    expected.stats.cards_drawn += cards_drawn;
    expected.stats.turns += turns;
    expected.hp = 0;
    expected.phase = RunPhase::Dead;
    if *next != expected {
        return Err("walk: a lost fight changed more than the phase, the HP and the report's stats".into());
    }
    Ok(())
}

/// A won fight's deterministic skeleton (R3584000, §15.6-§15.7): the collections and the map position are
/// untouched, the max bonus rises by `RUN_WIN_MAX_HP` with HP refilled to the new max, the win and the
/// report's counters land exactly, and the phase is a `Reward` with four packs. The rolled artifact and
/// the pack contents stay shape-only: the run rng draws them (CLAUDE.md rule 4), so pinning them would
/// flake the walks across seeds.
fn check_won_step(
    prior: &RunState,
    content: &RunContent,
    action: &RunAction,
    next: &RunState,
) -> Result<(), String> {
    if prior.phase != RunPhase::Fight {
        return Err(format!(
            "walk: a won fight starts in {:?}, not a fight",
            prior.phase
        ));
    }
    let RunAction::FightOver {
        won: true,
        hp,
        damage_dealt,
        healing_done,
        cards_drawn,
        turns,
    } = action
    else {
        return Err("walk: a won fight step holds no won report".into());
    };
    let (hp, damage_dealt, healing_done, cards_drawn, turns) =
        (*hp, *damage_dealt, *healing_done, *cards_drawn, *turns);
    if damage_dealt < 0 {
        return Err(format!(
            "walk: a fight deals no fewer than 0 damage, not {damage_dealt}"
        ));
    }
    if healing_done < 0 {
        return Err(format!("walk: a fight heals no fewer than 0, not {healing_done}"));
    }
    if cards_drawn < 0 {
        return Err(format!(
            "walk: a fight draws no fewer than 0 cards, not {cards_drawn}"
        ));
    }
    if turns < 0 {
        return Err(format!("walk: a fight lasts no fewer than 0 turns, not {turns}"));
    }
    let kind = match run_node(prior) {
        Some(node) if node.kind.is_fight() => node.kind,
        _ => return Err("walk: a won fight stands on no fight node".into()),
    };
    if next.deck != prior.deck {
        return Err(format!(
            "walk: a won fight moved the deck ({} cards from {})",
            next.deck.len(),
            prior.deck.len()
        ));
    }
    if next.artifacts != prior.artifacts {
        return Err("walk: a won fight moved the artifacts".into());
    }
    if next.blessings != prior.blessings {
        return Err("walk: a won fight moved the blessings".into());
    }
    if next.curses != prior.curses {
        return Err("walk: a won fight moved the curses".into());
    }
    if next.map != prior.map || next.row != prior.row || next.col != prior.col {
        return Err("walk: a won fight moved the run on the map".into());
    }
    let packs = match &next.phase {
        RunPhase::Reward { packs, .. } => packs.len(),
        _ => {
            return Err(format!(
                "walk: a won fight left {:?} instead of a reward",
                next.phase
            ));
        }
    };
    if packs != RUN_REWARD_PACKS {
        return Err(format!(
            "walk: a won fight dealt {packs} packs instead of {RUN_REWARD_PACKS}"
        ));
    }
    if next.max_hp_bonus != prior.max_hp_bonus + RUN_WIN_MAX_HP {
        return Err(format!(
            "walk: a won fight left max_hp_bonus {} from {}",
            next.max_hp_bonus, prior.max_hp_bonus
        ));
    }
    let max = run_max_hp(next, content);
    if next.hp != max {
        return Err(format!(
            "walk: a won fight left hp {} off the new max {max}",
            next.hp
        ));
    }
    let (was, now) = (&prior.stats, &next.stats);
    if now.fights_won != was.fights_won + 1 {
        return Err(format!(
            "walk: a won fight counted {} wins from {}",
            now.fights_won, was.fights_won
        ));
    }
    for (name, got, had, fight) in [
        ("elites", now.elites_won, was.elites_won, RunNodeKind::Elite),
        ("ghosts", now.ghosts_won, was.ghosts_won, RunNodeKind::Ghost),
        (
            "mini-bosses",
            now.mini_bosses_won,
            was.mini_bosses_won,
            RunNodeKind::MiniBoss,
        ),
        ("bosses", now.bosses_won, was.bosses_won, RunNodeKind::Boss),
    ] {
        let want = had + i32::from(kind == fight);
        if got != want {
            return Err(format!("walk: a won fight counted {got} {name} won from {had}"));
        }
    }
    let damage_taken = (run_max_hp(prior, content) - hp.max(1)).max(0);
    for (name, got, had, delta) in [
        ("damage dealt", now.damage_dealt, was.damage_dealt, damage_dealt),
        ("healing done", now.healing_done, was.healing_done, healing_done),
        ("cards drawn", now.cards_drawn, was.cards_drawn, cards_drawn),
        ("turns", now.turns, was.turns, turns),
        ("damage taken", now.damage_taken, was.damage_taken, damage_taken),
    ] {
        if got != had + delta {
            return Err(format!(
                "walk: a won fight counted {got} {name} from {had} on a report of {delta}"
            ));
        }
    }
    let coins = RUN_COINS.of(kind)
        + passive_total(prior, content, |e| match e {
            RunEffect::CoinsPerFight { n } => Some(n),
            _ => None,
        });
    if next.coins != prior.coins + coins || now.coins_earned != was.coins_earned + coins {
        return Err(format!(
            "walk: a won fight paid {} coins from {} on a {kind:?}",
            next.coins, prior.coins
        ));
    }
    let tickets = RUN_TICKETS.of(kind)
        + passive_total(prior, content, |e| match e {
            RunEffect::TicketsPerFight { n } => Some(n),
            _ => None,
        });
    if next.tickets != prior.tickets + tickets || now.tickets_earned != was.tickets_earned + tickets {
        return Err(format!(
            "walk: a won fight paid {} tickets from {} on a {kind:?}",
            next.tickets, prior.tickets
        ));
    }
    for (name, got, had) in [
        ("healed", now.healed, was.healed),
        ("nodes visited", now.nodes_visited, was.nodes_visited),
        ("coins spent", now.coins_spent, was.coins_spent),
        ("tickets spent", now.tickets_spent, was.tickets_spent),
        ("cards kept", now.cards_kept, was.cards_kept),
        ("cards bought", now.cards_bought, was.cards_bought),
        ("cards removed", now.cards_removed, was.cards_removed),
        (
            "cards made radiant",
            now.cards_made_radiant,
            was.cards_made_radiant,
        ),
        ("cards buffed", now.cards_buffed, was.cards_buffed),
        ("packs skipped", now.packs_skipped, was.packs_skipped),
        ("artifacts taken", now.artifacts_taken, was.artifacts_taken),
        ("artifacts leveled", now.artifacts_leveled, was.artifacts_leveled),
        ("blessings taken", now.blessings_taken, was.blessings_taken),
        ("events seen", now.events_seen, was.events_seen),
        ("chests opened", now.chests_opened, was.chests_opened),
    ] {
        if got != had {
            return Err(format!("walk: a won fight moved {name} to {got} from {had}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RUN_STARTER_SIZE;

    fn started() -> (RunState, RunContent) {
        let content = run_placeholder_content();
        let setup = RunSetup {
            seed: run_daily_seed("2026-11-01", 1),
            starter: content.starter_access[..RUN_STARTER_SIZE].to_vec(),
            artifacts: vec!["temp-greedy".into()],
            curses: Vec::new(),
        };
        let state = run_create(&setup, &RunUnlocks::default(), &content).unwrap();
        (state, content)
    }

    #[test]
    fn invariants_a_curse_twice_fails() {
        let (mut state, content) = started();
        let id = content
            .curses
            .first()
            .expect("the placeholder names curses")
            .id
            .clone();
        state.curses.push(id.clone());
        state.curses.push(id.clone());
        let err = check_run_invariants(&state, &content).unwrap_err();
        assert!(err.contains(&id), "{err}");
    }

    #[test]
    fn invariants_a_negative_score_term_fails() {
        let (mut state, content) = started();
        state.stats.damage_dealt = -1;
        let err = check_run_invariants(&state, &content).unwrap_err();
        assert!(err.contains("damage"), "{err}");
    }

    fn lost_fight() -> RunAction {
        RunAction::FightOver {
            won: false,
            hp: 0,
            damage_dealt: 0,
            healing_done: 0,
            cards_drawn: 0,
            turns: 1,
        }
    }

    #[test]
    fn invariants_a_dead_run_at_any_hp_up_to_its_max_passes() {
        let (mut state, content) = started();
        state.phase = RunPhase::Dead;
        let max = run_max_hp(&state, &content);
        for hp in [0, 1, max] {
            state.hp = hp;
            check_run_invariants(&state, &content).unwrap_or_else(|e| panic!("hp {hp}: {e}"));
        }
    }

    #[test]
    fn invariants_a_dead_run_above_its_max_hp_fails() {
        let (mut state, content) = started();
        state.phase = RunPhase::Dead;
        state.hp = run_max_hp(&state, &content) + 1;
        let err = check_run_invariants(&state, &content).unwrap_err();
        assert!(err.contains("dead"), "{err}");
    }

    /// A lost fight's prior: the started run in `Fight` phase on a node, with a report of nonzero counters.
    fn lost_fight_setup() -> (RunState, RunContent, RunAction) {
        let (mut prior, content) = started();
        prior.row = Some(0);
        prior.col = 0;
        prior.phase = RunPhase::Fight;
        prior.hp = 17;
        let action = RunAction::FightOver {
            won: false,
            hp: 0,
            damage_dealt: 21,
            healing_done: 3,
            cards_drawn: 9,
            turns: 6,
        };
        (prior, content, action)
    }

    #[test]
    fn step_a_lost_fight_at_hp_zero_passes() {
        let (prior, content, action) = lost_fight_setup();
        let next = run_reduce(&prior, &content, &action).unwrap();
        assert_eq!(next.stats.damage_taken, prior.stats.damage_taken + 17);
        check_run_step(&prior, &content, &action, &next).unwrap();
    }

    #[test]
    fn step_a_lost_fight_that_miscounts_a_stat_fails() {
        let (prior, content, action) = lost_fight_setup();
        let reduced = run_reduce(&prior, &content, &action).unwrap();
        type Miss = (&'static str, fn(&mut RunState));
        let misses: [Miss; 5] = [
            ("damage taken", |s| s.stats.damage_taken -= 1),
            ("damage dealt", |s| s.stats.damage_dealt -= 1),
            ("healing done", |s| s.stats.healing_done -= 1),
            ("cards drawn", |s| s.stats.cards_drawn -= 1),
            ("turns", |s| s.stats.turns -= 1),
        ];
        for (name, miss) in misses {
            let mut next = reduced.clone();
            miss(&mut next);
            let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
            assert!(err.contains("lost fight"), "{name}: {err}");
            assert!(err.contains(name), "{name}: {err}");
        }
    }

    #[test]
    fn step_a_lost_fight_that_skips_its_turns_fails() {
        let (prior, content, action) = lost_fight_setup();
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.stats.turns = prior.stats.turns;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("lost fight") && err.contains("turns"), "{err}");
    }

    #[test]
    fn step_a_lost_fight_that_moves_anything_else_fails() {
        let (prior, content, action) = lost_fight_setup();
        let reduced = run_reduce(&prior, &content, &action).unwrap();
        type Move = (&'static str, fn(&mut RunState));
        let moves: [Move; 6] = [
            ("deck", |s| {
                s.deck.pop();
            }),
            ("coins", |s| s.coins += 1),
            ("tickets", |s| s.tickets += 1),
            ("fights_won", |s| s.stats.fights_won += 1),
            ("max_hp_bonus", |s| s.max_hp_bonus += 1),
            ("rng_cursor", |s| s.rng_cursor += 1),
        ];
        for (name, mv) in moves {
            let mut next = reduced.clone();
            mv(&mut next);
            let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
            assert!(err.contains("lost fight"), "{name}: {err}");
        }
    }

    #[test]
    fn step_a_lost_fight_that_leaves_hp_fails() {
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            hp: 3,
            ..prior.clone()
        };
        let err = check_run_step(&prior, &content, &lost_fight(), &next).unwrap_err();
        assert!(err.contains("lost fight"), "{err}");
    }

    #[test]
    fn step_a_lost_fight_with_a_negative_counter_fails() {
        let (prior, content, base) = lost_fight_setup();
        let RunAction::FightOver {
            hp,
            damage_dealt,
            healing_done,
            cards_drawn,
            turns,
            ..
        } = base
        else {
            unreachable!("lost setup holds a lost report");
        };
        for (name, action) in [
            (
                "damage",
                RunAction::FightOver {
                    won: false,
                    hp,
                    damage_dealt: -1,
                    healing_done,
                    cards_drawn,
                    turns,
                },
            ),
            (
                "heals",
                RunAction::FightOver {
                    won: false,
                    hp,
                    damage_dealt,
                    healing_done: -1,
                    cards_drawn,
                    turns,
                },
            ),
            (
                "cards",
                RunAction::FightOver {
                    won: false,
                    hp,
                    damage_dealt,
                    healing_done,
                    cards_drawn: -1,
                    turns,
                },
            ),
            (
                "turns",
                RunAction::FightOver {
                    won: false,
                    hp,
                    damage_dealt,
                    healing_done,
                    cards_drawn,
                    turns: -1,
                },
            ),
        ] {
            let err = run_reduce(&prior, &content, &action).unwrap_err();
            assert!(err.contains("no fewer than 0"), "{name}: {err}");
            assert!(err.contains(name), "{name}: {err}");
            let next = RunState {
                phase: RunPhase::Dead,
                hp: 0,
                ..prior.clone()
            };
            let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
            assert!(err.contains("no fewer than 0"), "{name}: {err}");
            assert!(err.contains(name), "{name}: {err}");
        }
    }

    /// A won fight's prior: standing on a fight node of `kind` in `Fight` phase, the way `tests.rs`
    /// builds one (`fighting_on`).
    fn won_fight_setup(kind: RunNodeKind) -> (RunState, RunContent, RunAction) {
        let (mut prior, content) = started();
        prior.map[0][0].kind = kind;
        prior.row = Some(0);
        prior.col = 0;
        prior.phase = RunPhase::Fight;
        let action = RunAction::FightOver {
            won: true,
            hp: 12,
            damage_dealt: 30,
            healing_done: 2,
            cards_drawn: 12,
            turns: 8,
        };
        (prior, content, action)
    }

    #[test]
    fn step_a_won_fight_with_any_rolled_reward_passes() {
        for kind in [
            RunNodeKind::Fight,
            RunNodeKind::Elite,
            RunNodeKind::Ghost,
            RunNodeKind::MiniBoss,
            RunNodeKind::Boss,
        ] {
            let (prior, content, action) = won_fight_setup(kind);
            let next = run_reduce(&prior, &content, &action).unwrap();
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        }
    }

    #[test]
    fn step_a_won_fight_with_a_negative_counter_fails() {
        for kind in [
            RunNodeKind::Fight,
            RunNodeKind::Elite,
            RunNodeKind::Ghost,
            RunNodeKind::MiniBoss,
            RunNodeKind::Boss,
        ] {
            let (prior, content, base) = won_fight_setup(kind);
            let RunAction::FightOver {
                hp,
                damage_dealt,
                healing_done,
                cards_drawn,
                turns,
                ..
            } = base
            else {
                unreachable!("won setup holds a won report");
            };
            for (name, action) in [
                (
                    "damage",
                    RunAction::FightOver {
                        won: true,
                        hp,
                        damage_dealt: -1,
                        healing_done,
                        cards_drawn,
                        turns,
                    },
                ),
                (
                    "heals",
                    RunAction::FightOver {
                        won: true,
                        hp,
                        damage_dealt,
                        healing_done: -1,
                        cards_drawn,
                        turns,
                    },
                ),
                (
                    "cards",
                    RunAction::FightOver {
                        won: true,
                        hp,
                        damage_dealt,
                        healing_done,
                        cards_drawn: -1,
                        turns,
                    },
                ),
                (
                    "turns",
                    RunAction::FightOver {
                        won: true,
                        hp,
                        damage_dealt,
                        healing_done,
                        cards_drawn,
                        turns: -1,
                    },
                ),
            ] {
                let err = run_reduce(&prior, &content, &action).unwrap_err();
                assert!(err.contains("no fewer than 0"), "{kind:?} {name}: {err}");
                assert!(err.contains(name), "{kind:?} {name}: {err}");
                let err = check_run_step(&prior, &content, &action, &prior).unwrap_err();
                assert!(err.contains("no fewer than 0"), "{kind:?} {name}: {err}");
                assert!(err.contains(name), "{kind:?} {name}: {err}");
            }
            let zero = RunAction::FightOver {
                won: true,
                hp,
                damage_dealt,
                healing_done,
                cards_drawn,
                turns: 0,
            };
            let next = run_reduce(&prior, &content, &zero).unwrap();
            check_run_step(&prior, &content, &zero, &next)
                .unwrap_or_else(|e| panic!("{kind:?} zero turns: {e}"));
        }
    }

    #[test]
    fn step_a_won_fight_short_of_its_new_max_fails() {
        let (prior, content, action) = won_fight_setup(RunNodeKind::Fight);
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.hp -= 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("won fight"), "{err}");
        assert!(err.contains("new max"), "{err}");
    }

    #[test]
    fn step_a_won_fight_that_double_counts_its_win_fails() {
        let (prior, content, action) = won_fight_setup(RunNodeKind::Fight);
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.stats.fights_won += 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("won fight"), "{err}");
        assert!(err.contains("wins"), "{err}");
    }

    #[test]
    fn step_a_won_fight_that_moves_the_deck_fails() {
        let (prior, content, action) = won_fight_setup(RunNodeKind::Fight);
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.deck.pop();
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("won fight"), "{err}");
        assert!(err.contains("deck"), "{err}");
    }

    #[test]
    fn step_an_abandon_that_keeps_everything_but_the_phase_passes() {
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            ..prior.clone()
        };
        check_run_step(&prior, &content, &RunAction::Abandon, &next).unwrap();
    }

    #[test]
    fn step_an_abandon_that_moves_coins_fails() {
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            coins: prior.coins + 1,
            ..prior.clone()
        };
        let err = check_run_step(&prior, &content, &RunAction::Abandon, &next).unwrap_err();
        assert!(err.contains("abandon"), "{err}");
    }

    #[test]
    fn step_an_abandon_that_leaves_the_run_alive_fails() {
        let (prior, content) = started();
        let err = check_run_step(&prior, &content, &RunAction::Abandon, &prior).unwrap_err();
        assert!(err.contains("abandon"), "{err}");
    }

    /// A shop stay: rich and stocked, so every service below is accepted.
    fn shopping() -> (RunState, RunContent) {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Shop {
            stock: roll_shop(&prior, &content, &mut Rng::new("shop", 0)),
        };
        prior.coins = 10_000;
        prior.tickets = 1_000;
        (prior, content)
    }

    fn stock_index(prior: &RunState, card: bool) -> usize {
        match &prior.phase {
            RunPhase::Shop { stock } => stock
                .iter()
                .position(|item| matches!(item.good, RunShopGood::Card { .. }) == card)
                .expect("the stock holds a card and a relic"),
            _ => panic!("no shop to buy from"),
        }
    }

    /// A reward holding an unheld, non-blessing relic, so taking it is accepted.
    fn reward_with_relic() -> (RunState, RunContent, String) {
        let (mut prior, content) = started();
        let id = content
            .passives
            .iter()
            .filter(|p| p.kind != RunPassiveKind::Blessing)
            .map(|p| p.id.clone())
            .find(|id| !prior.artifacts.iter().any(|a| &a.id == id))
            .expect("an unheld relic");
        prior.phase = RunPhase::Reward {
            artifact: Some(id.clone()),
            packs: vec![RunPackKind::Random],
        };
        (prior, content, id)
    }

    #[test]
    fn step_a_shop_buy_at_its_discounted_price_passes() {
        let (prior, content) = shopping();
        let index = stock_index(&prior, true);
        let action = RunAction::Buy { index };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("buy card: {e}"));
    }

    #[test]
    fn step_a_shop_buy_of_a_relic_passes() {
        let (prior, content) = shopping();
        let index = stock_index(&prior, false);
        let action = RunAction::Buy { index };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("buy relic: {e}"));
    }

    #[test]
    fn step_a_buy_that_overcharges_by_one_coin_fails() {
        let (prior, content) = shopping();
        let index = stock_index(&prior, true);
        let action = RunAction::Buy { index };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.coins += 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("buy"), "{err}");
    }

    #[test]
    fn step_a_buy_that_marks_the_wrong_row_sold_fails() {
        let (prior, content) = shopping();
        let index = stock_index(&prior, true);
        let action = RunAction::Buy { index };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        let other = stock_index(&prior, false);
        let RunPhase::Shop { stock } = &mut next.phase else {
            panic!("a buy stays in its shop");
        };
        stock[index].sold = false;
        stock[other].sold = true;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("buy"), "{err}");
    }

    #[test]
    fn step_a_relic_take_passes() {
        let (prior, content, _) = reward_with_relic();
        let action = RunAction::TakeArtifact { take: true };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("take: {e}"));
    }

    #[test]
    fn step_a_relic_left_alone_passes() {
        let (prior, content, _) = reward_with_relic();
        let action = RunAction::TakeArtifact { take: false };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("leave: {e}"));
    }

    #[test]
    fn step_a_take_that_moves_the_deck_fails() {
        let (prior, content, _) = reward_with_relic();
        let action = RunAction::TakeArtifact { take: true };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.deck.push(RunCard {
            id: "traininggrounds-001".into(),
            radiant: false,
            buffs: 0,
        });
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("take"), "{err}");
    }

    #[test]
    fn step_a_shop_removal_at_its_price_passes() {
        let (prior, content) = shopping();
        let action = RunAction::RemoveCard { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("remove: {e}"));
    }

    #[test]
    fn step_a_shop_removal_that_keeps_the_card_fails() {
        let (prior, content) = shopping();
        let action = RunAction::RemoveCard { index: 0 };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.deck = prior.deck.clone();
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("removal"), "{err}");
    }

    #[test]
    fn step_a_campfire_removal_of_two_passes() {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Campfire;
        let action = RunAction::RemoveCards { indices: vec![0, 1] };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("remove two: {e}"));
    }

    #[test]
    fn step_a_campfire_removal_of_the_wrong_count_fails() {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Campfire;
        let action = RunAction::RemoveCards { indices: vec![0, 1] };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.deck.push(prior.deck[0].clone());
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("removal"), "{err}");
    }

    #[test]
    fn step_a_shop_radiant_at_its_price_passes() {
        let (prior, content) = shopping();
        let action = RunAction::MakeRadiant { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("radiant: {e}"));
    }

    #[test]
    fn step_a_campfire_radiant_for_free_passes() {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Campfire;
        let action = RunAction::MakeRadiant { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("free radiant: {e}"));
    }

    #[test]
    fn step_a_radiant_that_skips_the_ticket_fails() {
        let (prior, content) = shopping();
        let action = RunAction::MakeRadiant { index: 0 };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.tickets = prior.tickets;
        next.stats.tickets_spent = prior.stats.tickets_spent;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("radiant"), "{err}");
    }

    #[test]
    fn step_a_buff_at_its_price_passes() {
        let (prior, content) = shopping();
        let action = RunAction::Buff { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("buff: {e}"));
    }

    #[test]
    fn step_a_campfire_buff_for_free_passes() {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Campfire;
        let action = RunAction::Buff { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("free buff: {e}"));
    }

    #[test]
    fn r9069000_step_a_buff_of_an_immutable_card_fails() {
        let (prior, mut content) = shopping();
        let action = RunAction::Buff { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        let id = &prior.deck[0].id;
        let card = content.pool.iter_mut().find(|c| &c.id == id).unwrap();
        card.immutable = true;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("Immutable"), "{err}");
    }

    #[test]
    fn r9179000_step_a_level_up_that_keeps_no_more_fails() {
        let (mut prior, content) = shopping();
        prior.artifacts[0].level = 2;
        let action = RunAction::LevelArtifact { index: 0 };
        let next = step(&prior, &content, &action).unwrap();
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("keeps no more"), "{err}");
    }

    #[test]
    fn step_a_buff_that_buffs_two_cards_fails() {
        let (prior, content) = shopping();
        let action = RunAction::Buff { index: 0 };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.deck[1].buffs += 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("buff"), "{err}");
    }

    #[test]
    fn step_a_level_up_at_its_price_passes() {
        let (prior, content) = shopping();
        let action = RunAction::LevelArtifact { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("level: {e}"));
    }

    #[test]
    fn step_a_level_up_past_the_max_fails() {
        let (prior, content) = shopping();
        let action = RunAction::LevelArtifact { index: 0 };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.artifacts[0].level += 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("level"), "{err}");
    }

    #[test]
    fn step_a_campfire_rest_to_its_new_max_passes() {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Campfire;
        prior.hp = 1;
        let action = RunAction::GainMaxHp;
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("rest: {e}"));
    }

    #[test]
    fn step_a_rest_short_of_the_new_max_fails() {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Campfire;
        prior.hp = 1;
        let action = RunAction::GainMaxHp;
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.hp -= 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("rest"), "{err}");
    }

    #[test]
    fn step_a_go_onto_its_node_passes() {
        let (mut prior, content) = started();
        prior.map[0][0].kind = RunNodeKind::Campfire;
        let action = RunAction::Go { col: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("go: {e}"));
    }

    #[test]
    fn step_a_go_off_the_edge_fails() {
        let (mut first, content) = started();
        first.map[0][0].kind = RunNodeKind::Campfire;
        let mut prior = run_reduce(&first, &content, &RunAction::Go { col: 0 }).unwrap();
        prior.map[0][0].next = vec![0];
        // Back on the map: the phase guard must not stand in for the path arm below.
        prior.phase = RunPhase::Map;
        let action = RunAction::Go { col: 1 };
        let err = check_run_step(&prior, &content, &action, &prior).unwrap_err();
        assert!(err.contains("go"), "{err}");
        assert!(err.contains("path"), "{err}");
    }

    /// A started run whose first node is `kind`, stepped onto it by the reducer.
    fn go_onto(kind: RunNodeKind) -> (RunState, RunContent, RunAction, RunState) {
        let (mut prior, content) = started();
        prior.map[0][0].kind = kind;
        let action = RunAction::Go { col: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    /// The error of a go step that must fail, with the arm's own wording asserted, so a refusal by an
    /// earlier guard cannot stand in for it.
    fn go_fails(prior: &RunState, content: &RunContent, action: &RunAction, next: &RunState, needle: &str) {
        let err = check_run_step(prior, content, action, next).unwrap_err();
        assert!(err.contains("a go step"), "{err}");
        assert!(err.contains(needle), "{err}");
    }

    #[test]
    fn step_a_go_onto_a_fight_passes() {
        for kind in [RunNodeKind::Fight, RunNodeKind::Elite, RunNodeKind::Boss] {
            let (prior, content, action, next) = go_onto(kind);
            assert_eq!(next.phase, RunPhase::Fight);
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("fight go: {e}"));
        }
    }

    #[test]
    fn step_a_go_onto_a_fight_that_moves_the_cursor_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Fight);
        next.rng_cursor += 1;
        go_fails(&prior, &content, &action, &next, "rng cursor");
    }

    #[test]
    fn step_a_go_onto_a_fight_that_changes_the_phase_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Elite);
        next.phase = RunPhase::Map;
        go_fails(&prior, &content, &action, &next, "instead of its fight");
    }

    #[test]
    fn step_a_go_onto_a_fight_that_pays_coins_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Fight);
        next.coins += 1;
        go_fails(&prior, &content, &action, &next, "changed more than its step");
    }

    #[test]
    fn step_a_go_onto_a_shop_passes() {
        let (prior, content, action, next) = go_onto(RunNodeKind::Shop);
        assert!(matches!(next.phase, RunPhase::Shop { .. }));
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("shop go: {e}"));
    }

    /// The shop's stock out of a go step, for a mutation to edit.
    fn shop_stock(next: &mut RunState) -> &mut Vec<RunShopItem> {
        match &mut next.phase {
            RunPhase::Shop { stock } => stock,
            other => panic!("no shop: {other:?}"),
        }
    }

    #[test]
    fn step_a_go_onto_a_shop_that_stocks_a_sold_row_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shop);
        shop_stock(&mut next)[0].sold = true;
        go_fails(&prior, &content, &action, &next, "sold good");
    }

    #[test]
    fn step_a_go_onto_a_shop_that_stocks_a_deck_card_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shop);
        let id = prior.deck[0].id.clone();
        shop_stock(&mut next)[0].good = RunShopGood::Card { id };
        go_fails(&prior, &content, &action, &next, "in the deck already");
    }

    #[test]
    fn step_a_go_onto_a_shop_that_stocks_a_held_relic_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shop);
        let id = prior.artifacts[0].id.clone();
        shop_stock(&mut next)[0].good = RunShopGood::Artifact { id };
        go_fails(&prior, &content, &action, &next, "held already");
    }

    #[test]
    fn step_a_go_onto_a_shop_that_stocks_too_many_goods_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shop);
        let stock = shop_stock(&mut next);
        let spare = stock[0].clone();
        while stock.len() <= RUN_SHOP_CARDS + RUN_SHOP_ARTIFACTS {
            stock.push(spare.clone());
        }
        go_fails(&prior, &content, &action, &next, "goods, over");
    }

    #[test]
    fn step_a_go_onto_a_shop_that_leaves_for_the_map_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shop);
        next.phase = RunPhase::Map;
        go_fails(&prior, &content, &action, &next, "instead of its stock");
    }

    #[test]
    fn step_a_go_onto_a_shop_that_pays_coins_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shop);
        next.coins += 1;
        go_fails(&prior, &content, &action, &next, "changed more than its step");
    }

    #[test]
    fn step_a_go_onto_a_chest_passes() {
        let (prior, content, action, next) = go_onto(RunNodeKind::Chest);
        assert_eq!(next.phase, RunPhase::Map);
        assert_eq!(next.coins, prior.coins + RUN_CHEST_COINS);
        assert_eq!(next.tickets, prior.tickets + RUN_CHEST_TICKETS);
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("chest go: {e}"));
    }

    /// A chest's reducer state with its relic roll replaced by `taken` (an unheld relic, or none), so the
    /// cases below hold whichever way the seed rolls.
    fn chest_with_relic(taken: Option<&str>, counted: i32) -> (RunState, RunContent, RunAction, RunState) {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.artifacts = prior.artifacts.clone();
        if let Some(id) = taken {
            next.artifacts.push(RunArtifact {
                id: id.into(),
                level: 1,
            });
        }
        next.stats.artifacts_taken = prior.stats.artifacts_taken + counted;
        (prior, content, action, next)
    }

    #[test]
    fn step_a_go_onto_a_chest_with_a_relic_passes() {
        let (prior, content, action, next) = chest_with_relic(Some("temp-picky"), 1);
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("chest relic go: {e}"));
    }

    #[test]
    fn step_a_go_onto_a_chest_without_a_relic_passes() {
        let (prior, content, action, next) = chest_with_relic(None, 0);
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("bare chest go: {e}"));
    }

    #[test]
    fn step_a_go_onto_a_chest_that_pays_one_coin_extra_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.coins += 1;
        go_fails(&prior, &content, &action, &next, "chest paid");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_pays_one_ticket_short_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.tickets -= 1;
        go_fails(&prior, &content, &action, &next, "chest paid");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_skips_the_earned_stats_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.stats.coins_earned -= 1;
        go_fails(&prior, &content, &action, &next, "chest paid");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_skips_chests_opened_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.stats.chests_opened = prior.stats.chests_opened;
        go_fails(&prior, &content, &action, &next, "chest paid");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_stays_out_of_the_map_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.phase = RunPhase::Campfire;
        go_fails(&prior, &content, &action, &next, "instead of the map");
    }

    #[test]
    fn step_a_go_onto_a_chest_whose_cursor_did_not_move_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.rng_cursor = prior.rng_cursor;
        go_fails(&prior, &content, &action, &next, "drew nothing");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_takes_a_held_relic_fails() {
        let held = go_onto(RunNodeKind::Chest).0.artifacts[0].id.clone();
        let (prior, content, action, next) = chest_with_relic(Some(&held), 1);
        go_fails(&prior, &content, &action, &next, "relics from");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_takes_a_relic_unleveled_fails() {
        let (prior, content, action, mut next) = chest_with_relic(Some("temp-picky"), 1);
        next.artifacts.last_mut().unwrap().level = 2;
        go_fails(&prior, &content, &action, &next, "relics from");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_does_not_count_its_relic_fails() {
        let (prior, content, action, next) = chest_with_relic(Some("temp-picky"), 0);
        go_fails(&prior, &content, &action, &next, "relics taken");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_counts_a_relic_it_lacks_fails() {
        let (prior, content, action, next) = chest_with_relic(None, 1);
        go_fails(&prior, &content, &action, &next, "relics taken");
    }

    #[test]
    fn step_a_go_onto_a_chest_that_changes_the_deck_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Chest);
        next.deck.pop();
        go_fails(&prior, &content, &action, &next, "changed more than its step");
    }

    #[test]
    fn step_a_go_onto_a_shrine_passes() {
        let (prior, content, action, next) = go_onto(RunNodeKind::Shrine);
        assert!(matches!(next.phase, RunPhase::Shrine { .. }));
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("shrine go: {e}"));
    }

    /// The shrine's offers out of a go step, for a mutation to edit.
    fn shrine_offers(next: &mut RunState) -> &mut Vec<String> {
        match &mut next.phase {
            RunPhase::Shrine { offers } => offers,
            other => panic!("no shrine: {other:?}"),
        }
    }

    #[test]
    fn step_a_go_onto_a_shrine_offering_one_blessing_too_few_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shrine);
        shrine_offers(&mut next).pop();
        go_fails(&prior, &content, &action, &next, "blessings of");
    }

    #[test]
    fn step_a_go_onto_a_shrine_with_a_duplicate_offer_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shrine);
        let offers = shrine_offers(&mut next);
        offers[1] = offers[0].clone();
        go_fails(&prior, &content, &action, &next, "no open blessing");
    }

    #[test]
    fn step_a_go_onto_a_shrine_offering_a_held_blessing_fails() {
        let (mut prior, content) = started();
        prior.map[0][0].kind = RunNodeKind::Shrine;
        prior.blessings = vec!["temp-blessing-greed".into()];
        let action = RunAction::Go { col: 0 };
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("shrine go: {e}"));
        shrine_offers(&mut next)[0] = "temp-blessing-greed".into();
        go_fails(&prior, &content, &action, &next, "no open blessing");
    }

    #[test]
    fn step_a_go_onto_a_shrine_offering_a_non_blessing_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shrine);
        shrine_offers(&mut next)[0] = "temp-picky".into();
        go_fails(&prior, &content, &action, &next, "no open blessing");
    }

    #[test]
    fn step_a_go_onto_a_shrine_that_moves_a_coin_fails() {
        let (prior, content, action, mut next) = go_onto(RunNodeKind::Shrine);
        next.coins += 1;
        go_fails(&prior, &content, &action, &next, "changed more than its step");
    }

    /// A shrine with every blessing held already: nothing to offer.
    fn bare_shrine() -> (RunState, RunContent, RunAction, RunState) {
        let (mut prior, content) = started();
        prior.map[0][0].kind = RunNodeKind::Shrine;
        prior.blessings = content
            .passives
            .iter()
            .filter(|p| p.kind == RunPassiveKind::Blessing)
            .map(|p| p.id.clone())
            .collect();
        let action = RunAction::Go { col: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    #[test]
    fn step_a_go_onto_a_bare_shrine_passes_onto_the_map() {
        let (prior, content, action, next) = bare_shrine();
        assert_eq!(next.phase, RunPhase::Map);
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("bare shrine go: {e}"));
    }

    #[test]
    fn step_a_go_onto_a_bare_shrine_that_stays_in_a_shrine_phase_fails() {
        let (prior, content, action, mut next) = bare_shrine();
        next.phase = RunPhase::Shrine { offers: Vec::new() };
        go_fails(&prior, &content, &action, &next, "bare shrine leaves");
    }

    fn eventful() -> (RunState, RunContent, RunAction, RunState) {
        let (mut prior, content) = started();
        prior.map[0][0].kind = RunNodeKind::Event;
        prior.map[0][0].event = Some(content.events[0].id.clone());
        let action = RunAction::Go { col: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    #[test]
    fn step_a_go_onto_an_event_passes() {
        let (prior, content, action, next) = eventful();
        assert_eq!(next.stats.events_seen, prior.stats.events_seen + 1);
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("event go: {e}"));
    }

    #[test]
    fn step_a_go_onto_an_event_that_skips_events_seen_fails() {
        let (prior, content, action, mut next) = eventful();
        next.stats.events_seen = prior.stats.events_seen;
        go_fails(&prior, &content, &action, &next, "events seen");
    }

    #[test]
    fn step_a_go_onto_an_event_that_moves_the_cursor_fails() {
        let (prior, content, action, mut next) = eventful();
        next.rng_cursor += 1;
        go_fails(&prior, &content, &action, &next, "rng cursor");
    }

    #[test]
    fn step_a_go_onto_an_event_that_opens_another_fails() {
        let (prior, content, action, mut next) = eventful();
        next.phase = RunPhase::Event {
            id: "no-such-event".into(),
        };
        go_fails(&prior, &content, &action, &next, "instead of its event");
    }

    #[test]
    fn step_a_leave_for_the_map_passes() {
        let (prior, content) = shopping();
        let action = RunAction::Leave;
        let next = run_reduce(&prior, &content, &action).unwrap();
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("leave: {e}"));
    }

    #[test]
    fn step_a_leave_that_moves_coins_fails() {
        let (prior, content) = shopping();
        let action = RunAction::Leave;
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.coins += 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("leav"), "{err}");
    }

    /// A reward with its relic settled, on a fight node, so the Boss pack has an enemy deck to deal from.
    fn rewarding() -> (RunState, RunContent) {
        let (mut prior, content) = started();
        prior.row = Some(0);
        prior.col = 0;
        prior.phase = RunPhase::Reward {
            artifact: None,
            packs: vec![RunPackKind::Boss, RunPackKind::Random],
        };
        (prior, content)
    }

    fn open_pack_step(index: usize) -> (RunState, RunContent, RunAction, RunState) {
        let (prior, content) = rewarding();
        let action = RunAction::OpenPack { index };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    fn step_fails(prior: &RunState, content: &RunContent, action: &RunAction, next: &RunState, needle: &str) {
        let err = check_run_step(prior, content, action, next).unwrap_err();
        assert!(err.contains(needle), "{err}");
    }

    #[test]
    fn step_an_open_pack_passes() {
        for index in [0, 1] {
            let (prior, content, action, next) = open_pack_step(index);
            assert!(matches!(next.phase, RunPhase::Pack { .. }));
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("pack {index}: {e}"));
        }
    }

    #[test]
    fn step_an_open_pack_that_moves_coins_fails() {
        let (prior, content, action, mut next) = open_pack_step(1);
        next.coins += 1;
        step_fails(&prior, &content, &action, &next, "changed more than the pack");
    }

    #[test]
    fn step_an_open_pack_with_a_wrong_keep_count_fails() {
        let (prior, content, action, mut next) = open_pack_step(1);
        if let RunPhase::Pack { keep, .. } = &mut next.phase {
            *keep += 1;
        }
        step_fails(&prior, &content, &action, &next, "keeps");
    }

    #[test]
    fn step_an_open_pack_offering_a_deck_card_fails() {
        let (prior, content, action, mut next) = open_pack_step(1);
        let held = prior.deck[0].id.clone();
        if let RunPhase::Pack { cards, .. } = &mut next.phase {
            cards[0] = held;
        }
        step_fails(&prior, &content, &action, &next, "in the deck already");
    }

    #[test]
    fn step_an_open_pack_dealing_a_card_twice_fails() {
        let (prior, content, action, mut next) = open_pack_step(1);
        if let RunPhase::Pack { cards, .. } = &mut next.phase {
            cards[1] = cards[0].clone();
        }
        step_fails(&prior, &content, &action, &next, "twice");
    }

    #[test]
    fn step_an_open_pack_past_its_size_fails() {
        let (prior, content, action, mut next) = open_pack_step(1);
        if let RunPhase::Pack { cards, .. } = &mut next.phase {
            cards.extend((0..RUN_PACK_SIZE).map(|i| format!("no-such-card-{i}")));
        }
        step_fails(&prior, &content, &action, &next, "past its size");
    }

    #[test]
    fn step_an_open_pack_that_stays_in_the_reward_fails() {
        let (prior, content, action, mut next) = open_pack_step(1);
        next.phase = prior.phase.clone();
        step_fails(&prior, &content, &action, &next, "instead of the pack");
    }

    /// A pack opened on a node of `kind`, with `artifacts` held, ready to keep from.
    fn packed(kind: RunNodeKind, artifacts: &[&str]) -> (RunState, RunContent) {
        let (mut prior, content) = rewarding();
        prior.map[0][0].kind = kind;
        prior.artifacts = artifacts
            .iter()
            .map(|id| RunArtifact {
                id: (*id).into(),
                level: 1,
            })
            .collect();
        let opened = run_reduce(&prior, &content, &RunAction::OpenPack { index: 1 }).unwrap();
        (opened, content)
    }

    fn keep_step(
        kind: RunNodeKind,
        artifacts: &[&str],
        skip: bool,
    ) -> (RunState, RunContent, RunAction, RunState) {
        let (prior, content) = packed(kind, artifacts);
        let cards = match &prior.phase {
            RunPhase::Pack { cards, keep } if !skip => cards[..*keep].to_vec(),
            RunPhase::Pack { .. } => Vec::new(),
            other => panic!("no pack: {other:?}"),
        };
        let action = RunAction::Keep { cards };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    #[test]
    fn step_a_keep_passes() {
        for kind in [RunNodeKind::Fight, RunNodeKind::MiniBoss, RunNodeKind::Boss] {
            let (prior, content, action, next) = keep_step(kind, &["temp-greedy"], false);
            assert!(next.deck.len() > prior.deck.len(), "a keep gains cards");
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        }
    }

    #[test]
    fn step_a_skipped_keep_passes() {
        let (prior, content, action, next) = keep_step(RunNodeKind::Fight, &["temp-picky"], true);
        assert_eq!(next.stats.packs_skipped, 1);
        assert_eq!(next.coins, prior.coins + 25);
        check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("skip: {e}"));
    }

    #[test]
    fn step_a_keep_that_adds_an_extra_card_fails() {
        let (prior, content, action, mut next) = keep_step(RunNodeKind::Fight, &["temp-greedy"], false);
        next.deck.push(RunCard {
            id: "no-such-card".into(),
            radiant: false,
            buffs: 0,
        });
        step_fails(&prior, &content, &action, &next, "changed more than its cards");
    }

    #[test]
    fn step_a_keep_that_skips_the_cards_kept_count_fails() {
        let (prior, content, action, mut next) = keep_step(RunNodeKind::Fight, &["temp-greedy"], false);
        next.stats.cards_kept -= 1;
        step_fails(&prior, &content, &action, &next, "changed more than its cards");
    }

    #[test]
    fn step_a_keep_that_makes_a_card_radiant_fails() {
        let (prior, content, action, mut next) = keep_step(RunNodeKind::Fight, &["temp-greedy"], false);
        let last = next.deck.len() - 1;
        next.deck[last].radiant = true;
        step_fails(&prior, &content, &action, &next, "changed more than its cards");
    }

    #[test]
    fn step_a_skipped_keep_that_pays_no_coins_fails() {
        let (prior, content, action, mut next) = keep_step(RunNodeKind::Fight, &["temp-picky"], true);
        next.coins = prior.coins;
        step_fails(&prior, &content, &action, &next, "changed more than its cards");
    }

    #[test]
    fn step_a_keep_that_lands_in_the_wrong_phase_fails() {
        let (prior, content, action, mut next) = keep_step(RunNodeKind::MiniBoss, &["temp-greedy"], false);
        assert_eq!(next.phase, RunPhase::ExtractCard);
        next.phase = RunPhase::Map;
        step_fails(&prior, &content, &action, &next, "changed more than its cards");
    }

    #[test]
    fn step_a_keep_of_a_card_outside_the_pack_fails() {
        let (prior, content, _, next) = keep_step(RunNodeKind::Fight, &["temp-greedy"], false);
        let keep = match &prior.phase {
            RunPhase::Pack { keep, .. } => *keep,
            other => panic!("no pack: {other:?}"),
        };
        let action = RunAction::Keep {
            cards: (0..keep).map(|i| format!("no-such-card-{i}")).collect(),
        };
        step_fails(&prior, &content, &action, &next, "not a distinct card");
    }

    fn extract_step(kind: RunNodeKind, index: Option<usize>) -> (RunState, RunContent, RunAction, RunState) {
        let (mut prior, content) = started();
        prior.artifacts.push(RunArtifact {
            id: "temp-big-heart".into(),
            level: 1,
        });
        prior.hp = run_max_hp(&prior, &content);
        prior.phase = match kind {
            RunNodeKind::Boss => RunPhase::ExtractArtifact,
            _ => RunPhase::ExtractCard,
        };
        let action = RunAction::Extract { index };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    #[test]
    fn step_an_extract_card_passes() {
        for index in [Some(0), None] {
            let (prior, content, action, next) = extract_step(RunNodeKind::MiniBoss, index);
            assert_eq!(next.phase, RunPhase::Map);
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{index:?}: {e}"));
        }
    }

    #[test]
    fn step_an_extract_artifact_passes() {
        for index in [Some(1), Some(0), None] {
            let (prior, content, action, next) = extract_step(RunNodeKind::Boss, index);
            assert_eq!(next.phase, RunPhase::Won);
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{index:?}: {e}"));
        }
    }

    #[test]
    fn step_an_extract_artifact_that_lowers_the_max_passes_with_its_hp() {
        let (prior, content, action, next) = extract_step(RunNodeKind::Boss, Some(1));
        assert!(next.hp < prior.hp, "losing temp-big-heart lowers the max HP");
        check_run_step(&prior, &content, &action, &next).unwrap();
    }

    #[test]
    fn step_an_extract_that_keeps_the_card_in_the_deck_fails() {
        let (prior, content, action, mut next) = extract_step(RunNodeKind::MiniBoss, Some(0));
        next.deck = prior.deck.clone();
        step_fails(
            &prior,
            &content,
            &action,
            &next,
            "changed more than its card or relic",
        );
    }

    #[test]
    fn step_an_extract_that_forgets_the_extracted_list_fails() {
        let (prior, content, action, mut next) = extract_step(RunNodeKind::MiniBoss, Some(0));
        next.extracted_cards.clear();
        step_fails(
            &prior,
            &content,
            &action,
            &next,
            "changed more than its card or relic",
        );
    }

    #[test]
    fn step_an_extract_that_counts_a_removal_fails() {
        let (prior, content, action, mut next) = extract_step(RunNodeKind::MiniBoss, Some(0));
        next.stats.cards_removed += 1;
        step_fails(
            &prior,
            &content,
            &action,
            &next,
            "changed more than its card or relic",
        );
    }

    #[test]
    fn step_an_extract_artifact_that_does_not_end_the_run_fails() {
        let (prior, content, action, mut next) = extract_step(RunNodeKind::Boss, Some(0));
        next.phase = RunPhase::Map;
        step_fails(
            &prior,
            &content,
            &action,
            &next,
            "changed more than its card or relic",
        );
    }

    #[test]
    fn step_an_extract_artifact_that_keeps_its_hp_fails() {
        let (prior, content, action, mut next) = extract_step(RunNodeKind::Boss, Some(1));
        next.hp = prior.hp;
        step_fails(
            &prior,
            &content,
            &action,
            &next,
            "changed more than its card or relic",
        );
    }

    #[test]
    fn step_a_declined_extract_that_moves_a_coin_fails() {
        let (prior, content, action, mut next) = extract_step(RunNodeKind::Boss, None);
        next.coins += 1;
        step_fails(
            &prior,
            &content,
            &action,
            &next,
            "changed more than its card or relic",
        );
    }

    /// An event of `option`, standing in the placeholder content as the only event, answered by option 0.
    fn choice_step(option: RunEventOption) -> (RunState, RunContent, RunAction, RunState) {
        let (mut prior, mut content) = started();
        content.events[0].options = vec![option];
        prior.phase = RunPhase::Event {
            id: content.events[0].id.clone(),
        };
        prior.coins = 100;
        prior.tickets = 10;
        let action = RunAction::Choose { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    fn option(coins: i32, tickets: i32, max_hp: i32, card: bool, artifact: bool) -> RunEventOption {
        RunEventOption {
            text: "an option".into(),
            max_hp,
            coins,
            tickets,
            card,
            artifact,
        }
    }

    #[test]
    fn step_a_choice_passes() {
        for (name, opt) in [
            ("walk away", option(0, 0, 0, false, false)),
            ("coins", option(-30, 3, 0, false, false)),
            ("gain coins", option(50, 0, 0, false, false)),
            ("lose max hp", option(0, 0, -5, false, false)),
            ("gain max hp", option(0, 0, 5, false, false)),
            ("a card", option(-30, 0, 0, true, false)),
            ("a relic", option(0, 0, -8, false, true)),
            ("a card and a relic", option(0, 0, 0, true, true)),
        ] {
            let (prior, content, action, next) = choice_step(opt);
            assert_eq!(next.phase, RunPhase::Map, "{name}");
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn step_a_choice_that_gains_a_relic_with_a_max_hp_rise_passes() {
        let (mut prior, mut content) = started();
        let heart = content
            .passives
            .iter()
            .find(|p| p.id == "temp-big-heart")
            .unwrap()
            .clone();
        content
            .passives
            .retain(|p| !matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic));
        content.passives.push(heart);
        content.events[0].options = vec![option(0, 0, -3, false, true)];
        prior.artifacts.clear();
        prior.phase = RunPhase::Event {
            id: content.events[0].id.clone(),
        };
        let action = RunAction::Choose { index: 0 };
        let next = run_reduce(&prior, &content, &action).unwrap();
        assert_eq!(next.artifacts.len(), 1);
        check_run_step(&prior, &content, &action, &next).unwrap();
    }

    #[test]
    fn step_a_choice_that_moves_one_extra_coin_fails() {
        let (prior, content, action, mut next) = choice_step(option(-30, 0, 0, false, false));
        next.coins += 1;
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    #[test]
    fn step_a_choice_that_skips_the_earned_stat_fails() {
        let (prior, content, action, mut next) = choice_step(option(50, 0, 0, false, false));
        next.stats.coins_earned -= 50;
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    #[test]
    fn step_a_choice_that_misses_the_max_hp_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, -5, false, false));
        next.max_hp_bonus = prior.max_hp_bonus;
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    #[test]
    fn step_a_choice_that_skips_the_damage_taken_stat_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, -5, false, false));
        assert!(next.stats.damage_taken > prior.stats.damage_taken || next.hp == prior.hp);
        next.stats.damage_taken = prior.stats.damage_taken + 99;
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    #[test]
    fn step_a_choice_that_gains_an_unasked_card_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, 0, false, false));
        let open = open_pool(&content).find(|c| !in_deck(&prior, &c.id)).unwrap();
        next.deck.push(RunCard {
            id: open.id.clone(),
            radiant: false,
            buffs: 0,
        });
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    #[test]
    fn step_a_card_choice_that_gains_no_card_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, 0, true, false));
        next.deck.pop();
        step_fails(&prior, &content, &action, &next, "a card choice left");
    }

    #[test]
    fn step_a_card_choice_that_deals_a_held_card_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, 0, true, false));
        let last = next.deck.len() - 1;
        next.deck[last].id = prior.deck[0].id.clone();
        step_fails(&prior, &content, &action, &next, "a card choice dealt");
    }

    #[test]
    fn step_a_relic_choice_that_levels_its_relic_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, 0, false, true));
        let last = next.artifacts.len() - 1;
        next.artifacts[last].level = 2;
        step_fails(&prior, &content, &action, &next, "a relic choice left");
    }

    #[test]
    fn step_a_choice_that_stays_in_the_event_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, 0, false, false));
        next.phase = prior.phase.clone();
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    #[test]
    fn step_a_choice_that_moves_the_cursor_when_nothing_is_drawn_fails() {
        let (prior, content, action, mut next) = choice_step(option(0, 0, 0, false, false));
        next.rng_cursor += 1;
        step_fails(&prior, &content, &action, &next, "changed more than its option");
    }

    fn bless_step(index: Option<usize>) -> (RunState, RunContent, RunAction, RunState) {
        let (mut prior, content) = started();
        prior.phase = RunPhase::Shrine {
            offers: vec!["temp-blessing-vitality".into(), "temp-blessing-greed".into()],
        };
        let action = RunAction::Bless { index };
        let next = run_reduce(&prior, &content, &action).unwrap();
        (prior, content, action, next)
    }

    #[test]
    fn step_a_blessing_passes() {
        for index in [Some(0), Some(1), None] {
            let (prior, content, action, next) = bless_step(index);
            assert_eq!(next.phase, RunPhase::Map);
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{index:?}: {e}"));
        }
    }

    #[test]
    fn step_a_blessing_that_raises_the_max_passes_with_its_hp() {
        let (prior, content, action, next) = bless_step(Some(0));
        assert!(next.hp > prior.hp || next.hp == run_max_hp(&next, &content));
        check_run_step(&prior, &content, &action, &next).unwrap();
    }

    #[test]
    fn step_a_blessing_that_adds_a_curse_fails() {
        let (prior, content, action, mut next) = bless_step(Some(1));
        next.curses.push("temp-curse-1".into());
        step_fails(&prior, &content, &action, &next, "changed more than its offer");
    }

    #[test]
    fn step_a_blessing_that_skips_its_stat_fails() {
        let (prior, content, action, mut next) = bless_step(Some(1));
        next.stats.blessings_taken -= 1;
        step_fails(&prior, &content, &action, &next, "changed more than its offer");
    }

    #[test]
    fn step_a_blessing_that_takes_the_wrong_offer_fails() {
        let (prior, content, action, mut next) = bless_step(Some(1));
        let last = next.blessings.len() - 1;
        next.blessings[last] = "temp-blessing-insight".into();
        step_fails(&prior, &content, &action, &next, "changed more than its offer");
    }

    #[test]
    fn step_a_declined_blessing_that_adds_one_fails() {
        let (prior, content, action, mut next) = bless_step(None);
        next.blessings.push("temp-blessing-greed".into());
        step_fails(&prior, &content, &action, &next, "changed more than its offer");
    }

    #[test]
    fn step_a_blessing_that_stays_in_the_shrine_fails() {
        let (prior, content, action, mut next) = bless_step(Some(0));
        next.phase = prior.phase.clone();
        step_fails(&prior, &content, &action, &next, "changed more than its offer");
    }

    #[test]
    fn step_an_answer_in_the_wrong_phase_fails() {
        let (prior, content) = started();
        for action in [
            RunAction::OpenPack { index: 0 },
            RunAction::Keep { cards: Vec::new() },
            RunAction::Extract { index: None },
            RunAction::Choose { index: 0 },
            RunAction::Bless { index: None },
        ] {
            let err = check_run_step(&prior, &content, &action, &prior).unwrap_err();
            assert!(err.contains("starts in"), "{action:?}: {err}");
        }
    }
}
