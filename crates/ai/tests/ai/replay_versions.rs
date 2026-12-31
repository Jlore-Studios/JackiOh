//! R767000, #767: a practice-shaped game (the AI on the medium handicap against a random player, real
//! cards) played on catalog version N replays step for step after a patch to N+1 that changes a card it
//! played. Folded under N's catalog, every step's view of both seats is the game's; a version the build
//! does not carry is `earlier_patch`, and a wrong final hash `rules_changed`.

use jackioh_ai::{MatchConfig, MatchHooks, MatchSetup, SeatController, play_match};
use jackioh_engine::config::REPLAY_PAGE_STEPS;
use jackioh_engine::testkit::{
    AI_DIFFICULTY, CardDefs, DECK_SIZE, GameState, IndexMap, PLAYER_IDS, PerPlayer, PerPlayerOpt, PlayerView,
    ReplayInput, ReplayOpen, ReplayRecord, ReplayRefusal, ShippedCatalog, clear_overrides, fold, hash_state,
    reduce_watched, register_catalog_as, register_shipped, registered_catalog, registered_win_rates,
    replay_open, replay_page, view_for,
};

use super::support::{random_decks_sized, register_cards};

const SEEDS_TRIED: u32 = 8;
/// The version the games are played on, and the build's after the patch.
const PLAYED_ON: &str = "v-n";
const BUILD: &str = "v-n+1";

/// R3882000: the cards whose scripts read the win rates of record (tier pools and KPIs, as `card_lists.rs`
/// pins them). The made-up version N ships no record, so a game that played one folds otherwise than on
/// the build and proves nothing here. Core #97 Zephrys reads them too: its Discover ranks every card by a
/// dry run (§10.7, R29), KPIs among them (#5382, #5347).
const RECORD_READERS: [&str; 6] = [
    "core-097",
    "stinkyscape-109",
    "stinkyscapeplus-095",
    "stinkyscapeplus-096",
    "stinkyscapeplus-097",
    "stinkyscapeplus-164",
];

fn patched(catalog: &CardDefs, unit: &str) -> CardDefs {
    let mut patched = catalog.clone();
    if let Some(def) = patched.get_mut(unit) {
        def.base.attack = def.base.attack.map(|attack| attack + 1);
        def.radiant.attack = def.radiant.attack.map(|attack| attack + 1);
    }
    patched
}

/// `random_decks_sized`'s deal less the `RECORD_READERS`, dropped after its shuffle: only a deal that held
/// one changes.
fn decks_without_record_readers(seed: &str, sizes: (i32, i32)) -> (Vec<String>, Vec<String>) {
    let spare = RECORD_READERS.len() as i32;
    let mut dealt = random_decks_sized(seed, (sizes.0 + sizes.1 + spare, 0)).0;
    dealt.retain(|id| !RECORD_READERS.contains(&id.as_str()));
    dealt.truncate((sizes.0 + sizes.1) as usize);
    let second = dealt.split_off(sizes.0 as usize);
    (dealt, second)
}

fn views(state: &GameState) -> [PlayerView; 2] {
    PLAYER_IDS.map(|seat| view_for(state, seat))
}

#[test]
fn r767000_a_practice_game_on_version_n_replays_step_for_step_after_a_patch_to_n_plus_1() {
    register_cards();
    let on_n = registered_catalog().clone();
    let medium = AI_DIFFICULTY.medium;
    let mut proved = 0;
    for n in 1..=SEEDS_TRIED {
        let seed = format!("replay-versions-{n}");
        let decks = decks_without_record_readers(&seed, (medium.deck_size, DECK_SIZE));
        let handicaps = PerPlayerOpt {
            p1: Some(medium),
            p2: None,
        };
        let config = MatchConfig {
            seed: seed.clone(),
            decks: decks.clone(),
            handicaps: Some(handicaps.clone()),
            controllers: PerPlayer::new(SeatController::Greedy, SeatController::Random),
            max_actions: Some(120),
            setup: MatchSetup::default(),
        };
        // Both seats' views of the dealt state and of the state after each action, taken as it is played.
        let mut shown: Vec<[PlayerView; 2]> = Vec::new();
        let mut dealt: Option<GameState> = None;
        let record = {
            let mut hooks = MatchHooks {
                after_action: Some(Box::new(|before, after, _, _| {
                    if shown.is_empty() {
                        dealt = Some(before.clone());
                        shown.push(views(before));
                    }
                    shown.push(views(after));
                })),
                ..MatchHooks::default()
            };
            play_match(&config, &mut hooks)
        };
        let input = |log| ReplayInput {
            seed: seed.clone(),
            decks: decks.clone(),
            log,
            handicaps: Some(handicaps.clone()),
            ..ReplayInput::default()
        };
        // A fold of the whole log carries every prefix's errors.
        let whole = fold(&input(record.log.clone()));
        assert!(whole.errors.is_empty(), "{seed}: {:?}", whole.errors);
        assert_eq!(hash_state(&whole.state), record.hash, "{seed}");
        if record
            .played
            .p1
            .iter()
            .chain(record.played.p2.iter())
            .any(|id| RECORD_READERS.contains(&id.as_str()))
        {
            continue;
        }
        let Some(unit) = record
            .played
            .p1
            .iter()
            .chain(record.played.p2.iter())
            .find(|id| on_n.get(*id).is_some_and(|def| def.base.attack.is_some()))
        else {
            continue;
        };
        // The match plays unwatched and a page is watched, so each action is taken again watched, still on N:
        // the views must be the match's own, and gain the trail a page's step is held to (R10440000).
        let mut state = dealt.expect("a game with a played unit took an action");
        assert_eq!(record.log.len() + 1, shown.len(), "{seed}");
        for (action, played) in record.log.iter().zip(&mut shown[1..]) {
            state = reduce_watched(&state, action, &PLAYER_IDS).state;
            for (watched, played) in views(&state).into_iter().zip(played) {
                played.trail.clone_from(&watched.trail);
                assert_eq!(
                    watched, *played,
                    "{seed}: watching {} changed its view",
                    action.nonce
                );
            }
        }
        assert!(
            shown.iter().flatten().any(|view| !view.trail.is_empty()),
            "{seed}: no step has a trail"
        );

        // N shipped with the table the game was played with (R1266000).
        register_shipped(vec![
            ShippedCatalog::new(PLAYED_ON, on_n.clone(), IndexMap::new())
                .with_win_rates(registered_win_rates().clone()),
        ]);
        register_catalog_as(patched(&on_n, unit), BUILD);
        let game = input(record.log.clone());
        if hash_state(&fold(&game).state) == record.hash {
            clear_overrides();
            continue;
        }
        let on = |version: &str, hash: &str| ReplayRecord {
            catalog_version: version.to_string(),
            final_hash: hash.to_string(),
        };
        let ReplayOpen::Ready { steps, checkpoints } =
            replay_open(&game, &on(PLAYED_ON, &record.hash), BUILD)
        else {
            panic!("{seed}: a game on a carried version was refused");
        };
        assert_eq!(steps, shown.len(), "{seed}");
        for (at, seat) in PLAYER_IDS.into_iter().enumerate() {
            let mut from = 0;
            while from < steps {
                let page = replay_page(&checkpoints, seat, from, REPLAY_PAGE_STEPS);
                assert!(!page.steps.is_empty(), "{seed} {seat} {from}");
                for step in &page.steps {
                    assert_eq!(
                        step.view, shown[step.step][at],
                        "{seed} {seat} step {}",
                        step.step
                    );
                }
                from += page.steps.len();
            }
        }
        let refused = |reason| ReplayOpen::Refused { reason };
        assert_eq!(
            replay_open(&game, &on("v-gone", &record.hash), BUILD),
            refused(ReplayRefusal::EarlierPatch)
        );
        assert_eq!(
            replay_open(&game, &on(PLAYED_ON, "00000000"), BUILD),
            refused(ReplayRefusal::RulesChanged)
        );
        clear_overrides();
        proved += 1;
    }
    assert!(proved > 0, "no seed played a unit whose patch changes its game");
}
