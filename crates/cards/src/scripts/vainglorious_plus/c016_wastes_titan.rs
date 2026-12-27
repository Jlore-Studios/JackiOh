//! SPEC §8.19 VG+ #16 Wastes Titan (R9663143, R4238000, R33, R2285000, R90).
//! Tribute 2 (Radiant 1), read off `staticFlags.tribute`, its price payable with its player's own backrow cards
//! beside their Units (`tribute_backrow`, R9663143). Cry, and each time it attacks as the attack is declared
//! (`when_attacks`, R2285000): Recruit (§6.3) its library's first Field Spell, Trap or Field Trap that lands, from
//! the top down (R4238000), a Trap face-down (R33); a full backrow recruits none.

use crate::query::BACKROW_TYPES;
use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-016";

const BASE_TRIBUTE: i32 = 2;
const RADIANT_TRIBUTE: i32 = 1;

fn recruit_backrow_card() -> Hook {
    hook(|_ctx| vec![recruit(json_as(json!({ "filter": { "type": BACKROW_TYPES } })))])
}

fn wastes_titan(tribute: i32) -> Script {
    Script {
        cry: Some(recruit_backrow_card()),
        when_attacks: Some(recruit_backrow_card()),
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            tribute_backrow: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wastes_titan(BASE_TRIBUTE),
        radiant: wastes_titan(RADIANT_TRIBUTE),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// VG+ #6: a Trap that waits for a death on the enemy's turn.
    const TRAP: &str = "vaingloriousplus-006";

    /// The deck, top first: a Unit, then a Trap, then a Field Spell.
    fn board(radiant: bool, own: Value, enemy: Value) -> Scenario {
        let own = merged(
            json!({
                "hand": [card_spec(ID, radiant), FILLER],
                "mana": 10,
                "library": [VANILLA, TRAP, MANA_WELL],
            }),
            own,
        );
        weapon_board("vgp-016", own, enemy)
    }

    fn defs(s: &Scenario, player: PlayerId) -> Vec<Option<String>> {
        (1..=BACKROW_ZONES).map(|lane| s.backrow(player, lane).map(|card| card.def_id)).collect()
    }

    #[test]
    fn r9663143_base_tributes_two_backrow_cards_and_recruits_one() {
        let mut s = board(
            false,
            json!({ "backrow": [{ "def": MANA_WELL, "lane": 1 }, { "def": TRAP, "lane": 3 }] }),
            json!({}),
        );
        let paid = [s.backrow(P1, 1).expect("a Field Spell").id, s.backrow(P1, 3).expect("a set Trap").id];
        s.play(ID, json!({ "zone": 1, "tributes": paid }));
        for id in &paid {
            assert_ne!(s.card(id.as_str()).zone.z(), ZoneName::Field);
        }
        let recruited = s.backrow(P1, 1).expect("the recruited Trap");
        assert_eq!(recruited.def_id, TRAP);
        assert!(jackioh_engine::preview::is_face_down(s.state(), &recruited));
        assert_eq!(s.pile(P1, "library").len(), 2, "the Unit on top stays");
    }

    #[test]
    fn r9663143_a_unit_and_a_backrow_card_pay_together() {
        let mut s = board(
            false,
            json!({
                "field": [{ "def": VANILLA, "lane": 2 }],
                "backrow": [{ "def": MANA_WELL, "lane": 1 }],
            }),
            json!({}),
        );
        let paid = [s.unit_at(P1, 2).id, s.backrow(P1, 1).expect("a Field Spell").id];
        s.play(ID, json!({ "zone": 2, "tributes": paid }));
        assert_eq!(s.unit_at(P1, 2).def_id, ID);
    }

    #[test]
    fn r9663143_radiant_tributes_one() {
        let mut s = board(true, json!({ "backrow": [{ "def": MANA_WELL, "lane": 1 }] }), json!({}));
        let paid = s.backrow(P1, 1).expect("a Field Spell").id;
        s.play(ID, json!({ "zone": 1, "tributes": [paid] }));
        assert_eq!(s.unit_at(P1, 1).def_id, ID);
        assert_eq!(defs(&s, P1)[0].as_deref(), Some(TRAP));
    }

    #[test]
    fn r9663143_an_enemys_backrow_card_pays_nothing() {
        let enemy = json!({ "backrow": [{ "def": MANA_WELL, "lane": 1 }, { "def": MANA_WELL, "lane": 2 }] });
        let s = board(true, json!({}), enemy);
        assert!(!s.can_play(ID));
    }

    #[test]
    fn it_recruits_again_as_it_attacks() {
        for radiant in [false, true] {
            let mut s = board(
                radiant,
                json!({ "field": [{ "def": ID, "lane": 1, "radiant": radiant }], "hand": [FILLER] }),
                json!({}),
            );
            let titan = s.unit_at(P1, 1);
            s.attack(&titan, "hero");
            assert_eq!(defs(&s, P1)[0].as_deref(), Some(TRAP));
        }
    }

    #[test]
    fn with_a_full_backrow_or_none_in_the_deck_it_recruits_nothing() {
        let backrow: Vec<Value> = (1..=BACKROW_ZONES).map(|lane| json!({ "def": MANA_WELL, "lane": lane })).collect();
        let field = json!([{ "def": ID, "lane": 1 }]);
        let mut s = board(false, json!({ "field": field, "backrow": backrow, "hand": [FILLER] }), json!({}));
        let titan = s.unit_at(P1, 1);
        s.attack(&titan, "hero");
        assert_eq!(s.pile(P1, "library").len(), 3);

        let mut s = board(
            false,
            json!({ "field": field, "library": [VANILLA, VANILLA], "hand": [FILLER] }),
            json!({}),
        );
        let titan = s.unit_at(P1, 1);
        s.attack(&titan, "hero");
        assert!(defs(&s, P1).iter().all(Option::is_none));
    }
}
