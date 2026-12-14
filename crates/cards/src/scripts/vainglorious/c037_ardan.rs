//! SPEC §8.16 VG #37 Ardan (R5865706, R1849005, R453).
//! Cry: a Cast (`cast_new`) of S #157 The Gauntlet, of Ardan's face. The Aura is `conditional_keywords`:
//! Indestructible while a Gauntlet acts and Ardan stands in one of its unit zones (`in_gauntlet`), its
//! own Gauntlet or another's (R5865706).

use jackioh_engine::prelude::*;
use jackioh_engine::restrictions::{gauntlet_acts, in_gauntlet};

use crate::scripts::stinkyscape::c157_the_gauntlet::ID as GAUNTLET;

pub const ID: &str = "vainglorious-037";

fn ardan(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![cast_new(json_as(json!({ "def": GAUNTLET, "radiant": radiant })))]
        })),
        conditional_keywords: Some(read_hook(|args| {
            if gauntlet_acts(args.state) && in_gauntlet(args.state, args.self_) {
                vec![Keyword::Indestructible]
            } else {
                Vec::new()
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ardan(false),
        radiant: ardan(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{GAUNTLET, ID};
    use crate::testing::*;

    fn gauntlets(s: &Scenario) -> Vec<CardInstance> {
        (1..=row_size(Row::Backrow))
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id == GAUNTLET)
            .collect()
    }

    fn played(radiant: bool, zone: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({ "zone": zone }));
        s
    }

    fn indestructible(s: &Scenario) -> bool {
        unit_has(s.state(), &s.card(ID), KeywordKind::Indestructible)
    }

    #[test]
    fn r5865706_its_cry_casts_the_gauntlet_and_it_is_indestructible_in_it() {
        let s = played(false, 2);
        let cast = nonempty(gauntlets(&s), "a Gauntlet");
        assert!(!cast[0].radiant);
        assert!(indestructible(&s));
    }

    #[test]
    fn r5865706_radiant_casts_a_radiant_gauntlet() {
        let s = played(true, 3);
        let cast = nonempty(gauntlets(&s), "a Gauntlet");
        assert!(cast[0].radiant);
        assert!(indestructible(&s));
    }

    #[test]
    fn r5865706_outside_the_gauntlet_it_is_not_indestructible() {
        let s = played(false, 1);
        assert_eq!(gauntlets(&s).len(), 1);
        assert!(!indestructible(&s));
    }

    #[test]
    fn r5865706_without_a_gauntlet_it_is_not_indestructible() {
        let s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "lane": 2 }] },
            "p2": { "hand": [FILLER] },
        }));
        assert!(!indestructible(&s));
    }
}
