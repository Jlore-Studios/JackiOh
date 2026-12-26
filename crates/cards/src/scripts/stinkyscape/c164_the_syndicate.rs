//! S #164 The Syndicate (SPEC §8.10 row 164; R1838000, R1838001, R1864002, R1864003, R129, R97, R987, R1040,
//! R1194000, R4821001, R767000, R9131014). Tradable is catalog data read in hand (R1838000); the aura is `tradable_hand_aura`
//! (R1864002). The `traded` trigger (R1864003) gets the card the Trade put in the deck and rolls once out of
//! `PERCENT`: below `exileChance` exile, below the sum make it Radiant in place, else nothing (50/50 since
//! #9131, so one or the other). Its net Lucky (Radiant prints 2) and its controller's Luck keep the best of
//! the rolls, Radiant over nothing over exile (R9131014, R987); `script_before_9131` rolls once. A card no longer in the deck rolls nothing (R129); the draw stands. A Radiant card in
//! a deck stays hidden (R97, R1838001).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-164";

const ROLL: &str = "syndicateRoll";

/// What the roll does, worst to best for the player who Traded (R9131014).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Exile,
    Nothing,
    Radiant,
}

impl Outcome {
    /// R8856000: what Extended stats calls it.
    fn words(self) -> &'static str {
        match self {
            Outcome::Exile => "Exiled",
            Outcome::Nothing => "Unchanged",
            Outcome::Radiant => "Made Radiant",
        }
    }
}

/// R1864003: one roll on the card the Trade put into the deck, none if it left (R129).
fn roll(ctx: &mut EffectContext<'_>, lucky: bool) -> Vec<Effect> {
    let Some(traded) = traded_card_of(ctx) else {
        return vec![];
    };
    let controller = ctx.controller;
    let in_deck = find_instance(ctx.state, &traded)
        .is_some_and(|card| matches!(card.zone, Zone::Library { player } if player == controller));
    if !in_deck {
        return vec![];
    }
    let exile_chance = param(&*ctx, "exileChance");
    let radiant_chance = param(&*ctx, "radiantChance");
    let luck = if lucky {
        ctx.live_self().map_or(0, |me| lucky_on(ctx.state, me)) + luck_of(ctx.state, controller)
    } else {
        0
    };
    // Worst to best, so the better of two rolls is the greater.
    let outcome = ctx.rng.lucky(
        luck,
        |rng| {
            let roll = rng.int(PERCENT);
            if roll < exile_chance {
                Outcome::Exile
            } else if roll < exile_chance + radiant_chance {
                Outcome::Radiant
            } else {
                Outcome::Nothing
            }
        },
        Ord::max,
    );
    let left = (PERCENT - exile_chance - radiant_chance).max(0);
    let odds = [
        (Outcome::Exile, exile_chance),
        (Outcome::Nothing, left),
        (Outcome::Radiant, radiant_chance),
    ];
    let odds = odds.map(|(at, percent)| (at.words().to_string(), at.words().to_string(), f64::from(percent)));
    let effects = match outcome {
        Outcome::Exile => vec![exile(json_as(json!({ "target": { "of": "instance", "instanceId": traded } })))],
        Outcome::Radiant => vec![set_radiant(json_as(json!({ "instanceId": traded })))],
        Outcome::Nothing => vec![],
    };
    report_then(ChanceRoll::new(outcome.words(), luck, odds.to_vec()), effects)
}

fn syndicate(lucky: bool) -> Script {
    Script {
        aura: Some(tradable_hand_aura()),
        triggers: vec![
            TriggerDef::new(ROLL, &[GameEventType::Traded], move |ctx, _event| roll(ctx, lucky))
                .with_when(|ctx, event| matches!(event, GameEvent::Traded { player } if *player == ctx.controller)),
        ],
        ..Script::default()
    }
}

fn faces(lucky: bool) -> CardScripts {
    let base = syndicate(lucky);
    // Same script: the faces differ only in declared numbers `param()` reads.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    faces(true)
}

/// R767000: before #9131 no luck touched the roll.
pub fn script_before_9131() -> CardScripts {
    faces(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const PRESTIGE: &str = "meditative-053"; // Prestige: Prints Tradable
    const TRADE_UNION: &str = "stinkyscape-165"; // The Trade Union: The same aura, and no roll.
    const RUSH: &str = "core-t-rush"; // Rush Token: a Unit-token card.

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Outcome {
        Exiled,
        Radiant,
        Left,
        DrawnBack,
    }

    fn with(seed: &str, field_spell: &str, radiant: bool, beside: &[&str]) -> Scenario {
        let mut field = vec![json!({ "def": field_spell, "lane": 1, "radiant": radiant })];
        field.extend(beside.iter().map(|def| json!({ "def": def })));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [FILLER, FILLER], "field": field, "library": filler(4) },
            "p2": { "hand": [PRESTIGE, FILLER], "library": filler(4) },
        }))
    }

    fn syndicate(seed: &str, radiant: bool) -> Scenario {
        with(seed, ID, radiant, &[])
    }

    fn stockpile(s: &Scenario) -> String {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == FILLER)
            .map(|card| card.id)
            .expect("a Stockpile in p1's hand")
    }

    fn outcome(s: &Scenario, id: &str) -> Outcome {
        let card = s.card(id);
        match card.zone {
            Zone::Exile { .. } => Outcome::Exiled,
            Zone::Hand { .. } => Outcome::DrawnBack,
            Zone::Library { .. } if card.radiant => Outcome::Radiant,
            Zone::Library { .. } => Outcome::Left,
            ref other => panic!("a traded card in {other:?}"),
        }
    }

    fn traded(s: &mut Scenario) -> (String, Outcome) {
        let id = stockpile(s);
        s.trade(&id);
        let became = outcome(s, &id);
        (id, became)
    }

    fn outcome_on(seed: &str, radiant: bool) -> Outcome {
        traded(&mut syndicate(seed, radiant)).1
    }

    #[test]
    fn r1864002_cards_in_your_hand_have_tradable_and_only_yours() {
        for radiant in [false, true] {
            let mut s = syndicate("syndicate-lent", radiant);
            let mine = stockpile(&s);
            assert!(is_tradable(s.state(), s.card(&mine)), "radiant {radiant}: lent by the aura");
            let theirs = s
                .hand(P2)
                .into_iter()
                .find(|card| card.def_id == FILLER)
                .expect("p2's Stockpile");
            assert!(!is_tradable(s.state(), &theirs), "radiant {radiant}: not the opponent's hand");
            s.trade(&mine);
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(trades_left(s.state(), P1), 0, "one Trade a turn");
        }
    }

    /// R4821001: the aura lends a Unit-token card Tradable, but R11 ends it on the way into the deck, so no
    /// Trade, and an empty deck's draw never fatigues.
    #[test]
    fn r4821001_a_unit_token_card_lent_tradable_has_no_trade_and_an_empty_deck_fatigues_nobody() {
        let mut s = scenario(json!({
            "p1": { "hand": [RUSH, FILLER], "field": [{ "def": ID, "lane": 1 }], "library": [] },
            "p2": { "hand": [FILLER], "library": filler(2) },
        }));
        let token = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == RUSH)
            .map(|card| card.id)
            .expect("a Rush Token card in p1's hand");
        assert!(is_tradable(s.state(), s.card(&token)), "lent by the aura");
        assert!(
            !legal_actions(s.state(), P1)
                .iter()
                .any(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == token)),
            "no Trade of the token is offered"
        );
        let fatigue = s.state().players.p1.fatigue_count;
        let health = s.state().players.p1.hero.health;
        s.expect_refused_with(|s| s.trade(&token), "is a Unit token");
        assert_eq!(
            (s.state().players.p1.fatigue_count, s.state().players.p1.hero.health),
            (fatigue, health),
            "a Trade fatigued its player"
        );
        s.expect_in_zone(&token, "hand");
    }

    /// A base Syndicate whose two chances are `chance` percent.
    fn syndicate_at(seed: &str, chance: i32) -> Scenario {
        let mut s = syndicate(seed, false);
        let id = s.backrow(P1, 1).expect("The Syndicate").id;
        for key in ["exileChance", "radiantChance"] {
            set_param(s.card_mut(&id), key, chance);
        }
        s
    }

    #[test]
    fn r1864003_one_roll_exiles_makes_radiant_or_leaves_the_card() {
        for wanted in [Outcome::Exiled, Outcome::Radiant, Outcome::Left] {
            let seed = seed_where(&format!("syndicate-{wanted:?}"), |seed| {
                traded(&mut syndicate_at(seed, 30)).1 == wanted
            });
            let mut s = syndicate_at(&seed, 30);
            let hand = s.hand(P1).len();
            let (id, became) = traded(&mut s);
            assert_eq!(became, wanted);
            assert_eq!(s.hand(P1).len(), hand, "{wanted:?}: the draw stands");
            let p2_events = js(&s.view(P2).events).to_string();
            match wanted {
                Outcome::Exiled => assert!(s
                    .last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Exiled { instance_id, .. } if *instance_id == id))),
                // Radiant in a deck stays hidden (R97, R1838001).
                Outcome::Radiant => {
                    assert!(s
                        .last_events()
                        .iter()
                        .any(|event| event.event_type() == GameEventType::RadiantSet));
                    assert!(!p2_events.contains(&format!("\"{id}\"")), "{p2_events}");
                }
                Outcome::Left | Outcome::DrawnBack => {
                    assert!(!p2_events.contains(&format!("\"{id}\"")), "{p2_events}");
                }
            }
        }
    }

    fn radiant_share(radiant: bool) -> f64 {
        let mut made = 0_u32;
        let mut rolled = 0_u32;
        for i in 0..200 {
            match outcome_on(&format!("syndicate-odds-{i}"), radiant) {
                Outcome::Radiant => made += 1,
                Outcome::Exiled => {}
                Outcome::Left => panic!("seed {i}: 50% and 50% leave nothing over"),
                Outcome::DrawnBack => continue,
            }
            rolled += 1;
        }
        f64::from(made) / f64::from(rolled)
    }

    #[test]
    fn r9131014_r1864003_half_are_exiled_and_half_made_radiant_and_lucky_2_keeps_the_better() {
        let base = radiant_share(false);
        assert!((0.38..=0.62).contains(&base), "{base}");
        // Three rolls, Radiant kept: 1 - 0.5^3.
        let lucky = radiant_share(true);
        assert!((0.79..=0.96).contains(&lucky), "{lucky}");
    }

    #[test]
    fn r767000_the_kept_script_rolls_once_whatever_its_lucky() {
        crate::under_kept(ID, script_before_9131(), || {
            let share = radiant_share(true);
            assert!((0.38..=0.62).contains(&share), "{share}");
        });
    }

    #[test]
    fn r1864003_the_radiant_face_never_leaves_a_card_in_the_deck_as_it_was() {
        let mut seen: Vec<Outcome> = Vec::new();
        for i in 0..40 {
            let became = outcome_on(&format!("syndicate-radiant-{i}"), true);
            assert_ne!(became, Outcome::Left, "seed {i}: exiled, else Radiant");
            if !seen.contains(&became) {
                seen.push(became);
            }
        }
        assert!(seen.contains(&Outcome::Exiled) && seen.contains(&Outcome::Radiant), "{seen:?}");
    }

    fn cursor_after(seed: &str, field_spell: &str, beside: &[&str]) -> u32 {
        let mut s = with(seed, field_spell, false, beside);
        traded(&mut s);
        s.state().rng_cursor
    }

    #[test]
    fn r1864003_r129_a_card_drawn_straight_back_rolls_nothing() {
        // The Trade Union lends the same Tradable and never rolls, so its cursor is the Trade's alone; a
        // traded card is drawn back only from a deck it is alone in (R2657003).
        let back = |field_spell: &str| {
            let mut s = scenario(json!({
                "seed": "syndicate-back",
                "p1": { "hand": [FILLER, FILLER], "field": [{ "def": field_spell, "lane": 1 }], "library": [] },
                "p2": { "hand": [PRESTIGE, FILLER], "library": filler(4) },
            }));
            let (_, became) = traded(&mut s);
            assert_eq!(became, Outcome::DrawnBack);
            s.state().rng_cursor
        };
        assert_eq!(back(ID), back(TRADE_UNION), "nothing rolled");
        let kept = seed_where("syndicate-kept", |seed| outcome_on(seed, false) != Outcome::DrawnBack);
        assert_eq!(cursor_after(&kept, ID, &[]), cursor_after(&kept, TRADE_UNION, &[]) + 1, "one roll");
    }

    /// Cursor after a Trade with Lucky 3 given to `field_spell` (R1438).
    fn cursor_after_lucky(seed: &str, field_spell: &str) -> u32 {
        let mut s = with(seed, field_spell, false, &[]);
        crate::give_lucky(&mut s, field_spell, 3);
        traded(&mut s);
        s.state().rng_cursor
    }

    #[test]
    fn r9131014_r987_each_lucky_given_to_it_rolls_it_once_more() {
        let kept = seed_where("syndicate-luck", |seed| {
            let mut s = with(seed, ID, false, &[]);
            crate::give_lucky(&mut s, ID, 3);
            traded(&mut s).1 != Outcome::DrawnBack
        });
        assert_eq!(
            cursor_after_lucky(&kept, ID),
            cursor_after_lucky(&kept, TRADE_UNION) + 1 + 3,
            "Lucky 3: three rolls more"
        );
    }

    #[test]
    fn r1864003_the_opponents_trades_roll_nothing() {
        let their_trade = |field_spell: &str| {
            let mut s = with("syndicate-theirs", field_spell, true, &[]);
            s.end_turn();
            assert_eq!(s.state().active, P2);
            let prestige = s.card(PRESTIGE).id.clone();
            s.trade(&prestige);
            let kinds: Vec<GameEventType> = s.last_events().iter().map(GameEvent::event_type).collect();
            (kinds, s.state().rng_cursor)
        };
        let (kinds, cursor) = their_trade(ID);
        assert!(kinds.contains(&GameEventType::Traded));
        assert!(!kinds.contains(&GameEventType::Exiled), "{kinds:?}");
        assert!(!kinds.contains(&GameEventType::RadiantSet), "{kinds:?}");
        assert_eq!(cursor, their_trade(TRADE_UNION).1, "nothing rolled");
    }

    #[test]
    fn r1864003_past_100_radiant_takes_what_is_left() {
        for i in 0..30 {
            let mut s = syndicate(&format!("syndicate-over-{i}"), false);
            let syndicate = s.backrow(P1, 1).expect("The Syndicate").id;
            set_param(s.card_mut(&syndicate), "radiantChance", PERCENT);
            assert_ne!(traded(&mut s).1, Outcome::Left, "seed {i}");
        }
    }

    #[test]
    fn r1864003_the_exile_chance_reads_through_param() {
        for i in 0..20 {
            let mut s = syndicate(&format!("syndicate-param-{i}"), false);
            let syndicate = s.backrow(P1, 1).expect("The Syndicate").id;
            set_param(s.card_mut(&syndicate), "exileChance", PERCENT);
            let became = traded(&mut s).1;
            assert!(
                matches!(became, Outcome::Exiled | Outcome::DrawnBack),
                "seed {i}: {became:?}"
            );
        }
    }
}
