//! SPEC §8.16 VG #111 Jacobi Trash Plebian (R5865100, R7780003, R70, R1180005, R453).
//! "Immune to Teleport Beans" is VG #14's: a Teleport Beans whose Unit is a Jacobi does nothing to it (R7780003).
//! Cry: one Cast (R70) of a new VG #14 at each other Unit on the board as the Cry begins, its controller's left to
//! right, then the opponent's, each aimed (R1180005) and casting nothing at a Unit gone by its turn. Radiant: a
//! Radiant one at each of its controller's Units.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-111";

const TELEPORT_BEANS: &str = "vainglorious-014";

/// Each other Unit `side` (its controller's, or the opponent's) as the Cry runs, left to right.
fn others(ctx: &mut EffectContext<'_>, mine: bool) -> Vec<String> {
    let me = ctx.self_.as_ref().map(|card| card.id.clone());
    let side = if mine { ctx.controller } else { opponent_of(ctx.controller) };
    active_units_of(&*ctx.state, side)
        .into_iter()
        .filter(|unit| Some(&unit.id) != me.as_ref())
        .map(|unit| unit.id.clone())
        .collect()
}

fn beans_at_each(mine: bool, radiant: bool) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(move |ctx: &mut EffectContext<'_>| others(ctx, mine)),
        each: Arc::new(move |instance_id: &str| {
            cast_new(json_as(json!({
                "def": TELEPORT_BEANS,
                "radiant": radiant,
                "aimAt": instance_id,
                "aimOnly": true,
            })))
        }),
    })
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![beans_at_each(true, radiant), beans_at_each(false, false)])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn seated(radiant_face: bool) -> Scenario {
        crate::register_all();
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": filler(4),
                    "field": [{ "def": BODY, "lane": 1 }], "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4), "field": [{ "def": BODY, "lane": 2 }, { "def": BODY, "lane": 4 }] },
        }))
    }

    fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    fn in_hand(s: &Scenario, player: PlayerId, id: &str) -> Option<CardInstance> {
        s.hand(player).into_iter().find(|card| card.id == id)
    }

    #[test]
    fn r7780003_the_cry_sends_every_other_unit_to_its_controller_s_hand_and_leaves_jacobi() {
        let mut s = seated(false);
        let mine = unit_or_blank(&s, P1, 1);
        let theirs = [unit_or_blank(&s, P2, 2), unit_or_blank(&s, P2, 4)];
        s.play(ID, json!({ "zone": 3 }));
        assert!(in_hand(&s, P1, &mine).is_some_and(|card| card.radiant));
        for id in &theirs {
            assert!(in_hand(&s, P2, id).is_some_and(|card| card.radiant), "{id}");
        }
        assert_eq!(s.unit(P1, 3).map(|unit| unit.def_id), Some(ID.to_string()));
    }

    #[test]
    fn r7780003_the_radiant_cry_casts_radiant_beans_at_allies_and_base_ones_at_enemies() {
        let mut s = seated(true);
        let mine = unit_or_blank(&s, P1, 1);
        let theirs = unit_or_blank(&s, P2, 2);
        s.play(ID, json!({ "zone": 3 }));
        assert!(in_hand(&s, P1, &mine).is_some());
        assert!(has(&s, &mine, KeywordKind::Charge), "a Radiant Beans at an ally");
        assert!(in_hand(&s, P2, &theirs).is_some(), "base Beans send it to its own controller");
        assert!(has(&s, &theirs, KeywordKind::Rush) && !has(&s, &theirs, KeywordKind::Charge));
    }

    #[test]
    fn r7780003_teleport_beans_aimed_at_jacobi_passes_it_by() {
        crate::register_all();
        let mut s = scenario(json!({
            "p1": { "hand": [TELEPORT_BEANS, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4), "field": [{ "def": ID, "lane": 2 }] },
        }));
        let jacobi = unit_or_blank(&s, P2, 2);
        s.play(TELEPORT_BEANS, json!({ "targets": [{ "pick": "instance", "instanceId": jacobi }] }));
        assert_eq!(unit_or_blank(&s, P2, 2), jacobi);
    }
}
