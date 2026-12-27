//! R767000, R9652001: the Disciple scripts issue #9652 replaced, each run only for the versions `KEPT_SCRIPTS` files it
//! under. Each took its Heroic card from the deck, else the graveyard, else made one (`add_wherever`, R7760011), and
//! while its controller had a Mighty one (`heroic_mighty`, R7760010) did something else instead.

use jackioh_engine::effects::for_rest_of_game;
use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

use crate::query::{disciple_of, heroic_cards, query};
use crate::scripts::vainglorious::{c096_heros_journey, c107_professors_pet, c124_songbird};

const MIHO: &str = "vainglorious-038";
const CATHERINE: &str = "vainglorious-044";
const VIOLA: &str = "vainglorious-054";
const YATES: &str = "vainglorious-069";
const THE_LAST_HERO: &str = "vainglorious-096-1";
const LYRA: &str = "vainglorious-106";
const MALENE: &str = "vainglorious-177";
/// VG #96.2's printed Armor, for the versions that declared no number.
const HEIR_ARMOR: i32 = 5;

fn take(def_id: &str, radiant: bool) -> Effect {
    add_wherever(AddWhereverArgs {
        def_id: def_id.to_string(),
        radiant: Some(radiant),
    })
}

/// The printed 1, or 2 on the Radiant face, for the versions that declared no number (`param_or`, R767000).
fn per_face(radiant: bool) -> i32 {
    if radiant { 2 } else { 1 }
}

fn both(face: fn(bool) -> Script) -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// `mighty`'s effects while its controller has a Mighty `heroic`; else the take, then `adds`'.
fn disciple(
    heroic: &'static str,
    radiant: bool,
    adds: fn(&mut EffectContext<'_>, bool) -> Vec<Effect>,
    mighty: fn(&mut EffectContext<'_>, bool) -> Vec<Effect>,
) -> Hook {
    hook(move |ctx| {
        if heroic_mighty(ctx.state, ctx.controller, heroic) {
            return mighty(ctx, radiant);
        }
        let mut effects = vec![take(heroic, radiant)];
        effects.extend(adds(ctx, radiant));
        effects
    })
}

/// VG #91.
pub fn coronation() -> CardScripts {
    both(|radiant| Script {
        cry: Some(hook(move |ctx| {
            let pool = query(&heroic_cards());
            let Some(heroic) = ctx.rng.pick(&pool).map(|def| def.id.clone()) else {
                return vec![];
            };
            let mut effects = vec![take(&heroic, radiant)];
            effects.extend(disciple_of(&heroic).map(|disciple| take(disciple, radiant)));
            effects
        })),
        ..Script::default()
    })
}

/// VG #96.
pub fn heros_journey() -> CardScripts {
    both(|radiant| c096_heros_journey::face(radiant, take))
}

/// VG #96.2: a Mighty hero made its controller immune to fatigue, the Radiant face with hero Armor.
pub fn heir_of_the_last_light() -> CardScripts {
    both(|radiant| Script {
        static_flags: Some(StaticFlags {
            cant_be_exiled: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(disciple(
            THE_LAST_HERO,
            radiant,
            |_, _| vec![exile_matching(json_as(json!({ "zones": ["library"] })))],
            |ctx, radiant| {
                let mut effects = vec![add_player_modifier(json_as(json!({
                    "mod": { "expiry": { "until": "never" }, "kind": "fatigueImmune" },
                })))];
                if radiant {
                    effects.push(gain_hero_armor(json_as(
                        json!({ "amount": param_or(&*ctx, "armor", HEIR_ARMOR) }),
                    )));
                }
                effects
            },
        )),
        ..Script::default()
    })
}

const MOUSE: &str = "vainglorious-097-1";
const COMPANION: &str = "vainglorious-097-2";
const ETERNAL_HUNT: &str = "eternalHunt";
/// The hunt's badge (R169).
const HUNT_LABEL: &str =
    "For the rest of the game, summon a MOUSE for your opponent at the start of their turn.";
const RADIANT_HUNT_LABEL: &str =
    "For the rest of the game, summon a Radiant MOUSE for your opponent at the start of their turn.";

fn mouse_for_opponent(radiant: bool) -> Effect {
    summon(json_as(
        json!({ "defId": MOUSE, "player": "enemy", "radiant": radiant }),
    ))
}

fn eternal_hunt(radiant: bool, amount: i32) -> Vec<Effect> {
    let mut effects = vec![damage_all(json_as(json!({
        "amount": amount,
        "side": "enemy",
        "heroes": false,
    })))];
    if radiant {
        effects.push(mouse_for_opponent(true));
    }
    effects.push(for_rest_of_game(json_as(json!({
        "step": ETERNAL_HUNT,
        "label": if radiant { RADIANT_HUNT_LABEL } else { HUNT_LABEL },
        "player": "enemy",
        "data": { "radiant": radiant },
    }))));
    effects.push(summon(json_as(json!({ "defId": COMPANION, "radiant": radiant }))));
    effects
}

/// VG #97: a hunt's mice, or the eternal hunt.
pub fn deathstalker_dario() -> CardScripts {
    both(|radiant| Script {
        cry: Some(disciple(
            YATES,
            radiant,
            |ctx, radiant| {
                (0..param_or(&*ctx, "mice", 3))
                    .map(|_| {
                        if radiant {
                            mouse_for_opponent(true)
                        } else {
                            add_to_hand(json_as(json!({ "defId": MOUSE })))
                        }
                    })
                    .collect()
            },
            |ctx, radiant| eternal_hunt(radiant, param_or(&*ctx, "damage", if radiant { 4 } else { 2 })),
        )),
        delayed: Some(hook(next_mouse)),
        ..Script::default()
    })
}

/// R7782006: at each of the opponent's turn starts, a MOUSE for the player whose turn starts; the face is carried
/// in the entry (R127).
fn next_mouse(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let radiant = ctx.data.get("radiant").and_then(Value::as_bool) == Some(true);
    let side = if ctx.state.active == ctx.controller {
        "self"
    } else {
        "enemy"
    };
    vec![summon(json_as(
        json!({ "defId": MOUSE, "player": side, "radiant": radiant }),
    ))]
}

const APPROPRIATIONS: &str = "classicplus-040";
const CULTURE: &str = "Culture";
/// "At a cost of (4)": Appropriations' X.
const CULTURE_X: i32 = 4;

/// VG #107.
pub fn professors_pet() -> CardScripts {
    both(|radiant| Script {
        cry: Some(disciple(
            LYRA,
            radiant,
            |ctx, radiant| {
                vec![c107_professors_pet::shuffle_books(param_or(
                    &*ctx,
                    "books",
                    if radiant { 6 } else { 3 },
                ))]
            },
            |_, radiant| {
                vec![cast_new(CastNewArgs {
                    def: CastNewDef::Def(CastDef {
                        def_id: APPROPRIATIONS.to_string(),
                        radiant: Some(radiant),
                    }),
                    radiant: None,
                    how: CastHow {
                        modes: Some(vec![CULTURE.to_string()]),
                        x: Some(CULTURE_X),
                        ..CastHow::default()
                    },
                })]
            },
        )),
        ..Script::default()
    })
}

const SHEEP: &str = "core-t-sheep";
/// Memory: the gained line.
const GUARD_KEY: &str = "guardsCatherine";

fn gains_the_guard(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let mut effects: Vec<Effect> = Vec::new();
    if radiant {
        let opponent = opponent_of(ctx.controller);
        effects.extend(
            zone_cards(ctx.state, opponent, OffFieldZone::Hand)
                .iter()
                .filter(|card| jackioh_engine::faces::card_type_of(ctx.state, card) == CardType::Unit)
                .map(|card| vanilla(json_as(json!({ "instanceId": card.id })))),
        );
    }
    effects.push(remember(json_as(json!({ "key": GUARD_KEY, "value": true }))));
    effects
}

/// R7782003: combat damage a friendly Catherine deals, on the opponent's turn, to the enemy Unit attacking her,
/// while this has the line; the Unit it struck.
fn attacker_struck(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::Damage {
        source_id: Some(source),
        target_id,
        combat: true,
        ..
    } = event
    else {
        return None;
    };
    let guards = ctx.live_self().is_some_and(|card| {
        card.memory.get(GUARD_KEY) == Some(&Value::Bool(true)) && card.zone.z() == ZoneName::Field
    });
    let catherine = find_instance(ctx.state, source)
        .is_some_and(|card| identity_of(&card.def_id) == CATHERINE && card.controller == ctx.controller);
    let attacker = find_instance(ctx.state, target_id).is_some_and(|card| {
        card.controller != ctx.controller
            && ctx.state.active == card.controller
            && card.zone.z() == ZoneName::Field
    });
    (guards && catherine && attacker).then(|| target_id.clone())
}

fn guard() -> TriggerDef {
    TriggerDef::new(
        "commander-guards-catherine",
        &[GameEventType::Damage],
        |ctx, event| {
            let Some(attacker) = attacker_struck(ctx, event) else {
                return vec![];
            };
            vec![forced_attack(json_as(json!({
                "attacker": { "of": "self" },
                "target": { "of": "instance", "instanceId": attacker },
            })))]
        },
    )
    .with_when(|ctx, event| attacker_struck(ctx, event).is_some())
}

/// VG #123: two Sheep Tokens, or the line that strikes Catherine's attacker.
pub fn commander_of_the_guard() -> CardScripts {
    both(|radiant| Script {
        cry: Some(disciple(
            CATHERINE,
            radiant,
            |ctx, _| {
                (0..param_or(&*ctx, "sheep", 2))
                    .map(|_| summon(json_as(json!({ "defId": SHEEP }))))
                    .collect()
            },
            gains_the_guard,
        )),
        triggers: vec![guard()],
        preview: Some(crate::live_counts::gained(
            "this attacks her attacker too",
            GUARD_KEY,
        )),
        ..Script::default()
    })
}

fn songbird_face(radiant: bool, casts: bool) -> Script {
    let cry = disciple(
        VIOLA,
        radiant,
        |_, _| vec![c124_songbird::choose_note()],
        |ctx, radiant| {
            let count = param_or(&*ctx, "notes", per_face(radiant));
            let cost = param_or(&*ctx, "setCost", 0);
            [c124_songbird::HARMONY_NOTE, c124_songbird::DISCORD_NOTE]
                .into_iter()
                .flat_map(|note| (0..count).map(move |i| (note, radiant && i == count - 1)))
                .map(|(note, radiant_note)| {
                    add_to_hand(json_as(
                        json!({ "defId": note, "radiant": radiant_note, "costOverride": cost }),
                    ))
                })
                .collect()
        },
    );
    c124_songbird::face(radiant, casts, cry)
}

/// VG #124: a Mighty Viola added the Notes at (0).
pub fn songbird() -> CardScripts {
    both(|radiant| songbird_face(radiant, false))
}

/// VG #124 before #9131, which cast the Note chosen.
pub fn songbird_before_9131() -> CardScripts {
    both(|radiant| songbird_face(radiant, true))
}

/// Memory: the Death was gained.
const DEATH_KEY: &str = "maleneDeath";

fn attendant_cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let graveyard = zone_cards(ctx.state, ctx.controller, OffFieldZone::Graveyard);
    if graveyard.iter().any(|card| identity_of(&card.def_id) == MALENE) {
        return vec![add_cost_rule(json_as(json!({
            "player": "enemy",
            "rule": { "types": ["Unit"], "amount": param_or(&*ctx, "tax", per_face(radiant)) },
            "lasts": "theirNextTurn",
        })))];
    }
    vec![
        take(MALENE, radiant),
        remember(json_as(json!({ "key": DEATH_KEY, "value": true }))),
    ]
}

/// R7782002: each Malene its controller holds in hand or deck costs less, for good.
fn attendant_death(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    if !ctx
        .self_
        .as_ref()
        .is_some_and(|me| crate::live_counts::remembers_true(me, DEATH_KEY))
    {
        return vec![];
    }
    let (hand, library) = (
        zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand),
        zone_cards(ctx.state, ctx.controller, OffFieldZone::Library),
    );
    let discount = param_or(&*ctx, "discount", per_face(radiant));
    hand.iter()
        .chain(library.iter())
        .filter(|card| identity_of(&card.def_id) == MALENE)
        .map(|card| {
            set_cost_mod(json_as(json!({
                "target": { "of": "instance", "instanceId": card.id },
                "amount": -discount,
            })))
        })
        .collect()
}

/// VG #178: the surcharge from the Cry with a Malene in the graveyard, else the Death gained.
pub fn manor_attendant() -> CardScripts {
    both(|radiant| Script {
        cry: Some(hook(move |ctx| attendant_cry(ctx, radiant))),
        death: Some(hook(move |ctx| attendant_death(ctx, radiant))),
        // R8394000: the Death only on the Disciple branch.
        death_when: Some(read_hook(|args| {
            args.self_.memory.get(DEATH_KEY) == Some(&Value::Bool(true))
        })),
        preview: Some(crate::live_counts::gained("gain", DEATH_KEY)),
        ..Script::default()
    })
}

const MINIONS_FOOT: &str = "vainglorious-019";
/// R7782001: the turns the Mighty branch's Unit sleeps, waking at the start of its controller's next turn.
const DORMANT_TURNS: i32 = 1;

/// VG #179: a Minion's Foot, or a random Dormant Unit.
pub fn miho_main() -> CardScripts {
    both(|radiant| Script {
        cry: Some(disciple(
            MIHO,
            radiant,
            |_, _| vec![summon(json_as(json!({ "defId": MINIONS_FOOT })))],
            |_, radiant| {
                vec![summon_random_with(json_as(json!({
                    "query": { "type": "Unit" },
                    "radiant": radiant,
                    "dormantTurns": DORMANT_TURNS,
                })))]
            },
        )),
        ..Script::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mark_mighty;
    use crate::testing::*;

    /// A script a replay keeps.
    type Kept = fn() -> CardScripts;

    const DARIO: &str = "vainglorious-097";
    const PET: &str = "vainglorious-107";
    const COMMANDER: &str = "vainglorious-123";
    const SONGBIRD: &str = "vainglorious-124";
    const ATTENDANT: &str = "vainglorious-178";
    const MIHO_MAIN: &str = "vainglorious-179";
    const HEIR: &str = "vainglorious-096-2";
    const CORONATION: &str = "vainglorious-091";
    const JOURNEY: &str = "vainglorious-096";

    /// `id`'s script of then on both faces, p1 holding it, with `held` in hand and a 1/9 across from it. Mighty
    /// marks `held`'s first.
    fn played(
        id: &str,
        kept: Kept,
        heroic: Option<&str>,
        check: impl Fn(&mut Scenario, bool),
    ) {
        crate::under_kept(id, kept(), || {
            for radiant in [false, true] {
                let mut hand = vec![json!({ "def": id, "radiant": radiant })];
                hand.extend(heroic.map(|heroic| json!({ "def": heroic })));
                let mut s = scenario(json!({
                    "p1": { "hand": hand, "mana": 10, "library": filler(4) },
                    "p2": { "hand": ["stand-in (2) 5/5"], "field": ["stand-in (1) 1/9"], "library": filler(6) },
                }));
                if let Some(heroic) = heroic {
                    mark_mighty(&mut s, P1, heroic);
                }
                s.play(id, json!({}));
                check(&mut s, radiant);
            }
        });
    }

    fn mice_on(s: &Scenario, seat: PlayerId) -> usize {
        (1..=5)
            .filter_map(|lane| s.unit(seat, lane))
            .filter(|card| card.def_id == MOUSE)
            .count()
    }

    /// R8855000: the two that could gain a line checked it once gained.
    #[test]
    fn r8855000_a_gained_line_was_checked_and_one_not_gained_was_not() {
        let gains: [(&str, Kept, &str); 2] = [
            (COMMANDER, commander_of_the_guard, GUARD_KEY),
            (ATTENDANT, manor_attendant, DEATH_KEY),
        ];
        for (id, kept, key) in gains {
            crate::under_kept(id, kept(), || {
                let mut s = scenario(json!({
                    "p1": { "field": [{ "def": id, "lane": 1 }], "library": filler(4) },
                    "p2": { "library": filler(4) },
                }));
                let card = s.unit_at(P1, 1);
                assert!(crate::preview_seen(&s, P1, &card.id).is_empty(), "{id}");
                s.card_mut(&card).memory.insert(key.to_string(), json!(true));
                assert_eq!(crate::preview_seen(&s, P1, &card.id).len(), 1, "{id}");
            });
        }
    }

    /// R7760011: each took its Heroic card out of the deck, turned Radiant by a Radiant Disciple.
    #[test]
    fn r7760011_each_disciple_takes_its_heroic_card_from_the_deck() {
        let disciples: [(&str, &str, Kept); 7] = [
            (HEIR, THE_LAST_HERO, heir_of_the_last_light),
            (DARIO, YATES, deathstalker_dario),
            (PET, LYRA, professors_pet),
            (COMMANDER, CATHERINE, commander_of_the_guard),
            (SONGBIRD, VIOLA, songbird),
            (ATTENDANT, MALENE, manor_attendant),
            (MIHO_MAIN, MIHO, miho_main),
        ];
        for (id, heroic, kept) in disciples {
            crate::under_kept(id, kept(), || {
                for radiant in [false, true] {
                    let mut s = scenario(json!({
                        "p1": { "hand": [{ "def": id, "radiant": radiant }], "mana": 10, "library": [FILLER, heroic, FILLER] },
                        "p2": { "library": filler(4) },
                    }));
                    let taken = s.card(heroic).id.clone();
                    s.play(id, json!({}));
                    let hers = s.card(taken.as_str());
                    assert!(
                        matches!(hers.zone, Zone::Hand { .. }) && hers.radiant == radiant,
                        "{id}"
                    );
                }
            });
        }
    }

    #[test]
    fn r7782000_coronation_and_the_journey_took_theirs_from_the_deck() {
        for (id, kept, taken) in [
            (CORONATION, coronation as Kept, 2),
            (JOURNEY, heros_journey, 1),
        ] {
            crate::under_kept(id, kept(), || {
                let library: Vec<&str> = crate::query::DISCIPLE_OF
                    .iter()
                    .flat_map(|(heroic, disciple)| [*heroic, *disciple])
                    .collect();
                let mut s = scenario(json!({
                    "p1": { "hand": [id], "mana": 10, "library": library },
                    "p2": { "library": filler(4) },
                }));
                s.play(id, json!({}));
                assert_eq!(s.pile(P1, "library").len(), library.len() - taken, "{id}");
            });
        }
    }

    #[test]
    fn r7760010_beside_a_mighty_last_hero_the_heir_makes_you_immune_to_fatigue() {
        played(HEIR, heir_of_the_last_light, Some(THE_LAST_HERO), |s, _| {
            assert!(jackioh_engine::draw::fatigue_immune(s.state(), P1));
            assert_eq!(def_ids(&s.hand(P1)), [THE_LAST_HERO], "none added");
            assert_eq!(s.pile(P1, "library").len(), 4, "the deck stays");
        });
    }

    #[test]
    fn r7782006_dario_hunts_or_with_a_mighty_yates_hunts_for_the_rest_of_the_game() {
        played(DARIO, deathstalker_dario, None, |s, radiant| {
            let held = s.hand(P1).iter().filter(|card| card.def_id == MOUSE).count();
            assert_eq!((held, mice_on(s, P2)), if radiant { (0, 3) } else { (3, 0) });
        });
        played(DARIO, deathstalker_dario, Some(YATES), |s, radiant| {
            assert_eq!(s.unit_at(P2, 1).damage, if radiant { 4 } else { 2 });
            assert_eq!(mice_on(s, P2), usize::from(radiant));
            assert!(
                s.state()
                    .players
                    .p1
                    .backrow
                    .iter()
                    .flatten()
                    .any(|card| card.def_id == COMPANION)
            );
            s.end_turn();
            assert_eq!(
                mice_on(s, P2),
                usize::from(radiant) + 1,
                "one at their turn start"
            );
        });
    }

    #[test]
    fn r7782007_beside_a_mighty_lyra_the_pet_casts_appropriations() {
        played(PET, professors_pet, Some(LYRA), |s, _| {
            assert!(s.state().pending.is_none(), "no mode or X asked");
            let cast = s
                .events_of("cardResolved")
                .iter()
                .filter(|event| js(event)["defId"] == APPROPRIATIONS)
                .count();
            assert_eq!(cast, 1);
        });
    }

    #[test]
    fn r7782003_the_commander_summons_sheep_or_strikes_catherines_attacker() {
        played(COMMANDER, commander_of_the_guard, None, |s, _| {
            assert_eq!(
                (1..=5)
                    .filter_map(|lane| s.unit(P1, lane))
                    .filter(|card| card.def_id == SHEEP)
                    .count(),
                2
            );
        });
        crate::under_kept(COMMANDER, commander_of_the_guard(), || {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": COMMANDER, "radiant": radiant }], "mana": 10, "library": filler(4), "field": [{ "def": CATHERINE, "lane": 3 }] },
                    "p2": { "hand": ["stand-in (2) 5/5"], "field": [{ "def": "stand-in (1) 3/9", "lane": 3 }], "library": filler(4) },
                }));
                mark_mighty(&mut s, P1, CATHERINE);
                s.play(COMMANDER, json!({}));
                assert_eq!(s.hand(P2)[0].vanilla, radiant);
                s.end_turn();
                let (attacker, catherine) = (s.unit_at(P2, 3).id.clone(), s.unit_at(P1, 3).id.clone());
                s.attack(&attacker, &catherine);
                let commander = s.unit_at(P1, 1).id.clone();
                let hits = s
                    .events_of("damage")
                    .iter()
                    .filter(|event| {
                        js(event)["sourceId"] == commander.as_str()
                            && js(event)["targetId"] == attacker.as_str()
                    })
                    .count();
                assert_eq!(hits, 1);
            }
        });
    }

    #[test]
    fn r7782004_beside_a_mighty_viola_the_songbird_adds_free_notes() {
        played(SONGBIRD, songbird, Some(VIOLA), |s, radiant| {
            let notes: Vec<i32> = s
                .hand(P1)
                .iter()
                .filter(|card| card.def_id != VIOLA)
                .map(|card| jackioh_engine::mana::effective_cost(s.state(), card, Default::default()))
                .collect();
            assert_eq!(notes, vec![0; if radiant { 4 } else { 2 }]);
        });
    }

    #[test]
    fn r767000_before_9131_the_songbird_cast_the_chosen_note() {
        played(SONGBIRD, songbird_before_9131, None, |s, _| {
            s.answer(pick::mode("discord"));
            assert_eq!(def_ids(&s.hand(P1)), [VIOLA], "no Note added");
            let cast = s
                .events_of("cardResolved")
                .iter()
                .filter(|event| js(event)["defId"] == c124_songbird::DISCORD_NOTE)
                .count();
            assert_eq!(cast, 1);
        });
    }

    #[test]
    fn r7782002_the_attendant_taxes_from_its_cry_or_lowers_a_malene_in_the_deck_too() {
        const KILL: &str = "core-016"; // Hit Job: the removal
        crate::under_kept(ATTENDANT, manor_attendant(), || {
            for (radiant, by) in [(false, 1), (true, 2)] {
                let board = |graveyard: Value| {
                    scenario(json!({
                        "p1": { "hand": [{ "def": ATTENDANT, "radiant": radiant }, KILL], "mana": 10, "library": [MALENE, MALENE, FILLER], "graveyard": graveyard },
                        "p2": { "hand": ["stand-in (3) 2/2"], "library": filler(4) },
                    }))
                };
                let mut s = board(json!([MALENE]));
                s.play(ATTENDANT, json!({}));
                s.end_turn();
                let unit = s.hand(P2)[0].clone();
                assert_eq!(
                    jackioh_engine::mana::effective_cost(s.state(), &unit, Default::default()),
                    3 + by
                );
                let mut s = board(json!([]));
                s.play(ATTENDANT, json!({}));
                let attendant = s.unit_at(P1, 1);
                s.play(KILL, pick::targets(pick::instance(&attendant)));
                let left: Vec<i32> = s
                    .pile(P1, "library")
                    .iter()
                    .filter(|card| card.def_id == MALENE)
                    .map(|card| card.cost_mod)
                    .collect();
                assert_eq!(left, [-by]);
            }
        });
    }

    #[test]
    fn r7782001_beside_a_mighty_miho_her_main_summons_a_dormant_unit() {
        played(MIHO_MAIN, miho_main, Some(MIHO), |s, _| {
            let turns: Vec<Option<i32>> = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|card| card.def_id != MIHO_MAIN)
                .map(|card| card.slumber.as_ref().and_then(|slumber| slumber.turns))
                .collect();
            assert_eq!(turns, [Some(DORMANT_TURNS)]);
        });
    }
}
