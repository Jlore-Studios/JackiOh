//! VG T-professional-covenant Professional Covenant (SPEC §7 row T-professional-covenant; §6.3 Marketplace; R10343017, R10343018, R10343019, R3047001).
//! One of the Marketplace's contracts: what it Discovers is its row of `MARKETPLACE_SHELVES`, and `market_contracts.rs`
//! holds the script they share.

use jackioh_engine::prelude::CardScripts;

pub const ID: &str = "vainglorious-t-professional-covenant";

pub fn script() -> CardScripts {
    crate::market_contracts::contract(ID)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::market_contracts::tests::{discovers_its_band, makes_the_pick_free};

    #[test]
    fn r10343018_base_it_discovers_a_card_of_its_costs_for_0() {
        discovers_its_band(ID, false);
        makes_the_pick_free(ID, false);
    }

    #[test]
    fn r10343018_radiant_it_discovers_a_radiant_card_of_its_costs_for_0() {
        discovers_its_band(ID, true);
        makes_the_pick_free(ID, true);
    }
}
