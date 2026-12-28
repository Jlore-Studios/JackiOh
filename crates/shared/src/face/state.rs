//! The per-card states a face draws beside its printed text (SPEC §10.8): Brittle (B3.3, R385), Temporary
//! (#2437), enchantments (B5 E39), a unit-zone card as a Unit (B3.1, R383), Degrade/Upgrade (B3.4, R386,
//! `tuning.rs`), open quests (Classic #90, B5 E33, R404), a staged quest's stage (R1854000). Each is a badge
//! and an inspect line (R373, R432: "(N) Cost" the noun, "costs (N)" the verb; ME-CN, R1301: Chinese faces),
//! read off the face (CLAUDE.md rule 7); the quest's box is `quest.rs` (R2450000).

use indexmap::IndexMap;
use jackioh_engine::wire::{
    CardType, Enchantment, QuestOpenView, QuestStageState, QuestStageView, QuestView, Rarity,
};

use crate::config::TEMPORARY_LAST_COUNT;

use super::language::Tongue;
use super::tuning::verdict_word;
use super::types::{
    AnimatedFace, BadgeIcon, DormantFace, FaceTuning, Locale, StarshipFace, StateBadge, StateBadgeKind,
    TuneVerdict,
};
use super::words::Words;

/// #2437: Temporary's glyph; each glyph is in text presentation (U+FE0E).
const TEMPORARY_GLYPH: &str = "\u{231B}\u{FE0E}";
/// R1174000: frost.
const FROZEN_GLYPH: &str = "\u{2744}\u{FE0E}";
const DORMANT_GLYPH: &str = "\u{263E}\u{FE0E}";
const STARSHIP_GLYPH: &str = "\u{2604}\u{FE0E}";
pub const EVOLVED_GLYPH: &str = "\u{2726}\u{FE0E}";
/// R3536005, §6.3
pub const EVOLVED_WORDS: &str =
    "Evolved: its Evolve has happened, or happens as it enters the field; it evolves only once";

/// B5 E35, §6.1
const BERSERK_WORDS: &str = "Berserk: at the start and end of its controller's turn it attacks its own hero";
/// R1174000, R2246000, R9131001, §6.1
const FROZEN_WORDS: &str = "Frozen: can't attack, switch position, use its Activate or, as a Trap, reveal; it thaws at the end of the turn it could have acted in";
/// R1848000, R2246000, §6.1
const FROZEN_FOREVER_WORDS: &str =
    "Frozen forever: can't attack, switch position or use its Activate, and never thaws";
/// R1839000, §6.1: no countdown.
const DORMANT_WORDS: &str =
    "Dormant: it can't attack or be attacked and nothing reaches it, until an effect awakens it";
/// R1839001: the last countdown turn.
const DORMANT_NEXT_TURN_WORDS: &str =
    "Dormant: it awakens at the start of its controller's next turn; until then nothing reaches it";

/// R9534001: made during the game. One glyph, as every note's is: the word ran into the words beside it.
const CREATED_GLYPH: &str = "+";
/// R9534001: a card's old version.
const PAST_GLYPH: &str = "\u{21BA}\u{FE0E}";
/// R9534001
const PAST_WORDS: &str = "Past card: as it was in {version}";

pub fn brittle_words(words: Words, count: i32) -> String {
    words.say_with("Brittle {n}: crumbles at 0", &[("n", count.to_string())])
}

/// #2437, R637, R2179001: with the count left in its owner's hand.
pub fn temporary_words(words: Words, count: i32) -> String {
    if count > TEMPORARY_LAST_COUNT {
        return words.say_with(
            "Temporary {n}: discarded after {n} of its owner's ends of turn",
            &[("n", count.to_string())],
        );
    }
    words.say("Temporary 1: discarded at the end of its owner's turn")
}

pub fn quest_progress(quest: &QuestOpenView) -> String {
    format!("{}/{}", quest.progress, quest.goal)
}

/// R404: an open quest in words, "Quest: Draw 2 cards (1/2)"; R1854002: with the cost its play must have.
pub fn quest_words(words: Words, quest: &QuestOpenView) -> String {
    words.whole(|words| quest_sentence(words, quest))
}

fn quest_sentence(words: Words, quest: &QuestOpenView) -> String {
    let text = words.say(&quest.text);
    let progress = quest_progress(quest);
    match quest.cost {
        None => words.say_with(
            "Quest: {text} ({progress})",
            &[("text", text), ("progress", progress)],
        ),
        Some(cost) => words.say_with(
            "Quest: {text}, a card that costs ({cost}) ({progress})",
            &[("text", text), ("cost", cost.to_string()), ("progress", progress)],
        ),
    }
}

/// R1854000: a staged line's current stage (the open one, else the one awaiting a return, else the last
/// done) and its number.
pub fn current_stage(stages: &[QuestStageView]) -> Option<(&QuestStageView, usize)> {
    let at = stages
        .iter()
        .position(|stage| stage.state == QuestStageState::Current)
        .or_else(|| stages.iter().position(|stage| stage.hear_back.is_some()))
        .or_else(|| {
            stages
                .iter()
                .rposition(|stage| stage.state == QuestStageState::Done)
        })?;
    Some((&stages[at], at + 1))
}

/// R1854000, R1854004, R2450000: "Stage 2 of 3, Comradery", with the turns left while waiting.
pub fn stage_title(words: Words, number: usize, of: usize, name: &str, wait: Option<i32>) -> String {
    let base = [
        ("n", number.to_string()),
        ("of", of.to_string()),
        ("name", name.to_string()),
    ];
    match wait {
        None => words.say_with("Stage {n} of {of}, {name}", &base),
        Some(wait) if wait <= 1 => words.say_with("Stage {n} of {of}, {name}, hearing back next turn", &base),
        Some(wait) => {
            let mut all = base.to_vec();
            all.push(("turns", wait.to_string()));
            words.say_with("Stage {n} of {of}, {name}, hearing back in {turns} turns", &all)
        }
    }
}

pub fn stage_words(words: Words, stages: &[QuestStageView]) -> String {
    if !stages.is_empty() && stages.iter().all(|stage| stage.state == QuestStageState::Done) {
        return words.say("Quest complete");
    }
    match current_stage(stages) {
        None => String::new(),
        Some((stage, number)) => words.whole(|words| {
            stage_title(
                words,
                number,
                stages.len(),
                &words.say(&stage.name),
                stage.hear_back,
            )
        }),
    }
}

/// E39, R432: an enchantment in words; `radiant` is the face it rides (Classic #55's swap, R671).
pub fn enchantment_words(words: Words, enchantment: &Enchantment, radiant: bool) -> String {
    match enchantment {
        Enchantment::ReturnAfterResolve { floor } => words.say_with(
            "Returns to hand · can't cost less than ({floor})",
            &[("floor", floor.to_string())],
        ),
        Enchantment::CastOnDraw => words.say("Cast on draw"),
        Enchantment::TargetEnemies => words.say("Targets enemies"),
        Enchantment::SwapsBook { .. } => {
            if radiant {
                words.say("End of turn: Become a random other Radiant Book")
            } else {
                words.say("End of turn: Become a random other Book")
            }
        }
        Enchantment::Trace { rarity, cost } => {
            words.whole(|words| trace_words(words, *rarity, *cost, radiant))
        }
        Enchantment::CastOnDiscard => words.say("Cast on Discard"),
        Enchantment::DisenchantDiscount { amount, .. } => words.say_with(
            "Disenchant: The others cost ({amount}) less",
            &[("amount", amount.to_string())],
        ),
        Enchantment::Overload { amount } => {
            words.say_with("Overload ({amount})", &[("amount", amount.to_string())])
        }
        // R9686000.
        Enchantment::Bind { turns: 1 } => words.say("Bound: can't be played this turn"),
        Enchantment::Bind { turns } => words.say_with(
            "Bound: can't be played for {turns} turns",
            &[("turns", turns.to_string())],
        ),
    }
}

/// R7767001, R7767002: a Trace's text on the card it became, its kept cost after it.
fn trace_words(words: Words, rarity: Rarity, cost: Option<i32>, radiant: bool) -> String {
    let rarity = words.say(rarity.as_str());
    let line = if radiant {
        words.say_with(
            "End of turn: Transform this into a random Radiant {rarity} card",
            &[("rarity", rarity)],
        )
    } else {
        words.say_with(
            "End of turn: Transform this into a random {rarity} card",
            &[("rarity", rarity)],
        )
    };
    match cost {
        Some(cost) => {
            let always = words.say_with("It always costs ({cost})", &[("cost", cost.to_string())]);
            format!("{line} · {always}")
        }
        None => line,
    }
}

/// R1852000, R1852003, R1852005: pieces held, launched or not.
pub fn starship_words(words: Words, pieces: i32, launched: bool) -> String {
    if launched {
        return words.say_with(
            "Starship: launched with {n} Starship Pieces fused into it",
            &[("n", pieces.to_string())],
        );
    }
    words.say_with(
        "Dormant Starship: {n} Starship Pieces fused into it; its Activate launches it",
        &[("n", pieces.to_string())],
    )
}

/// R1839000, R1839001: with its countdown, if any.
pub fn dormant_words(words: Words, turns: Option<i32>) -> String {
    match turns {
        None => words.say(DORMANT_WORDS),
        Some(turns) if turns <= 1 => words.say(DORMANT_NEXT_TURN_WORDS),
        Some(turns) => words.say_with(
            "Dormant: it awakens {n} of its controller's turns from now; until then nothing reaches it",
            &[("n", turns.to_string())],
        ),
    }
}

fn enchantment_icon(enchantment: &Enchantment) -> BadgeIcon {
    match enchantment {
        Enchantment::ReturnAfterResolve { .. } => BadgeIcon::ReturnHand,
        Enchantment::CastOnDraw => BadgeIcon::CastOnDraw,
        Enchantment::TargetEnemies => BadgeIcon::Target,
        Enchantment::SwapsBook { .. } => BadgeIcon::Cog,
        Enchantment::Trace { .. } => BadgeIcon::Cog,
        Enchantment::CastOnDiscard => BadgeIcon::CastOnDraw,
        Enchantment::DisenchantDiscount { .. } => BadgeIcon::Cog,
        Enchantment::Overload { .. } => BadgeIcon::Cog,
        Enchantment::Bind { .. } => BadgeIcon::Chains,
    }
}

fn enchantment_kind(enchantment: &Enchantment) -> (StateBadgeKind, &'static str) {
    match enchantment {
        Enchantment::ReturnAfterResolve { .. } => (StateBadgeKind::ReturnAfterResolve, "returnAfterResolve"),
        Enchantment::CastOnDraw => (StateBadgeKind::CastOnDraw, "castOnDraw"),
        Enchantment::TargetEnemies => (StateBadgeKind::TargetEnemies, "targetEnemies"),
        Enchantment::SwapsBook { .. } => (StateBadgeKind::SwapsBook, "swapsBook"),
        Enchantment::Trace { .. } => (StateBadgeKind::Trace, "trace"),
        Enchantment::CastOnDiscard => (StateBadgeKind::CastOnDiscard, "castOnDiscard"),
        Enchantment::DisenchantDiscount { .. } => (StateBadgeKind::DisenchantDiscount, "disenchantDiscount"),
        Enchantment::Overload { .. } => (StateBadgeKind::Overload, "overload"),
        Enchantment::Bind { .. } => (StateBadgeKind::Bind, "bind"),
    }
}

/// R383: a Field Spell, Trap or Field Trap in a unit zone as a Unit, and an Animated card's return lane.
pub fn animated_words(words: Words, animated: &AnimatedFace, type_: CardType) -> String {
    match animated.home {
        None => {
            let kind = words.tongue(false).type_word(type_).to_string();
            words.say_with(
                "Animated: this {type} stands in a unit zone as a Unit",
                &[("type", kind)],
            )
        }
        Some(lane) => words.say_with(
            "Animated on your turn: back to its backrow (lane {lane}) at the end of its controller's turn",
            &[("lane", lane.to_string())],
        ),
    }
}

pub fn distinct_enchantments(list: &[Enchantment]) -> Vec<&Enchantment> {
    let mut out: Vec<&Enchantment> = Vec::new();
    for entry in list {
        if !out.contains(&entry) {
            out.push(entry);
        }
    }
    out
}

pub struct BadgeFacts<'a> {
    pub words: Words<'a>,
    pub radiant: bool,
    pub type_: CardType,
    /// The card's own words (R1301).
    pub tongue: Tongue<'a>,
    pub brittle: Option<i32>,
    pub temporary: Option<i32>,
    pub quest: Option<&'a QuestView>,
    pub tuning: Option<&'a FaceTuning>,
    pub enchantments: &'a [Enchantment],
    pub animated: Option<&'a AnimatedFace>,
    pub berserk: bool,
    pub frozen: bool,
    pub frozen_forever: bool,
    pub dormant: Option<&'a DormantFace>,
    pub starship: Option<&'a StarshipFace>,
    pub created: bool,
    /// R8748000: its maker's name, in the face's language.
    pub maker: Option<&'a str>,
    /// R9534001: the version a past card is.
    pub past: Option<&'a str>,
    pub evolved: bool,
}

fn data(pairs: &[(&str, String)]) -> IndexMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

pub fn state_badges(facts: &BadgeFacts<'_>) -> Vec<StateBadge> {
    let words = facts.words;
    let mut badges = Vec::new();
    if let Some(brittle) = facts.brittle {
        badges.push(StateBadge {
            kind: StateBadgeKind::Brittle,
            text: Some(brittle.to_string()),
            icon: Some(BadgeIcon::Brittle),
            words: brittle_words(words, brittle),
            data: data(&[("data-brittle", brittle.to_string())]),
        });
    }
    // #2437: a hand card's Temporary count (R1839000).
    if let Some(temporary) = facts.temporary {
        badges.push(StateBadge {
            kind: StateBadgeKind::Temporary,
            text: Some(format!("{TEMPORARY_GLYPH}{temporary}")),
            icon: None,
            words: temporary_words(words, temporary),
            data: data(&[("data-temporary", temporary.to_string())]),
        });
    }
    if let Some(quest) = facts.quest {
        for open in &quest.open {
            badges.push(StateBadge {
                kind: StateBadgeKind::Quest,
                text: Some(quest_progress(open)),
                icon: None,
                words: quest_words(words, open),
                data: data(&[
                    ("data-quest", open.id.clone()),
                    ("data-progress", open.progress.to_string()),
                    ("data-goal", open.goal.to_string()),
                ]),
            });
        }
    }
    let stages: &[QuestStageView] = facts
        .quest
        .and_then(|quest| quest.stages.as_deref())
        .unwrap_or(&[]);
    if let Some((stage, number)) = current_stage(stages) {
        let mut pairs = vec![
            ("data-stage", number.to_string()),
            ("data-stages", stages.len().to_string()),
            ("data-stage-state", stage.state.as_str().to_string()),
        ];
        if let Some(waiting) = stage.hear_back {
            pairs.push(("data-hear-back", waiting.to_string()));
        }
        badges.push(StateBadge {
            kind: StateBadgeKind::QuestStage,
            text: Some(format!("{number}/{}", stages.len())),
            icon: None,
            words: stage_words(words, stages),
            data: data(&pairs),
        });
    }
    if let Some(tuning) = facts.tuning {
        let key = match tuning.verdict {
            TuneVerdict::Upgraded => "upgraded",
            TuneVerdict::Degraded => "degraded",
            TuneVerdict::Tuned => "tuned",
        };
        badges.push(StateBadge {
            kind: StateBadgeKind::Tuned,
            text: Some(tuning.glyph.clone()),
            icon: None,
            words: tuning.summary.clone(),
            data: data(&[
                ("data-tuned", key.to_string()),
                ("data-tuned-word", verdict_word(tuning.verdict).to_string()),
            ]),
        });
    }
    for enchantment in distinct_enchantments(facts.enchantments) {
        let (kind, name) = enchantment_kind(enchantment);
        let mut pairs = vec![("data-enchantment", name.to_string())];
        if let Enchantment::ReturnAfterResolve { floor } = enchantment {
            pairs.push(("data-floor", floor.to_string()));
        }
        badges.push(StateBadge {
            kind,
            text: None,
            icon: Some(enchantment_icon(enchantment)),
            words: enchantment_words(words, enchantment, facts.radiant),
            data: data(&pairs),
        });
    }
    if let Some(animated) = facts.animated {
        badges.push(StateBadge {
            kind: StateBadgeKind::Animated,
            text: None,
            icon: Some(BadgeIcon::Cog),
            words: animated_words(words, animated, facts.type_),
            data: data(&[(
                "data-animated",
                animated.home.map_or("true".to_string(), |home| home.to_string()),
            )]),
        });
    }
    if facts.berserk {
        badges.push(StateBadge {
            kind: StateBadgeKind::Berserk,
            text: None,
            icon: Some(BadgeIcon::Sword),
            words: words.say(BERSERK_WORDS),
            data: data(&[("data-berserk", "true".to_string())]),
        });
    }
    if facts.frozen {
        let line = if facts.frozen_forever {
            FROZEN_FOREVER_WORDS
        } else {
            FROZEN_WORDS
        };
        badges.push(StateBadge {
            kind: StateBadgeKind::Frozen,
            text: Some(FROZEN_GLYPH.to_string()),
            icon: None,
            words: words.say(line),
            data: data(&[(
                "data-frozen",
                if facts.frozen_forever { "forever" } else { "true" }.to_string(),
            )]),
        });
    }
    if facts.evolved {
        badges.push(StateBadge {
            kind: StateBadgeKind::Evolved,
            text: Some(EVOLVED_GLYPH.to_string()),
            icon: None,
            words: words.say(EVOLVED_WORDS),
            data: data(&[("data-evolved", "true".to_string())]),
        });
    }
    if let Some(dormant) = facts.dormant {
        badges.push(StateBadge {
            kind: StateBadgeKind::Dormant,
            text: Some(dormant.turns.map_or(DORMANT_GLYPH.to_string(), |turns| {
                format!("{DORMANT_GLYPH}{turns}")
            })),
            icon: None,
            words: dormant_words(words, dormant.turns),
            data: data(&[(
                "data-dormant",
                dormant
                    .turns
                    .map_or("true".to_string(), |turns| turns.to_string()),
            )]),
        });
    }
    if let Some(starship) = facts.starship {
        badges.push(StateBadge {
            kind: StateBadgeKind::Starship,
            text: Some(format!("{STARSHIP_GLYPH}{}", starship.pieces)),
            icon: None,
            words: starship_words(words, starship.pieces, starship.launched),
            data: data(&[
                (
                    "data-starship",
                    if starship.launched { "launched" } else { "dormant" }.to_string(),
                ),
                ("data-starship-pieces", starship.pieces.to_string()),
            ]),
        });
    }
    // R8748000: a card shown in Chinese (R1301) says how it came to be in Chinese to any reader.
    let words = if facts.tongue.is_chinese() {
        Words::new(Locale::ZhCn)
    } else {
        words
    };
    // MD-B6, R943: a Created card; R2647000: only the inspect notes list it.
    if facts.created {
        badges.push(StateBadge {
            kind: StateBadgeKind::Created,
            text: Some(CREATED_GLYPH.to_string()),
            icon: None,
            words: match facts.maker {
                Some(name) => words.say_with("Created by {name}", &[("name", name.to_string())]),
                None => words.say("Created: made during the game"),
            },
            data: data(&[("data-created", "true".to_string())]),
        });
    }
    // R9534001: under it, in the same notes alone: the face's name already ends with the version.
    if let Some(version) = facts.past {
        badges.push(StateBadge {
            kind: StateBadgeKind::Past,
            text: Some(PAST_GLYPH.to_string()),
            icon: None,
            words: words.say_with(PAST_WORDS, &[("version", version.to_string())]),
            data: data(&[("data-past", version.to_string())]),
        });
    }
    badges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(name: &str, state: QuestStageState, hear_back: Option<i32>) -> QuestStageView {
        QuestStageView {
            name: name.to_string(),
            state,
            goals: Vec::new(),
            reward: String::new(),
            hear_back,
        }
    }

    #[test]
    fn the_stage_a_line_stands_at_is_the_open_one_then_the_one_it_hears_back_with_then_the_last_done() {
        let stages = [
            stage("A", QuestStageState::Done, None),
            stage("B", QuestStageState::Current, None),
            stage("C", QuestStageState::Upcoming, None),
        ];
        assert_eq!(current_stage(&stages).map(|(_, number)| number), Some(2));
        let waiting = [
            stage("A", QuestStageState::Done, None),
            stage("B", QuestStageState::Upcoming, Some(2)),
        ];
        assert_eq!(current_stage(&waiting).map(|(_, number)| number), Some(2));
        let done = [
            stage("A", QuestStageState::Done, None),
            stage("B", QuestStageState::Done, None),
        ];
        assert_eq!(current_stage(&done).map(|(_, number)| number), Some(2));
        assert!(current_stage(&[]).is_none());
    }

    #[test]
    fn a_stage_is_named_with_the_turns_left_before_it_opens() {
        let en = Words::new(Locale::En);
        assert_eq!(
            stage_title(en, 2, 3, "Comradery", None),
            "Stage 2 of 3, Comradery"
        );
        assert_eq!(
            stage_title(en, 2, 3, "Comradery", Some(1)),
            "Stage 2 of 3, Comradery, hearing back next turn"
        );
        assert_eq!(
            stage_title(en, 2, 3, "Comradery", Some(4)),
            "Stage 2 of 3, Comradery, hearing back in 4 turns"
        );
    }

    #[test]
    fn a_temporary_card_says_how_many_ends_of_turn_it_has() {
        let en = Words::new(Locale::En);
        assert_eq!(
            temporary_words(en, 1),
            "Temporary 1: discarded at the end of its owner's turn"
        );
        assert_eq!(
            temporary_words(en, 3),
            "Temporary 3: discarded after 3 of its owner's ends of turn"
        );
    }

    fn open(cost: Option<i32>) -> QuestOpenView {
        serde_json::from_value(serde_json::json!({
            "id": "q", "text": "Draw 2 cards", "progress": 1, "goal": 3, "rewards": [], "cost": cost,
        }))
        .expect("an open quest")
    }

    /// R404, R1854002
    #[test]
    fn r404_an_open_quest_says_its_goal_and_progress() {
        let en = Words::new(Locale::En);
        assert_eq!(quest_progress(&open(None)), "1/3");
        assert_eq!(quest_words(en, &open(None)), "Quest: Draw 2 cards (1/3)");
        assert_eq!(
            quest_words(en, &open(Some(2))),
            "Quest: Draw 2 cards, a card that costs (2) (1/3)"
        );
    }

    /// R1854000: a staged quest's words: complete when every stage is done, else its current stage.
    #[test]
    fn r1854000_a_staged_quests_words_are_complete_or_its_stage() {
        let en = Words::new(Locale::En);
        let done = [
            stage("Initiation", QuestStageState::Done, None),
            stage("Comradery", QuestStageState::Done, None),
        ];
        assert_eq!(stage_words(en, &done), "Quest complete");
        let current = [
            stage("Initiation", QuestStageState::Done, None),
            stage("Comradery", QuestStageState::Current, None),
        ];
        assert_eq!(stage_words(en, &current), "Stage 2 of 2, Comradery");
        assert_eq!(stage_words(en, &[]), "");
    }

    /// E39, R432, R671
    #[test]
    fn r432_each_enchantment_in_words() {
        let en = Words::new(Locale::En);
        assert_eq!(
            enchantment_words(en, &Enchantment::ReturnAfterResolve { floor: 2 }, false),
            "Returns to hand · can't cost less than (2)"
        );
        assert_eq!(
            enchantment_words(en, &Enchantment::CastOnDraw, false),
            "Cast on draw"
        );
        assert_eq!(
            enchantment_words(en, &Enchantment::TargetEnemies, false),
            "Targets enemies"
        );
        let swap = Enchantment::SwapsBook {
            from: "classic-055".to_string(),
        };
        assert_eq!(
            enchantment_words(en, &swap, false),
            "End of turn: Become a random other Book"
        );
        assert_eq!(
            enchantment_words(en, &swap, true),
            "End of turn: Become a random other Radiant Book"
        );
    }

    /// R1852003, R1852005, R1839001: Starship words before and after launch; Dormant countdown.
    #[test]
    fn r1839001_a_starships_and_a_dormant_cards_words() {
        let en = Words::new(Locale::En);
        assert_eq!(
            starship_words(en, 3, true),
            "Starship: launched with 3 Starship Pieces fused into it"
        );
        assert_eq!(
            starship_words(en, 3, false),
            "Dormant Starship: 3 Starship Pieces fused into it; its Activate launches it"
        );
        assert_eq!(dormant_words(en, None), en.say(DORMANT_WORDS));
        assert_eq!(dormant_words(en, Some(1)), en.say(DORMANT_NEXT_TURN_WORDS));
        assert_eq!(
            dormant_words(en, Some(3)),
            "Dormant: it awakens 3 of its controller's turns from now; until then nothing reaches it"
        );
        assert_ne!(
            DORMANT_WORDS, DORMANT_NEXT_TURN_WORDS,
            "PREMISE: the two read differently"
        );
    }

    #[test]
    fn r383_an_animated_cards_words() {
        let en = Words::new(Locale::En);
        assert_eq!(
            animated_words(en, &AnimatedFace { home: None }, CardType::FieldSpell),
            "Animated: this Field Spell stands in a unit zone as a Unit"
        );
        assert_eq!(
            animated_words(en, &AnimatedFace { home: Some(2) }, CardType::Trap),
            "Animated on your turn: back to its backrow (lane 2) at the end of its controller's turn"
        );
    }

    #[test]
    fn each_enchantment_once_and_a_badges_data_by_key() {
        let list = [
            Enchantment::CastOnDraw,
            Enchantment::TargetEnemies,
            Enchantment::CastOnDraw,
        ];
        assert_eq!(
            distinct_enchantments(&list),
            vec![&Enchantment::CastOnDraw, &Enchantment::TargetEnemies]
        );
        let pairs = data(&[("count", "2".to_string())]);
        assert_eq!(pairs.get("count").map(String::as_str), Some("2"));
    }
}
