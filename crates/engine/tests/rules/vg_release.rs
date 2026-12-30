//! R9663000 (Vainglorious+) and #8144 (R8144000): wave 1's release (#7753) ships the Vainglorious set (R5865100), held while tracker #5865
//! built it (R1420): its row turns `Shipped`. Its real cards' pools and
//! decks are the cards crate's (`tests/cross/query.rs`); the AI's gate on it is the AI crate's.

use jackioh_engine::catalog::set_is_open;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{SET_TABLE, SetRow, SetStage, set_row};

const VG: SetName = SetName::Vainglorious;
const VGP: SetName = SetName::VaingloriousPlus;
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

/// R9663000: the newest set since is Vainglorious+.
#[test]
fn r8144000_it_ships_open_just_before_vainglorious_plus() {
    assert!(set_ships(VG));
    assert_eq!(
        SHIPPED_SETS[SHIPPED_SETS.len() - 3..],
        [SetName::StinkyscapePlusPlus, VG, VGP]
    );
    assert!(set_is_open(VG));
    assert_eq!(newest_shipped_set(), VGP);
    assert_eq!(LeanPick::parse(VG_NAME), Some(LeanPick::Set(VG)));
    assert!(LeanPick::choices().contains(&LeanPick::Set(VG)));
    assert_eq!(LeanPick::Newest.resolve(), VGP);
}

#[test]
fn r8144000_a_preview_of_it_or_another_set_changes_nothing() {
    {
        let _preview = preview_sets(&[VG, SetName::Boss]);
        assert!(set_is_open(VG));
        assert_eq!(newest_shipped_set(), VGP);
    }
    assert!(set_is_open(VG));
    assert_eq!(newest_shipped_set(), VGP);
}

#[test]
fn r9663000_vainglorious_plus_ships_wrapped_into_vainglorious_as_the_newest_set() {
    assert_eq!(
        *set_row(VGP),
        SetRow {
            set: VGP,
            stage: SetStage::Shipped,
            segment: "vaingloriousplus",
            abbreviation: Some("VG+"),
            shadow_ban_share: Some(SHARE),
        }
    );
    let shipped = |row: &&SetRow| row.stage == SetStage::Shipped;
    assert_eq!(SET_TABLE.iter().rfind(shipped).map(|row| row.set), Some(VGP));
    assert!(set_is_open(VGP));
    assert_eq!(LeanPick::parse("Vainglorious+"), Some(LeanPick::Set(VGP)));
    assert_eq!(LeanPick::Newest.resolve(), VGP);
}
