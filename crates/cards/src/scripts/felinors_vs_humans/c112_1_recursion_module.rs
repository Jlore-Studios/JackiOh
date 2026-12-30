//! FvH #112.1 Recursion Module (SPEC §8.14 row 112.1; R5239006, R5262002).
//! Base: `StaticFlags.flashback_without_cry` (R5239006): a play that spends Flashback runs no Cry, so a fused
//! Jilliax carrying it keeps its modules and discovers none. Radiant: plain Flashback, so a replay runs the
//! Cry again (R5262002 reads that replay's X).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-1";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            flashback_without_cry: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let radiant = Script::default();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;
    use crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::tests::{flashed_back, fused_with};

    /// FvH #112.3 Haywire Module, the other module fused in.
    const HAYWIRE: &str = "felinorsvshumans-112-3";

    fn on_field(radiant: bool) -> Scenario {
        scenario(json!({ "p1": { "hand": ["core-005"], "field": [card_spec(ID, radiant)] } }))
    }

    fn quiet(s: &Scenario) -> Option<bool> {
        jackioh_engine::scripts::flags_of(s.state(), &s.unit_at(P1, 1)).flashback_without_cry
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    /// Fused into FvH #112 Jilliax Deluxe for X 2 beside Haywire Module, destroyed, then played again by the
    /// Flashback this gives it: whether that play opened an offer of modules.
    fn replay_offers(radiant: bool) -> bool {
        let mut s = fused_with(&format!("recursion-replay-{radiant}"), radiant, 2, ID, HAYWIRE);
        flashed_back(&mut s);
        assert!(
            !active_units_of(s.state(), P1).is_empty(),
            "radiant {radiant}: the replayed fused card on the field"
        );
        s.state()
            .pending
            .as_ref()
            .is_some()
    }

    #[test]
    fn r5239006_the_base_face_flashes_back_without_its_cry() {
        let s = on_field(false);
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Flashback));
        assert_eq!(quiet(&s), Some(true));
        assert!(!replay_offers(false), "the Flashback play ran no Cry");
    }

    #[test]
    fn r5239006_the_radiant_face_flashes_back_with_its_cry() {
        let s = on_field(true);
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Flashback));
        assert_eq!(quiet(&s), None);
        // R10232004: the Cry runs with X 0 (R5262002), which affords no module since each costs (1) or more.
        assert!(!replay_offers(true), "no module is offered for X 0");
    }
}
