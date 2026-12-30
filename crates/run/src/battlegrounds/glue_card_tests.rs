//! Issue #9965's cards as the content has them.

use jackioh_engine::wire::{AttackHealth, KeywordKind};

use super::content::{BgEffect, BgSelect, BgTribe, BgWho};
use super::glue::{BgGain, BgGainTo, is_nothing};
use super::human_felinor_tests::{CAT, STEVEN};
use super::rules::shows;
use super::testing::Lobby;
use super::{BgAction, BgPhase};

const OGRE: &str = "bg-boulder-fist-ogre";
const REVENANT: &str = "bg-plagiarized-revenant-process";
const TUG: &str = "bg-salvage-tug";
const TRAPS: [&str; 2] = ["bg-explosive-trap", "bg-pocket-peptides"];

fn clear_shop(lobby: &mut Lobby) {
    lobby.with(|table| {
        for card in std::mem::take(&mut table.seat_mut(0).shop.units) {
            table.give_back(&card);
        }
    });
}

fn plus(own: (i32, i32), attack: i32, health: i32) -> (i32, i32) {
    (own.0 + attack, own.1 + health)
}

#[test]
fn medina_outfitter_and_old_timer_catboy_pay_once_a_shop_whatever_the_purse() {
    let mut lobby = Lobby::new("once", 2);
    lobby.seat_mut(0).tier = 6;
    let outfitter = lobby.field(0, "bg-medina-outfitter", 1);
    let catboy = lobby.field(0, "bg-old-timer-catboy", 2);
    let had = |lobby: &Lobby| (lobby.stats(0, outfitter), lobby.stats(0, catboy));
    let own = had(&lobby);
    for shop in 1..=2 {
        for (slot, id) in (1..).zip(TRAPS) {
            let trap = lobby.give(0, id);
            lobby.play(0, trap, slot, None);
        }
        for id in [STEVEN, CAT, CAT] {
            let uid = lobby.field(0, id, 3);
            lobby.act(0, BgAction::Sell { uid });
        }
        assert_eq!(
            had(&lobby),
            (plus(own.0, shop, shop), plus(own.1, shop, shop)),
            "shop {shop}"
        );
        lobby.next_shop();
    }
}

#[test]
fn a_beast_that_eats_feeds_the_pack_only_as_long_as_the_shop_has_units() {
    let mut lobby = Lobby::new("eats", 2);
    let jaw = lobby.field(0, "bg-grumpjaw", 1);
    let eater = lobby.field(0, "bg-lane-eater", 2);
    let (own, beside) = (lobby.stats(0, jaw), lobby.stats(0, eater));
    clear_shop(&mut lobby);
    for _ in 0..2 {
        lobby.show(0, OGRE);
    }
    lobby.cast(0, "bg-release-a-beast", Some(eater));
    // The Ogre is a 4/5; the Lane Eater hears its own meal.
    assert_eq!(lobby.stats(0, eater), plus(beside, 4 + 2, 5 + 2));
    assert_eq!(lobby.stats(0, jaw), plus(own, 2, 2));
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Combat);
    assert_eq!(lobby.stats(0, jaw), plus(own, 2 + 4 + 2, 2 + 5 + 2));
    assert_eq!(lobby.stats(0, eater), plus(beside, 4 + 4, 5 + 4));
}

#[test]
fn kethspiracy_makes_a_piece_and_one_trick_backs_a_tribe() {
    let mut lobby = Lobby::new("spells", 2);
    let steven = lobby.field(0, STEVEN, 1);
    let cat = lobby.field(0, CAT, 2);
    let (own, other) = (lobby.stats(0, steven), lobby.stats(0, cat));
    lobby.cast(0, "bg-kethspiracy", Some(steven));
    let card = lobby.card(0, steven);
    assert!(shows(&lobby.content, card, KeywordKind::StarshipPiece));
    assert_eq!(lobby.stats(0, steven), plus(own, 1, 1));
    lobby.cast(0, "bg-one-trick", Some(steven));
    assert_eq!(lobby.stats(0, steven), plus(own, 2, 2));
    assert_eq!(lobby.stats(0, cat), other);
    let late = lobby.field(0, STEVEN, 3);
    assert_eq!(
        lobby.stats(0, late),
        plus(own, 1, 1),
        "one that joins later has it"
    );
}

#[test]
fn jlockeeds_spacerace_propaganda_grows_the_starship_each_shop() {
    let mut lobby = Lobby::new("ship", 2);
    let field = lobby.give(0, "bg-jlockeeds-spacerace-propaganda");
    lobby.play(0, field, 1, None);
    for shops in 1..=2 {
        lobby.next_shop();
        let grown = AttackHealth {
            attack: shops,
            health: shops,
        };
        assert_eq!(lobby.seat(0).starship, grown);
    }
}

#[test]
fn commander_of_the_guard_shields_the_humans_that_go_in_alone() {
    let mut lobby = Lobby::new("guard", 2);
    for (lane, id) in (1..).zip(["bg-commander-of-the-guard", STEVEN, CAT]) {
        lobby.field(0, id, lane);
    }
    let units = lobby.with(|table| table.field(0).warband).units;
    let shield = |at: usize| {
        let mut given = units[at].keywords.iter();
        given.any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    };
    assert_eq!([0, 1, 2].map(shield), [true, true, false]);
}

/// What seat 0 keeps of its fights with `ours` against each of `foes`.
fn keeps(ours: [&str; 5], radiant: bool, foes: &[[&str; 5]]) -> Vec<BgGain> {
    let mut gains = Vec::new();
    for (count, foes) in foes.iter().enumerate() {
        let mut lobby = Lobby::new(&format!("keeps-{count}"), 2);
        for (lane, (own, foe)) in (1..).zip(ours.into_iter().zip(foes)) {
            let uid = lobby.field(0, own, lane);
            if radiant && lane == 1 {
                super::rules::card_mut(lobby.seat_mut(0), uid)
                    .expect("there")
                    .radiant = true;
            }
            lobby.field(1, foe, lane);
        }
        lobby.end();
        let fight = lobby.state.fights.first().expect("a fight");
        gains.extend(fight.gains[usize::from(fight.pair.a != 0)].iter().copied());
    }
    gains
}

/// My Pawn takes the Kraken as the Runt falls, and the Kraken kills a Steven for the thief.
#[test]
fn r9965000_a_unit_the_enemy_took_brings_home_what_it_gained_there() {
    let mut lobby = Lobby::new("taken", 2);
    lobby.field(0, STEVEN, 1);
    lobby.field(0, STEVEN, 2);
    let kraken = lobby.field(0, "bg-the-kraken", 3);
    let runt = lobby.field(1, "bg-runt", 3);
    let pawn = lobby.give(1, "bg-my-pawn");
    lobby.play(1, pawn, 1, None);
    let own = [lobby.stats(0, kraken), lobby.stats(1, runt)];
    lobby.end();
    let fight = lobby.state.fights.first().expect("a fight");
    let home = usize::from(fight.pair.a != 0);
    let meal = BgGain {
        to: BgGainTo::Unit { place: 3 },
        gained: AttackHealth { attack: 4, health: 2 },
    };
    assert_eq!(fight.gains[home], [meal]);
    assert_eq!(fight.gains[1 - home], []);
    lobby.end();
    let now = [lobby.stats(0, kraken), lobby.stats(1, runt)];
    assert_eq!(now, [plus(own[0], 4, 2), own[1]]);
}

/// The bots value `leaves` and the card's script leaves it, so nothing else ties the two (R9965006).
#[test]
fn r9965006_what_an_entry_leaves_its_card_leaves_in_a_fight() {
    let content = super::human_felinor_tests::bg_content_ready();
    let ones = ["bg-runt"; 5];
    // Units die on both sides, one at a time.
    let even = ["bg-arg-arg-defender"; 5];
    let strong = super::testing::STRONG;
    let mut read = 0;
    for unit in content.units.values().filter(|unit| !unit.leaves.is_empty()) {
        for effect in &unit.leaves {
            let (to, kin) = match effect {
                BgEffect::GrowStarship { .. } => (BgGainTo::Starship, TUG),
                BgEffect::Buff {
                    to: BgSelect { who: BgWho::This, .. },
                    ..
                } => (BgGainTo::Unit { place: 1 }, OGRE),
                BgEffect::Buff { .. } => {
                    let [tribe] = unit.tribes[..] else {
                        panic!("{}", unit.id)
                    };
                    let kin = match tribe {
                        BgTribe::Human => STEVEN,
                        BgTribe::Felinor => CAT,
                        BgTribe::Plagiarized => REVENANT,
                        BgTribe::Fleet => TUG,
                        BgTribe::Beast | BgTribe::All => OGRE,
                    };
                    (BgGainTo::Tribe { tribe }, kin)
                }
                other => panic!("{}: {other:?}", unit.id),
            };
            for radiant in [false, true] {
                let gains = keeps([&unit.id, kin, kin, kin, kin], radiant, &[ones, even, strong]);
                let kept = |gain: &BgGain| gain.to == to && !is_nothing(&gain.gained);
                assert!(gains.iter().any(kept), "{} ({radiant}): {gains:?}", unit.id);
                read += 1;
            }
        }
    }
    assert!(read >= 14, "{read}");
}
