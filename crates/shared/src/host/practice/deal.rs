//! How a practice game is dealt (SPEC §9.9, §9.10): the decks, handicaps and setup the engine creates the
//! game from. Both the page's worker and the server's claim check read it, so a claim folds from exactly
//! the game the worker dealt (R1303000, R2560000).

use jackioh_ai::{AiDeckOptions, build_ai_deck, fixture_gated_sets};
use jackioh_engine::jlards::JlardsSetup;
use jackioh_engine::{
    AI_DIFFICULTY, AI_TUTORIAL, CreateGameOptions, DECK_SIZE, DeckMark, Format, FormatPick, Handicap,
    LastBoardEntry, LeanPick, PerPlayerOpt, PlayerId, Rng, SetName, SetupKind, TUTORIAL_HUMAN,
};

use crate::formats::resolve_format;

use super::types::{PracticeConfig, PracticeDeckChoice};

/// A game dealt: what `create_game` takes, and the config it is played under.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// The game as the engine creates it.
    pub options: CreateGameOptions,
    /// The config played under: a run fight's seed replaces the asked one (R2706000).
    pub config: PracticeConfig,
}

/// R433: the seats whose deck was dealt rather than built, so the human is shown none of it going in. The
/// AI's is never counted dealt: no view shows its seat, and R185's redaction would hide its own library.
fn dealt_seats(config: &PracticeConfig) -> Option<Vec<PlayerId>> {
    // R2706000: a run deck is built over the run, not dealt; R4582000: an Assault fight's is the attempt's.
    if config.is_mode_fight() || config.is_lesson() {
        return None;
    }
    matches!(config.deck, PracticeDeckChoice::Random { .. }).then(|| vec![config.human_seat])
}

/// R1373, R924000: the pick a random deck leans on; R1373's `lean_newest` reads as "newest".
fn lean_of(lean_set: Option<LeanPick>, lean_newest: Option<bool>) -> Option<LeanPick> {
    lean_set.or((lean_newest == Some(true)).then_some(LeanPick::Newest))
}

/// R6372000: the format a free game's Random deck is dealt in, the pick resolved with itself (R6368000);
/// none for All sets and for any other deck.
fn format_of(config: &PracticeConfig) -> Option<Format> {
    if config.is_mode_fight()
        || config.is_lesson()
        || !matches!(config.deck, PracticeDeckChoice::Random { .. })
    {
        return None;
    }
    match resolve_format(config.format, config.format, &config.seed) {
        Some(FormatPick::Format(format)) => Some(format),
        Some(FormatPick::All | FormatPick::Random) | None => None,
    }
}

/// `create_game` checks a preset or saved deck like any other (§2.6). R1373, R924000: a random deck leans
/// as asked, "newest" (R1371) resolved here; the AI's never leans. A player's random deck is dealt from
/// every set: neither the AI's shadow ban nor its soft gate (R1390) applies. R6372000: in `format`, "newest"
/// is the format's newest set and a lean outside it is none (R6368000). R9288000: primed.
fn human_deck(
    seed: &str,
    choice: &PracticeDeckChoice,
    format: Option<Format>,
) -> Result<Vec<String>, String> {
    match choice {
        PracticeDeckChoice::Random {
            lean_set,
            lean_newest,
        } => {
            // R6370000: a lean outside the format deals none.
            let lean = lean_of(*lean_set, *lean_newest).and_then(|pick| pick.resolve_in(format));
            Ok(build_ai_deck(
                &mut Rng::new(&format!("{seed}:human-deck"), 0),
                DECK_SIZE,
                &AiDeckOptions {
                    lean_set: lean,
                    format,
                    ..AiDeckOptions::player()
                },
            ))
        }
        PracticeDeckChoice::Preset {
            cards: Some(cards), ..
        }
        | PracticeDeckChoice::Saved { cards, .. } => Ok(cards.clone()),
        PracticeDeckChoice::Preset { id, cards: None } => Err(format!("unknown preset deck \"{id}\"")),
        PracticeDeckChoice::Jlards { .. } => Err("a Jlore Jlards game deals its own decks".to_string()),
    }
}

/// The decks and handicaps a game is dealt: both decks, the AI's handicap and the human's if any.
struct Deal {
    human_deck: Vec<String>,
    ai_deck: Vec<String>,
    handicap: Handicap,
    human_handicap: Option<Handicap>,
}

/// §9.10, R291: a lesson's fixed decks, the tutorial handicap on the AI (R290) and `TUTORIAL_HUMAN` on the
/// human, whose deck is smaller than `DECK_SIZE` (R1705005); or a free game's (§9.9), none on the human.
/// R2706000: a run fight plays its setup's decks and handicaps whatever `deck` and `difficulty` say, as
/// R4582000's Assault fight does.
fn deal_decks(config: &PracticeConfig, format: Option<Format>) -> Result<Deal, String> {
    if let Some(run) = &config.run {
        return Ok(Deal {
            human_deck: run.human_deck.clone(),
            ai_deck: run.enemy_deck.clone(),
            handicap: run.enemy_handicap,
            human_handicap: Some(run.human_handicap),
        });
    }
    if let Some(assault) = &config.assault {
        return Ok(Deal {
            human_deck: assault.human_deck.clone(),
            ai_deck: assault.enemy_deck.clone(),
            handicap: assault.enemy_handicap,
            human_handicap: Some(assault.human_handicap),
        });
    }
    if let Some(lesson) = &config.lesson {
        let Some(deal) = &config.lesson_deal else {
            return Err(format!("unknown tutorial lesson \"{lesson}\""));
        };
        // R2201001: the lesson's pool hold rides on both seats' handicaps (lessons 1–4).
        let hold = deal.pool_hold.then_some(true);
        return Ok(Deal {
            human_deck: deal.human_deck.clone(),
            ai_deck: deal.ai_deck.clone(),
            handicap: Handicap {
                pool_hold: hold.or(AI_TUTORIAL.pool_hold),
                ..AI_TUTORIAL
            },
            human_handicap: Some(Handicap {
                pool_hold: hold.or(TUTORIAL_HUMAN.pool_hold),
                ..TUTORIAL_HUMAN
            }),
        });
    }
    let handicap = AI_DIFFICULTY[config.difficulty];
    Ok(Deal {
        human_deck: human_deck(&config.seed, &config.deck, format)?,
        ai_deck: build_ai_deck(
            &mut Rng::new(&format!("{}:ai-deck", config.seed), 0),
            handicap.deck_size,
            &AiDeckOptions {
                mana_cap: Some(handicap.mana_cap),
                banned: config.ai_banned.clone(),
                // R5678004: the frozen pool's sets only.
                gated_sets: config.ai_banned.as_ref().map(|_| fixture_gated_sets()),
                // R6372000: dealt in the format, keeping its own ban and gate (R1390).
                format,
                ..AiDeckOptions::default()
            },
        ),
        handicap,
        human_handicap: None,
    })
}

/// `body` and `rest` in seat order, as `home` and its opponent.
fn seat_ordered<T>(home: PlayerId, body: T, rest: T) -> (T, T) {
    match home {
        PlayerId::P1 => (body, rest),
        PlayerId::P2 => (rest, body),
    }
}

/// `value` at `seat`, nothing at the other.
fn only_at<T>(seat: PlayerId, value: T) -> PerPlayerOpt<T> {
    let mut at = PerPlayerOpt::default();
    match seat {
        PlayerId::P1 => at.p1 = Some(value),
        PlayerId::P2 => at.p2 = Some(value),
    }
    at
}

/// Deals the game `config` asks for. `Err` is the engine's reason for a refused deck (size, duplicate,
/// unknown card, handicap) or the config's own (unknown preset, lesson with no decks): the page is told why.
pub fn deal(asked: &PracticeConfig) -> Result<Opening, String> {
    // R2706000: a run fight plays on its setup's seed (the run's, row and column: DR14 B9), so everything
    // below, the AI's stream included, reads it.
    let mut config = asked.clone();
    if let Some(run) = &asked.run {
        config.seed = run.seed.clone();
    }
    // R4582000: an Assault fight plays on its level's seed (`{day seed}-L{level}-A{attempt}`), likewise.
    if let Some(assault) = &asked.assault {
        config.seed = assault.seed.clone();
    }
    if let Some(complexity) = config.jlards_complexity() {
        return deal_jlards(config, complexity);
    }
    let human = config.human_seat;
    let format = format_of(&config);
    let Deal {
        human_deck,
        ai_deck,
        handicap,
        human_handicap,
    } = deal_decks(&config, format)?;
    let mut handicaps = only_at(human.opponent(), handicap);
    if let Some(own) = human_handicap {
        match human {
            PlayerId::P1 => handicaps.p1 = Some(own),
            PlayerId::P2 => handicaps.p2 = Some(own),
        }
    }
    // R508: the human's last board, on a free game only; the AI's seat never has one. R923000: a sandbox
    // brings none; R2706000, R4582000: nor does a run's or Assault's fight.
    let board: Vec<LastBoardEntry> = if config.is_lesson() || config.is_sandbox() || config.is_mode_fight() {
        Vec::new()
    } else {
        config.last_board.clone().unwrap_or_default()
    };
    let last_boards = (!board.is_empty()).then(|| seat_ordered(human, board, Vec::new()));
    // R2706000: the run deck's Radiant and buffed cards, at the human's seat; R4582000: the Assault
    // enemy's, at the AI's. None, no key, so a game without marks hashes as before (DR14 B3).
    let deck_marks = config
        .run
        .as_ref()
        .filter(|run| !run.human_marks.is_empty())
        .map(|run| only_at::<Vec<DeckMark>>(human, run.human_marks.clone()))
        .or_else(|| {
            config
                .assault
                .as_ref()
                .filter(|assault| !assault.enemy_marks.is_empty())
                .map(|assault| only_at::<Vec<DeckMark>>(human.opponent(), assault.enemy_marks.clone()))
        });
    // R4595000: an Assault enemy's deck is dealt from the sets its setup names, at the AI's seat. None,
    // no key, so every other game hashes as before.
    let deck_sets = config
        .assault
        .as_ref()
        .filter(|assault| !assault.enemy_sets.is_empty())
        .map(|assault| only_at::<Vec<SetName>>(human.opponent(), assault.enemy_sets.clone()));
    let options = CreateGameOptions {
        seed: config.seed.clone(),
        decks: seat_ordered(human, human_deck, ai_deck),
        handicaps: Some(handicaps),
        dealt: dealt_seats(&config),
        last_boards,
        deck_marks,
        deck_sets,
        // R923000: the one game whose dev tools the engine takes.
        sandbox: config.is_sandbox().then_some(true),
        // R6372000: the game's random pools are held to the format (R6369000).
        format,
        ..CreateGameOptions::default()
    };
    checked(options, config)
}

/// R10376000: a game of Jlore Jlards (§19.1): the engine deals the decks and the shop from the seed, and
/// neither seat has a handicap or a last board, so the tier is the AI's play alone.
fn deal_jlards(config: PracticeConfig, complexity: u8) -> Result<Opening, String> {
    let options = CreateGameOptions {
        seed: config.seed.clone(),
        jlards: Some(JlardsSetup::at(complexity)),
        ..CreateGameOptions::default()
    };
    checked(options, config)
}

/// `create_game` panics on an illegal deck, and a WebAssembly panic is a trap the page cannot catch, so the
/// engine's own check goes first (R184).
fn checked(options: CreateGameOptions, config: PracticeConfig) -> Result<Opening, String> {
    jackioh_engine::validate_setup(&options, jackioh_engine::registered_catalog(), SetupKind::New)
        .map_err(|error| error.to_string())?;
    Ok(Opening { options, config })
}
