//! S #37 Kwzka (SPEC §8.10 row 37; §6.2, R56, R62, R66, R70, R82, R963, R1045000, R1876002, R1876004, R437,
//! R275, R10176000). While it acts on the field, each Unit the opponent plays (a play, R70: a summon is none) whose cost
//! paid (R56) is less than this card's cost now (R66) is Allured as it arrives (R963, R1045000): the engine's
//! delayed steal at its controller's next turn start, destroyed with no room, carrying the public pink
//! `allure` mark while it waits (R1876004). Death (§6.2): `remove_allures` (R1876002) clears every Allure
//! mark on the field, both sides', and cancels its steal. R10176000: `wouldAllure` asks the trigger's own match
//! (`allures`) ahead of a play, to mark hand cards.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-037";

const ALLURE_STEP: &str = "unit";

/// R1045000, R963: Allure one enemy Unit at the start of this player's next turn.
fn allure(instance_id: &str) -> Effect {
    delay(json_as(json!({
        "at": { "phase": "start", "player": "self" },
        "step": ALLURE_STEP,
        "hook": DELAYED_ALLURE_HOOK,
        "data": { "instanceId": instance_id },
        "watch": instance_id,
        "mark": { "mark": ALLURE_MARK, "color": ALLURE_MARK_COLOR },
    })))
}

/// R1876004, R10176000: whether `me` Allures `card`, played by `player` for `cost_paid`: an enemy Unit, for less
/// than `me` costs now.
fn allures(state: &GameState, me: &CardInstance, controller: PlayerId, player: PlayerId, card: &CardInstance, cost_paid: i32) -> bool {
    player != controller && card_type_of(state, card) == CardType::Unit && cost_paid < cost_now(state, me)
}

/// R1876004: the enemy Unit a `cardPlayed` names, still on the field, played for less than this costs now.
fn cheaper_enemy_unit(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::CardPlayed {
        player,
        instance_id,
        cost_paid,
        ..
    } = event
    else {
        return None;
    };
    let me = ctx.self_.as_ref()?;
    let played = find_instance(ctx.state, instance_id)?;
    (acts_on_field(ctx.state, played) && allures(ctx.state, me, ctx.controller, *player, played, *cost_paid))
        .then(|| played.id.clone())
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("allure", &[GameEventType::CardPlayed], |ctx, event| {
                cheaper_enemy_unit(ctx, event)
                    .map(|id| vec![allure(&id)])
                    .unwrap_or_default()
            })
            .with_when(|ctx, event| cheaper_enemy_unit(ctx, event).is_some()),
        ],
        would_allure: Some(would_allure_hook(|args| {
            allures(args.state, args.self_, args.controller, args.player, args.card, args.cost_paid)
        })),
        death: Some(hook(|_ctx| vec![remove_allures()])),
        ..Script::default()
    };
    // Radiant adds Divine Shield, catalog data.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::ALLURE_MARK;
    use jackioh_engine::marks::marks_on;
    use crate::testing::*;

    use super::ID;

    const VANILLA: &str = "core-008";
    const FANATIC: &str = "core-050";

    fn board(radiant: bool, p2_hand: Value, p2_field: Value) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "field": [card_spec(ID, radiant), VANILLA],
                "library": filler(6),
            },
            "p2": { "hand": p2_hand, "field": p2_field, "library": filler(6), "mana": 10 },
        }));
        s.state_mut().players.p2.auto_end_turn = Some(false);
        s
    }

    fn allured(s: &Scenario, card: &CardInstance) -> bool {
        marks_on(s.state(), &card.id).iter().any(|mark| mark.mark == ALLURE_MARK)
    }

    #[test]
    fn r1876004_a_cheaper_enemy_unit_played_is_allured_and_stolen_at_your_next_turn() {
        let mut s = board(false, json!([VANILLA, FILLER]), json!([]));
        s.play(VANILLA, json!({ "zone": 1 }));
        let theirs = s.unit_at(P2, 1);
        assert!(allured(&s, &theirs));
        s.end_turn();
        assert_eq!(s.card(&theirs).controller, P1);
        assert!(!allured(&s, &theirs));
    }

    #[test]
    fn r1876004_one_at_its_cost_or_above_is_not() {
        let mut s = board(false, json!([MENACE, FILLER]), json!([]));
        s.play(MENACE, json!({ "zone": 1 }));
        let theirs = s.unit_at(P2, 1);
        assert!(!allured(&s, &theirs));
        s.end_turn();
        assert_eq!(s.card(&theirs).controller, P2);
    }

    #[test]
    fn r1876004_a_summoned_unit_is_no_play_and_is_not_allured() {
        let mut s = board(false, json!([MR_TOKEN, FILLER]), json!([]));
        s.play(MR_TOKEN, json!({ "zone": 1 }));
        let played = s.unit_at(P2, 1);
        let token = s.unit_at(P2, 2);
        assert!(allured(&s, &played));
        assert!(!allured(&s, &token));
    }

    #[test]
    fn r1876004_your_own_plays_are_never_allured() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA, FILLER], "field": [ID], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(VANILLA, json!({ "zone": 2 }));
        assert!(!allured(&s, &s.unit_at(P1, 2)));
    }

    #[test]
    fn r1876002_its_death_removes_every_allure_on_the_field_so_nothing_is_stolen() {
        let mut s = board(false, json!([FANATIC, FILLER]), json!([{ "def": MENACE, "lane": 5 }]));
        let vanilla = s.unit_at(P1, 2);
        // K-Pop Fanatic costs (3), as Kwzka does: paid at (2) it costs less (R56).
        s.card_mut(FANATIC).cost_mod = -1;
        s.play(FANATIC, json!({ "zone": 1, "targets": [{ "pick": "instance", "instanceId": vanilla.id }] }));
        let fanatic = s.unit_at(P2, 1);
        assert!(allured(&s, &fanatic) && allured(&s, &vanilla));
        let kwzka = s.unit_at(P1, 1);
        s.attack(s.unit_at(P2, 5), &kwzka);
        assert!(s.unit(P1, 1).is_none(), "Kwzka died");
        assert!(!allured(&s, &fanatic) && !allured(&s, &vanilla));
        s.end_turn();
        assert_eq!(s.card(&fanatic).controller, P2, "Kwzka's steal canceled");
        s.end_turn();
        assert_eq!(s.card(&vanilla).controller, P1, "the Fanatic's steal canceled too");
    }

    #[test]
    fn r275_radiant_12_18_with_divine_shield() {
        let mut s = board(true, json!([VANILLA, FILLER]), json!([]));
        let kwzka = s.unit_at(P1, 1);
        assert!(unit_has(s.state(), &kwzka, KeywordKind::DivineShield));
        s.expect_stats(&kwzka, json!({ "attack": 12, "health": 18 }));
        s.play(VANILLA, json!({ "zone": 1 }));
        assert!(allured(&s, &s.unit_at(P2, 1)));
    }

    const POINTMASTER: &str = "core-020"; // Pointmaster: cheaper than Kwzka
    const SPELL_2: &str = "stand-in (2) Spell";
    const DORMANT: &str = "stinkyscape-017"; // Imprisoned Ship Smith: arrives Dormant
    const YAMATO: &str = "stinkyscape-128"; // Jlockeed's Yamato Cannon: Embiggen, both prices below Kwzka
    const JILLIAX: &str = "core-056"; // Jilliax: Embiggen, only the base price below Kwzka
    const CHALICE: &str = "classic-087";

    /// The definitions of `player`'s hand cards their own view gives `key: true`.
    fn marked(s: &Scenario, player: PlayerId, key: &str) -> Vec<String> {
        let view = js(&s.view(player));
        must(view["you"]["hand"].as_array(), "their own hand")
            .iter()
            .filter(|card| card.get(key).is_some())
            .map(|card| {
                assert_eq!(card[key], json!(true), "never false");
                must(card["defId"].as_str(), "a defId").to_string()
            })
            .collect()
    }

    fn warned(s: &Scenario) -> Vec<String> {
        marked(s, P2, "alluredOnPlay")
    }

    #[test]
    fn r10176000_a_cheaper_unit_in_the_enemys_hand_is_marked_a_3_cost_unit_and_a_2_cost_spell_are_not() {
        for radiant in [false, true] {
            let s = board(radiant, json!([POINTMASTER, MENACE, SPELL_2]), json!([]));
            assert_eq!(warned(&s), [POINTMASTER], "radiant: {radiant}");
        }
    }

    #[test]
    fn r10176000_your_own_kwzka_marks_nothing_and_the_opponents_hand_stays_a_count() {
        let mut s = board(false, json!([POINTMASTER]), json!([]));
        let own = s.hand(P1)[0].id.clone();
        s.card_mut(&own).def_id = POINTMASTER.to_string();
        assert!(marked(&s, P1, "alluredOnPlay").is_empty());
        let view = js(&s.view(P1));
        assert_eq!(view["opponent"]["hand"], json!({ "count": 1 }));
        assert!(!view.to_string().contains("alluredOnPlay"));
    }

    #[test]
    fn r10176000_the_marked_unit_is_allured_when_played_and_the_unmarked_one_is_not() {
        let mut s = board(false, json!([POINTMASTER, MENACE, FILLER]), json!([]));
        assert_eq!(warned(&s), [POINTMASTER]);
        s.play(POINTMASTER, json!({ "zone": 1 }));
        s.play(MENACE, json!({ "zone": 2 }));
        assert!(allured(&s, &s.unit_at(P2, 1)));
        assert!(!allured(&s, &s.unit_at(P2, 2)));
    }

    #[test]
    fn r10176000_the_mark_moves_with_either_cost_and_ends_when_kwzka_leaves() {
        let mut s = board(false, json!([POINTMASTER, COLLATERAL, FILLER]), json!([]));
        let kwzka = s.unit_at(P1, 1);
        for (theirs, its, expected) in [(0, 0, true), (1, 0, false), (1, 1, true), (0, -1, false), (0, 0, true)] {
            s.card_mut(POINTMASTER).cost_mod = theirs;
            s.card_mut(&kwzka).cost_mod = its;
            assert_eq!(warned(&s) == [POINTMASTER], expected, "hand {theirs}, Kwzka {its}");
        }
        s.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": kwzka.id }] }));
        assert!(s.unit(P1, 1).is_none(), "Kwzka left");
        assert!(warned(&s).is_empty());
    }

    #[test]
    fn r10176000_a_unit_that_arrives_dormant_is_neither_marked_nor_allured() {
        let mut s = board(false, json!([DORMANT, FILLER]), json!([]));
        assert!(warned(&s).is_empty());
        s.play(DORMANT, json!({ "zone": 1 }));
        assert!(!allured(&s, &s.unit_at(P2, 1)));

        // Awakened for good (R3039000), it would arrive awake.
        let mut awake = board(false, json!([DORMANT, FILLER]), json!([]));
        awake.card_mut(DORMANT).awakened = Some(true);
        assert_eq!(warned(&awake), [DORMANT]);
        awake.play(DORMANT, json!({ "zone": 1 }));
        assert!(allured(&awake, &awake.unit_at(P2, 1)));
    }

    #[test]
    fn r10176000_an_embiggen_unit_is_marked_only_when_both_prices_are_below_kwzkas_cost() {
        let mut s = board(false, json!([YAMATO, JILLIAX]), json!([]));
        assert_eq!(warned(&s), [YAMATO]);
        // Whether or not the mana is there.
        s.state_mut().players.p2.mana.current = 0;
        assert_eq!(warned(&s), [YAMATO]);
        s.card_mut(JILLIAX).cost_mod = -1;
        assert_eq!(warned(&s), [YAMATO, JILLIAX]);
    }

    #[test]
    fn r10176000_a_unit_plague_chalice_would_counter_carries_only_its_warning() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "field": [ID],
                "backrow": [{ "def": CHALICE, "counters": { "plague": 2 } }],
                "library": filler(6),
            },
            "p2": { "hand": [POINTMASTER], "library": filler(6), "mana": 10 },
        }));
        assert_eq!(marked(&s, P2, "counteredOnPlay"), [POINTMASTER]);
        assert!(warned(&s).is_empty());
        s.card_mut(CHALICE).counters.plague = Some(5);
        assert!(marked(&s, P2, "counteredOnPlay").is_empty());
        assert_eq!(warned(&s), [POINTMASTER]);
    }
}
