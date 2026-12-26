//! SPEC §8.12 S+ #160 Icarus (§6.1, §6.3, E35, R1420, R3535000, R3537001, R5966000, R767000).
//! Immune to Spells (E35) is catalog data: no Spell picks it, while its own Cry and Activate are no Spell's.
//! Tribute 2 is the play validator's (R101, R366). The Cry is `equip_picks` (R1841002, R1862002): one Discover
//! of three from the Weapon-tagged cards of the rarity, the pool naming its set (R1420), the pick fused into
//! this with its Activate (R1751000), wearing its host's face (R77). The Activate, once a turn (R384, R1857003),
//! summons S+ #60 Radi (Radiant on the Radiant face) into the leftmost open zone (R64, R688) and triggers its
//! Cry as if played (R411): its Discover is asked, its Weapon equipped into the Radi. R3537001: offered while
//! the Radi has a zone to enter (R430); a Radi is no Flying Unit, so a full unit row has none (R2248000).

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-160";

const RADI: &str = "stinkyscapeplus-060";

const TRIBUTE: i32 = 2;
const TRIBUTE_BEFORE_9280: i32 = 3;

const USES: i32 = 1;

const PICKS: i32 = 1;

fn radi_cry() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| {
            summoned_so_far(ctx)
                .into_iter()
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| identity_of(&card.def_id) == RADI))
                .collect()
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

fn summon_radi(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: "summonRadi".to_string(),
        label: if radiant {
            "Summon a Radiant Radi".to_string()
        } else {
            "Summon a Radi".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        // R430, R64, R688, R5966000: a Radi has its whole fit to enter, or the Activate is not offered.
        can_activate: Some(condition_hook(move |c| summon_lands_for(c.state, c.controller, RADI, radiant))),
        has: None,
        run: hook(move |_ctx| vec![summon(json_as(json!({ "defId": RADI, "radiant": radiant }))), radi_cry()]),
    }
}

fn arm(radiant: bool, rarity: Rarity, tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        activations: vec![summon_radi(radiant)],
        cry: Some(hook(move |_ctx| {
            vec![equip_picks(json_as(json!({
                "query": { "set": SetName::StinkyscapePlus, "tags": [Tag::Weapon], "rarity": rarity },
                "times": PICKS,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: arm(false, Rarity::Epic, TRIBUTE),
        radiant: arm(true, Rarity::Legendary, TRIBUTE),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: arm(false, Rarity::Epic, TRIBUTE_BEFORE_9280),
        radiant: arm(true, Rarity::Legendary, TRIBUTE_BEFORE_9280),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::effects::EQUIP_PICK_STEP;
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    const CRYO: &str = "stinkyscapeplus-022"; // Cryofluid: a Spell that declares one Unit, for the "no Spell picks it" check.

    /// E35: Immune to Spells on both faces, so no Spell may pick it, yet the Cry's Weapon lands.
    #[test]
    fn it_is_immune_to_spells_on_both_faces_so_no_spell_picks_it() {
        for radiant in [false, true] {
            let s = weapon_board(
                "s160-immune",
                json!({ "field": [card_spec(ID, radiant), VANILLA], "hand": [CRYO], "mana": 10 }),
                json!({}),
            );
            let icarus = s.card(ID).clone();
            assert!(
                s.stats(&icarus).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::ImmuneToSpells),
                "radiant {radiant}"
            );
            let cryo = s.card(CRYO).id.clone();
            let picks: Vec<Selection> = legal_actions(s.state(), P1)
                .into_iter()
                .flat_map(|action| match action {
                    ActionBody::Play { instance_id, targets, .. } if instance_id == cryo => targets.unwrap_or_default(),
                    _ => Vec::new(),
                })
                .collect();
            assert!(!picks.contains(&Selection::Instance { instance_id: icarus.id.clone() }), "radiant {radiant}");
            let vanilla = s.unit_at(P1, 2).id;
            assert!(picks.contains(&Selection::Instance { instance_id: vanilla }), "radiant {radiant}");
        }
    }

    const RARE: [&str; 3] = ["stinkyscapeplus-008", "stinkyscapeplus-143", "stinkyscapeplus-146"];
    const EPIC: [&str; 3] = ["stinkyscapeplus-009", "stinkyscapeplus-144", "stinkyscapeplus-147"];
    const LEGENDARY: [&str; 3] = ["stinkyscapeplus-010", "stinkyscapeplus-145", "stinkyscapeplus-148"];

    fn summon_it() -> Value {
        json!({ "ability": "summonRadi" })
    }

    fn offers(s: &Scenario) -> Vec<String> {
        let pending = s.state().pending.clone().expect("a Discover is open");
        assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
        assert_eq!(pending.resume.step, EQUIP_PICK_STEP);
        let mut offered = s.prompt_modes();
        offered.sort();
        offered
    }

    fn pick_for(s: &mut Scenario, host: &str, pool: &[&str]) {
        let offered = offers(s);
        assert_eq!(offered, pool, "the whole pool is offered");
        let before = s.stats(host).health;
        s.answer(json!(offered[0]));
        let def = crate::card_def(&offered[0]);
        let gained = if s.card(host).radiant { def.radiant.health } else { def.base.health }.unwrap_or_default();
        assert_eq!(s.stats(host).health, before + gained, "{}", offered[0]);
    }

    fn icarus_on(radiant: bool) -> Scenario {
        weapon_board(
            "s160",
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "field": [VANILLA] }),
        )
    }

    fn radis(s: &Scenario) -> Vec<CardInstance> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == RADI)
            .collect()
    }

    fn played(radiant: bool, seed: &str) -> (Scenario, String) {
        let mut s = weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant)], "field": [VANILLA, VANILLA], "mana": 10 }),
            json!({ "field": [VANILLA] }),
        );
        let tributes = [1, 2].map(|lane| s.unit_at(P1, lane).id);
        s.play(ID, json!({ "zone": 4, "tributes": tributes }));
        (s, ID.to_string())
    }

    mod base {
        use super::*;

        #[test]
        fn r1862002_the_cry_discovers_one_epic_weapon_and_equips_it() {
            let (mut s, _) = played(false, "s160-cry");
            let host = s.unit_at(P1, 4).id;
            pick_for(&mut s, host.as_str(), &EPIC);
            assert_no_prompt(&s);
            let kinds: Vec<KeywordKind> = s.stats(host.as_str()).keywords.iter().map(|keyword| keyword.kind()).collect();
            assert!(kinds.contains(&KeywordKind::ImmuneToSpells), "its own Immune to Spells stays: {kinds:?}");
        }

        #[test]
        fn r101_it_needs_tribute_2_exactly() {
            let mut s = weapon_board(
                "s160-tribute",
                json!({ "hand": [ID], "field": [VANILLA, VANILLA, VANILLA], "mana": 10 }),
                json!({}),
            );
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
            let lanes = [1, 2, 3].map(|lane| s.unit_at(P1, lane).id);
            s.expect_refused(|s| s.play(ID, json!({ "zone": 5 })));
            s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": [lanes[0].as_str()] })));
            s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": lanes })));
        }

        #[test]
        fn r411_the_activate_summons_a_radi_and_triggers_its_cry_which_equips_a_rare_weapon_into_it() {
            let mut s = icarus_on(false);
            assert_eq!(activate_actions_for(s.state(), P1, s.card(ID)).len(), 1);
            s.activate(ID, summon_it());
            let [radi] = radis(&s).try_into().expect("one Radi");
            assert!(!radi.radiant);
            assert_eq!(s.unit_at(P1, 2).id, radi.id, "the leftmost open zone (R64)");
            // The Radi's Cry was triggered as if it was played: its Discover of Rare Weapons (R411).
            let before = s.stats(radi.id.as_str()).health;
            assert_eq!(offers(&s), RARE);
            s.answer(json!(RARE[0]));
            let def = crate::card_def(RARE[0]);
            assert_eq!(s.stats(radi.id.as_str()).health, before + def.base.health.unwrap_or_default());
            assert_no_prompt(&s);
            // R384: one use a turn; it is back next turn.
            assert!(activate_actions_for(s.state(), P1, s.card(ID)).is_empty());
            s.expect_refused(|s| s.activate(ID, summon_it()));
            next_turn_of(&mut s, P1);
            assert_eq!(activate_actions_for(s.state(), P1, s.card(ID)).len(), 1);
        }

        #[test]
        fn r3537001_with_no_unit_zone_the_activate_is_not_offered() {
            let mut s = weapon_board(
                "s160-full",
                json!({ "field": [ID, VANILLA, VANILLA, VANILLA, VANILLA] }),
                json!({}),
            );
            assert!(activate_actions_for(s.state(), P1, s.card(ID)).is_empty());
            s.expect_refused(|s| s.activate(ID, summon_it()));
            assert!(radis(&s).is_empty());
        }

        #[test]
        fn r3537001_the_radi_is_summoned_not_played_so_nothing_is_spent_but_the_use() {
            let mut s = icarus_on(false);
            let mana = s.state().players.p1.mana.current;
            s.activate(ID, summon_it());
            s.answer(json!(RARE[0]));
            assert_eq!(s.state().players.p1.mana.current, mana);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862002_the_cry_discovers_one_legendary_weapon_and_equips_it() {
            let (mut s, _) = played(true, "s160-radiant-cry");
            let host = s.unit_at(P1, 4).id;
            assert!(s.card(host.as_str()).radiant);
            pick_for(&mut s, host.as_str(), &LEGENDARY);
            assert_no_prompt(&s);
        }

        #[test]
        fn r411_the_activate_summons_a_radiant_radi_whose_cry_discovers_an_epic_weapon() {
            let mut s = icarus_on(true);
            s.activate(ID, summon_it());
            let [radi] = radis(&s).try_into().expect("one Radi");
            assert!(radi.radiant);
            assert_eq!(s.stats(radi.id.as_str()).attack, 2);
            let before = s.stats(radi.id.as_str()).health;
            assert_eq!(offers(&s), EPIC);
            s.answer(json!(EPIC[0]));
            let def = crate::card_def(EPIC[0]);
            assert_eq!(s.stats(radi.id.as_str()).health, before + def.radiant.health.unwrap_or_default());
            assert_no_prompt(&s);
        }
    }

    /// Icarus and `bodies` more Units in lanes 1 to `bodies + 1`, the lasting GIGA held (R5700060).
    fn icarus_crowded(radiant: bool, bodies: usize) -> Scenario {
        let mut field = vec![json!(card_spec(ID, radiant))];
        field.extend((0..bodies).map(|_| json!(VANILLA)));
        let mut s = weapon_board("s160-r5966000", json!({ "field": field }), json!({ "field": [VANILLA] }));
        crate::hold_lasting_giga(&mut s, P1);
        s
    }

    fn icarus_offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let mut s = icarus_crowded(radiant, 3);
            assert_eq!(icarus_offers(&s), 0, "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, summon_it()));
            assert!(radis(&s).is_empty(), "radiant {radiant}");

            let mut s = icarus_crowded(radiant, 2);
            assert_eq!(icarus_offers(&s), 1, "radiant {radiant}");
            s.activate(ID, summon_it());
            let radi = s.unit_at(P1, 4);
            assert_eq!(radi.def_id, RADI, "radiant {radiant}");
            assert_eq!(radi.giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, crate::history::icarus_before_5966(), || {
            for radiant in [false, true] {
                let s = icarus_crowded(radiant, 3);
                assert_eq!(icarus_offers(&s), 1, "radiant {radiant}");
            }
        });
    }
}
