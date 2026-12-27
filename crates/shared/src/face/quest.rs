//! A Quest card's rules box (the Quest tag, R1837000; R2450000): it prints only the stage the card stands at.
//!
//! A staged Quest (Stinkyscape #7 The Greatest Heist, #112 Job Application, R1854000) has a catalog line per
//! stage, "Quest: Stage 2, Comradery. <goal>. Reward: <reward>." (or a Chinese face's, R1301), and prints one
//! in their place: on the field, the stage the view's line stands at (`QuestView.stages`) with the goal it
//! drew (R1854002) or, while waiting to hear back, the turns left (R1854004); off the field, its first. A
//! staged Quest with no stage lines (Vainglorious's five, R9022000) prints its quest once: its own Quest line
//! with the count, or its current stage in the view's words where one line covers several stages. In
//! Too Deep's tree (Classic #90, R404, R543) has no stage lines: on the field it prints its text, open quests
//! with rewards and auras; off the field, its text alone.
//!
//! All of it is the catalog face's words and the view's public quest line, the same on both seats (R1854000,
//! CLAUDE.md rule 7). Radiant marks (R277) and tuned numbers (R386) move with their words (`assemble`). The
//! hover preview, touch sheet and detail view keep the whole text; the inspect overlay lists every stage.

use jackioh_engine::wire::{QuestStageState, QuestStageView, QuestView, Tag};

use super::chinese::list_separator;
use super::diff::TextRange;
use super::language::Tongue;
use super::state::{current_stage, quest_progress, quest_words, stage_title, stage_words};
use super::text::Text;
use super::tuning::TunedRange;
use super::words::Words;

pub struct QuestFace {
    pub text: Text,
    pub less: bool,
}

const QUEST_TAG: Tag = Tag::Quest;

/// A stage line's head, English or a Chinese face's (R1301), and where its reward starts.
#[derive(Clone, Copy)]
pub struct StageForm<'a> {
    pub lead: &'a str,
    pub before: &'a str,
    pub middle: &'a str,
    pub stop: &'a str,
    pub reward: &'a str,
    /// What stands around a progress, "(7/10)".
    pub count: [&'a str; 2],
}

const STAGE_FORMS: [StageForm<'static>; 2] = [
    StageForm {
        lead: "Quest: ",
        before: "Stage ",
        middle: ", ",
        stop: ". ",
        reward: "Reward: ",
        count: [" (", ")"],
    },
    StageForm {
        lead: "任务：",
        before: "第",
        middle: "阶段，",
        stop: "。",
        reward: "奖励：",
        count: ["（", "）"],
    },
];

struct StageLine {
    number: usize,
    name: String,
    start: usize,
    quest: usize,
    goal: usize,
    reward: usize,
    end: usize,
    stop: String,
}

struct Line {
    start: usize,
    end: usize,
    stage: Option<StageLine>,
}

enum Piece {
    Span { from: usize, to: usize },
    Words(String),
}

/// The forms a text may be in: English, Chinese, and the `Language` it is in (R9596000).
fn forms_of(tongue: Tongue<'_>) -> Vec<StageForm<'_>> {
    STAGE_FORMS.into_iter().chain(tongue.stage_form()).collect()
}

fn starts_with_at(line: &[char], at: usize, literal: &str) -> Option<usize> {
    let mut i = at;
    for c in literal.chars() {
        if line.get(i) != Some(&c) {
            return None;
        }
        i += 1;
    }
    Some(i)
}

fn stage_of(line: &[char], start: usize, forms: &[StageForm<'_>]) -> Option<StageLine> {
    for form in forms {
        let Some(lead_end) = starts_with_at(line, 0, form.lead) else {
            continue;
        };
        let Some(number_at) = starts_with_at(line, lead_end, form.before) else {
            continue;
        };
        let digits = line[number_at..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits == 0 {
            continue;
        }
        let Some(name_at) = starts_with_at(line, number_at + digits, form.middle) else {
            continue;
        };
        let stop: Vec<char> = form.stop.chars().collect();
        let Some(stop_at) = (name_at + 1..line.len()).find(|at| line[*at..].starts_with(&stop)) else {
            continue;
        };
        let head = stop_at + stop.len();
        let number = line[number_at..number_at + digits]
            .iter()
            .collect::<String>()
            .parse()
            .ok()?;
        let reward_words: Vec<char> = form.reward.chars().collect();
        let reward = (head..line.len()).find(|at| line[*at..].starts_with(&reward_words));
        return Some(StageLine {
            number,
            name: line[name_at..stop_at].iter().collect(),
            start,
            quest: start + lead_end,
            goal: start + head,
            reward: start + reward.unwrap_or(line.len()),
            end: start + line.len(),
            stop: form.stop.to_string(),
        });
    }
    None
}

fn lines_of(full: &[char], forms: &[StageForm<'_>]) -> Vec<Line> {
    let mut start = 0;
    full.split(|c| *c == '\n')
        .map(|line| {
            let at = start;
            start += line.len() + 1;
            Line {
                start: at,
                end: at + line.len(),
                stage: stage_of(line, at, forms),
            }
        })
        .collect()
}

fn assemble(text: &Text, pieces: &[Piece]) -> Text {
    let mut full: Vec<char> = Vec::new();
    let mut marks: Vec<TextRange> = Vec::new();
    let mut tuned: Vec<TunedRange> = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Words(words) => full.extend(words.chars()),
            Piece::Span { from, to } => {
                let by = full.len() as isize - *from as isize;
                for mark in &text.marks {
                    let (start, end) = (mark.start.max(*from), mark.end.min(*to));
                    if start < end {
                        marks.push(TextRange {
                            start: start.saturating_add_signed(by),
                            end: end.saturating_add_signed(by),
                        });
                    }
                }
                for range in &text.tuned {
                    if range.start >= *from && range.end <= *to {
                        tuned.push(TunedRange {
                            start: range.start.saturating_add_signed(by),
                            end: range.end.saturating_add_signed(by),
                            ..range.clone()
                        });
                    }
                }
                full.extend(&text.full[*from..*to]);
            }
        }
    }
    Text { full, marks, tuned }
}

fn printed_stage(line: &StageLine, title: String) -> Vec<Piece> {
    vec![
        Piece::Words(format!("{title}{}", line.stop)),
        Piece::Span {
            from: line.start,
            to: line.quest,
        },
        Piece::Span {
            from: line.goal,
            to: line.end,
        },
    ]
}

fn stage_pieces(words: Words, lines: &[&StageLine], quest: Option<&QuestView>) -> Option<Vec<Piece>> {
    let Some(stages) = quest.and_then(|quest| quest.stages.as_deref()) else {
        let first = lines.first()?;
        return Some(printed_stage(
            first,
            stage_title(words, first.number, lines.len(), &first.name, None),
        ));
    };
    let quest = quest?;
    if !stages.is_empty() && stages.iter().all(|stage| stage.state == QuestStageState::Done) {
        return Some(vec![Piece::Words(stage_words(words, stages))]);
    }
    let (stage, number) = current_stage(stages)?;
    let line = lines.iter().find(|one| one.number == number)?;
    let title = stage_title(words, number, stages.len(), &line.name, stage.hear_back);
    let open = if stage.state == QuestStageState::Current {
        quest.open.as_slice()
    } else {
        &[]
    };
    if open.is_empty() {
        return Some(printed_stage(line, title));
    }
    let goals: Vec<String> = open.iter().map(|one| quest_words(words, one)).collect();
    Some(vec![
        Piece::Words(format!(
            "{title}{}{}{}",
            line.stop,
            goals.join(&line.stop),
            line.stop
        )),
        Piece::Span {
            from: line.reward,
            to: line.end,
        },
    ])
}

/// R9022000: a staged Quest's line that is no stage line: its quest's or its reward's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Quest,
    Reward,
}

fn part_of<'f>(line: &[char], forms: &'f [StageForm<'f>]) -> Option<(Part, &'f StageForm<'f>)> {
    forms.iter().find_map(|form| {
        if starts_with_at(line, 0, form.lead).is_some() {
            Some((Part::Quest, form))
        } else if starts_with_at(line, 0, form.reward).is_some() {
            Some((Part::Reward, form))
        } else {
            None
        }
    })
}

/// Where a Quest line's goal ends: its first full stop, or the line's end.
fn goal_end(full: &[char], line: &Line, form: &StageForm<'_>) -> usize {
    let stop: Vec<char> = form.stop.trim_end().chars().collect();
    (line.start..line.end)
        .find(|at| {
            full[*at..line.end].starts_with(&stop)
                && (!form.stop.ends_with(' ') || at + stop.len() == line.end || full[at + stop.len()] == ' ')
        })
        .unwrap_or(line.end)
}

/// R9022000: a Quest line with the count its stage has open after the goal's words, or "Quest complete" in
/// their place.
fn counted_line(
    words: Words,
    full: &[char],
    line: &Line,
    form: &StageForm<'_>,
    quest: &QuestView,
) -> Vec<Piece> {
    let end = goal_end(full, line, form);
    let rest = Piece::Span {
        from: end,
        to: line.end,
    };
    if quest.open.is_empty() {
        return vec![Piece::Words(words.say("Quest complete")), rest];
    }
    let [before, after] = form.count;
    let counts: String = quest
        .open
        .iter()
        .map(|one| format!("{before}{}{after}", quest_progress(one)))
        .collect();
    vec![
        Piece::Span {
            from: line.start,
            to: end,
        },
        Piece::Words(counts),
        rest,
    ]
}

/// R9022000, in R2450000's form: the current stage in the view's words, or "Quest complete".
fn viewed_stage(
    words: Words,
    form: &StageForm<'_>,
    stages: &[QuestStageView],
    quest: &QuestView,
) -> Option<String> {
    let title = stage_words(words, stages);
    if stages.iter().all(|stage| stage.state == QuestStageState::Done) {
        return Some(title);
    }
    let (stage, _) = current_stage(stages)?;
    let goals: Vec<String> = if quest.open.is_empty() {
        let printed = |goal: &String| format!("{}{}", form.lead, words.say(goal));
        stage.goals.iter().map(printed).collect()
    } else {
        quest.open.iter().map(|one| quest_words(words, one)).collect()
    };
    let stop = form.stop;
    Some(format!(
        "{title}{stop}{}{stop}{}{}{}",
        goals.join(stop),
        form.reward,
        words.say(&stage.reward),
        stop.trim_end()
    ))
}

/// R9022000: the box of a staged Quest whose text has no stage lines. As many Quest lines as stages: the
/// current stage's takes its count. One for several: that stage takes the Quest and Reward lines' place.
/// Else (fused Quests) the text stands as it is.
fn unlined_face(
    words: Words,
    text: &Text,
    lines: &[Line],
    stages: &[QuestStageView],
    quest: &QuestView,
    forms: &[StageForm<'_>],
) -> Option<QuestFace> {
    let parts: Vec<Option<(Part, &StageForm<'_>)>> = lines
        .iter()
        .map(|line| part_of(&text.full[line.start..line.end], forms))
        .collect();
    let quests: Vec<usize> = (0..lines.len())
        .filter(|at| parts[*at].is_some_and(|(part, _)| part == Part::Quest))
        .collect();
    let (_, number) = current_stage(stages)?;
    let counted = (quests.len() == stages.len()).then(|| quests[number - 1]);
    if counted.is_none() && quests.len() != 1 {
        return None;
    }
    let mut pieces: Vec<Piece> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let printed = match parts[at] {
            Some((Part::Quest, form)) if counted == Some(at) => {
                counted_line(words, &text.full, line, form, quest)
            }
            Some((Part::Quest, form)) if counted.is_none() => {
                vec![Piece::Words(viewed_stage(words, form, stages, quest)?)]
            }
            Some((Part::Reward, _)) if counted.is_none() => continue,
            _ => vec![Piece::Span {
                from: line.start,
                to: line.end,
            }],
        };
        if !pieces.is_empty() {
            pieces.push(Piece::Words("\n".to_string()));
        }
        pieces.extend(printed);
    }
    Some(QuestFace {
        text: assemble(text, &pieces),
        less: counted.is_none(),
    })
}

fn tree_words(words: Words, quest: &QuestView) -> String {
    let quests: Vec<String> = quest
        .open
        .iter()
        .map(|one| {
            if one.rewards.is_empty() {
                quest_words(words, one)
            } else {
                let rewards: Vec<String> = one.rewards.iter().map(|reward| words.say(&reward.text)).collect();
                words.say_with(
                    "{quest}. Rewards: {rewards}.",
                    &[
                        ("quest", quest_words(words, one)),
                        ("rewards", rewards.join(list_separator(words))),
                    ],
                )
            }
        })
        .collect();
    let mut lines = if quests.is_empty() {
        vec![words.say("Quest complete")]
    } else {
        quests
    };
    lines.extend(quest.auras.iter().map(|aura| words.say(&aura.text)));
    lines.iter().map(|line| format!("\n{line}")).collect()
}

/// R2450000: what a Quest card's rules box prints, or `None` for a face that prints its text as is.
pub fn quest_face_text(
    words: Words,
    tags: &[Tag],
    text: &Text,
    quest: Option<&QuestView>,
) -> Option<QuestFace> {
    if !tags.contains(&QUEST_TAG) {
        return None;
    }
    let forms = forms_of(words.tongue(false));
    let lines = lines_of(&text.full, &forms);
    let stages: Vec<&StageLine> = lines.iter().filter_map(|line| line.stage.as_ref()).collect();
    if !stages.is_empty() {
        let printed = stage_pieces(words, &stages, quest)?;
        let mut printed = Some(printed);
        let mut pieces: Vec<Piece> = Vec::new();
        let mut placed = false;
        for line in &lines {
            if line.stage.is_some() && placed {
                continue;
            }
            if !pieces.is_empty() {
                pieces.push(Piece::Words("\n".to_string()));
            }
            match &line.stage {
                None => pieces.push(Piece::Span {
                    from: line.start,
                    to: line.end,
                }),
                Some(_) => {
                    pieces.extend(printed.take().unwrap_or_default());
                    placed = true;
                }
            }
        }
        return Some(QuestFace {
            text: assemble(text, &pieces),
            less: true,
        });
    }
    let quest = quest?;
    if let Some(stages) = quest.stages.as_deref().filter(|stages| !stages.is_empty()) {
        return unlined_face(words, text, &lines, stages, quest, &forms);
    }
    let pieces = [
        Piece::Span {
            from: 0,
            to: text.len(),
        },
        Piece::Words(tree_words(words, quest)),
    ];
    Some(QuestFace {
        text: assemble(text, &pieces),
        less: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::types::Locale;

    fn staged(text: &str) -> Text {
        Text::plain(text)
    }

    #[test]
    fn a_staged_quest_off_the_field_prints_its_first_stage() {
        let words = Words::new(Locale::En);
        let text = staged(
            "Quest: Stage 1, Initiation. Play 2 cards. Reward: Draw a card.\nQuest: Stage 2, Comradery. Play 3 cards. Reward: Gain 2 Armor.",
        );
        let got = quest_face_text(words, &[Tag::Quest], &text, None).expect("a quest box");
        assert!(got.less);
        assert_eq!(
            got.text.string(),
            "Stage 1 of 2, Initiation. Quest: Play 2 cards. Reward: Draw a card."
        );
    }

    #[test]
    fn a_tree_off_the_field_prints_its_text_alone() {
        let words = Words::new(Locale::En);
        assert!(quest_face_text(words, &[Tag::Quest], &staged("Quests are drawn."), None).is_none());
        assert!(quest_face_text(words, &[], &staged("Quest: Stage 1, A. B."), None).is_none());
    }
    const TWO_STAGES: &str = "Quest: Stage 1, Initiation. Play 2 cards. Reward: Draw a card.\nQuest: Stage 2, Comradery. Play 3 cards. Reward: Gain 2 Armor.";

    fn stage(name: &str, state: &str) -> serde_json::Value {
        serde_json::json!({ "name": name, "state": state, "goals": [], "reward": "" })
    }

    fn quest_view(open: serde_json::Value, stages: Option<serde_json::Value>) -> QuestView {
        let mut view = serde_json::json!({ "open": open, "auras": [] });
        if let Some(stages) = stages {
            view["stages"] = stages;
        }
        serde_json::from_value(view).expect("a quest view")
    }

    fn open_quest(text: &str) -> serde_json::Value {
        serde_json::json!({ "id": "q", "text": text, "progress": 1, "goal": 3, "rewards": [] })
    }

    fn printed(text: &Text, quest: Option<&QuestView>) -> String {
        let face = quest_face_text(Words::new(Locale::En), &[Tag::Quest], text, quest).expect("a quest box");
        face.text.string()
    }

    /// R2450000: lines before a staged Quest's stages print whole, then its first stage.
    #[test]
    fn r2450000_a_line_before_the_stages_prints_whole() {
        let text = staged(&format!("Gain 1 Armor.\n{TWO_STAGES}"));
        assert_eq!(
            printed(&text, None),
            "Gain 1 Armor.\nStage 1 of 2, Initiation. Quest: Play 2 cards. Reward: Draw a card."
        );
    }

    /// R1854002: on the field the current stage prints its name, goals drawn and reward.
    #[test]
    fn r1854002_the_current_stage_prints_the_goals_it_drew_and_its_reward() {
        let open = open_quest("Play 3 Spells");
        let quest = quest_view(
            serde_json::json!([open.clone()]),
            Some(serde_json::json!([
                stage("Initiation", "done"),
                stage("Comradery", "current")
            ])),
        );
        let drawn = quest_words(
            Words::new(Locale::En),
            &serde_json::from_value(open).expect("an open quest"),
        );
        assert_eq!(
            printed(&staged(TWO_STAGES), Some(&quest)),
            format!("Stage 2 of 2, Comradery. {drawn}. Reward: Gain 2 Armor.")
        );
    }

    /// R1854000: a staged Quest with every stage done says so.
    #[test]
    fn r1854000_a_quest_whose_every_stage_is_done_is_complete() {
        let quest = quest_view(
            serde_json::json!([]),
            Some(serde_json::json!([
                stage("Initiation", "done"),
                stage("Comradery", "done")
            ])),
        );
        assert_eq!(printed(&staged(TWO_STAGES), Some(&quest)), "Quest complete");
    }

    /// R277, R386: a mark and a tuned number move with their words into the printed stage.
    #[test]
    fn r277_r386_marks_and_tuned_numbers_move_with_their_words() {
        let text = Text {
            full: TWO_STAGES.chars().collect(),
            marks: vec![TextRange { start: 16, end: 28 }, TextRange { start: 33, end: 34 }],
            tuned: vec![TunedRange {
                start: 33,
                end: 34,
                key: "n".to_string(),
                printed: 1,
                way: crate::face::types::Way::Better,
                spell_damage: None,
            }],
        };
        let face = quest_face_text(Words::new(Locale::En), &[Tag::Quest], &text, None).expect("a quest box");
        assert_eq!(
            face.text.string(),
            "Stage 1 of 2, Initiation. Quest: Play 2 cards. Reward: Draw a card."
        );
        assert_eq!(face.text.marks, vec![TextRange { start: 38, end: 39 }]);
        let tuned: Vec<(usize, usize)> = face
            .text
            .tuned
            .iter()
            .map(|range| (range.start, range.end))
            .collect();
        assert_eq!(tuned, vec![(38, 39)]);
    }

    #[test]
    fn r1854000_a_stage_name_is_never_empty() {
        let text = staged("Quest: Stage 1, . Play 2 cards. Reward: Draw.");
        assert_eq!(
            printed(&text, None),
            "Stage 1 of 1, . Play 2 cards. Quest: Reward: Draw."
        );
    }

    /// R404: In Too Deep's tree on the field prints its text, then each open quest and aura.
    #[test]
    fn r404_a_tree_on_the_field_prints_its_open_quests() {
        let quest = quest_view(serde_json::json!([open_quest("Draw 2 cards")]), None);
        let face = quest_face_text(
            Words::new(Locale::En),
            &[Tag::Quest],
            &staged("Quests are drawn."),
            Some(&quest),
        )
        .expect("a quest box");
        assert!(!face.less);
        assert_eq!(face.text.string(), "Quests are drawn.\nQuest: Draw 2 cards (1/3)");
    }

    fn counted(progress: i32) -> serde_json::Value {
        serde_json::json!({ "id": "q", "text": "Destroy 10 Units", "progress": progress, "goal": 10, "rewards": [] })
    }

    fn view_stage(name: &str, state: &str, goal: &str, reward: &str) -> serde_json::Value {
        serde_json::json!({ "name": name, "state": state, "goals": [goal], "reward": reward })
    }

    const CULL: &str =
        "Indestructible\nQuest: Destroy 10 Units. After each, gain 2 Credits.\nReward: Gain 50 Credits.";

    /// R9022000: a Quest line for the one stage takes the count, or "Quest complete" for its goal.
    #[test]
    fn r9022000_a_quest_line_of_its_own_takes_the_count() {
        let one = |state: &str| {
            serde_json::json!([view_stage("Cull", state, "Destroy 10 Units", "Gain 50 Credits")])
        };
        let open = quest_view(serde_json::json!([counted(7)]), Some(one("current")));
        let face = quest_face_text(Words::new(Locale::En), &[Tag::Quest], &staged(CULL), Some(&open))
            .expect("a box");
        assert!(!face.less);
        assert_eq!(
            face.text.string(),
            "Indestructible\nQuest: Destroy 10 Units (7/10). After each, gain 2 Credits.\nReward: Gain 50 Credits."
        );
        let done = quest_view(serde_json::json!([]), Some(one("done")));
        assert_eq!(
            printed(&staged(CULL), Some(&done)),
            "Indestructible\nQuest complete. After each, gain 2 Credits.\nReward: Gain 50 Credits."
        );
        assert_eq!(
            printed(&staged("Quest: Destroy 10 Units"), Some(&open)),
            "Quest: Destroy 10 Units (7/10)"
        );
    }

    /// R9022000, R1301: the line's language gives the brackets, whatever the reader's.
    #[test]
    fn r9022000_a_chinese_quest_line_takes_the_count_in_its_own_brackets() {
        let open = quest_view(
            serde_json::json!([counted(7)]),
            Some(serde_json::json!([view_stage(
                "Cull",
                "current",
                "Destroy 10 Units",
                "Gain"
            )])),
        );
        assert_eq!(
            printed(
                &staged("不可摧毁\n任务：消灭10个单位。每消灭一个后，获得2信用点。\n奖励：获得50信用点。"),
                Some(&open)
            ),
            "不可摧毁\n任务：消灭10个单位（7/10）。每消灭一个后，获得2信用点。\n奖励：获得50信用点。"
        );
    }

    /// R9022000: one Quest line for several stages gives way, with its reward, to the current stage.
    #[test]
    fn r9022000_one_quest_line_for_several_stages_gives_way_to_the_current_one() {
        let text = staged("Cry: Draw.\nQuest: Pass each trial.\nReward: The next one.");
        let stages = |second: &str| {
            serde_json::json!([
                view_stage("First", "done", "Pass", "Draw a card"),
                view_stage("Second", second, "Pass again", "Gain 1 mana")
            ])
        };
        let open =
            serde_json::json!([{ "id": "q", "text": "Pass again", "progress": 0, "goal": 1, "rewards": [] }]);
        let current = quest_view(open, Some(stages("current")));
        let face =
            quest_face_text(Words::new(Locale::En), &[Tag::Quest], &text, Some(&current)).expect("a box");
        assert!(face.less);
        assert_eq!(
            face.text.string(),
            "Cry: Draw.\nStage 2 of 2, Second. Quest: Pass again (0/1). Reward: Gain 1 mana."
        );
        let done = quest_view(serde_json::json!([]), Some(stages("done")));
        assert_eq!(printed(&text, Some(&done)), "Cry: Draw.\nQuest complete");
    }

    /// R9022000: two fused Quests' lines each keep their words, the open one its count; a mix the lines do not
    /// match prints no box.
    #[test]
    fn r9022000_fused_quests_keep_every_line() {
        let text = staged("Quest: Destroy 10 Units. Pay.\nReward: A.\nQuest: Crit.\nReward: B.");
        let stages = |count: usize| {
            let mut all = vec![view_stage("Cull", "current", "Destroy 10 Units", "A")];
            all.resize(count, view_stage("Dance", "upcoming", "Crit", "B"));
            quest_view(serde_json::json!([counted(7)]), Some(serde_json::json!(all)))
        };
        assert_eq!(
            printed(&text, Some(&stages(2))),
            "Quest: Destroy 10 Units (7/10). Pay.\nReward: A.\nQuest: Crit.\nReward: B."
        );
        assert!(quest_face_text(Words::new(Locale::En), &[Tag::Quest], &text, Some(&stages(3))).is_none());
    }
}
