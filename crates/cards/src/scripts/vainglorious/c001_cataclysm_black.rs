//! SPEC §8.16 VG #1 Cataclysm Black (R5865100).
//! STUB (#5865): slice VG-B (docs/vainglorious-set.md VG5) replaces this with its script and tests; it
//! needs no engine piece the plan names. Until then it runs no hook: its keywords and stats are catalog
//! data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-001";

pub fn script() -> CardScripts {
    CardScripts { base: Script::default(), radiant: Script::default() }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::SetName;

    /// R5865100: the set is held, and every entry the foundation wrote has its script, a stub until its
    /// slice builds it (`c001_cataclysm_black.rs` is the stubs' prover).
    #[test]
    fn r5865100_every_vainglorious_entry_has_a_script_and_the_set_is_held() {
        let scripts = crate::scripts_of();
        let set: Vec<&str> = crate::CATALOG
            .values()
            .filter(|def| def.set == SetName::Vainglorious)
            .map(|def| def.id.as_str())
            .collect();
        assert!(set.contains(&super::ID));
        let missing: Vec<&str> = set.into_iter().filter(|id| !scripts.contains_key(*id)).collect();
        assert_eq!(missing, Vec::<&str>::new());
        assert!(!jackioh_engine::catalog::set_is_open(SetName::Vainglorious));
    }
}
