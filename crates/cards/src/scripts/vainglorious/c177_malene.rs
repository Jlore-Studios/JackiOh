//! SPEC §8.16 VG #177 Malene (R5865100, R5865020, R5865403, R7758000, R7760030, R7782010, R7782012, R8394000,
//! R8513000, R767000; §6.3, R1174000). Heroic (E3), Mighty when played by Flashback (E9's `flashback` term, R7760030).
//! Options, by key: Light Ribbons and Shadow Tendrils hit 4 different random enemy Units, on the field
//! (`damage`, then a Freeze or Fragile that a dead one passes) or in the opponent's hand (`hit_hand_unit`: a
//! Health loss, and a Freeze it lands with, R7782010); Royal
//! Amnesty buffs her; Wicked Escapade grants Reborn and a Choose one of the other three, remembered and run
//! at her Death (Royal Amnesty there doing nothing), with its `heroicOption` cue (R10019000). Radiant prints
//! Disenchant (catalog data, R7760020).

use indexmap::IndexMap;
use jackioh_engine::effects::{HitHandUnitArgs, chosen_options, choose_mode, hit_hand_unit, remember};
use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

use crate::live_counts::{on_field, worded};

pub const ID: &str = "vainglorious-177";

const RIBBONS: &str = "lightRibbons";
const TENDRILS: &str = "shadowTendrils";
const AMNESTY: &str = "royalAmnesty";
const ESCAPADE: &str = "wickedEscapade";
const OPTIONS: [&str; 4] = [RIBBONS, TENDRILS, AMNESTY, ESCAPADE];

const HITS: i32 = 4;
/// The printed numbers of a catalog that declares none.
#[derive(Clone, Copy)]
struct Printed {
    damage: i32,
    buff: i32,
}
const PRINTED: Printed = Printed { damage: 3, buff: 3 };
const PRINTED_BEFORE_9131: Printed = Printed { damage: 4, buff: 4 };
const ESCAPADE_STEP: &str = "escapade";
/// Memory: the option her Death runs.
const ESCAPADE_KEY: &str = "escapadeDeath";
/// What Wicked Escapade Discovers, by id and name.
const ESCAPADE_PICKS: [(&str, &str); 3] =
    [(RIBBONS, "Light Ribbons"), (TENDRILS, "Shadow Tendrils"), (AMNESTY, "Royal Amnesty")];

fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

/// 4 different random enemy Units, on the field or in the opponent's hand, each hit; `freeze` or Fragile after.
fn hits(ctx: &mut EffectContext<'_>, hit_damage: i32, freeze_them: bool) -> Vec<Effect> {
    let (count, amount) = (param_or(&*ctx, "hits", HITS), param_or(&*ctx, "damage", hit_damage));
    let enemy = opponent_of(ctx.controller);
    let mut pool: Vec<(String, bool)> =
        active_units_of(ctx.state, enemy).into_iter().map(|card| (card.id.clone(), false)).collect();
    pool.extend(
        zone_cards(ctx.state, enemy, OffFieldZone::Hand)
            .iter()
            .filter(|card| jackioh_engine::faces::card_type_of(ctx.state, card) == CardType::Unit)
            .map(|card| (card.id.clone(), true)),
    );
    let mut effects = Vec::new();
    for (id, in_hand) in ctx.rng.shuffle(&pool).into_iter().take(usize::try_from(count).unwrap_or(0)) {
        if in_hand {
            effects.push(hit_hand_unit(HitHandUnitArgs {
                instance_id: id,
                amount,
                freeze: freeze_them.then_some(true),
                keyword: (!freeze_them).then_some(Keyword::Fragile),
            }));
            continue;
        }
        effects.push(damage(json_as(json!({ "to": instance(&id), "amount": amount }))));
        effects.push(if freeze_them {
            freeze(json_as(json!({ "target": instance(&id) })))
        } else {
            grant_keyword(json_as(json!({ "target": instance(&id), "keyword": { "kind": "Fragile" } })))
        });
    }
    effects
}

fn option_effects(ctx: &mut EffectContext<'_>, option: &str, printed: Printed) -> Vec<Effect> {
    match option {
        RIBBONS => hits(ctx, printed.damage, true),
        TENDRILS => hits(ctx, printed.damage, false),
        AMNESTY => {
            let stats = param_or(&*ctx, "buff", printed.buff);
            vec![
                buff(json_as(json!({ "target": { "of": "self" }, "attack": stats, "health": stats }))),
                grant_keyword(json_as(json!({ "target": { "of": "self" }, "keyword": { "kind": "Divine Shield" } }))),
            ]
        }
        ESCAPADE => vec![
            grant_keyword(json_as(json!({ "target": { "of": "self" }, "keyword": { "kind": "Reborn" } }))),
            choose_mode(ChooseModeArgs {
                options: ESCAPADE_PICKS.map(|(option, _)| option.to_string()).to_vec(),
                step: ESCAPADE_STEP.to_string(),
                labels: Some(ESCAPADE_PICKS.map(|(option, name)| (option.to_string(), name.to_string())).into()),
                ..ChooseModeArgs::default()
            }),
        ],
        _ => vec![],
    }
}

fn cry(ctx: &mut EffectContext<'_>, printed: Printed) -> Vec<Effect> {
    let chosen = heroic_options(ctx, &OPTIONS);
    let mighty = mighty(ctx);
    let mut effects = Vec::new();
    for option in chosen {
        effects.push(option_cue(&option, mighty));
        effects.extend(option_effects(ctx, &option, printed));
    }
    effects
}

/// R7782010: Wicked Escapade's pick, run at her Death; Royal Amnesty has nothing to land on (R7782012).
/// R10019000: the pick's cue first, so its pop-up shows.
fn death(ctx: &mut EffectContext<'_>, printed: Printed) -> Vec<Effect> {
    let picked = ctx
        .self_
        .as_ref()
        .and_then(|me| me.memory.get(ESCAPADE_KEY))
        .and_then(Value::as_str)
        .map(str::to_string);
    match picked {
        Some(option) if option != AMNESTY => {
            let mut effects = vec![option_cue(&option, false)];
            effects.extend(option_effects(ctx, &option, printed));
            effects
        }
        _ => vec![],
    }
}

/// R8855000: the option her Death runs, by name, a pick §10.6 tells her controller alone; Royal Amnesty runs nothing there.
fn promised() -> PreviewHook {
    on_field(|ctx| {
        let kept = ctx.self_.memory.get(ESCAPADE_KEY).and_then(Value::as_str);
        let named = kept.and_then(|kept| ESCAPADE_PICKS.iter().find(|(option, _)| *option == kept));
        named.map(|(_, name)| worded("to gain as a Death", 1, name.to_string()))
    })
}

fn face(printed: Printed) -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": { "flashback": true } }))),
        cry: Some(hook(move |ctx| cry(ctx, printed))),
        death: Some(hook(move |ctx| death(ctx, printed))),
        // R8394000: the Death once Wicked Escapade's pick is kept.
        death_when: Some(read_hook(|args| args.self_.memory.contains_key(ESCAPADE_KEY))),
        resume: IndexMap::from([(
            ESCAPADE_STEP,
            hook(|ctx| match chosen_options(ctx).into_iter().next() {
                Some(option) => vec![remember(json_as(json!({ "key": ESCAPADE_KEY, "value": option })))],
                None => vec![],
            }),
        )]),
        preview: Some(promised()),
        preview_private: true,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(PRINTED),
        radiant: face(PRINTED),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(PRINTED_BEFORE_9131),
        radiant: face(PRINTED_BEFORE_9131),
    }
}

/// R767000, R8513000.
pub fn script_before_8513() -> CardScripts {
    optional_mighty(script_before_9131())
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use jackioh_engine::effects::FREEZE_ON_LANDING;
    use jackioh_engine::heroic::MIGHTY;

    use super::{AMNESTY, ESCAPADE, ID, PRINTED, RIBBONS, TENDRILS, script_before_8513};

    const BIG: &str = "stand-in (5) 2/9";
    const SMALL: &str = "stand-in (1) 1/3";
    const KILL: &str = "core-016"; // Hit Job: the removal

    fn played(radiant: bool, option: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KILL], "mana": 10, "library": filler(4) },
            "p2": { "field": [BIG, BIG], "hand": [BIG, SMALL], "mana": 10, "library": filler(4) },
        }));
        s.play(ID, json!({ "modes": [option] }));
        s
    }

    fn ribbons_hit_four_and_freeze_survivors(radiant: bool) {
        let s = played(radiant, RIBBONS);
        for lane in [1, 2] {
            let unit = s.unit_at(P2, lane);
            assert_eq!(unit.damage, PRINTED.damage);
            assert!(unit.frozen.is_some(), "a survivor on the field is Frozen");
        }
        let hand = s.hand(P2);
        let big = hand.iter().find(|card| card.def_id == BIG).expect("the 9-Health card survives");
        assert_eq!(big.buffs.health, -PRINTED.damage, "its Health lowered, carried as it lands");
        assert_eq!(big.damage, 0, "damage is field state (R78)");
        assert_eq!(big.memory.get(FREEZE_ON_LANDING), Some(&Value::Bool(true)), "it lands Frozen");
        assert!(hand.iter().all(|card| card.def_id != SMALL), "the 3-Health card is destroyed in hand");
        assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == SMALL), "and discarded");
    }

    /// R7782010: Shadow Tendrils' survivors, on the field and in hand, gain Fragile.
    fn tendrils_give_survivors_fragile(radiant: bool) {
        let s = played(radiant, TENDRILS);
        let fragile = |card: &CardInstance| card.granted_keywords.contains(&Keyword::Fragile);
        assert!(fragile(&s.unit_at(P2, 1)) && fragile(&s.unit_at(P2, 2)));
        let big = s.hand(P2).into_iter().find(|card| card.def_id == BIG).expect("survives");
        assert!(fragile(&big));
    }

    /// R7760030: her Flashback play from the graveyard is offered Mighty and runs every option.
    fn flashback_play_is_mighty(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "graveyard": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "field": [BIG, BIG], "hand": [BIG, SMALL], "library": filler(4) },
        }));
        let malene = s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == ID).expect("Malene");
        let mighty = legal_actions(s.state(), P1)
            .into_iter()
            .find(|action| {
                matches!(action, ActionBody::Play { instance_id, embiggen: Some(true), .. } if *instance_id == malene.id)
            })
            .expect("her Mighty Flashback play is offered");
        s.act(mighty, P1, "Malene's Mighty Flashback play");
        s.answer(pick::mode(AMNESTY));
        let on_field = s.unit_at(P1, 1);
        assert!(on_field.granted_keywords.contains(&Keyword::Reborn), "Wicked Escapade ran");
        assert_eq!(on_field.buffs.health, 3, "Royal Amnesty ran");
        assert!(s.unit_at(P2, 1).damage > 0, "the hits ran");
    }

    fn flashback_only_mighty_hand_only_normal(radiant: bool) {
        let s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        assert_eq!(embiggens_in(s.state(), P1, &s.card(ID).id), vec![false], "in hand");
        let mut s = scenario(json!({
            "p1": { "graveyard": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "field": [BIG], "library": filler(4) },
        }));
        let id = s.card(ID).id.clone();
        assert_eq!(embiggens_in(s.state(), P1, &id), vec![true], "her Flashback play");
        let mighty = plays_in(s.state(), P1, &id).remove(0);
        let ActionBody::Play { embiggen, modes, .. } = &mighty else { panic!("a play") };
        assert_eq!((*embiggen, modes.clone()), (Some(true), Some(vec![MIGHTY.to_string()])));
        for normal in [Some(false), None] {
            let mut refused = mighty.clone();
            if let ActionBody::Play { embiggen, modes, .. } = &mut refused {
                *embiggen = normal;
                *modes = Some(vec![AMNESTY.to_string()]);
            }
            s.expect_refused_with(|s| s.act(refused, P1, "Malene's normal Flashback play"), "is played Mighty now");
        }
        s.act(mighty, P1, "Malene's Mighty Flashback play");
        s.answer(pick::mode(AMNESTY));
        assert_eq!(s.unit_at(P1, 1).buffs.health, 3, "Royal Amnesty ran");
    }

    #[test]
    fn r8513000_the_script_kept_for_before_8513_offers_the_choice() {
        crate::under_kept(ID, script_before_8513(), || {
            let mut s = scenario(json!({
                "p1": { "graveyard": [{ "def": ID }], "mana": 10, "library": filler(4) },
                "p2": { "library": filler(4) },
            }));
            let id = s.card(ID).id.clone();
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false, true]);
            let normal = plays_in(s.state(), P1, &id)
                .into_iter()
                .find(|action| {
                    matches!(action, ActionBody::Play { modes: Some(modes), .. } if modes == &vec![AMNESTY.to_string()])
                })
                .expect("her normal Royal Amnesty play");
            s.act(normal, P1, "Malene's normal Flashback play");
            assert_eq!(s.unit_at(P1, 1).buffs.health, 3, "the number of its own printing, 3 since issue #9131");
        });
    }

    /// The options cued since `from`, with each cue's Mighty mark.
    fn cues(s: &Scenario, from: usize) -> Vec<(String, Option<bool>)> {
        s.events()[from..]
            .iter()
            .filter_map(|event| match event {
                GameEvent::HeroicOption { option, mighty, .. } => Some((option.clone(), *mighty)),
                _ => None,
            })
            .collect()
    }

    fn death_cues_the_option_it_runs(radiant: bool) {
        for (option, expected) in
            [(RIBBONS, vec![(RIBBONS.to_string(), None)]), (TENDRILS, vec![(TENDRILS.to_string(), None)]), (AMNESTY, vec![])]
        {
            let mut s = played(radiant, ESCAPADE);
            s.answer(pick::mode(option));
            let malene = s.unit_at(P1, 1);
            s.state_mut().players[P1].mana.current = 10;
            let from = s.events().len();
            s.play(KILL, pick::targets(pick::instance(&malene)));
            assert_eq!(cues(&s, from), expected, "{option}");
        }
    }

    fn shows_death(s: &Scenario) -> Option<bool> {
        view_for(s.state(), P2).opponent.units[0].as_ref().expect("Malene in lane 1").has_death
    }

    mod base {
        use super::*;

        #[test]
        fn r8513000_her_flashback_play_is_only_mighty_and_her_hand_play_only_normal() {
            flashback_only_mighty_hand_only_normal(false);
        }

        #[test]
        fn r8394000_her_view_marks_a_death_only_once_wicked_escapade_gave_it() {
            assert_eq!(shows_death(&played(false, RIBBONS)), None, "another pick leaves her no Death");
            assert_eq!(shows_death(&played(false, AMNESTY)), None);
            let mut s = played(false, ESCAPADE);
            s.answer(pick::mode(RIBBONS));
            assert_eq!(shows_death(&s), Some(true), "Wicked Escapade's Death is hers");
        }

        #[test]
        fn r7782010_light_ribbons_hits_field_and_hand_and_freezes_survivors() {
            ribbons_hit_four_and_freeze_survivors(false);
        }

        #[test]
        fn r7782010_an_immutable_hand_unit_is_unchanged() {
            const STONE: &str = "stand-in (5) 2/9 Immutable";
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID }], "mana": 10, "library": filler(4) },
                "p2": { "hand": [STONE], "library": filler(4) },
            }));
            s.play(ID, json!({ "modes": [RIBBONS] }));
            let stone = s.hand(P2).into_iter().find(|card| card.def_id == STONE).expect("survives");
            assert_eq!(stone.buffs.health, 0);
            assert!(stone.memory.get(FREEZE_ON_LANDING).is_none());
        }

        #[test]
        fn r7782010_a_frozen_hand_survivor_lands_frozen() {
            let mut s = played(false, RIBBONS);
            s.end_turn();
            s.state_mut().players[P2].mana.current = 10;
            let big = s.hand(P2).into_iter().find(|card| card.def_id == BIG).expect("survives");
            s.play(&big.id, json!({}));
            let landed = s.card(&big.id);
            assert!(landed.frozen.is_some(), "Frozen as it lands");
            assert!(landed.memory.get(FREEZE_ON_LANDING).is_none(), "the mark is spent");
        }

        #[test]
        fn r7782010_shadow_tendrils_gives_survivors_fragile() {
            tendrils_give_survivors_fragile(false);
        }

        #[test]
        fn r7760030_her_base_flashback_play_is_mighty_and_runs_every_option() {
            flashback_play_is_mighty(false);
        }

        #[test]
        fn royal_amnesty_gives_her_3_3_and_divine_shield() {
            let s = played(false, AMNESTY);
            let malene = s.unit_at(P1, 1);
            assert_eq!(malene.buffs.attack, 3);
            assert_eq!(malene.buffs.health, 3);
            assert!(malene.granted_keywords.contains(&Keyword::DivineShield));
        }

        #[test]
        fn r7782010_wicked_escapade_runs_its_pick_at_her_death() {
            let mut s = played(false, ESCAPADE);
            s.answer(pick::mode(RIBBONS));
            let malene = s.unit_at(P1, 1);
            assert!(malene.granted_keywords.contains(&Keyword::Reborn));
            assert_eq!(s.unit_at(P2, 1).damage, 0, "nothing yet");
            s.play(KILL, pick::targets(pick::instance(&malene)));
            assert_eq!(s.unit_at(P2, 1).damage, PRINTED.damage, "her Death ran Light Ribbons");
        }

        #[test]
        fn r10019000_her_death_cues_the_option_it_runs() {
            death_cues_the_option_it_runs(false);
        }

        #[test]
        fn r7782012_royal_amnesty_at_her_death_leaves_her_card_clean() {
            let mut s = played(false, ESCAPADE);
            s.answer(pick::mode(AMNESTY));
            let malene = s.unit_at(P1, 1);
            s.state_mut().players[P1].mana.current = 10;
            s.play(KILL, pick::targets(pick::instance(&malene)));
            let card = s.card(&malene.id);
            assert_eq!((card.buffs.attack, card.buffs.health), (0, 0), "no +3/+3: {card:?}");
            assert!(!card.granted_keywords.contains(&Keyword::DivineShield), "no Divine Shield");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8513000_her_radiant_flashback_play_is_only_mighty_and_her_hand_play_only_normal() {
            flashback_only_mighty_hand_only_normal(true);
        }

        #[test]
        fn r7782010_radiant_light_ribbons_hits_field_and_hand() {
            ribbons_hit_four_and_freeze_survivors(true);
        }

        #[test]
        fn r7760030_her_flashback_play_is_mighty_and_runs_every_option() {
            flashback_play_is_mighty(true);
        }

        #[test]
        fn r7782010_radiant_shadow_tendrils_gives_survivors_fragile() {
            tendrils_give_survivors_fragile(true);
        }

        #[test]
        fn r10019000_her_radiant_death_cues_the_option_it_runs() {
            death_cues_the_option_it_runs(true);
        }

        #[test]
        fn r7760020_radiant_has_disenchant() {
            assert!(
                card_def(ID).radiant.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Disenchant)
            );
        }
    }
}
