//! BG7: what each hero's power does, one test a hero.

use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{GameEvent, Keyword, KeywordKind, PLAYER_IDS, has_keyword};

use super::combat::{CombatInput, WarbandUnit, watch_combat};
use super::content::{BgBackrowKind, bg_content};
use super::testing::{Lobby, STRONG};
use super::{BgAction, BgFindTo, BgTribe, bg_view};
use crate::config::{BG_SHOP_UNITS, BG_TIER_COST};

/// A 4/2 with no text.
const BODY: &str = "bg-spikey-steven";
const RICH: i32 = 100;

pub(super) fn rich(seed: &str) -> Lobby {
    let mut lobby = Lobby::new(seed, 2);
    lobby.seat_mut(0).gold = RICH;
    lobby
}

fn with_hero(seed: &str, hero: &str) -> Lobby {
    let mut lobby = rich(seed);
    assert!(lobby.content.heroes.contains_key(hero), "{hero}");
    lobby.seat_mut(0).hero = Some(hero.into());
    lobby
}

/// The Units of seat 0's warband, the shop closed.
pub(super) fn fielded(lobby: &mut Lobby) -> Vec<WarbandUnit> {
    lobby.end();
    lobby.seat(0).fielded.clone().expect("a warband").warband.units
}

/// The fight seat 0 is in once the shop is closed, seat 0's side first.
pub(super) fn fight_of(lobby: &mut Lobby) -> CombatInput {
    lobby.end();
    let fight = &lobby.state.fights[0];
    assert_eq!(fight.refused, None);
    let mut input = fight.input.clone();
    if fight.pair.a != 0 {
        std::mem::swap(&mut input.p1, &mut input.p2);
    }
    input
}

/// Every event of a fight and every board of it.
pub(super) fn seen(input: &CombatInput) -> (Vec<GameEvent>, Vec<GameState>) {
    let (mut events, mut boards) = (Vec::new(), Vec::new());
    watch_combat(input, &mut |state| {
        events.extend(
            state
                .applied
                .last()
                .into_iter()
                .flat_map(|step| step.events.clone()),
        );
        boards.push(state.clone());
    })
    .expect("a fight");
    (events, boards)
}

/// A side's Units that fight, as (attack, health).
pub(super) fn bodies(state: &GameState, side: usize) -> Vec<(i32, i32)> {
    let units = fighters_of(state, PLAYER_IDS[side]);
    let views = units.into_iter().map(|unit| unit_view(state, unit));
    views.map(|view| (view.attack, view.health)).collect()
}

const HEROES: [&str; 16] = [
    "gary",
    "big_d_fender",
    "the_felinors",
    "ky",
    "yile",
    "jlease",
    "zoomerbin",
    "zephrys",
    "yates",
    "mr_vanilla",
    "tempo_timmy",
    "jlockeed_shredder_10",
    "silly_silas",
    "jazakus",
    "xxfreshjack",
    "drake_breeder",
];

#[test]
fn bg7_there_are_sixteen_heroes_each_with_a_test() {
    let content = bg_content();
    let here = include_str!("hero_tests.rs");
    for hero in HEROES {
        assert!(here.contains(&format!("fn bg7_{hero}_")), "{hero}");
        let id = format!("bg-hero-{}", hero.replace('_', "-"));
        assert!(content.heroes.contains_key(&id), "{id}");
    }
    assert_eq!(content.heroes.len(), HEROES.len());
}

#[test]
fn bg7_gary_flips_four_coins_for_a_unit() {
    let mut lobby = with_hero("gary", "bg-hero-gary");
    let unit = lobby.field(0, BODY, 1);
    let before = lobby.stats(0, unit);
    lobby.act(0, lobby.power(Some(unit)));
    let after = lobby.stats(0, unit);
    assert_eq!((after.0 - before.0) + (after.1 - before.1), 4);
}

#[test]
fn bg7_big_d_fender_hardens_his_taunt_units_in_combat() {
    let mut lobby = with_hero("fender", "bg-hero-big-d-fender");
    lobby.field(0, "bg-midrange-menace", 1);
    lobby.field(0, BODY, 2);
    let units = fielded(&mut lobby);
    assert_eq!(
        units[0].buffs.map(|buffs| (buffs.attack, buffs.health)),
        Some((2, 0))
    );
    assert_eq!(units[0].keywords, [Keyword::Armor { n: 1 }]);
    assert_eq!((units[1].buffs, units[1].keywords.len()), (None, 0));
}

#[test]
fn bg7_the_felinors_copies_a_low_unit_every_other_round() {
    let mut lobby = with_hero("felinors", "bg-hero-the-felinors");
    let unit = lobby.field(0, BODY, 1);
    let high = lobby.field(0, "bg-azoth", 2);
    assert_eq!(
        lobby.refused(0, lobby.power(Some(high))),
        "Pick one of your Units of Tier 3 or lower."
    );
    lobby.act(0, lobby.power(Some(unit)));
    assert_eq!(
        (lobby.seat(0).hand[0].id.as_str(), lobby.seat(0).hand[0].copies),
        (BODY, 1)
    );
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    assert_eq!(
        lobby.refused(0, lobby.power(Some(unit))),
        "You can use your hero power again next round."
    );
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    lobby.act(0, lobby.power(Some(unit)));
}

#[test]
fn bg7_yile_pays_less_gold_and_some_health_to_raise_the_tavern() {
    let mut lobby = with_hero("yile", "bg-hero-yile");
    lobby.act(0, lobby.tier_up(0));
    assert_eq!(
        (RICH - lobby.seat(0).gold, lobby.seat(0).health),
        (BG_TIER_COST[0] - 2, 28)
    );
    lobby.seat_mut(0).health = 2;
    lobby.act(0, lobby.tier_up(0));
    assert_eq!(lobby.seat(0).health, 1, "only a combat puts a player out");
}

#[test]
fn bg7_jlease_gets_a_beast_every_third_refresh() {
    let mut lobby = with_hero("jlease", "bg-hero-jlease");
    for refresh in 1..=6 {
        lobby.act(0, lobby.refresh());
        assert_eq!(lobby.seat(0).hand.len(), refresh / 3);
    }
    let beast = &lobby.content.units[&lobby.seat(0).hand[0].id];
    assert!(beast.tribes.contains(&BgTribe::Beast));
}

#[test]
fn bg7_zephrys_wishes_three_times_a_game() {
    let mut lobby = with_hero("wishes", "bg-hero-zephrys");
    for _ in 0..3 {
        lobby.act(0, lobby.power(None));
        let uid = lobby.seat(0).finds[0].options[0].uid;
        lobby.act(0, BgAction::PickFind { uid });
        lobby.next_shop();
    }
    assert_eq!(
        lobby.refused(0, lobby.power(None)),
        "Three Wishes is spent for this game."
    );
}

#[test]
fn bg7_ky_finds_a_unit_above_the_tavern_on_powers_of_two() {
    let mut lobby = with_hero("ky", "bg-hero-ky");
    assert_eq!(
        lobby.refused(0, lobby.power(None)),
        "Powers of Two works on its own."
    );
    for round in 2..=4 {
        lobby.next_shop();
        assert_eq!(
            lobby.seat(0).finds.len(),
            usize::from(round == 4),
            "round {round}"
        );
        for find in &lobby.seat(0).finds {
            assert!(
                find.options
                    .iter()
                    .all(|card| lobby.content.units[&card.id].tier == 2)
            );
        }
    }
}

#[test]
fn bg7_yates_spells_his_word_from_what_he_buys() {
    let mut lobby = with_hero("yates", "bg-hero-yates");
    // "Personal Trainer" gives O, then S, then E; never two letters at once.
    for letters in ["O", "OS", "OSE", "OSE"] {
        let uid = lobby.show(0, "bg-personal-trainer");
        lobby.act(0, BgAction::Buy { uid });
        assert_eq!(lobby.seat(0).letters, letters);
    }
    lobby.seat_mut(0).letters = "MOSE".into();
    let uid = lobby.show(0, "bg-plagiarized-cluster-drone");
    lobby.act(0, BgAction::Buy { uid });
    assert_eq!(
        (lobby.seat(0).letters.as_str(), lobby.seat(0).finds.len()),
        ("", 1)
    );
}

#[test]
fn bg7_zoomerbin_arms_a_trap_hidden_from_its_own_player() {
    let mut lobby = with_hero("zoomerbin", "bg-hero-zoomerbin");
    lobby.act(0, lobby.power(None));
    let trap = lobby.seat(0).backrow[0].clone().expect("a Trap");
    assert_eq!(lobby.content.backrow[&trap.id].kind, BgBackrowKind::Trap);
    let view = bg_view(&lobby.state, &lobby.content, 0);
    let shown = view.own.backrow[0].as_ref().expect("a card back");
    assert_eq!(shown.id, None);
    assert!(
        !serde_json::to_string(&view.own.backrow)
            .expect("json")
            .contains(&trap.id)
    );
    lobby.seat_mut(0).power_round = 0;
    assert_eq!(
        lobby.refused(0, lobby.power(None)),
        "Your backrow has no empty slot."
    );
}

#[test]
fn bg7_mr_vanilla_takes_a_units_text_and_leaves_the_rest() {
    let mut lobby = with_hero("vanilla", "bg-hero-mr-vanilla");
    let bare = lobby.field(0, BODY, 1);
    let brute = lobby.field(0, "bg-ravager", 2);
    let sleeper = lobby.field(0, "bg-tubbs", 3);
    assert_eq!(
        lobby.refused(0, lobby.power(Some(bare))),
        "Pick one of your Units that has text.",
        "it has no text to lose"
    );
    lobby.act(0, lobby.power(Some(brute)));
    assert_eq!(lobby.stats(0, brute), (4 + 3, 4 + 3));
    assert!(!super::rules::shows(
        &lobby.content,
        lobby.card(0, brute),
        KeywordKind::Charge
    ));
    let view = bg_view(&lobby.state, &lobby.content, 0);
    let shown = view.own.board[1].as_ref().expect("the brute");
    assert!(shown.vanilla && shown.tribes.contains(&BgTribe::Human));
    lobby.seat_mut(0).power_round = 0;
    assert!(
        !lobby.refused(0, lobby.power(Some(brute))).is_empty(),
        "once is enough"
    );
    lobby.act(0, lobby.power(Some(sleeper)));
    assert_eq!(lobby.card(0, sleeper).dormant, 0, "its sleep was its text");

    let input = fight_of(&mut lobby);
    assert!(!input.p1.units[0].vanilla && input.p1.units[1].vanilla);
    let (_, boards) = seen(&input);
    let units = fighters_of(&boards[0], PLAYER_IDS[0]);
    let brute = unit_view(&boards[0], units[1]);
    assert_eq!((brute.attack, brute.health, brute.keywords.len()), (7, 7, 0));
}

#[test]
fn bg7_tempo_timmy_attacks_first_with_first_strike_in_front() {
    // The other side has more Units, so without him it would begin.
    let mut lobby = with_hero("timmy", "bg-hero-tempo-timmy");
    lobby.field(0, BODY, 2);
    lobby.field(0, "bg-4-mana-7-7", 4);
    // All of STRONG but Paragon mk2, whose Charge comes before anyone's turn (R9944001).
    for (id, lane) in STRONG[..4].iter().zip(1..) {
        lobby.field(1, id, lane);
    }
    let input = fight_of(&mut lobby);
    assert_eq!(input.p1.units[0].keywords, [Keyword::FirstStrike]);
    assert!(input.p1.units[1].keywords.is_empty());
    let (events, boards) = seen(&input);
    let attacker = events.iter().find_map(|event| match event {
        GameEvent::AttackDeclared { attacker_id, .. } => Some(attacker_id),
        _ => None,
    });
    assert_eq!(attacker, Some(&fighters_of(&boards[0], PLAYER_IDS[0])[0].id));
}

#[test]
fn bg7_jlockeed_shredder_10_hits_every_enemy_unit_and_harder_later() {
    for (round, damage) in [(7, 1), (8, 2)] {
        let mut lobby = with_hero("shredder", "bg-hero-jlockeed-shredder-10");
        lobby.state.round = round;
        lobby.field(0, "bg-4-mana-7-7", 1);
        lobby.field(1, "bg-4-mana-7-7", 1);
        lobby.field(1, "bg-4-mana-7-7", 3);
        let (events, _) = seen(&fight_of(&mut lobby));
        let first: Vec<i32> = events
            .iter()
            .take_while(|event| !matches!(event, GameEvent::AttackDeclared { .. }))
            .filter_map(|event| match event {
                GameEvent::Damage { amount, .. } => Some(*amount),
                _ => None,
            })
            .collect();
        assert_eq!(first, [damage; 2], "round {round}");
    }
}

#[test]
fn bg7_silly_silas_trades_a_unit_for_one_of_the_shops() {
    let mut lobby = with_hero("silas", "bg-hero-silly-silas");
    let unit = lobby.field(0, "bg-arm-of-the-jempire", 1);
    let low = lobby.field(0, BODY, 2);
    lobby.with(|table| {
        for card in std::mem::take(&mut table.seat_mut(0).shop.units) {
            table.give_back(&card);
        }
    });
    let high = lobby.show(0, "bg-4-mana-7-7");
    assert_eq!(
        lobby.refused(0, lobby.power(Some(unit))),
        "You have no Unit of the tier of a Unit in the shop, or higher.",
        "nothing in the shop is of its tier or lower"
    );
    let shown: Vec<u32> = [
        "bg-direwolf",
        "bg-lone-drifter",
        "bg-midrange-menace",
        "bg-vicious-fledgeling",
    ]
    .map(|id| lobby.show(0, id))
    .to_vec();
    assert_eq!(
        lobby.refused(0, lobby.power(Some(low))),
        "Pick one of your Units of the tier of a Unit in the shop, or higher."
    );
    lobby.act(0, lobby.power(Some(unit)));
    assert_eq!(lobby.seat(0).gold, RICH);
    let find = lobby.seat(0).finds[0].clone();
    assert_eq!((find.to, find.options.len()), (BgFindTo::Shop, 3));
    assert!(find.options.iter().all(|card| shown.contains(&card.uid)));
    let in_shop = |lobby: &Lobby| -> Vec<u32> {
        let mut uids: Vec<u32> = lobby.seat(0).shop.units.iter().map(|card| card.uid).collect();
        uids.sort_unstable();
        uids
    };
    assert_eq!(
        in_shop(&lobby).len(),
        3,
        "the one passed over, the one out of reach and the one given"
    );
    let picked = find.options[1].uid;
    lobby.act(0, BgAction::PickFind { uid: picked });
    assert_eq!(lobby.seat(0).hand[0].uid, picked);
    let mut left: Vec<u32> = [high, unit]
        .into_iter()
        .chain(shown)
        .filter(|uid| *uid != picked)
        .collect();
    left.sort_unstable();
    assert_eq!(in_shop(&lobby), left);
    assert!(lobby.seat(0).board[0].is_none());
}

/// The offers a trade shows keep what Rain Check gave them, in the find, in the shop and past a refresh.
#[test]
fn r9254004_a_kept_unit_stays_kept_through_a_trade() {
    for (refreshed, picks_it) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut lobby = with_hero("kept", "bg-hero-silly-silas");
        lobby.with(|table| {
            for card in std::mem::take(&mut table.seat_mut(0).shop.units) {
                table.give_back(&card);
            }
        });
        let given = lobby.field(0, "bg-arm-of-the-jempire", 1);
        let kept = lobby.show(0, "bg-direwolf");
        let other = lobby.show(0, BODY);
        lobby.with(|table| table.seat_mut(0).shop.units[0].less = 1);
        lobby.cast(0, "bg-rain-check", Some(kept));
        lobby.act(0, lobby.power(Some(given)));
        let view = bg_view(&lobby.state, &lobby.content, 0);
        let mut options = view.own.finds[0].options.iter();
        assert!(options.any(|card| card.uid == kept && card.kept), "its tag");
        let traded = |lobby: &Lobby| {
            let units = &lobby.seat(0).shop.units;
            units
                .iter()
                .find(|card| card.uid == given)
                .map(|card| (card.less, card.kept))
        };
        assert_eq!(traded(&lobby), Some((0, None)), "the one given has neither");
        if refreshed {
            lobby.act(0, lobby.refresh());
        }
        let uid = if picks_it { kept } else { other };
        lobby.act(0, BgAction::PickFind { uid });
        let own = lobby.seat(0);
        assert_eq!(
            (own.hand[0].uid, own.hand[0].less, own.hand[0].kept),
            (uid, 0, None)
        );
        assert!(
            own.shop.units.len() as i32 <= BG_SHOP_UNITS[0],
            "it takes a place of the shop"
        );
        lobby.next_shop();
        let back = lobby.seat(0).shop.units.iter().find(|card| card.uid == kept);
        let back = back.map(|card| (card.less, card.kept));
        assert_eq!(back, (!picks_it).then_some((2, None)), "less by one more, once");
        lobby.whole();
    }
}

#[test]
fn bg7_jazakus_drinks_one_of_three_potions_at_once() {
    for (at, buffs, keywords) in [
        (0, Some((2, 0)), vec![]),
        (1, Some((0, 3)), vec![]),
        (2, None, vec![Keyword::Cleave]),
    ] {
        let mut lobby = with_hero("jazakus", "bg-hero-jazakus");
        lobby.field(0, BODY, 1);
        lobby.act(0, lobby.power(None));
        let find = lobby.seat(0).finds[0].clone();
        assert_eq!((find.to, find.options.len()), (BgFindTo::Cast, 3));
        lobby.act(
            0,
            BgAction::PickFind {
                uid: find.options[at].uid,
            },
        );
        assert!(lobby.seat(0).hand.is_empty());
        let units = fielded(&mut lobby);
        assert_eq!(units[0].buffs.map(|buffs| (buffs.attack, buffs.health)), buffs);
        assert_eq!(units[0].keywords, keywords);
        lobby.end();
        let units = fielded(&mut lobby);
        assert_eq!(
            (units[0].buffs, units[0].keywords.len()),
            (None, 0),
            "for one combat"
        );
    }
}

#[test]
fn bg7_xxfreshjack_launches_a_ship_of_his_taverns_size() {
    let mut lobby = with_hero("fresh", "bg-hero-xxfreshjack");
    lobby.seat_mut(0).tier = 4;
    lobby.field(0, "bg-runt", 1);
    lobby.field(1, "bg-4-mana-7-7", 1);
    let input = fight_of(&mut lobby);
    let hold: Vec<_> = input.p1.starship.iter().map(|piece| piece.stats).collect();
    assert_eq!(hold.len(), 1);
    assert_eq!(hold[0].map(|stats| (stats.attack, stats.health)), Some((4, 4)));
    let (_, boards) = seen(&input);
    assert!(
        boards.iter().any(|board| bodies(board, 0) == [(4, 4)]),
        "it launched"
    );
}

#[test]
fn bg7_drake_breeder_fuses_a_beast_into_its_neighbor() {
    let mut lobby = with_hero("drake", "bg-hero-drake-breeder");
    let wolf = lobby.field(0, "bg-direwolf", 1);
    let krul = lobby.field(0, "bg-krul", 2);
    let human = lobby.field(0, BODY, 3);
    for (unit, why) in [(krul, "a Human stands to its right"), (human, "it is no Beast")] {
        assert_eq!(
            lobby.refused(0, lobby.power(Some(unit))),
            "Pick one of your Beast Units with a Beast Unit to its right.",
            "{why}"
        );
    }
    lobby.act(0, lobby.power(Some(wolf)));
    assert_eq!(lobby.stats(0, wolf), (4 + 5, 3 + 10));
    assert!(lobby.seat(0).board[1].is_none());
    let keywords = super::rules::keywords_of(&lobby.content, lobby.card(0, wolf));
    assert!(
        has_keyword(&keywords, KeywordKind::Windfury) && has_keyword(&keywords, KeywordKind::FirstStrike)
    );
    lobby.next_shop();
    lobby.field(0, "bg-krul", 2);
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    assert_eq!(
        lobby.refused(0, lobby.power(Some(wolf))),
        "You can use your hero power again next round."
    );
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    lobby.act(0, lobby.power(Some(wolf)));
}
