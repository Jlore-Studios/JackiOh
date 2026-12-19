//! #8144 (R8144000): wave 1's release (#7753) ships the Vainglorious set (R5865100), held while tracker #5865
//! built it (R1420): its row turns `Shipped` and it is the newest set (R1371). Its real cards' pools and
//! decks are the cards crate's (`tests/cross/query.rs`); the AI's gate on it is the AI crate's.

use jackioh_engine::catalog::set_is_open;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{SetRow, SetStage, set_row};

const VG: SetName = SetName::Vainglorious;
const VG_NAME: &str = "Vainglorious";
const SEGMENT: &str = "vainglorious";
const ABBREVIATION: &str = "VG";
const SHARE: (usize, usize) = (1, 5);

#[test]
fn r8144000_its_row_ships_with_its_segment_abbreviation_and_share() {
    assert_eq!(
        *set_row(VG),
        SetRow {
            set: VG,
            stage: SetStage::Shipped,
            segment: SEGMENT,
            abbreviation: Some(ABBREVIATION),
            shadow_ban_share: Some(SHARE),
        }
    );
}

#[test]
fn r8144000_it_ships_open_as_the_newest_set() {
    assert!(set_ships(VG));
    assert_eq!(SHIPPED_SETS.last(), Some(&VG));
    assert_eq!(
        SHIPPED_SETS.iter().rev().nth(1),
        Some(&SetName::StinkyscapePlusPlus)
    );
    assert!(set_is_open(VG));
    assert_eq!(newest_shipped_set(), VG);
    assert_eq!(LeanPick::parse(VG_NAME), Some(LeanPick::Set(VG)));
    assert!(LeanPick::choices().contains(&LeanPick::Set(VG)));
    assert_eq!(LeanPick::Newest.resolve(), VG);
}

#[test]
fn r8144000_a_preview_of_it_or_another_set_changes_nothing() {
    {
        let _preview = preview_sets(&[VG, SetName::Boss]);
        assert!(set_is_open(VG));
        assert_eq!(newest_shipped_set(), VG);
    }
    assert!(set_is_open(VG));
    assert_eq!(newest_shipped_set(), VG);
}
