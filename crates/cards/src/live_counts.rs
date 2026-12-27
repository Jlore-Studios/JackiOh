//! The counts and numbers a card's text goes by, one line of a script each (issue #8855, R8855000): the
//! `preview` hooks (R280) of a count toward a goal, a once-a-turn offer, a gained line and a number the
//! board answers. A read of the state as the card's text reads it, never a rule of its own.

use jackioh_engine::prelude::*;

/// A declared line's check, as C+ #34 marks its chosen one.
const HELD: &str = "✓";

fn shown_in(
    zone: Option<ConditionZone>,
    read: impl Fn(&ConditionContext<'_>) -> Vec<PreviewValue> + Send + Sync + 'static,
) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| {
        if zone.is_some_and(|zone| zone != ctx.zone) {
            Vec::new()
        } else {
            read(&ctx)
        }
    })
}

/// What a card on the field shows, and one in hand does not.
pub fn on_field<V: IntoIterator<Item = PreviewValue>>(
    read: impl Fn(&ConditionContext<'_>) -> V + Send + Sync + 'static,
) -> PreviewHook {
    shown_in(Some(ConditionZone::Field), move |ctx| {
        read(ctx).into_iter().collect()
    })
}

/// What a card in hand shows, and one on the field does not: its numbers were settled as it was played.
pub fn in_hand<V: IntoIterator<Item = PreviewValue>>(
    read: impl Fn(&ConditionContext<'_>) -> V + Send + Sync + 'static,
) -> PreviewHook {
    shown_in(Some(ConditionZone::Hand), move |ctx| {
        read(ctx).into_iter().collect()
    })
}

/// What a card shows in hand and on the field alike.
pub fn anywhere<V: IntoIterator<Item = PreviewValue>>(
    read: impl Fn(&ConditionContext<'_>) -> V + Send + Sync + 'static,
) -> PreviewHook {
    shown_in(None, move |ctx| read(ctx).into_iter().collect())
}

/// "{2/3}": a count toward a goal, or of a cap.
pub fn of_goal(label: &str, value: i32, goal: i32) -> PreviewValue {
    worded(label, value, format!("{value}/{goal}"))
}

/// "{1/1}" once an offer is spent, "{0/1}" before.
pub fn once(label: &str, spent: bool) -> PreviewValue {
    of_goal(label, i32::from(spent), 1)
}

/// A number a word stands for.
pub fn worded(label: &str, value: i32, display: String) -> PreviewValue {
    PreviewValue {
        display: Some(display),
        ..count_preview(label, value)
    }
}

/// On the field, a check after a line the card gained as it was played (`key` in its memory), and nothing
/// on one that did not.
pub fn gained(label: &'static str, key: &'static str) -> PreviewHook {
    on_field(move |ctx| {
        let held = remembers_true(ctx.self_, key);
        held.then(|| worded(label, 1, HELD.to_string()))
    })
}

/// Whether `card` remembers `key` as true.
pub fn remembers_true(card: &CardInstance, key: &str) -> bool {
    card.memory.get(key) == Some(&Value::Bool(true))
}

/// Whether `card` remembers `key` as the turn being played.
pub fn remembers_this_turn(ctx: &ConditionContext<'_>, key: &str) -> bool {
    ctx.self_.memory.get(key).and_then(Value::as_i64) == Some(i64::from(ctx.state.turn))
}

fn counted(entries: usize) -> i32 {
    i32::try_from(entries).unwrap_or(i32::MAX)
}

/// The cards in its controller's hand but this one.
pub fn others_in_hand(ctx: &ConditionContext<'_>) -> i32 {
    let held = zone_count(ctx.state, ctx.controller, OffFieldZone::Hand);
    held - i32::from(ctx.zone == ConditionZone::Hand)
}

/// The empty spaces in its controller's hand once this has left it.
pub fn spaces_in_hand(ctx: &ConditionContext<'_>) -> i32 {
    (hand_cap_of(ctx.state, ctx.controller) - others_in_hand(ctx)).max(0)
}

/// The mana its controller has left after paying for this card in hand, 0 when it can't be paid.
pub fn mana_left(ctx: &ConditionContext<'_>) -> i32 {
    (unspent_mana_of(ctx.state, ctx.controller) - cost_now(ctx.state, ctx.self_)).max(0)
}

/// `player`'s active Units but this card.
pub fn other_units(ctx: &ConditionContext<'_>, player: PlayerId) -> i32 {
    counted(
        active_units_of(ctx.state, player)
            .iter()
            .filter(|unit| unit.id != ctx.self_.id)
            .count(),
    )
}

/// Its controller's active Units that are one card, fused into or not (R9455000).
pub fn units_named(ctx: &ConditionContext<'_>, def_id: &str) -> i32 {
    counted(
        active_units_of(ctx.state, ctx.controller)
            .iter()
            .filter(|unit| identity_of(&unit.def_id) == def_id)
            .count(),
    )
}

/// Its controller's Units, of the number its `key` asks.
pub fn units_of_goal(ctx: &ConditionContext<'_>, key: &str) -> PreviewValue {
    let units = active_units_of(ctx.state, ctx.controller).len();
    of_goal("or more Units", counted(units), param(ctx, key))
}

/// The full steps of `per` Health its controller's hero is missing.
pub fn missing_health_steps(ctx: &ConditionContext<'_>, per: i32) -> i32 {
    let hero = hero_of(ctx.state, ctx.controller).health;
    (starting_health_of(ctx.state, ctx.controller) - hero).max(0) / per.max(1)
}

/// The highest Attack, or Health, among `players`' active Units, the dash with none; its own among them when
/// `counts_itself`, as a card that reads the field its Cry stands on does.
pub fn highest(ctx: &ConditionContext<'_>, players: &[PlayerId], counts_itself: bool) -> [PreviewValue; 2] {
    let on_field = players
        .iter()
        .flat_map(|player| active_units_of(ctx.state, *player));
    let views: Vec<UnitView> = on_field
        .chain(counts_itself.then_some(ctx.self_))
        .map(|unit| unit_view(ctx.state, unit))
        .collect();
    let shown = |label: &str, most: Option<i32>| match most {
        Some(most) => count_preview(label, most),
        None => worded(label, 0, NOTHING_REMEMBERED.to_string()),
    };
    [
        shown("the highest Attack", views.iter().map(|view| view.attack).max()),
        shown("the highest Health", views.iter().map(|view| view.health).max()),
    ]
}

/// #64: whether its controller has paid for this turn's first cheap card.
pub fn cheap_play(limit: i32) -> PreviewHook {
    on_field(move |ctx| {
        let limit = param_or(ctx, "giftLimit", limit);
        [once(
            "card you play each turn",
            paid_at_most(ctx.state, ctx.controller, limit),
        )]
    })
}

/// The Units its opponent has attacked with this turn, of its limit.
pub fn attackers(limit: i32) -> PreviewHook {
    on_field(move |ctx| {
        let attacked = attackers_this_turn(ctx.state, ctx.controller.opponent());
        [of_goal(
            "each turn",
            counted(attacked.len()),
            param_or(ctx, "attackers", limit),
        )]
    })
}

/// VG #28, #42: whether this turn's first attack has taken its rider.
pub fn first_attack() -> PreviewHook {
    on_field(|ctx| {
        [once(
            "Your first attack each turn",
            remembers_this_turn(ctx, FIRST_ATTACK_RIDDEN_KEY),
        )]
    })
}

/// The steps of Health its controller's hero is missing.
pub fn missing_health() -> PreviewHook {
    anywhere(|ctx| {
        let steps = missing_health_steps(ctx, param(ctx, "health"));
        [count_preview("Health your hero is missing", steps)]
    })
}

/// The cards in hand after the words, for a card that counts them as it is played.
pub fn hand_count(label: &'static str) -> PreviewHook {
    in_hand(move |ctx| [count_preview(label, others_in_hand(ctx))])
}

/// The empty spaces in hand, likewise.
pub fn hand_spaces(label: &'static str) -> PreviewHook {
    in_hand(move |ctx| [count_preview(label, spaces_in_hand(ctx))])
}

/// The cards a "Discard your hand" would discard: none while the hand is guarded.
pub fn hand_discarded(label: &'static str) -> PreviewHook {
    in_hand(move |ctx| {
        let guarded = jackioh_engine::draw::discard_guarded(ctx.state, ctx.controller);
        [count_preview(
            label,
            if guarded { 0 } else { others_in_hand(ctx) },
        )]
    })
}

/// The returns by Reborn a card has used, of `returns` a game, by `key`'s name of each.
pub fn returns_used(returns: i32, key: fn(&str, i32) -> String) -> PreviewHook {
    on_field(move |ctx| {
        let returns = param_or(ctx, "returns", returns);
        let spent = |n: &i32| once_a_game_used(ctx.state, ctx.controller, &key(&ctx.self_.id, *n));
        [of_goal(
            "a game",
            counted((1..=returns).filter(spent).count()),
            returns,
        )]
    })
}

/// The Created cards in its controller's hand; for its script's `preview_private`.
pub fn created_in_hand() -> PreviewHook {
    anywhere(|ctx| {
        let held = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand);
        let created = held
            .iter()
            .filter(|card| card.id != ctx.self_.id && is_created(card))
            .count();
        [count_preview(
            "for each Created card in your hand",
            counted(created),
        )]
    })
}

/// C+ #26: the mana its Cry would lose.
pub fn mana_lost() -> PreviewHook {
    in_hand(|ctx| [count_preview("per mana lost", mana_left(ctx))])
}

/// VG #51: what each side of its coin counts.
pub fn cards_or_spaces() -> PreviewHook {
    in_hand(|ctx| {
        [
            count_preview("for each card in your hand", others_in_hand(ctx)),
            count_preview("for each empty space in it", spaces_in_hand(ctx)),
        ]
    })
}

/// VG #194: its controller's Units whose one hold is spent.
pub fn holds_spent() -> TallyHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<UnitTally> {
        let units = active_units_of(ctx.state, ctx.controller);
        let held = units.into_iter().filter(|unit| half_held(unit));
        held.map(|unit| UnitTally {
            instance_id: unit.id.clone(),
            value: 1,
            goal: 1,
        })
        .collect()
    })
}

/// IA #62: what the opponent has unspent, while it is their turn.
pub fn opponents_mana() -> PreviewHook {
    on_field(|ctx| {
        let left = unspent_mana_of(ctx.state, ctx.controller.opponent());
        (!ctx.your_turn).then(|| count_preview("unspent mana", left))
    })
}

/// IA #95: the friendly Units beside each friendly Unit.
pub fn units_beside() -> PreviewHook {
    anywhere(|ctx| {
        let units = active_units_of(ctx.state, ctx.controller).len();
        [count_preview(
            "for each other friendly Unit",
            counted(units.saturating_sub(1)),
        )]
    })
}

/// M #11: whether this turn's first play is behind its controller.
pub fn first_play() -> PreviewHook {
    on_field(|ctx| {
        let played = !played_ids_this_turn(ctx.state, ctx.controller).is_empty();
        [once("The first card you play each turn", played)]
    })
}

/// S #46: the actions the AI has taken this turn, of `limit`.
pub fn ai_actions(limit: i32) -> PreviewHook {
    on_field(move |ctx| {
        let taken = subsystems::autopilot::aura_actions_taken(ctx.state, ctx.controller, limit);
        [of_goal("actions of each of your turns", taken, limit)]
    })
}

#[cfg(test)]
mod tests {
    use super::remembers_true;
    use crate::testing::*;

    const FREE_SPELL: &str = "stand-in (0) Spell";
    const UNIT: &str = "stand-in (0) 2/3";
    const BIG: &str = "stand-in (1) 7/2";
    const FACES: [bool; 2] = [false, true];

    /// The text a face prints, its declared numbers filled in.
    fn printed(id: &str, radiant: bool) -> String {
        let def = card_def(id);
        let text = if radiant {
            &def.radiant.text
        } else {
            &def.base.text
        };
        let params = def.params.iter().flatten();
        params.fold(text.clone(), |text, param| {
            let number = if radiant { param.radiant } else { param.base };
            text.replace(&format!("{{{}}}", param.key), &number.to_string())
        })
    }

    /// What `viewer` reads on `card`, as its face prints it: "label {value}", "" for nothing.
    fn read(s: &Scenario, viewer: PlayerId, card: &CardInstance) -> String {
        let face = printed(&card.def_id, card.radiant);
        let shown = preview_seen(s, viewer, &card.id).into_iter();
        let shown =
            shown.inspect(|(label, ..)| assert!(face.contains(label), "\"{label}\" is in \"{face}\""));
        let braces = shown.map(|(label, value, display)| {
            format!("{label} {{{}}}", display.unwrap_or_else(|| value.to_string()))
        });
        braces.collect::<Vec<_>>().join("; ")
    }

    /// What both seats read on a public card.
    #[track_caller]
    fn both(s: &Scenario, card: &CardInstance) -> String {
        let mine = read(s, P1, card);
        assert_eq!(mine, read(s, P2, card), "both seats read one count");
        mine
    }

    fn duel(p1: Value, p2: Value) -> Scenario {
        let side = |given: Value| merged(json!({ "mana": 10, "library": filler(6) }), given);
        scenario(json!({ "seed": "live-counts", "p1": side(p1), "p2": side(p2) }))
    }

    /// `id` in p1's hand beside `others`, over p1's `field` and p2's.
    fn in_hand(id: &str, radiant: bool, others: &[&str], field: &[&str], enemies: &[&str]) -> Scenario {
        let mut hand = vec![card_spec(id, radiant)];
        hand.extend(others.iter().map(|other| json!(other)));
        duel(
            json!({ "hand": hand, "field": field }),
            json!({ "field": enemies }),
        )
    }

    /// What p1 reads on its first hand card, which p2 reads nothing of.
    #[track_caller]
    fn held(s: &Scenario) -> String {
        let card = &s.hand(P1)[0];
        assert_eq!(read(s, P2, card), "", "an opponent's hand says nothing");
        read(s, P1, card)
    }

    fn on_board(id: &str, radiant: bool) -> (Scenario, CardInstance) {
        let row = if card_def(id).type_ == CardType::Unit {
            "field"
        } else {
            "backrow"
        };
        let s = duel(json!({ row: [card_spec(id, radiant)] }), json!({}));
        let card = if row == "field" {
            s.unit_at(P1, 1)
        } else {
            s.backrow(P1, 1).expect("it stands")
        };
        (s, card)
    }

    const FIRST_TIMES: [(&str, &str); 13] = [
        ("felinorsvshumans-145", "The first time a friendly Unit dies"),
        ("infiniteassault-112", "The first time a friendly Unit dies"),
        (
            "stinkyscapeplus-027",
            "The first time this falls below half Health",
        ),
        ("stinkyscapeplus-075", "The first time you launch a Starship"),
        ("stinkyscapeplus-086", "The first time your opponent plays a Unit"),
        ("stinkyscapeplus-087", "The first time a Starship is launched"),
        (
            "stinkyscapeplus-088",
            "The first time this switches from Defense Position to Attack Position",
        ),
        ("stinkyscapeplus-092", "The first time this survives damage"),
        ("stinkyscapeplus-101", "The first time this destroys a Unit"),
        ("stinkyscapeplus-161", "The first time your turn starts"),
        ("stinkyscapeplus-t-ai-05", "The first time your turn starts"),
        ("felinorsvshumans-068", "The first time a card transforms"),
        ("battlegrounds-037", "Start of combat"),
    ];

    #[test]
    fn r8855000_a_first_time_says_whether_it_is_spent_on_both_seats() {
        for (id, label) in FIRST_TIMES {
            for radiant in FACES {
                let (mut s, card) = on_board(id, radiant);
                if id == "felinorsvshumans-068" && radiant {
                    assert_eq!(both(&s, &card), "", "its Radiant face has no first time");
                    continue;
                }
                assert_eq!(both(&s, &card), format!("{label} {{0/1}}"), "{id}");
                let spent = json!(true);
                s.card_mut(&card)
                    .memory
                    .insert(crate::first_time::MARK.to_string(), spent);
                assert_eq!(both(&s, &card), format!("{label} {{1/1}}"), "{id}");
            }
        }
    }

    #[test]
    fn r8855000_intrepid_initiate_spends_its_first_spell_on_its_base_face_alone() {
        const INITIATE: &str = "felinorsvshumans-054";
        for radiant in FACES {
            let mut s = duel(
                json!({ "field": [card_spec(INITIATE, radiant)], "hand": [FREE_SPELL, FILLER] }),
                json!({}),
            );
            let initiate = s.unit_at(P1, 1);
            let shown = |count: &str| match radiant {
                true => String::new(),
                false => format!("The first time you play a Spell {{{count}}}"),
            };
            assert_eq!(both(&s, &initiate), shown("0/1"));
            s.play(FREE_SPELL, json!({}));
            assert_eq!(both(&s, &initiate), shown("1/1"));
        }
    }

    #[test]
    fn r8855000_a_once_a_turn_offer_reads_spent_as_the_turn_spends_it() {
        let offers = [
            ("core-064", "card you play each turn"),
            ("meditative-011", "The first card you play each turn"),
        ];
        for (id, label) in offers {
            for radiant in FACES {
                let mut s = duel(
                    json!({ "backrow": [card_spec(id, radiant)], "hand": [FREE_SPELL, FILLER, FILLER] }),
                    json!({ "hand": [FILLER] }),
                );
                let card = s.backrow(P1, 1).expect("it stands");
                assert_eq!(both(&s, &card), format!("{label} {{0/1}}"), "{id}");
                s.play(FREE_SPELL, json!({}));
                assert_eq!(both(&s, &card), format!("{label} {{1/1}}"), "{id}");
                s.end_turn();
                s.end_turn();
                assert_eq!(
                    both(&s, &card),
                    format!("{label} {{0/1}}"),
                    "{id}: a new turn, a new offer"
                );
            }
        }
    }

    #[test]
    fn r8855000_the_first_draw_is_spent_by_the_turns_own_draw() {
        for radiant in FACES {
            let (mut s, card) = on_board("stinkyscapeplus-030", radiant);
            assert_eq!(both(&s, &card), "The first card you draw each turn {0/1}");
            s.end_turn();
            s.end_turn();
            assert_eq!(both(&s, &card), "The first card you draw each turn {1/1}");
        }
    }

    #[test]
    fn r8855000_the_first_attack_and_the_attackers_of_a_turn_are_counted() {
        for radiant in FACES {
            for id in ["vainglorious-028", "vainglorious-042"] {
                let mut s = duel(
                    json!({ "backrow": [card_spec(id, radiant)], "field": [UNIT], "hand": [FILLER] }),
                    json!({ "field": ["stand-in (4) 1/30"] }),
                );
                let card = s.backrow(P1, 1).expect("it stands");
                assert_eq!(both(&s, &card), "Your first attack each turn {0/1}", "{id}");
                s.attack(s.unit_at(P1, 1), s.unit_at(P2, 1));
                assert_eq!(both(&s, &card), "Your first attack each turn {1/1}", "{id}");
            }
            for (id, limits) in [("felinorsvshumans-160", [2, 1]), ("infiniteassault-152", [3, 2])] {
                let limit = limits[usize::from(radiant)];
                let mut s = duel(
                    json!({ "field": [UNIT], "hand": [FILLER] }),
                    json!({ "field": [card_spec(id, radiant)] }),
                );
                let limiter = s.unit_at(P2, 1);
                assert_eq!(both(&s, &limiter), format!("each turn {{0/{limit}}}"), "{id}");
                s.attack(s.unit_at(P1, 1), &limiter);
                assert_eq!(both(&s, &limiter), format!("each turn {{1/{limit}}}"), "{id}");
            }
        }
    }

    #[test]
    fn r8855000_anti_greed_machine_counts_the_draws_of_the_player_it_limits() {
        const MACHINE: &str = "classic-049";
        let (mut s, base) = on_board(MACHINE, false);
        assert_eq!(both(&s, &base), "each turn {0/1}");
        s.end_turn();
        assert_eq!(both(&s, &base), "each turn {1/1}", "their turn's own draw");
        let (mut s, radiant) = on_board(MACHINE, true);
        s.end_turn();
        assert_eq!(both(&s, &radiant), "each turn {1/1}");
        s.end_turn();
        assert_eq!(both(&s, &radiant), "each turn {0/1}", "yours are not limited");
    }

    #[test]
    fn r8855000_the_ais_actions_are_counted_and_none_are_taken_on_the_other_turn() {
        for radiant in FACES {
            let (mut s, card) = on_board("stinkyscape-046", radiant);
            s.end_turn();
            assert_eq!(both(&s, &card), "actions of each of your turns {0/3}");
        }
    }

    #[test]
    fn r8855000_segment_counts_what_it_countered_this_turn_on_its_base_face_alone() {
        for radiant in FACES {
            let (mut s, card) = on_board("stinkyscapeplus-043", radiant);
            s.card_mut(&card).face_up = Some(true);
            let shown = |count: i32| {
                if radiant {
                    String::new()
                } else {
                    format!("per turn {{{count}/1}}")
                }
            };
            assert_eq!(both(&s, &card), shown(0));
            let countered = json!({ "turn": s.state().turn, "count": 1 });
            s.card_mut(&card)
                .memory
                .insert("@countered".to_string(), countered);
            assert_eq!(both(&s, &card), shown(1));
        }
    }

    #[test]
    fn r8855000_a_wax_rager_made_by_a_death_this_turn_reads_spent() {
        for radiant in FACES {
            let mut s = duel(
                json!({ "field": [card_spec("stinkyscapeplusplus-010", radiant)], "hand": [HIT_JOB, FILLER] }),
                json!({}),
            );
            let label = if radiant {
                "Summon a Radiant Wax Rager"
            } else {
                "Summon a Wax Rager"
            };
            let first = s.unit_at(P1, 1);
            assert_eq!(both(&s, &first), format!("{label} {{0/1}}"));
            s.play(HIT_JOB, pick::targets(pick::instance(&first)));
            let second = s.unit_at(P1, 1);
            assert_ne!(first.id, second.id);
            assert_eq!(both(&s, &second), format!("{label} {{1/1}}"));
        }
    }

    #[test]
    fn r8855000_loopback_counts_the_returns_it_has_used() {
        for id in ["felinorsvshumans-192", "infiniteassault-223"] {
            for radiant in FACES {
                let mut s = duel(
                    json!({ "field": [card_spec(id, radiant)], "hand": [HIT_JOB, FILLER] }),
                    json!({}),
                );
                let first = s.unit_at(P1, 1);
                assert_eq!(both(&s, &first), "a game {0/3}", "{id}");
                s.play(HIT_JOB, pick::targets(pick::instance(&first)));
                assert_eq!(both(&s, &s.unit_at(P1, 1)), "a game {1/3}", "{id}");
            }
        }
    }

    #[test]
    fn r8855000_a_count_toward_a_goal_reads_of_its_goal() {
        const DRONE: &str = "infiniteassault-004-1";
        for radiant in FACES {
            let mut s = duel(
                json!({
                    "backrow": [card_spec("infiniteassault-015", radiant)],
                    "field": [DRONE, DRONE, UNIT],
                    "hand": [card_spec("infiniteassault-081", radiant)],
                }),
                json!({}),
            );
            let foundry = s.backrow(P1, 1).expect("it stands");
            assert_eq!(both(&s, &foundry), "or more Drones {2/4}");
            assert_eq!(held(&s), "or more Units {3/4}");

            let (armories, first) = on_board("vainglorious-185", radiant);
            assert_eq!(both(&armories, &first), "or more {1/3}");

            let (rod_board, rod) = on_board("stinkyscape-016", radiant);
            s = rod_board;
            let counted = both(&s, &rod);
            if radiant {
                assert_eq!(counted, "", "a Radiant one has no goal left");
            } else {
                assert_eq!(counted, "make this Radiant {1/12}", "Animated");
                s.end_turn();
                assert_eq!(both(&s, &rod), "make this Radiant {2/12}");
            }
        }
    }

    #[test]
    fn r8855000_a_face_down_traps_count_is_its_controllers_alone() {
        for radiant in FACES {
            let traps = json!([
                card_spec("infiniteassault-140", radiant),
                card_spec("vainglorious-195", radiant),
                card_spec("infiniteassault-208", radiant),
                card_spec("infiniteassault-062", radiant),
            ]);
            let mut s = duel(
                json!({ "hand": [UNIT, FILLER] }),
                json!({ "backrow": traps, "field": [UNIT, UNIT] }),
            );
            s.play(UNIT, json!({ "zone": 1 }));
            let left = s.state().players[P1].mana.current;
            let shown = [
                "in a turn {1/3}".to_string(),
                "in a turn {1/2}".to_string(),
                "or more Units {2/3}".to_string(),
                format!("unspent mana {{{left}}}"),
            ];
            for (lane, count) in (1..).zip(shown) {
                let trap = s.backrow(P2, lane).expect("it is set");
                assert_eq!(read(&s, P2, &trap), count);
                assert_eq!(read(&s, P1, &trap), "", "a card back says nothing");
            }
            let theirs = json!(s.view(P1)).to_string();
            for words in ["unspent mana", "in a turn", "or more Units"] {
                assert!(
                    !theirs.contains(words),
                    "\"{words}\" is nowhere in the opponent's view"
                );
            }
        }
    }

    #[test]
    fn r8855000_a_count_of_a_hidden_hand_is_its_controllers_alone() {
        for id in ["felinorsvshumans-158", "infiniteassault-011"] {
            for radiant in FACES {
                let mut s = duel(
                    json!({ "field": [card_spec(id, radiant)], "hand": [UNIT, UNIT, UNIT] }),
                    json!({}),
                );
                for at in 0..2 {
                    let card = s.hand(P1)[at].clone();
                    s.card_mut(&card).created = Some(true);
                }
                let turret = s.unit_at(P1, 1);
                assert_eq!(read(&s, P1, &turret), "for each Created card in your hand {2}");
                assert_eq!(
                    read(&s, P2, &turret),
                    "",
                    "{id}: it would tell what the hand holds"
                );
            }
        }
    }

    #[test]
    fn r8855000_a_hand_or_space_count_is_what_the_play_counts() {
        let drakes = [
            ("vainglorious-045", "for each card in your hand", 2),
            ("vainglorious-046", "for each card in your hand", 2),
            ("vainglorious-047", "for each empty space in your hand", 8),
            ("vainglorious-048", "for each empty space in your hand", 8),
        ];
        for (id, label, count) in drakes {
            for radiant in FACES {
                let mut s = in_hand(id, radiant, &[FILLER, FILLER], &[], &[]);
                assert_eq!(held(&s), format!("{label} {{{count}}}"), "{id}");
                let drake = s.hand(P1)[0].clone();
                let printed = unit_view(s.state(), &drake);
                let gain = jackioh_engine::params::params_of(s.state(), id)[0].clone();
                let each = if radiant { gain.radiant } else { gain.base };
                s.play(&drake, json!({ "zone": 1 }));
                let grown = unit_view(s.state(), &s.unit_at(P1, 1));
                let gained = (grown.attack - printed.attack) + (grown.health - printed.health);
                assert_eq!(gained, count * each, "{id} gains by the count it showed");
            }
        }
        for radiant in FACES {
            let s = in_hand("vainglorious-051", radiant, &[FILLER, FILLER], &[], &[]);
            assert_eq!(
                held(&s),
                "for each card in your hand {2}; for each empty space in it {8}"
            );
            let s = in_hand("felinorsvshumans-104", radiant, &[FILLER, FILLER], &[], &[UNIT]);
            assert_eq!(held(&s), "for each card in your hand {2}");
            let s = in_hand("core-076", radiant, &[FILLER, FILLER], &[], &[]);
            assert_eq!(held(&s), "as it holds {2}");
            for id in ["felinorsvshumans-134", "infiniteassault-108"] {
                let s = in_hand(id, radiant, &[FILLER, FILLER], &[], &[]);
                assert_eq!(held(&s), "Draw that many cards {2}");
            }
        }
    }

    #[test]
    fn r8855000_mana_left_is_what_the_play_leaves() {
        for radiant in FACES {
            let s = in_hand("infiniteassault-061", radiant, &[], &[], &[]);
            assert_eq!(held(&s), "for each mana you have left {7}");
            let echoes = if radiant { 36 } else { 18 };
            let s = in_hand("meditative-005", radiant, &[], &[UNIT], &[]);
            assert_eq!(held(&s), format!("Echo X {{{echoes}}}"));
            let mut s = in_hand("classicplus-026", radiant, &[FILLER], &[], &[]);
            assert_eq!(held(&s), "per mana lost {7}");
            let tommy = s.hand(P1)[0].clone();
            let printed = unit_view(s.state(), &tommy);
            s.play(&tommy, json!({ "zone": 1 }));
            let per = if radiant { 6 } else { 3 };
            assert_eq!(
                unit_view(s.state(), &s.unit_at(P1, 1)).attack,
                printed.attack + 7 * per
            );
        }
    }

    #[test]
    fn r8855000_the_highest_stats_are_the_ones_the_play_copies() {
        for radiant in FACES {
            let mut s = in_hand("felinorsvshumans-035", radiant, &[FILLER], &[UNIT], &[BIG]);
            let own = unit_view(s.state(), &s.hand(P1)[0]);
            let (attack, health) = (own.attack.max(7), own.health.max(3));
            assert_eq!(
                held(&s),
                format!("the highest Attack {{{attack}}}; the highest Health {{{health}}}")
            );
            let looks = s.hand(P1)[0].clone();
            s.play(&looks, json!({ "zone": 2 }));
            if !radiant {
                let now = unit_view(s.state(), &s.unit_at(P1, 2));
                assert_eq!((now.attack, now.health), (attack, health));
            }
            for id in [
                "felinorsvshumans-118",
                "infiniteassault-016",
                "infiniteassault-176",
            ] {
                let s = in_hand(id, radiant, &[], &[UNIT], &[BIG, UNIT]);
                let shown = held(&s);
                let copies_health = radiant || id != "infiniteassault-176";
                let health = if copies_health {
                    "; the highest Health {3}"
                } else {
                    ""
                };
                assert_eq!(shown, format!("the highest Attack {{7}}{health}"), "{id}");
                let alone = held(&in_hand(id, radiant, &[], &[UNIT], &[]));
                assert!(
                    alone.starts_with("the highest Attack {—}"),
                    "{id}: no enemy Unit to copy"
                );
            }
        }
    }

    #[test]
    fn r8855000_a_count_of_the_board_reads_the_board_the_play_would_find() {
        for radiant in FACES {
            let board = |id: &str| held(&in_hand(id, radiant, &[], &[UNIT, UNIT], &[UNIT, UNIT, UNIT]));
            assert_eq!(board("infiniteassault-079"), "for each other friendly Unit {2}");
            assert_eq!(board("infiniteassault-088"), "for each enemy Unit {3}");
            assert_eq!(board("infiniteassault-095"), "for each other friendly Unit {1}");
            assert_eq!(board("meditative-073"), "for each Armor on the field {0}");
            assert_eq!(board("vainglorious-117"), "per Spell Damage you have {0}");
            assert_eq!(board("stinkyscape-137-2"), "your Starship's Health {0}");
            assert_eq!(board("stinkyscape-137-3"), "your Starship's Attack {0}");
            let fused = i32::from(radiant);
            assert_eq!(
                board("stinkyscape-133"),
                format!("Starship Piece fused into it {{{fused}}}")
            );

            let mut s = duel(
                json!({
                    "hand": [card_spec("infiniteassault-039", radiant)],
                    "backrow": ["core-018", "core-018"],
                    "graveyard": [UNIT, UNIT],
                }),
                json!({}),
            );
            assert_eq!(held(&s), "for each face-down card you have {2}");
            s = duel(
                json!({ "hand": [card_spec("felinorsvshumans-076", radiant)], "graveyard": [UNIT, UNIT] }),
                json!({}),
            );
            assert_eq!(held(&s), "for each card exiled {2}");
        }
    }

    #[test]
    fn r8855000_the_missing_health_is_counted_in_the_cards_steps() {
        for id in ["felinorsvshumans-167", "infiniteassault-071"] {
            for (radiant, steps) in [(false, 2), (true, 4)] {
                let s = duel(
                    json!({ "field": [card_spec(id, radiant)], "health": 10 }),
                    json!({}),
                );
                let throttler = s.unit_at(P1, 1);
                assert_eq!(
                    both(&s, &throttler),
                    format!("Health your hero is missing {{{steps}}}"),
                    "{id}"
                );
            }
        }
    }

    #[test]
    fn r8855000_copycat_construct_names_the_last_unit_you_played() {
        for radiant in FACES {
            let hand = json!([card_spec("puzzlebox-015", radiant), MOTHS, FILLER]);
            let mut s = duel(json!({ "hand": hand }), json!({}));
            assert_eq!(held(&s), "the last Unit you played this turn {—}");
            s.play(MOTHS, json!({ "zone": 1 }));
            let name = card_def(MOTHS).name.clone();
            let named = if radiant { format!("Radiant {name}") } else { name };
            assert_eq!(
                held(&s),
                format!("the last Unit you played this turn {{{named}}}")
            );
        }
    }

    #[test]
    fn r8855000_a_line_gained_as_it_was_played_is_checked_and_one_not_gained_is_not() {
        let lines = [
            (
                "vainglorious-123",
                "guardsCatherine",
                "this attacks her attacker too {✓}",
            ),
            ("vainglorious-178", "maleneDeath", "gain {✓}"),
            ("stinkyscape-026", "gainedPieceActivate", "End of turn {✓}"),
        ];
        for (id, key, shown) in lines {
            for radiant in FACES {
                let (mut s, card) = on_board(id, radiant);
                assert_eq!(both(&s, &card), "", "{id}");
                s.card_mut(&card).memory.insert(key.to_string(), json!(true));
                assert!(remembers_true(s.card(&card), key));
                assert_eq!(both(&s, &card), shown, "{id}");
            }
        }
    }

    #[test]
    fn r8855000_malene_names_the_effect_her_death_runs() {
        const MALENE: &str = "vainglorious-177";
        for radiant in FACES {
            let mut s = duel(json!({ "hand": [card_spec(MALENE, radiant), FILLER] }), json!({}));
            s.play(MALENE, json!({ "zone": 1, "modes": ["wickedEscapade"] }));
            assert_eq!(both(&s, &s.unit_at(P1, 1)), "");
            s.answer(pick::mode("shadowTendrils"));
            let malene = s.unit_at(P1, 1);
            assert_eq!(read(&s, P1, &malene), "to gain as a Death {Shadow Tendrils}");
            assert_eq!(read(&s, P2, &malene), "", "§10.6: the pick is hers alone");
        }
    }

    #[test]
    fn r8855000_vain_crystal_shows_the_share_it_was_infused_with() {
        for radiant in FACES {
            let (mut s, card) = on_board("vainglorious-191", radiant);
            let label = "that much Health";
            assert_eq!(both(&s, &card), format!("{label} {{0%}}"));
            s.card_mut(&card)
                .memory
                .insert(crate::infusion::INFUSION.to_string(), json!(1));
            assert_eq!(both(&s, &card), format!("{label} {{50%}}"));
        }
    }

    #[test]
    fn r8855000_a_grown_copy_says_what_it_gives() {
        for (radiant, first, grown) in [(false, 2, 4), (true, 4, 8)] {
            let mut s = in_hand("infiniteassault-207", radiant, &[FILLER], &[UNIT], &[]);
            assert_eq!(held(&s), "", "the first gives what it prints");
            s.play(
                "infiniteassault-207",
                pick::targets(pick::instance(&s.unit_at(P1, 1))),
            );
            let copy = s
                .pile(P1, "library")
                .into_iter()
                .find(|card| card.def_id == "infiniteassault-207");
            let copy = copy.expect("a copy is shuffled in");
            assert_eq!(
                read(&s, P1, &copy) + &read(&s, P2, &copy),
                "",
                "a deck says nothing"
            );
            let side = &mut s.state_mut().players[P1];
            side.library.retain(|card| card.id != copy.id);
            side.hand.insert(
                0,
                CardInstance {
                    zone: Zone::Hand { player: P1 },
                    ..copy
                },
            );
            assert_eq!(held(&s), format!("+{first}/+{first} {{+{grown}/+{grown}}}"));
        }
    }

    /// The tallies both seats read on p1's Unit in lane 1, as "value/goal".
    fn tallied(s: &Scenario) -> Vec<String> {
        let shown = |view: Value, side: &str| {
            let tallies = view[side]["units"][0]["tallies"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            tallies
                .iter()
                .map(|tally| format!("{}/{}", tally["value"], tally["goal"]))
                .collect::<Vec<_>>()
        };
        let mine = shown(json!(s.view(P1)), "you");
        assert_eq!(mine, shown(json!(s.view(P2)), "opponent"));
        mine
    }

    #[test]
    fn r8855000_shawarmas_eaten_and_holds_spent_are_badges_on_the_unit() {
        for radiant in FACES {
            let mut s = duel(
                json!({
                    "field": [UNIT, card_spec("vainglorious-113", radiant)],
                    "backrow": [card_spec("stinkyscapeplus-061-1", radiant)],
                }),
                json!({}),
            );
            let packer = s.unit_at(P1, 2);
            assert_eq!(tallied(&s), Vec::<String>::new());
            assert_eq!(both(&s, &packer), "eats its next Shawarma {0/3}");
            s.end_turn();
            assert_eq!(tallied(&s), ["1/3"]);
            assert_eq!(both(&s, &packer), "eats its next Shawarma {1/3}");

            let mut s = duel(
                json!({
                    "field": ["stand-in (4) 1/30"],
                    "backrow": [card_spec("vainglorious-194", radiant)],
                }),
                json!({}),
            );
            assert_eq!(tallied(&s), Vec::<String>::new());
            let unit = s.unit_at(P1, 1);
            s.card_mut(&unit)
                .memory
                .insert("@halfHeld".to_string(), json!(true));
            assert!(
                jackioh_engine::damage_rules::half_held(s.card(&unit)),
                "the key a hold writes"
            );
            assert_eq!(tallied(&s), ["1/1"]);
        }
    }
}
