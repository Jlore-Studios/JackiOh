//! C #90 In Too Deep (SPEC §8.6 row 90; §2.1, §6.3, §8, §10.1, §10.6, R79, R404, R543, R3042000, R767000, R5762000, R4331000, R11, R102, R113, R454, R766, R2618000, R7372001; its Cry Overloads, R4353021, R9280003).
//! Base offers a reward prompt; a non-active player's is drawn at random in its action (R79, R5710000); reward
//! G's discard prompt waits for the
//! opponent's next turn start while they are not active, its quest behind it (R1279000, R174); Radiant
//! gives every reward and opens all paths (R543). Leaving the field resets the quest line (R78). Rewards
//! cite R60, §2.4, R471, R689, R16, R540, §10.4 layer 5, R347, R46; quests R541, R542.
//! `script_v0_4_0f` and `script_v0_5_11o` keep the older goals for replays (R767000; #1704, R3042000).

use jackioh_engine::effects::{
    bounce, buff_random_unit, choose_from_hand, choose_reward, choose_target, chosen_options, damage,
    discard, draw, exile_bottom_of_library, heal, next_turn_mana, place_plague_tokens, recruit,
    return_random_from_graveyard,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-090";

const REWARD_HEAL: i32 = 6;
const REWARD_DAMAGE: i32 = 3;
const REWARD_RETURN: i32 = 2;
const REWARD_PLAGUE: i32 = 3;
const REWARD_BUFF: i32 = 3;
const REWARD_DISCARD: i32 = 2;
const REWARD_DRAW: i32 = 2;
const REWARD_MANA: i32 = 100;

#[derive(Clone, Copy)]
struct QuestNumbers {
    draws: i32,
    kills: i32,
    permanents: i32,
    float: i32,
    damage: i32,
    stats: i32,
    big_float: i32,
    exiles: i32,
    grave_units: i32,
}

/// R3042000: each goal about a fifth up (rounded up, at least one more), quest 10's by half.
const QUESTS: QuestNumbers = QuestNumbers {
    draws: 3,
    kills: 3,
    permanents: 5,
    float: 4,
    damage: 18,
    stats: 16,
    big_float: 6,
    exiles: 4,
    grave_units: 9,
};
const QUESTS_V0_5_11O: QuestNumbers = QuestNumbers {
    draws: 2,
    kills: 2,
    permanents: 4,
    float: 3,
    damage: 15,
    stats: 13,
    big_float: 5,
    exiles: 3,
    grave_units: 6,
};
const QUESTS_V0_4_0F: QuestNumbers = QuestNumbers {
    draws: 2,
    kills: 2,
    permanents: 3,
    float: 3,
    damage: 12,
    stats: 10,
    big_float: 5,
    exiles: 3,
    grave_units: 6,
};

fn quest(id: &str, text: &str, goal: QuestGoal, rewards: &[&str]) -> QuestDef {
    QuestDef {
        id: id.to_string(),
        text: text.to_string(),
        goal,
        rewards: rewards.iter().map(|reward| reward.to_string()).collect(),
    }
}

fn reward(id: &str, text: &str, next: Option<&str>) -> QuestRewardDef {
    QuestRewardDef {
        id: id.to_string(),
        text: text.to_string(),
        next: next.map(str::to_string),
    }
}

/// The quest tree (R404): what completes each quest, and where each reward leads.
fn in_too_deep_quests(numbers: QuestNumbers) -> QuestBook {
    QuestBook {
        first: "1".to_string(),
        quests: vec![
            quest(
                "1",
                &format!("Draw {} cards", numbers.draws),
                QuestGoal::Draws { count: numbers.draws },
                &["A", "B"],
            ),
            quest(
                "2",
                &format!("Destroy {} enemy permanents", numbers.kills),
                QuestGoal::EnemyPermanentsDestroyed { count: numbers.kills },
                &["C", "D"],
            ),
            quest(
                "3",
                &format!("Control {} or more permanents at once", numbers.permanents),
                QuestGoal::PermanentsControlled {
                    count: numbers.permanents,
                },
                &["D", "E"],
            ),
            quest(
                "4",
                &format!("Float {} or more mana", numbers.float),
                QuestGoal::UnspentManaAtTurnEnd { mana: numbers.float },
                &["F", "G"],
            ),
            quest(
                "5",
                &format!("Your cards deal {} damage to enemies", numbers.damage),
                QuestGoal::DamageToEnemies {
                    amount: numbers.damage,
                },
                &["G", "H"],
            ),
            quest(
                "6",
                &format!(
                    "Your Units have {0} or more total Attack and {0} or more total health at once",
                    numbers.stats
                ),
                QuestGoal::UnitTotals { total: numbers.stats },
                &["H", "I"],
            ),
            quest(
                "7",
                &format!("Float {} or more mana", numbers.big_float),
                QuestGoal::UnspentManaAtTurnEnd {
                    mana: numbers.big_float,
                },
                &["J"],
            ),
            quest(
                "8",
                &format!("{} cards enter either exile", numbers.exiles),
                QuestGoal::CardsExiled { count: numbers.exiles },
                &["K"],
            ),
            quest(
                "9",
                "A draw of yours takes the last card of your deck",
                QuestGoal::DeckEmptiedByDraw,
                &["L"],
            ),
            quest(
                "10",
                &format!("Have {} or more Units in your graveyard", numbers.grave_units),
                QuestGoal::UnitsInGraveyard {
                    count: numbers.grave_units,
                },
                &["M"],
            ),
        ],
        rewards: vec![
            reward("A", "Heal your hero 6", Some("2")),
            reward("B", "Deal 3 damage to a target", Some("3")),
            reward("C", "Return 2 random cards from your graveyard to your hand", Some("4")),
            reward("D", "Place 3 Plague Counters", Some("5")),
            reward("E", "A random Unit of yours gets +3/+3", Some("6")),
            reward("F", "Bounce a target permanent", Some("7")),
            reward("G", "Your opponent discards 2 cards of their choice", Some("8")),
            reward("H", "Draw 2 cards", Some("9")),
            reward("I", "Recruit a card", Some("10")),
            reward("J", "Gain 100 mana on your next turn", None),
            reward("K", "Exile your opponent's deck", None),
            reward("L", "Aura: you may play cards from your graveyard", None),
            reward("M", "Aura: your Units have Indestructible", None),
        ],
    }
}

const GRAVEYARD_AURA: &str = "L";
const INDESTRUCTIBLE_AURA: &str = "M";

const TARGET_DAMAGE_STEP: &str = "rewardB";
const BOUNCE_STEP: &str = "rewardF";
const DISCARD_STEP: &str = "rewardG";
const REWARD_STEP: &str = "reward";
const REWARD_G_DEFERRED_STEP: &str = "rewardGDeferred";
/// The deferred reward G's path, re-entered behind its discard while this card keeps its stay (R174).
const REWARD_G_PATH_STEP: &str = "rewardGPath";

fn reward_g_prompt() -> Effect {
    choose_from_hand(json_as(json!({
        "of": "enemy",
        "by": "enemy",
        "count": REWARD_DISCARD,
        "step": DISCARD_STEP,
        "prompt": "In Too Deep: discard 2 cards",
    })))
}

fn reward_g_defers(ctx: &EffectContext<'_>) -> bool {
    ctx.state.active != opponent_of(ctx.controller)
}

/// One reward's own effects, before the quest it leads to opens. `defer_g` is R1279000's wait; the kept
/// v0.3.16 scripts pass `false`, asking G at once.
fn reward_effects(ctx: &EffectContext<'_>, id: &str, defer_g: bool) -> Vec<Effect> {
    match id {
        "A" => vec![heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": REWARD_HEAL })))],
        "B" => vec![choose_target(json_as(json!({
            "step": TARGET_DAMAGE_STEP,
            "scope": { "side": "any", "of": ["unit", "hero"] },
            "prompt": "Deal 3 damage",
        })))],
        "C" => vec![return_random_from_graveyard(json_as(json!({ "count": REWARD_RETURN })))],
        "D" => vec![place_plague_tokens(json_as(json!({ "count": REWARD_PLAGUE })))],
        "E" => vec![buff_random_unit(json_as(json!({ "attack": REWARD_BUFF, "health": REWARD_BUFF })))],
        "F" => vec![choose_target(json_as(json!({
            "step": BOUNCE_STEP,
            "scope": { "side": "any", "of": ["unit", "backrow"] },
            "prompt": "Bounce a permanent",
        })))],
        "G" => {
            // R1279000: no opponent-held prompt opens while its holder is not active: the discard waits for
            // the start of their next turn; on their turn it asks at once.
            if defer_g && reward_g_defers(ctx) {
                let mut effects = vec![delay(json_as(json!({
                    "at": { "phase": "start", "player": "enemy" },
                    "step": REWARD_G_DEFERRED_STEP,
                    "hook": RESUME_HOOK,
                })))];
                // The discard is the reward earned and comes even if this card is gone (R76); its quest is
                // this stay's, so it waits behind it and is forgotten if the card leaves (R174, R78).
                if let Some(card) = &ctx.self_ {
                    effects.push(delay(json_as(json!({
                        "at": { "phase": "start", "player": "enemy" },
                        "step": REWARD_G_PATH_STEP,
                        "hook": RESUME_HOOK,
                        "watch": card.id,
                    }))));
                }
                effects
            } else {
                vec![reward_g_prompt()]
            }
        }
        "H" => vec![draw(json_as(json!({ "count": REWARD_DRAW })))],
        "I" => vec![recruit(Default::default())],
        "J" => vec![next_turn_mana(json_as(json!({ "amount": REWARD_MANA })))],
        "K" => {
            vec![exile_bottom_of_library(json_as(json!({ "player": "enemy", "count": LIBRARY_CAP })))]
        }
        GRAVEYARD_AURA | INDESTRUCTIBLE_AURA => vec![subsystems::hold_quest_aura(id)],
        _ => vec![],
    }
}

fn path_of(id: &str) -> Vec<Effect> {
    let book = in_too_deep_quests(QUESTS);
    let next = subsystems::quest_reward_of(&book, id).and_then(|reward| reward.next.clone());
    match next {
        None => vec![],
        Some(next) => vec![subsystems::open_quest(next)],
    }
}

fn completed_here(ctx: &EffectContext<'_>, event: &GameEvent, numbers: QuestNumbers) -> Option<QuestDef> {
    let GameEvent::QuestCompleted {
        instance_id, quest, ..
    } = event
    else {
        return None;
    };
    if ctx.self_.as_ref().map(|card| card.id.as_str()) != Some(instance_id.as_str()) {
        return None;
    }
    let book = in_too_deep_quests(numbers);
    subsystems::quest_def_of(&book, quest).cloned()
}

fn reward_options(quest: &QuestDef) -> Vec<Value> {
    let book = in_too_deep_quests(QUESTS);
    quest
        .rewards
        .iter()
        .map(|id| {
            let label = subsystems::quest_reward_of(&book, id)
                .map(|reward| reward.text.clone())
                .unwrap_or_else(|| id.clone());
            json!({ "id": id, "label": label })
        })
        .collect()
}

fn quest_completed(radiant: bool, defer_g: bool, numbers: QuestNumbers) -> TriggerDef {
    TriggerDef::new(
        "quest-completed",
        &[GameEventType::QuestCompleted],
        move |ctx, event| {
            let Some(quest) = completed_here(ctx, event, numbers) else {
                return vec![];
            };
            if radiant {
                let mut effects: Vec<Effect> =
                    quest.rewards.iter().flat_map(|id| reward_effects(ctx, id, defer_g)).collect();
                effects.extend(quest.rewards.iter().flat_map(|id| {
                    // R1279000: G's path waits with its prompt for the deferred step.
                    if defer_g && id.as_str() == "G" && reward_g_defers(ctx) {
                        vec![]
                    } else {
                        path_of(id)
                    }
                }));
                return effects;
            }
            vec![choose_reward(json_as(json!({
                "step": REWARD_STEP,
                "rewards": reward_options(&quest),
                "prompt": format!("Quest complete: {}", quest.text),
            })))]
        },
    )
}

/// R9280003: Overload, its Cry's before #10232 (R767000).
const OVERLOAD: i32 = 2;

fn overloading(script: Script) -> Script {
    Script {
        cry: Some(hook(|ctx| vec![next_turn_mana(json_as(json!({ "amount": -param_or(&*ctx, "mana", OVERLOAD) })))])),
        ..script
    }
}

/// `spends`: R4331000's end, a line ending on a reward that is no Aura (J or K) sends the card to the
/// graveyard; the kept v0.6.9c and before pass `false`.
fn in_too_deep(radiant: bool, defer_g: bool, numbers: QuestNumbers, spends: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        quests: Some(in_too_deep_quests(numbers)),
        triggers: vec![quest_completed(radiant, defer_g, numbers)],
        resume: IndexMap::from([
            (
                REWARD_STEP,
                hook(move |ctx| match chosen_options(ctx).into_iter().next() {
                    None => vec![],
                    Some(id) => {
                        let mut effects = reward_effects(ctx, &id, defer_g);
                        // R1279000: G's path waits with its prompt for the deferred step.
                        if !(defer_g && id == "G" && reward_g_defers(ctx)) {
                            effects.extend(path_of(&id));
                        }
                        // R4331000: J and K end the line with nothing lasting, so the card is spent. L and M
                        // are Auras (`end_quest_line` finds them held); Radiant ends only once L and M are
                        // held: never spent.
                        if spends && path_of(&id).is_empty() {
                            effects.push(end_quest_line());
                        }
                        effects
                    }
                }),
            ),
            // R1279000: the wait is over; G's prompt opens, and its path, due behind it (R68), opens
            // after the answer, or at once when their hand is empty.
            (REWARD_G_DEFERRED_STEP, hook(|_ctx| vec![reward_g_prompt()])),
            (REWARD_G_PATH_STEP, hook(|_ctx| path_of("G"))),
            (
                TARGET_DAMAGE_STEP,
                hook(|_ctx| vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": REWARD_DAMAGE })))]),
            ),
            (
                BOUNCE_STEP,
                hook(|_ctx| vec![bounce(json_as(json!({ "target": { "of": "chosen" } })))]),
            ),
            (
                DISCARD_STEP,
                hook(|ctx| {
                    (0..ctx.targets.len())
                        .map(|index| discard(json_as(json!({ "target": { "of": "chosen", "index": index } }))))
                        .collect()
                }),
            ),
        ]),
        aura: Some(aura_hook(|a| {
            if subsystems::held_quest_auras(a.self_).iter().any(|id| id == INDESTRUCTIBLE_AURA) {
                vec![AuraEntry {
                    applies: your_units(&a),
                    mod_: StatMod {
                        keywords: Some(vec![Keyword::Indestructible]),
                        ..StatMod::default()
                    },
                }]
            } else {
                vec![]
            }
        })),
        // Reward L: you may play cards from your graveyard while this stands (E11, R454).
        graveyard_play: Some(read_hook(|a| {
            if subsystems::held_quest_auras(a.self_).iter().any(|id| id == GRAVEYARD_AURA) {
                vec![GraveyardPlayPermission::default()]
            } else {
                vec![]
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: in_too_deep(false, true, QUESTS, true),
        radiant: in_too_deep(true, true, QUESTS, true),
    }
}

pub fn script_before_10232() -> CardScripts {
    let CardScripts { base, radiant } = script();
    CardScripts {
        base: overloading(base),
        radiant: overloading(radiant),
    }
}

pub fn script_before_9280() -> CardScripts {
    script()
}

/// R767000: v0.6.9c and later versions after v0.5.11r: a line ending on J or K left the card on the field.
pub fn script_v0_6_9c() -> CardScripts {
    crate::history::aura_by_controller(CardScripts {
        base: in_too_deep(false, true, QUESTS, false),
        radiant: in_too_deep(true, true, QUESTS, false),
    })
}

/// R767000: v0.5.11r back to v0.4.0f: the goals of #1704, before #3042.
pub fn script_v0_5_11o() -> CardScripts {
    crate::history::aura_by_controller(CardScripts {
        base: in_too_deep(false, true, QUESTS_V0_5_11O, false),
        radiant: in_too_deep(true, true, QUESTS_V0_5_11O, false),
    })
}

/// R767000: v0.4.0f back to `script_v0_3_16`: quest 3 at 3 permanents, 5 at 12 damage, 6 at totals of 10.
pub fn script_v0_4_0f() -> CardScripts {
    crate::history::aura_by_controller(CardScripts {
        base: in_too_deep(false, true, QUESTS_V0_4_0F, false),
        radiant: in_too_deep(true, true, QUESTS_V0_4_0F, false),
    })
}

/// R767000: v0.3.16 and before: reward G asked at once, its quest opened beside the prompt.
pub fn script_v0_3_16() -> CardScripts {
    crate::history::aura_by_controller(CardScripts {
        base: in_too_deep(false, false, QUESTS_V0_4_0F, false),
        radiant: in_too_deep(true, false, QUESTS_V0_4_0F, false),
    })
}

// R404, R540, R543: the tree, each quest and reward, both faces; `line` sets up deep quest states.
#[cfg(test)]
mod tests {
    use super::{QUESTS, REWARD_DAMAGE, script, script_before_9280};
    use crate::testing::*;

    use std::collections::BTreeMap;

    const ITD: &str = "classic-090";

    /// R63: no hit against an empty enemy exile.
    const CURSE: &str = "classic-001";
    const MAGIC_JAMMED: &str = "core-036";
    const SELECTIVE_BREEDING: &str = "core-042";
    const VANILLA: &str = "core-008";
    const SHEEOPLE: &str = "classic-082";
    const TIMMY: &str = "core-011";
    const TOKEN_MAKER: &str = "core-015";
    const VIRUS: &str = "core-090-1";

    /// So §2.5 never ends a turn on its own.
    const SPARE_HAND: [&str; 3] = [CURSE, SPELL, TIMMY];
    const SPARE_LIBRARY: [&str; 4] = [VANILLA, VANILLA, VANILLA, VANILLA];
    const MIND_CONTROL: &str = "core-049";
    const GIFTED: &str = "core-064";
    const EXPERIMENT: &str = "core-085";
    const LOCKDOWN: &str = "classic-084";
    const BOOK_OF_BOOKS: &str = "classicplus-054";
    const BOOK_OF_STATS: &str = "classicplus-057";
    /// Issue #473's loop: seeds tried for a Book of Books that adds a Book of Stats, and the mana the replays may spend.
    const BOOK_OF_STATS_SEEDS: u32 = 64;
    const REPLAY_MANA: i32 = 6;

    fn merge_into(target: &mut Value, extra: Value) {
        if let (Some(target), Value::Object(extra)) = (target.as_object_mut(), extra) {
            for (key, value) in extra {
                target.insert(key, value);
            }
        }
    }

    fn spare(extra: Value) -> Value {
        let mut side = json!({ "hand": SPARE_HAND, "library": SPARE_LIBRARY });
        merge_into(&mut side, extra);
        side
    }

    fn itd_and_spare_hand() -> Vec<&'static str> {
        let mut hand = vec![ITD];
        hand.extend(SPARE_HAND);
        hand
    }

    fn line(s: &Scenario) -> Option<subsystems::QuestMemory> {
        subsystems::quest_memory_of(s.card(ITD))
    }

    fn line_json(memory: &subsystems::QuestMemory) -> Value {
        json!({
            "active": memory.active,
            "progress": memory.progress,
            "done": memory.done,
            "auras": memory.auras,
            "waiting": memory.waiting,
        })
    }

    fn expect_line_matches(s: &Scenario, pattern: Value) {
        let memory = line_json(&must(line(s), "a quest line"));
        assert!(matches_object(&memory, &pattern), "quest line {memory} does not match {pattern}");
    }

    /// R4331000: the line ended on a single-use reward, so it went to p1's graveyard.
    fn expect_spent(s: &Scenario) {
        assert!(s.state().players.p1.backrow.iter().flatten().all(|card| card.def_id != ITD), "off the field");
        assert!(
            s.pile(P1, "graveyard").iter().any(|card| card.def_id == ITD),
            "In Too Deep is in p1's graveyard"
        );
    }

    fn expect_line_equals(s: &Scenario, want: Value) {
        assert_eq!(line_json(&must(line(s), "a quest line")), want);
    }

    fn progress_of(s: &Scenario) -> Value {
        json!(must(line(s), "a quest line").progress)
    }

    fn active_of(s: &Scenario) -> Vec<String> {
        must(line(s), "a quest line").active
    }

    fn set_line(s: &mut Scenario, memory: Value) {
        let mut line = json!({ "active": [], "progress": {}, "done": [], "auras": [], "waiting": [] });
        merge_into(&mut line, memory);
        let id = s.card(ITD).id.clone();
        find_instance_mut(s.state_mut(), &id)
            .expect("In Too Deep in the state")
            .memory
            .insert(subsystems::QUEST_MEMORY_KEY.to_string(), line);
    }

    fn on_quest(s: &mut Scenario, id: &str, progress: i32, extra: Value) {
        let mut memory = json!({ "active": [id], "progress": { id: progress } });
        merge_into(&mut memory, extra);
        set_line(s, memory);
    }

    fn any_action(s: &mut Scenario) {
        s.play(CURSE, json!({}));
    }

    fn shown(s: &Scenario, viewer: PlayerId) -> PublicBackrowView {
        let view = s.view(viewer);
        let card = s.card(ITD);
        let side = if view.you.player == card.controller {
            &view.you
        } else {
            &view.opponent
        };
        for entry in side.backrow.iter().flatten() {
            if let BackrowView::Public(entry) = entry
                && entry.instance_id == card.id
            {
                return entry.clone();
            }
        }
        panic!("{viewer} is not shown In Too Deep");
    }

    fn open_ids(s: &Scenario, viewer: PlayerId) -> Option<Vec<String>> {
        shown(s, viewer)
            .quest
            .map(|quest| quest.open.iter().map(|open| open.id.clone()).collect())
    }

    fn first_open(s: &Scenario, viewer: PlayerId) -> Value {
        json!(shown(s, viewer).quest.and_then(|quest| quest.open.first().cloned()))
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    fn completed_in(events: &[GameEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::QuestCompleted { quest, .. } => Some(quest.clone()),
                _ => None,
            })
            .collect()
    }

    fn reward_keys(s: &Scenario, player: PlayerId) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "a reward prompt");
        assert_eq!(pending.kind, PromptKind::Reward);
        assert_eq!(pending.player_id, player);
        pending.options.iter().map(|option| option.key.clone()).collect()
    }

    /// R5710000: `player`'s off-turn reward was drawn.
    fn reward_drawn_at_random(s: &Scenario, player: PlayerId) {
        assert!(s.state().pending.is_none(), "R5710000: nothing is left asking the player not on turn");
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::PromptOpened { player: holder, kind: Some(PromptKind::Reward), .. } if *holder == player
        )));
        assert!(
            s.last_events()
                .iter()
                .any(|event| matches!(event, GameEvent::PromptAnswered { player: holder, .. } if *holder == player))
        );
    }

    fn pending_kind(s: &Scenario) -> Option<PromptKind> {
        s.state().pending.as_ref().map(|pending| pending.kind)
    }

    fn instance_pick(instance_id: &str) -> Value {
        json!({ "pick": "instance", "instanceId": instance_id })
    }

    fn destroyed_sides(events: &[GameEvent]) -> Option<(PlayerId, PlayerId)> {
        events.iter().find_map(|event| match event {
            GameEvent::Destroyed { owner, controller, .. } => Some((*owner, *controller)),
            _ => None,
        })
    }

    fn offers_play_of(s: &Scenario, player: PlayerId, instance_id: &str) -> bool {
        !plays_in(s.state(), player, instance_id).is_empty()
    }

    fn prompt_opened_for_a_reward(events: &[GameEvent]) -> bool {
        events.iter().any(|event| {
            matches!(
                event,
                GameEvent::PromptOpened {
                    kind: Some(PromptKind::Reward),
                    ..
                }
            )
        })
    }

    mod c_n90_in_too_deep {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn s2_1_quickdraw_both_faces_carry_the_flag_that_starts_it_in_the_opening_hand() {
                let s = scenario(json!({ "p1": { "library": [ITD, card_spec(ITD, true)] } }));
                let library = s.pile(P1, "library");
                let plain = must(library.first().cloned(), "base");
                let shiny = must(library.get(1).cloned(), "radiant");
                assert_eq!(jackioh_engine::scripts::flags_of(s.state(), &plain).quickdraw, Some(true));
                assert_eq!(jackioh_engine::scripts::flags_of(s.state(), &shiny).quickdraw, Some(true));
            }

            #[test]
            fn r404_the_quest_tree_is_data_in_the_card_file_ten_quests_their_rewards_and_where_each_reward_leads() {
                crate::register_all();
                let scripts = script();
                for face in [&scripts.base, &scripts.radiant] {
                    let book = must(face.quests.clone(), "the tree");
                    assert_eq!(book.first, "1");
                    let rewards_of: BTreeMap<String, String> = book
                        .quests
                        .iter()
                        .map(|quest| (quest.id.clone(), quest.rewards.concat()))
                        .collect();
                    let want: BTreeMap<String, String> = [
                        ("1", "AB"),
                        ("2", "CD"),
                        ("3", "DE"),
                        ("4", "FG"),
                        ("5", "GH"),
                        ("6", "HI"),
                        ("7", "J"),
                        ("8", "K"),
                        ("9", "L"),
                        ("10", "M"),
                    ]
                    .iter()
                    .map(|(id, rewards)| (id.to_string(), rewards.to_string()))
                    .collect();
                    assert_eq!(rewards_of, want);
                    let next_of: BTreeMap<String, Option<String>> = book
                        .rewards
                        .iter()
                        .map(|reward| (reward.id.clone(), reward.next.clone()))
                        .collect();
                    let want: BTreeMap<String, Option<String>> = [
                        ("A", Some("2")),
                        ("B", Some("3")),
                        ("C", Some("4")),
                        ("D", Some("5")),
                        ("E", Some("6")),
                        ("F", Some("7")),
                        ("G", Some("8")),
                        ("H", Some("9")),
                        ("I", Some("10")),
                        ("J", None),
                        ("K", None),
                        ("L", None),
                        ("M", None),
                    ]
                    .iter()
                    .map(|(id, next)| (id.to_string(), next.map(str::to_string)))
                    .collect();
                    assert_eq!(next_of, want);
                }
            }

            #[test]
            fn r3042000_every_goal_is_a_fifth_up_and_quest_10_half_again_on_both_faces() {
                crate::register_all();
                let scripts = script();
                for face in [&scripts.base, &scripts.radiant] {
                    let book = must(face.quests.clone(), "the tree");
                    let goal = |id: &str| -> QuestGoal {
                        must(book.quests.iter().find(|quest| quest.id == id).cloned(), "the quest").goal
                    };
                    let text = |id: &str| -> String {
                        must(book.quests.iter().find(|quest| quest.id == id).cloned(), "the quest").text
                    };
                    assert_eq!(goal("1"), QuestGoal::Draws { count: 3 });
                    assert_eq!(goal("2"), QuestGoal::EnemyPermanentsDestroyed { count: 3 });
                    assert_eq!(goal("3"), QuestGoal::PermanentsControlled { count: 5 });
                    assert_eq!(goal("4"), QuestGoal::UnspentManaAtTurnEnd { mana: 4 });
                    assert_eq!(goal("5"), QuestGoal::DamageToEnemies { amount: 18 });
                    assert_eq!(goal("6"), QuestGoal::UnitTotals { total: 16 });
                    assert_eq!(goal("7"), QuestGoal::UnspentManaAtTurnEnd { mana: 6 });
                    assert_eq!(goal("8"), QuestGoal::CardsExiled { count: 4 });
                    assert_eq!(goal("9"), QuestGoal::DeckEmptiedByDraw);
                    assert_eq!(goal("10"), QuestGoal::UnitsInGraveyard { count: 9 });
                    assert_eq!(text("1"), "Draw 3 cards");
                    assert_eq!(text("2"), "Destroy 3 enemy permanents");
                    assert_eq!(text("3"), "Control 5 or more permanents at once");
                    assert_eq!(text("4"), "Float 4 or more mana");
                    assert_eq!(text("5"), "Your cards deal 18 damage to enemies");
                    assert_eq!(
                        text("6"),
                        "Your Units have 16 or more total Attack and 16 or more total health at once"
                    );
                    assert_eq!(text("7"), "Float 6 or more mana");
                    assert_eq!(text("8"), "4 cards enter either exile");
                    assert_eq!(text("10"), "Have 9 or more Units in your graveyard");
                }
            }

            #[test]
            fn r46_indestructible_a_destroy_leaves_it_in_its_zone_with_its_quest_line() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "hand": [MAGIC_JAMMED, SPELL] },
                    "active": "p2",
                }));
                on_quest(&mut s, "2", 1, json!({}));
                let itd = s.card(ITD).id.clone();
                s.play(MAGIC_JAMMED, json!({ "targets": [instance_pick(&itd)] }));
                s.expect_in_zone(ITD, "field");
                expect_line_matches(&s, json!({ "active": ["2"], "progress": { "2": 1 } }));
            }

            #[test]
            fn quest_1_lives_in_the_quest_line_not_the_card_text_the_static_face_names_no_quest() {
                crate::register_all();
                let def = crate::card_def(ITD);
                assert!(!def.base.text.contains("Quest:"));
                assert!(!def.radiant.text.contains("Quest:"));
                let mut s = scenario(json!({
                    "p1": { "hand": itd_and_spare_hand(), "library": SPARE_LIBRARY },
                    "p2": spare(json!({})),
                }));
                s.play(ITD, json!({}));
                assert_eq!(open_ids(&s, P1), Some(strings(&["1"])));
                assert_eq!(open_ids(&s, P2), Some(strings(&["1"])));
            }

            #[test]
            fn r9280003_r4353021_its_cry_overloaded_2_on_both_faces_until_issue_10232() {
                let overload = |radiant: bool| {
                    let mut hand = vec![json!({ "def": ITD, "radiant": radiant })];
                    hand.extend(SPARE_HAND.map(|def| json!(def)));
                    let mut s = scenario(json!({
                        "p1": { "hand": hand, "library": SPARE_LIBRARY },
                        "p2": spare(json!({})),
                    }));
                    s.play(ITD, json!({}));
                    s.state().players.p1.mana.next_turn_mod
                };
                assert_eq!([overload(false), overload(true)], [0, 0]);
                crate::under_kept(ITD, script_before_9280(), || {
                    assert_eq!([overload(false), overload(true)], [0, 0], "R767000: none before #9280");
                });
            }

            #[test]
            fn r404_quest_1_opens_as_it_enters_0_of_3_and_both_views_show_it_with_rewards_a_and_b_on_offer() {
                let mut s = scenario(json!({
                    "p1": { "hand": itd_and_spare_hand(), "library": SPARE_LIBRARY },
                    "p2": spare(json!({})),
                }));
                s.play(ITD, json!({}));
                expect_line_equals(
                    &s,
                    json!({ "active": ["1"], "progress": { "1": 0 }, "done": [], "auras": [], "waiting": [] }),
                );
                for viewer in [P1, P2] {
                    assert_eq!(
                        json!(shown(&s, viewer).quest),
                        json!({
                            "open": [
                                {
                                    "id": "1",
                                    "text": "Draw 3 cards",
                                    "progress": 0,
                                    "goal": 3,
                                    "rewards": [
                                        { "id": "A", "text": "Heal your hero 6" },
                                        { "id": "B", "text": "Deal 3 damage to a target" },
                                    ],
                                },
                            ],
                            "auras": [],
                        })
                    );
                    let reports: Vec<String> = s
                        .view(viewer)
                        .events
                        .iter()
                        .filter_map(|event| match event {
                            GameEvent::QuestProgressed { instance_id, .. } => Some(instance_id.clone()),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(reports, vec![s.card(ITD).id.clone()]);
                }
            }

            #[test]
            fn r404_counted_from_the_moment_it_opens_draws_before_it_entered_do_not_count_three_after_it_complete_quest_1() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [STOCKPILE, ITD, STOCKPILE, CURSE, TIMMY],
                        "library": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA],
                        "mana": 10,
                    },
                    "p2": spare(json!({})),
                }));
                s.play(STOCKPILE, json!({}));
                s.play(ITD, json!({}));
                assert_eq!(progress_of(&s), json!({ "1": 0 }));
                s.play(STOCKPILE, json!({}));
                assert_eq!(progress_of(&s), json!({ "1": 2 }));
                assert!(completed_in(s.last_events()).is_empty());
                s.play(CURSE, json!({}));
                assert_eq!(completed_in(s.last_events()), vec!["1"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:A", "mode:B"]);
                let labels: Vec<String> = must(s.state().pending.clone(), "the prompt")
                    .options
                    .iter()
                    .map(|option| option.label.clone())
                    .collect();
                assert_eq!(labels, vec!["Heal your hero 6", "Deal 3 damage to a target"]);
                let answers: Vec<Vec<Selection>> = legal_actions(s.state(), P1)
                    .into_iter()
                    .filter_map(|action| match action {
                        ActionBody::Answer { selection, .. } => Some(selection),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    answers,
                    vec![
                        vec![Selection::Mode { option: "A".to_string() }],
                        vec![Selection::Mode { option: "B".to_string() }],
                    ]
                );
                assert!(
                    !legal_actions(s.state(), P2)
                        .iter()
                        .any(|action| matches!(action, ActionBody::Answer { .. }))
                );
                expect_line_matches(&s, json!({ "active": [], "done": ["1"] }));
            }

            #[test]
            fn r404_the_opponents_draws_count_for_nothing_of_yours() {
                let mut s = scenario(json!({ "p1": spare(json!({ "backrow": [ITD] })), "p2": spare(json!({})) }));
                s.end_turn();
                assert_eq!(s.state().active, P2);
                assert!(
                    s.events()
                        .iter()
                        .any(|event| matches!(event, GameEvent::Drawn { player: PlayerId::P2, .. }))
                );
                assert_eq!(progress_of(&s), json!({ "1": 0 }));
            }

            #[test]
            fn r541_a_draw_burned_at_the_hand_cap_and_a_draw_cast_on_draw_are_draws_of_yours() {
                crate::register_all();
                // Eleven cards: the Curse leaves ten, and its draw fills the hand (§2.4, R4).
                let mut hand = vec![CURSE];
                hand.extend([VANILLA; 10]);
                let mut burn = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": hand, "library": [VANILLA] },
                    "p2": spare(json!({})),
                }));
                burn.play(CURSE, json!({}));
                assert!(
                    burn.last_events()
                        .iter()
                        .any(|event| matches!(event, GameEvent::Burned { .. }))
                );
                assert_eq!(progress_of(&burn), json!({ "1": 1 }));

                let mut cast = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": [CURSE, CURSE, TIMMY], "library": [VIRUS, VANILLA, VANILLA, VANILLA] },
                    "p2": spare(json!({})),
                }));
                cast.play(CURSE, json!({}));
                // The virus is drawn and cast (R58), and the draw goes on.
                assert_eq!(
                    cast.last_events()
                        .iter()
                        .filter(|event| matches!(event, GameEvent::Drawn { player: PlayerId::P1, .. }))
                        .count(),
                    2
                );
                assert_eq!(progress_of(&cast), json!({ "1": 2 }));
                cast.play(CURSE, json!({}));
                assert_eq!(completed_in(cast.last_events()), vec!["1"]);
            }

            #[test]
            fn r404_reward_a_heal_your_hero_6_then_quest_2_opens() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "hand": [STOCKPILE, TIMMY], "health": 15 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "1", QUESTS.draws - 2, json!({}));
                s.play(STOCKPILE, json!({}));
                s.answer(json!("A"));
                s.expect_health(P1, 26);
                expect_line_matches(&s, json!({ "active": ["2"], "done": ["1"] }));
                let open: Vec<Value> = must(shown(&s, P2).quest, "the quest view")
                    .open
                    .iter()
                    .map(|quest| json!([quest.id, quest.progress, quest.goal]))
                    .collect();
                assert_eq!(open, vec![json!(["2", 0, QUESTS.kills])]);
            }

            #[test]
            fn r404_reward_b_deal_3_damage_to_a_target_asked_as_it_resolves_then_quest_3_opens() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "hand": [STOCKPILE, TIMMY] })),
                    "p2": spare(json!({ "field": [VANILLA] })),
                }));
                on_quest(&mut s, "1", QUESTS.draws - 2, json!({}));
                s.play(STOCKPILE, json!({}));
                s.answer(json!("B"));
                assert_eq!(pending_kind(&s), Some(PromptKind::Target));
                assert!(active_of(&s).is_empty());
                let foe = must(s.unit(P2, 1), "the enemy unit");
                s.answer(json!(foe.id));
                assert_eq!(s.card(&foe).damage, 3);
                expect_line_matches(&s, json!({ "active": ["3"], "done": ["1"] }));
            }

            #[test]
            fn r404_quest_2_three_enemy_permanents_destroyed_by_anything_your_own_deaths_count_for_nothing() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [TIMMY],
                        "hand": [HIT_JOB, NETHER, SPELL],
                        "library": SPARE_LIBRARY,
                        "mana": 10,
                    },
                    "p2": spare(json!({ "field": [VANILLA, TIMMY, { "def": RUSH_TOKEN }] })),
                }));
                on_quest(&mut s, "2", 0, json!({}));
                let timmy = must(s.unit(P1, 1), "Timmy");
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&timmy.id)] }));
                assert_eq!(progress_of(&s), json!({ "2": 0 }));
                s.play(NETHER, json!({}));
                s.expect_in_zone(ITD, "field");
                assert_eq!(completed_in(s.last_events()), vec!["2"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:C", "mode:D"]);

                let mut short = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": [NETHER, SPELL], "library": SPARE_LIBRARY, "mana": 10 },
                    "p2": spare(json!({ "field": [VANILLA, { "def": RUSH_TOKEN }] })),
                }));
                on_quest(&mut short, "2", 0, json!({}));
                short.play(NETHER, json!({}));
                assert!(completed_in(short.last_events()).is_empty());
                assert_eq!(progress_of(&short), json!({ "2": 2 }));
            }

            #[test]
            fn r542_r2618000_quest_2_counts_the_side_a_permanent_died_on_an_enemy_unit_you_have_stolen_is_yours_as_it_dies() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "hand": [MIND_CONTROL, HIT_JOB, HIT_JOB, SPELL],
                        "library": SPARE_LIBRARY,
                        "mana": 12,
                    },
                    "p2": spare(json!({ "field": [VANILLA, TIMMY] })),
                }));
                on_quest(&mut s, "2", 0, json!({}));
                let vanilla = must(s.unit(P2, 1), "Vanilla");
                s.play(MIND_CONTROL, json!({ "targets": [instance_pick(&vanilla.id)] }));
                assert_eq!(s.card(&vanilla).controller, P1);
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&vanilla.id)] }));
                // R2618000: it died on p1's side, so the event names p1 as its owner as well.
                assert_eq!(destroyed_sides(s.last_events()), Some((P1, P1)));
                assert_eq!(progress_of(&s), json!({ "2": 0 }));
                let timmy = must(s.unit(P2, 2), "Timmy");
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&timmy.id)] }));
                assert_eq!(destroyed_sides(s.last_events()), Some((P2, P2)));
                assert_eq!(progress_of(&s), json!({ "2": 1 }));
            }

            #[test]
            fn r404_reward_c_2_different_random_cards_from_your_graveyard_to_your_hand_then_quest_4() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "graveyard": [VANILLA, TIMMY, MENACE] })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "2", QUESTS.kills, json!({}));
                any_action(&mut s);
                assert_eq!([s.hand(P1).len(), s.pile(P1, "graveyard").len()], [3, 4]);
                s.answer(json!("C"));
                let back: IndexSet<String> = s
                    .last_events()
                    .iter()
                    .filter_map(|event| match event {
                        GameEvent::AddedToHand { instance_id, .. } => Some(instance_id.clone()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(back.len(), 2);
                assert_eq!([s.hand(P1).len(), s.pile(P1, "graveyard").len()], [5, 2]);
                expect_line_matches(&s, json!({ "active": ["4"], "done": ["2"] }));
            }

            #[test]
            fn r60_reward_c_with_one_card_in_the_graveyard_returns_that_one() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "graveyard": [MENACE] })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "2", QUESTS.kills, json!({}));
                any_action(&mut s);
                s.answer(json!("C"));
                let hand = def_ids(&s.hand(P1));
                assert!(hand.iter().any(|id| id == MENACE));
                assert!(hand.iter().any(|id| id == CURSE));
                assert!(s.pile(P1, "graveyard").is_empty());
            }

            #[test]
            fn r471_r689_reward_d_three_plague_counter_placements_on_the_one_permanent_a_single_prompt_of_yours_names_then_quest_5() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "field": [VANILLA] })),
                    "p2": spare(json!({ "field": [MENACE] })),
                }));
                on_quest(&mut s, "2", QUESTS.kills, json!({}));
                any_action(&mut s);
                s.answer(json!("D"));
                let foe = must(s.unit(P2, 1), "Menace");
                assert_eq!(pending_kind(&s), Some(PromptKind::Target));
                assert!(active_of(&s).is_empty());
                s.answer(json!(foe.id));
                assert_eq!(s.card(&foe).counters.plague, Some(3));
                expect_line_matches(&s, json!({ "active": ["5"], "done": ["2"] }));
            }

            #[test]
            fn r404_quest_3_5_or_more_permanents_of_yours_at_once_this_card_included_the_opponents_do_not_count() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [TIMMY, VANILLA, MENACE],
                        "hand": [VANILLA, SPELL],
                        "library": SPARE_LIBRARY,
                    },
                    "p2": spare(json!({ "field": [MENACE, VANILLA] })),
                }));
                on_quest(&mut s, "3", 0, json!({}));
                assert!(matches_object(
                    &first_open(&s, P1),
                    &json!({ "id": "3", "progress": 4, "goal": 5 })
                ));
                s.play(SPELL, json!({}));
                assert!(completed_in(s.last_events()).is_empty());
                s.play(VANILLA, json!({}));
                assert_eq!(completed_in(s.last_events()), vec!["3"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:D", "mode:E"]);
            }

            #[test]
            fn r60_reward_e_a_random_unit_of_yours_gets_3_3_then_quest_6_with_none_nothing_and_quest_6_still_opens() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD, MANA_WELL, GIFTED], "field": [TIMMY, TOKEN_MAKER] })),
                    "p2": spare(json!({ "field": [MENACE] })),
                }));
                on_quest(&mut s, "3", 0, json!({}));
                any_action(&mut s);
                s.answer(json!("E"));
                let buffed: Vec<GameEvent> = s
                    .last_events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::Buffed { .. }))
                    .cloned()
                    .collect();
                assert_eq!(buffed.len(), 1);
                assert!(matches_object(&json!(buffed[0]), &json!({ "attack": 3, "health": 3 })));
                let ours = [must(s.unit(P1, 1), "a").id, must(s.unit(P1, 2), "b").id];
                let buffed_id = match &buffed[0] {
                    GameEvent::Buffed { instance_id, .. } => instance_id.clone(),
                    _ => String::new(),
                };
                assert!(ours.contains(&buffed_id));
                expect_line_matches(&s, json!({ "active": ["6"], "done": ["3"] }));

                let mut none = scenario(json!({
                    "p1": spare(json!({
                        "backrow": [ITD, MANA_WELL, GIFTED, LOCKDOWN, { "def": EXPERIMENT, "faceUp": false }],
                    })),
                    "p2": spare(json!({ "field": [MENACE] })),
                }));
                on_quest(&mut none, "3", 0, json!({}));
                any_action(&mut none);
                none.answer(json!("E"));
                assert!(
                    !none
                        .last_events()
                        .iter()
                        .any(|event| matches!(event, GameEvent::Buffed { .. }))
                );
                expect_line_matches(&none, json!({ "active": ["6"], "done": ["3"] }));
            }

            #[test]
            fn r404_quest_4_a_turn_of_yours_ending_with_4_or_more_unspent_mana_3_is_not_enough_and_the_opponents_turn_is_not_yours() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "mana": 4 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "4", 0, json!({}));
                s.end_turn();
                assert_eq!(completed_in(s.last_events()), vec!["4"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:F", "mode:G"]);

                let mut short = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "mana": 3 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut short, "4", 0, json!({}));
                short.end_turn();
                assert!(short.state().pending.is_none());
                assert_eq!(short.state().active, P2);
                short.state_mut().players.p2.mana.current = 5;
                short.end_turn();
                assert_eq!(progress_of(&short), json!({ "4": 0 }));
            }

            #[test]
            fn r404_reward_f_bounce_a_target_permanent_then_quest_7() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": spare(json!({ "field": [MENACE] })),
                }));
                on_quest(&mut s, "4", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("F"));
                assert_eq!(pending_kind(&s), Some(PromptKind::Target));
                let foe = must(s.unit(P2, 1), "Menace");
                s.answer(json!(foe.id));
                s.expect_in_zone(&foe, "hand");
                expect_line_matches(&s, json!({ "active": ["7"], "done": ["4"] }));
            }

            #[test]
            fn r78_reward_f_on_in_too_deep_itself_it_goes_to_your_hand_its_quest_line_ends_and_played_again_it_starts_at_quest_1() {
                let mut s = scenario(json!({ "p1": spare(json!({ "backrow": [ITD] })), "p2": spare(json!({})) }));
                on_quest(&mut s, "4", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("F"));
                let itd = s.card(ITD).id.clone();
                s.answer(json!(itd));
                s.expect_in_zone(ITD, "hand");
                assert!(line(&s).is_none());
                s.play(ITD, json!({}));
                expect_line_equals(
                    &s,
                    json!({ "active": ["1"], "progress": { "1": 0 }, "done": [], "auras": [], "waiting": [] }),
                );
            }

            #[test]
            fn r16_reward_g_your_opponent_discards_2_cards_of_their_choice_their_own_prompt_then_quest_8() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "hand": [VANILLA, TIMMY, MENACE], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "4", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("G"));
                // No opponent-held prompt opens while its holder is not active (R1279000).
                assert_no_prompt(&s);
                s.end_turn();
                let pending = must(s.state().pending.clone(), "the discard prompt");
                assert_eq!(pending.kind, PromptKind::Hand);
                assert_eq!(pending.player_id, P2);
                assert_eq!([pending.min, pending.max], [2, 2]);
                // p1 sees only that a prompt is open (R81, §10.8).
                assert_eq!(json!(s.view(P1).pending), json!({ "forYou": false, "pendingFor": "p2" }));
                let hand = s.hand(P2);
                let first = must(hand.first().cloned(), "a card");
                let second = must(hand.get(1).cloned(), "a card");
                s.answer(json!([first.id, second.id]));
                let left = def_ids(&s.hand(P2));
                assert_eq!(left, vec![MENACE, VANILLA]);
                expect_line_matches(&s, json!({ "active": ["8"], "done": ["4"] }));
            }

            #[test]
            fn r16_reward_g_with_one_card_in_the_opponents_hand_discards_that_one() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "hand": [MENACE], "library": [] },
                }));
                on_quest(&mut s, "4", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("G"));
                assert_no_prompt(&s);
                s.end_turn();
                let pending = s.state().pending.clone();
                assert_eq!(
                    [
                        pending.as_ref().map(|pending| pending.min),
                        pending.as_ref().map(|pending| pending.max)
                    ],
                    [Some(1), Some(1)]
                );
                let menace = must(s.hand(P2).first().cloned(), "Menace");
                s.answer(json!(menace.id));
                assert!(s.hand(P2).is_empty());
            }

            #[test]
            fn r1279000_r16_reward_g_deferred_to_an_empty_hand_asks_nothing_and_still_opens_quest_8() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "hand": [], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "4", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("G"));
                assert_no_prompt(&s);
                s.end_turn();
                assert_no_prompt(&s);
                let left = def_ids(&s.hand(P2));
                assert_eq!(left, vec![VANILLA]);
                expect_line_matches(&s, json!({ "active": ["8"], "done": ["4"] }));
            }

            #[test]
            fn r1279000_r5710000_r767000_a_game_on_v0_3_15_folds_under_the_kept_script_reward_g_s_discard_drawn_at_once() {
                crate::register_all();
                let shipped = crate::shipped_catalog("v0.4.0").expect("v0.4.0 is carried");
                jackioh_engine::with_shipped(Some(shipped), || {
                    let mut s = scenario(json!({
                        "p1": spare(json!({ "backrow": [ITD] })),
                        "p2": { "hand": [VANILLA, TIMMY, MENACE], "library": SPARE_LIBRARY },
                    }));
                    on_quest(&mut s, "4", 1, json!({}));
                    any_action(&mut s);
                    s.answer(json!("G"));
                    assert!(s.state().pending.is_none(), "R5710000: p2 is not asked on p1's turn");
                    assert!(s.last_events().iter().any(|event| matches!(
                        event,
                        GameEvent::PromptOpened { player: P2, kind: Some(PromptKind::Hand), .. }
                    )));
                    let left = def_ids(&s.hand(P2));
                    assert_eq!(left.len(), 1, "two of three discarded: {left:?}");
                    assert!([VANILLA, TIMMY, MENACE].contains(&left[0].as_str()));
                    expect_line_matches(&s, json!({ "active": ["8"], "done": ["4"] }));
                });
            }

            #[test]
            fn r1279000_reward_g_waits_for_the_opponent_s_turn() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "hand": [VANILLA, TIMMY, MENACE], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "5", QUESTS.damage, json!({}));
                any_action(&mut s);
                s.answer(json!("G"));
                assert_no_prompt(&s);
                s.end_turn();
                let pending = must(s.state().pending.clone(), "the discard prompt");
                assert_eq!(pending.kind, PromptKind::Hand);
                assert_eq!(pending.player_id, P2);
                assert_eq!([pending.min, pending.max], [2, 2]);
                let hand = s.hand(P2);
                let first = must(hand.first().cloned(), "a card");
                let second = must(hand.get(1).cloned(), "a card");
                s.answer(json!([first.id, second.id]));
                let left = def_ids(&s.hand(P2));
                assert_eq!(left, vec![MENACE, VANILLA]);
                expect_line_matches(&s, json!({ "active": ["8"], "done": ["5"] }));
            }

            /// R5710000: p1's reward, completed in p2's attack, is drawn; G's discard then asks p2, on turn (R1279000).
            #[test]
            fn r1279000_r5710000_reward_g_drawn_off_turn_asks_its_discard_at_once_when_the_quest_completes_on_the_opponent_s_turn()
             {
                const CURSORS_TRIED: u32 = 64;
                let attacked = |offset: u32| {
                    let mut s = scenario(json!({
                        "active": "p2",
                        "p1": {
                            "backrow": [ITD],
                            "field": [{ "def": VANILLA, "lane": 1 }],
                            "hand": SPARE_HAND,
                            "library": SPARE_LIBRARY,
                        },
                        "p2": {
                            "field": [{ "def": TIMMY, "lane": 1 }],
                            "hand": SPARE_HAND,
                            "library": SPARE_LIBRARY,
                        },
                    }));
                    on_quest(&mut s, "5", QUESTS.damage - 1, json!({}));
                    s.state_mut().rng_cursor += offset;
                    let timmy = must(s.unit(P2, 1), "Timmy").clone();
                    let vanilla = must(s.unit(P1, 1), "Vanilla").clone();
                    s.attack(&timmy, &vanilla);
                    assert!(
                        s.state().pending.as_ref().is_none_or(|pending| pending.player_id == P2),
                        "p1 is not asked on p2's turn"
                    );
                    s
                };
                let mut s = must(
                    (0..CURSORS_TRIED)
                        .map(attacked)
                        .find(|s| s.state().pending.as_ref().is_some_and(|pending| pending.kind == PromptKind::Hand)),
                    "a cursor whose draw is reward G",
                );
                let pending = must(s.state().pending.clone(), "the discard prompt");
                assert_eq!(pending.kind, PromptKind::Hand);
                assert_eq!(pending.player_id, P2);
                assert_eq!([pending.min, pending.max], [2, 2]);
                let hand = s.hand(P2);
                let first = must(hand.first().cloned(), "a card");
                let second = must(hand.get(1).cloned(), "a card");
                s.answer(json!([first.id, second.id]));
                assert_eq!(s.hand(P2).len(), 1);
                expect_line_matches(&s, json!({ "active": ["8"], "done": ["5"] }));
            }

            #[test]
            fn r1279000_r174_reward_g_s_waiting_quest_ends_with_the_stay_a_replayed_in_too_deep_does_not_open_it() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "mana": 10 })),
                    "p2": { "hand": [VANILLA, TIMMY, MENACE], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "5", QUESTS.damage, json!({}));
                any_action(&mut s);
                s.answer(json!("G"));
                assert_no_prompt(&s);
                on_quest(&mut s, "4", 1, json!({}));
                s.play(SPELL, json!({}));
                s.answer(json!("F"));
                let itd = s.card(ITD).id.clone();
                s.answer(json!(itd));
                s.expect_in_zone(ITD, "hand");
                s.play(ITD, json!({}));
                assert_eq!(active_of(&s), strings(&["1"]));
                s.end_turn();
                let pending = must(s.state().pending.clone(), "the discard prompt");
                assert_eq!((pending.kind, pending.player_id), (PromptKind::Hand, P2));
                let hand = s.hand(P2);
                let first = must(hand.first().cloned(), "a card");
                let second = must(hand.get(1).cloned(), "a card");
                s.answer(json!([first.id, second.id]));
                let left = def_ids(&s.hand(P2));
                assert_eq!(left, vec![MENACE, VANILLA]);
                assert_eq!(active_of(&s), strings(&["1"]));
            }

            #[test]
            fn r542_quest_5_damage_your_cards_deal_to_the_enemy_hero_and_enemy_units_18_in_all_your_own_side_and_the_opponents_hits_count_for_nothing() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [MENACE],
                        "hand": [LUNAR, LUNAR, LUNAR, LUNAR, SPELL],
                        "library": SPARE_LIBRARY,
                        "mana": 10,
                    },
                    "p2": spare(json!({ "field": [VANILLA] })),
                }));
                on_quest(&mut s, "5", 0, json!({}));
                s.play(LUNAR, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
                assert_eq!(progress_of(&s), json!({ "5": 0 }));
                let vanilla = must(s.unit(P2, 1), "Vanilla");
                s.play(LUNAR, json!({ "targets": [instance_pick(&vanilla.id)] }));
                assert_eq!(progress_of(&s), json!({ "5": 3 }));
                s.attack(MENACE, "hero");
                assert_eq!(progress_of(&s), json!({ "5": 12 }));
                s.play(LUNAR, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
                assert_eq!(progress_of(&s), json!({ "5": 15 }));
                assert!(completed_in(s.last_events()).is_empty());
                s.play(LUNAR, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
                assert_eq!(completed_in(s.last_events()), vec!["5"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:G", "mode:H"]);
                assert_eq!(json!(must(shown(&s, P2).quest, "the quest view").open), json!([]));
            }

            #[test]
            fn r404_reward_h_draw_2_then_quest_9_whose_count_starts_after_those_draws() {
                let mut s = scenario(json!({ "p1": spare(json!({ "backrow": [ITD] })), "p2": spare(json!({})) }));
                on_quest(&mut s, "5", QUESTS.damage, json!({}));
                any_action(&mut s);
                s.answer(json!("H"));
                assert_eq!(
                    s.last_events()
                        .iter()
                        .filter(|event| matches!(event, GameEvent::Drawn { .. }))
                        .count(),
                    2
                );
                expect_line_matches(&s, json!({ "active": ["9"], "done": ["5"], "progress": { "9": 0 } }));
            }

            #[test]
            fn r404_reward_h_that_empties_your_deck_opens_quest_9_on_an_empty_deck_which_completes_it_at_once() {
                let mut s = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": [CURSE, TIMMY], "library": [VANILLA, VANILLA, VANILLA] },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "5", QUESTS.damage, json!({}));
                s.play(CURSE, json!({}));
                s.answer(json!("H"));
                assert!(s.pile(P1, "library").is_empty());
                assert_eq!(completed_in(s.last_events()), vec!["9"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:L"]);
            }

            #[test]
            fn r404_quest_6_your_units_total_attack_and_total_health_both_16_or_more_at_once() {
                let mut s = scenario(json!({
                    "p1": { "backrow": [ITD], "field": [MENACE], "hand": [TIMMY, VANILLA, SPELL], "library": SPARE_LIBRARY },
                    "p2": spare(json!({ "field": [MENACE] })),
                }));
                on_quest(&mut s, "6", 0, json!({}));
                assert!(matches_object(
                    &first_open(&s, P1),
                    &json!({ "id": "6", "progress": 9, "goal": 16 })
                ));
                s.play(TIMMY, json!({}));
                assert!(completed_in(s.last_events()).is_empty());
                s.play(VANILLA, json!({}));
                assert_eq!(completed_in(s.last_events()), vec!["6"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:H", "mode:I"]);

                let mut short = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [MENACE, TIMMY, TIMMY],
                        "hand": [CURSE, SPELL],
                        "library": SPARE_LIBRARY,
                    },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut short, "6", 0, json!({}));
                assert!(matches_object(
                    &first_open(&short, P1),
                    &json!({ "id": "6", "progress": 15, "goal": 16 })
                ));
                any_action(&mut short);
                assert!(completed_in(short.last_events()).is_empty());
            }

            #[test]
            fn r404_reward_i_recruit_the_first_permanent_from_the_top_of_your_deck_then_quest_10() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [MENACE, VANILLA, TIMMY],
                        "hand": [CURSE, TIMMY],
                        "library": [SPELL, SPELL, VANILLA, MENACE],
                    },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "6", 0, json!({}));
                s.play(CURSE, json!({}));
                s.answer(json!("I"));
                assert_eq!(must(s.unit(P1, 4), "the recruit").def_id, VANILLA);
                let library = def_ids(&s.pile(P1, "library"));
                assert_eq!(library, vec![SPELL, MENACE]);
                expect_line_matches(&s, json!({ "active": ["10"], "done": ["6"] }));
            }

            #[test]
            fn r404_quest_7_a_turn_of_yours_ending_with_6_or_more_unspent_mana_5_is_not_enough() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "mana": 6 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "7", 0, json!({}));
                s.end_turn();
                assert_eq!(completed_in(s.last_events()), vec!["7"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:J"]);

                let mut short = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "mana": 5 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut short, "7", 0, json!({}));
                short.end_turn();
                assert!(short.state().pending.is_none());
            }

            #[test]
            fn r540_r4331000_reward_j_100_mana_on_your_next_turn_next_turn_mana_and_the_line_ends_there_spending_the_card() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "mana": 6 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "7", 0, json!({}));
                s.end_turn();
                s.answer(json!("J"));
                expect_spent(&s);
                assert_eq!(s.state().active, P2);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, 100);
                s.end_turn();
                assert_eq!(s.state().active, P1);
                // R7372001: the refresh gives its max and the whole 100 more.
                let mana = &s.state().players.p1.mana;
                assert_eq!(mana.current, mana.max + 100);
            }

            /// R767000: through v0.6.9c a line that ended on J left In Too Deep on the field.
            #[test]
            fn r767000_the_script_kept_for_v0_6_9c_keeps_the_card_after_reward_j() {
                crate::under_kept(ITD, crate::scripts::classic::c090_in_too_deep::script_v0_6_9c(), || {
                    let mut s = scenario(json!({
                        "p1": spare(json!({ "backrow": [ITD], "mana": 6 })),
                        "p2": spare(json!({})),
                    }));
                    on_quest(&mut s, "7", 0, json!({}));
                    s.end_turn();
                    s.answer(json!("J"));
                    expect_line_matches(&s, json!({ "active": [], "done": ["7"] }));
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, 100);
                });
            }

            #[test]
            fn r404_quest_8_four_cards_entering_either_exile_pile_a_unit_token_ceases_to_exist_instead_r11() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "hand": [TRUE_STRIKE, TRUE_STRIKE, COLLATERAL, SPELL],
                        "library": SPARE_LIBRARY,
                        "mana": 10,
                    },
                    "p2": spare(json!({ "field": [VANILLA, RUSH_TOKEN] })),
                }));
                on_quest(&mut s, "8", 0, json!({}));
                let token = must(s.unit(P2, 2), "the token");
                s.play(TRUE_STRIKE, json!({ "targets": [instance_pick(&token.id)] }));
                assert_eq!(progress_of(&s), json!({ "8": 1 }));
                let vanilla = must(s.unit(P2, 1), "Vanilla");
                s.play(COLLATERAL, json!({ "targets": [instance_pick(&vanilla.id)] }));
                assert_eq!(progress_of(&s), json!({ "8": 3 }));
                assert!(completed_in(s.last_events()).is_empty());
                s.play(TRUE_STRIKE, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
                assert_eq!(completed_in(s.last_events()), vec!["8"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:K"]);
            }

            #[test]
            fn r404_quest_8_does_not_count_a_unit_token_exiled_from_the_field() {
                let mut s = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": [COLLATERAL, SPELL], "library": SPARE_LIBRARY, "mana": 10 },
                    "p2": spare(json!({ "field": [RUSH_TOKEN] })),
                }));
                on_quest(&mut s, "8", 0, json!({}));
                let token = must(s.unit(P2, 1), "the token");
                s.play(COLLATERAL, json!({ "targets": [instance_pick(&token.id)] }));
                assert_eq!(progress_of(&s), json!({ "8": 1 }));
            }

            #[test]
            fn r404_r4331000_reward_k_your_opponents_deck_every_card_of_it_to_their_exile_spending_the_card() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "hand": [SPELL], "library": [VANILLA, TIMMY, MENACE] },
                }));
                on_quest(&mut s, "8", QUESTS.exiles, json!({}));
                any_action(&mut s);
                s.answer(json!("K"));
                assert!(s.pile(P2, "library").is_empty());
                let mut exiled = def_ids(&s.pile(P2, "exile"));
                exiled.sort();
                let mut want = vec![MENACE, TIMMY, VANILLA];
                want.sort();
                assert_eq!(exiled, want);
                expect_spent(&s);
            }

            #[test]
            fn r404_quest_9_only_the_draw_of_yours_that_takes_your_decks_last_card_a_deck_emptied_any_other_way_does_not() {
                let mut s = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": [CURSE, CURSE, TIMMY], "library": [VANILLA, VANILLA] },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "9", 0, json!({}));
                s.play(CURSE, json!({}));
                assert_eq!(progress_of(&s), json!({ "9": 0 }));
                s.play(CURSE, json!({}));
                assert_eq!(completed_in(s.last_events()), vec!["9"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:L"]);

                let mut milled = scenario(json!({
                    "p1": { "backrow": [ITD], "hand": [SELECTIVE_BREEDING, CURSE, TIMMY], "library": [VANILLA, VANILLA] },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut milled, "9", 0, json!({}));
                milled.play(SELECTIVE_BREEDING, json!({}));
                assert!(milled.pile(P1, "library").is_empty());
                assert_eq!(progress_of(&milled), json!({ "9": 0 }));
                milled.play(CURSE, json!({}));
                assert!(must(line(&milled), "a quest line").done.is_empty());
            }

            #[test]
            fn r454_r4331000_reward_l_you_may_play_cards_from_your_graveyard_while_it_stands_an_exile_ends_the_aura_and_the_line_r78() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "graveyard": [TIMMY] })),
                    "p2": { "hand": [COLLATERAL, SPELL], "library": SPARE_LIBRARY, "mana": 10 },
                }));
                on_quest(&mut s, "9", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("L"));
                // R4331000: L is an Aura, so the line's end keeps the card on the field.
                expect_line_matches(&s, json!({ "auras": ["L"], "active": [], "done": ["9"] }));
                assert_eq!(
                    json!(must(shown(&s, P2).quest, "the quest view").auras),
                    json!([{ "id": "L", "text": "Aura: you may play cards from your graveyard" }])
                );
                let timmy = must(
                    s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == TIMMY),
                    "Timmy in the graveyard",
                );
                assert!(offers_play_of(&s, P1, &timmy.id));

                s.end_turn();
                let itd = s.card(ITD).id.clone();
                s.play(COLLATERAL, json!({ "targets": [instance_pick(&itd)] }));
                s.expect_in_zone(ITD, "exile");
                assert!(line(&s).is_none());
                s.end_turn();
                assert!(!offers_play_of(&s, P1, &timmy.id));
            }

            #[test]
            fn r766_issue_473_a_book_of_stats_book_of_books_priced_0_is_replayed_under_reward_l_at_its_printed_1_never_for_free() {
                crate::register_all();
                // Issue #473's sweep: C+ #54 priced a C+ #57 at (0), it reached the graveyard with its (0),
                // and reward L replayed it for free until the action cap. #54's Books are random, so the
                // first seed that adds a Book of Stats is played.
                let (mut s, stats) = (0..BOOK_OF_STATS_SEEDS)
                    .find_map(|n| {
                        let mut s = scenario(json!({
                            "seed": format!("r766-book-of-stats-{n}"),
                            "p1": {
                                "hand": [BOOK_OF_BOOKS, CURSE, SPELL, TIMMY],
                                "library": SPARE_LIBRARY,
                                "backrow": [ITD],
                                "field": [VANILLA],
                                "mana": REPLAY_MANA,
                            },
                            "p2": { "hand": [SPELL], "library": SPARE_LIBRARY },
                        }));
                        s.play(BOOK_OF_BOOKS, json!({}));
                        let stats = s.hand(P1).into_iter().find(|card| card.def_id == BOOK_OF_STATS)?;
                        Some((s, stats))
                    })
                    .expect("a seed whose Book of Books adds a Book of Stats");
                assert_eq!(s.card(&stats).cost_override, Some(0));

                on_quest(&mut s, "9", 1, json!({}));
                any_action(&mut s);
                s.answer(json!("L"));
                expect_line_matches(&s, json!({ "auras": ["L"] }));

                let unit = must(s.unit(P1, 1), "p1's unit").id;
                let mana = s.state().players[P1].mana.current;
                s.play(&stats, json!({ "targets": [instance_pick(&unit)] }));
                s.expect_mana(P1, mana);
                s.expect_stats(&unit, json!({ "attack": 9, "health": 9 }));
                let lying = s.card(&stats).clone();
                assert_eq!(lying.zone.z(), ZoneName::Graveyard);
                assert_eq!((lying.cost_mod, lying.cost_override), (0, None));
                assert!(offers_play_of(&s, P1, &stats.id));

                let mut replays = 0;
                while offers_play_of(&s, P1, &stats.id) {
                    assert!(replays < mana, "the Book was replayed past the mana it costs");
                    let action = json!({
                        "type": "play",
                        "playerId": "p1",
                        "instanceId": stats.id,
                        "targets": [instance_pick(&unit)],
                        "nonce": format!("r766-replay-{replays}"),
                    });
                    let result = reduce(s.state(), &json_as::<Action>(action));
                    assert_eq!(result.error, None);
                    let paid: Vec<i32> = result
                        .events
                        .iter()
                        .filter_map(|event| match event {
                            GameEvent::CardPlayed { cost_paid, from: Some(PlayedFrom::Graveyard), .. } => Some(*cost_paid),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(paid, vec![1]);
                    *s.state_mut() = result.state;
                    replays += 1;
                    assert_eq!(s.card(&stats).zone.z(), ZoneName::Graveyard);
                }
                assert_eq!(replays, mana);
                s.expect_mana(P1, 0);
                let buffed = 4 + 5 * (1 + mana);
                s.expect_stats(&unit, json!({ "attack": buffed, "health": buffed }));
            }

            #[test]
            fn r347_reward_m_your_units_have_indestructible_and_so_no_taunt_while_it_stands_an_exile_ends_it() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "field": [MENACE] })),
                    "p2": { "hand": [COLLATERAL, SPELL], "library": SPARE_LIBRARY, "mana": 10 },
                }));
                let menace = must(s.unit(P1, 1), "Menace");
                assert!(has_keyword(&s.stats(&menace).keywords, KeywordKind::Taunt));
                set_line(&mut s, json!({ "active": [], "done": ["10"], "auras": ["M"] }));
                assert!(has_keyword(&s.stats(&menace).keywords, KeywordKind::Indestructible));
                assert!(!has_keyword(&s.stats(&menace).keywords, KeywordKind::Taunt));
                s.end_turn();
                let itd = s.card(ITD).id.clone();
                s.play(COLLATERAL, json!({ "targets": [instance_pick(&itd)] }));
                assert!(!has_keyword(&s.stats(&menace).keywords, KeywordKind::Indestructible));
                assert!(has_keyword(&s.stats(&menace).keywords, KeywordKind::Taunt));
            }

            #[test]
            fn r102_r5710000_a_lockdown_fused_onto_it_unlicensed_experimentation_leaves_its_quest_line_quest_2_counts_on() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": spare(json!({ "backrow": [ITD, { "def": EXPERIMENT, "faceUp": false }] })),
                    "p2": {
                        "field": [VANILLA],
                        "hand": [LOCKDOWN, HIT_JOB, SPELL],
                        "library": SPARE_LIBRARY,
                        "mana": 10,
                    },
                }));
                on_quest(&mut s, "2", QUESTS.kills - 1, json!({}));
                let itd = s.card(ITD).clone();
                s.play(LOCKDOWN, json!({}));
                assert!(
                    s.last_events()
                        .iter()
                        .any(|event| matches!(event, GameEvent::Fused { .. }))
                );
                assert_ne!(s.card(&itd.id).def_id, ITD);
                let memory = line_json(&must(subsystems::quest_memory_of(s.card(&itd.id)), "the quest line"));
                assert!(matches_object(
                    &memory,
                    &json!({ "active": ["2"], "progress": { "2": QUESTS.kills - 1 } })
                ));
                let vanilla = must(s.unit(P2, 1), "Vanilla");
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&vanilla.id)] }));
                assert_eq!(completed_in(s.last_events()), vec!["2"]);
                reward_drawn_at_random(&s, P1);
            }

            #[test]
            fn r78_a_tribute_ends_aura_m_fused_with_a_lockdown_its_activate_tributes_the_card_and_your_units_lose_indestructible() {
                let older = crate::scripts::classic::c084_lockdown::script_before_9686();
                crate::under_kept(LOCKDOWN, older, || {
                    let mut s = scenario(json!({
                        "active": "p2",
                        "p1": spare(json!({ "backrow": [ITD, { "def": EXPERIMENT, "faceUp": false }], "field": [MENACE] })),
                        "p2": { "hand": [LOCKDOWN, SPELL], "library": SPARE_LIBRARY, "mana": 10 },
                    }));
                    set_line(&mut s, json!({ "active": [], "done": ["10"], "auras": ["M"] }));
                    let itd = s.card(ITD).clone();
                    let menace = must(s.unit(P1, 1), "Menace");
                    s.play(LOCKDOWN, json!({}));
                    assert_ne!(s.card(&itd.id).def_id, ITD);
                    assert!(has_keyword(&s.stats(&menace).keywords, KeywordKind::Indestructible));
                    s.end_turn();
                    s.activate(&itd.id, json!({ "ability": "tribute" }));
                    s.expect_in_zone(&itd.id, "graveyard");
                    assert!(!has_keyword(&s.stats(&menace).keywords, KeywordKind::Indestructible));
                });
            }

            #[test]
            fn r404_quest_10_nine_units_in_your_graveyard_a_spell_there_is_none_then_reward_m() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [TIMMY],
                        "graveyard": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, SPELL],
                        "hand": [HIT_JOB, SPELL],
                        "library": SPARE_LIBRARY,
                    },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "10", 0, json!({}));
                assert!(matches_object(
                    &first_open(&s, P1),
                    &json!({ "id": "10", "progress": 8, "goal": 9 })
                ));
                let timmy = must(s.unit(P1, 1), "Timmy");
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&timmy.id)] }));
                assert_eq!(completed_in(s.last_events()), vec!["10"]);
                assert_eq!(reward_keys(&s, P1), vec!["mode:M"]);
                s.answer(json!("M"));
                expect_line_matches(&s, json!({ "active": [], "auras": ["M"], "done": ["10"] }));
            }

            /// R5762000: B's target pick names no aim, so drawn on p2's turn it lands on p2's side.
            #[test]
            fn r5762000_r5710000_reward_b_drawn_off_turn_deals_its_3_damage_to_an_enemy_never_to_its_holder_s_side() {
                const CURSORS_TRIED: u32 = 64;
                let mut drawn_b = 0;
                for offset in 0..CURSORS_TRIED {
                    let mut s = scenario(json!({
                        "active": "p2",
                        "p1": {
                            "backrow": [ITD],
                            "field": [
                                { "def": SHEEOPLE, "lane": 1 },
                                { "def": VANILLA, "lane": 2 },
                                { "def": VANILLA, "lane": 3 },
                            ],
                            "hand": SPARE_HAND,
                            "library": SPARE_LIBRARY,
                        },
                        "p2": {
                            "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                            "hand": [HIT_JOB, SPELL],
                            "library": SPARE_LIBRARY,
                        },
                    }));
                    on_quest(&mut s, "1", QUESTS.draws - 1, json!({}));
                    s.state_mut().rng_cursor += offset;
                    let sheeople = must(s.unit(P1, 1), "Sheeople");
                    let enemy_side = [
                        "hero-p2".to_string(),
                        must(s.unit(P2, 1), "p2's lane 1").id,
                        must(s.unit(P2, 2), "p2's lane 2").id,
                    ];
                    s.play(HIT_JOB, json!({ "targets": [instance_pick(&sheeople.id)] }));
                    assert!(s.state().pending.is_none(), "cursor +{offset}: nothing waits on p1 on p2's turn");
                    // Quest 3 opens on reward B alone (A opens 2).
                    if active_of(&s) != strings(&["3"]) {
                        continue;
                    }
                    drawn_b += 1;
                    let hits: Vec<(String, i32)> = s
                        .last_events()
                        .iter()
                        .filter_map(|event| match event {
                            GameEvent::Damage { target_id, amount, .. } => Some((target_id.clone(), *amount)),
                            _ => None,
                        })
                        .collect();
                    let [(target, amount)] = hits.as_slice() else {
                        panic!("cursor +{offset}: B deals one hit, not {hits:?}");
                    };
                    assert_eq!(*amount, REWARD_DAMAGE, "cursor +{offset}");
                    assert!(enemy_side.contains(target), "cursor +{offset}: B hit {target}, on p1's side");
                }
                assert!(drawn_b > 0, "some cursor draws reward B");
            }

            #[test]
            fn r79_r5710000_a_quest_completed_on_the_opponents_turn_is_noticed_then_and_its_reward_drawn_at_random() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": spare(json!({ "backrow": [ITD] })),
                    "p2": { "field": [VANILLA], "hand": [HIT_JOB, SPELL], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "2", QUESTS.kills - 1, json!({}));
                let vanilla = must(s.unit(P2, 1), "Vanilla");
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&vanilla.id)] }));
                assert_eq!(s.state().active, P2);
                reward_drawn_at_random(&s, P1);
                let done = line_json(&must(line(&s), "the quest line"));
                assert!(
                    matches_object(&done, &json!({ "active": ["4"], "done": ["2"] }))
                        || matches_object(&done, &json!({ "active": ["5"], "done": ["2"] })),
                    "reward C or D taken: {done}"
                );
                let reports: Vec<String> = s
                    .view(P2)
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        GameEvent::QuestCompleted { instance_id, .. } => Some(instance_id.clone()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(reports, vec![s.card(ITD).id.clone()]);
            }

            #[test]
            fn r113_a_reward_paused_on_its_own_question_survives_a_json_round_trip_and_finishes_the_same() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "hand": [STOCKPILE, TIMMY] })),
                    "p2": spare(json!({ "field": [VANILLA] })),
                }));
                on_quest(&mut s, "1", QUESTS.draws - 2, json!({}));
                s.play(STOCKPILE, json!({}));
                s.answer(json!("B"));
                let paused = s.state().clone();
                let revived: GameState = serde_json::from_str(&serde_json::to_string(&paused).unwrap()).unwrap();
                assert_eq!(revived, paused);
                let foe = must(s.unit(P2, 1), "Vanilla");
                let choice_id = must(revived.pending.clone(), "the target prompt").id;
                let result = reduce(
                    &revived,
                    &json_as::<Action>(json!({
                        "type": "answer",
                        "playerId": "p1",
                        "choiceId": choice_id,
                        "selection": [instance_pick(&foe.id)],
                        "nonce": "itd-round-trip",
                    })),
                );
                assert!(result.error.is_none());
                s.answer(json!(foe.id));
                assert_eq!(hash_state(&result.state), hash_state(s.state()));
                let card = must(result.state.players.p1.backrow[0].clone(), "In Too Deep");
                assert_eq!(must(subsystems::quest_memory_of(&card), "the quest line").active, vec!["3"]);
            }

            #[test]
            fn s9_2_a_game_through_quest_1_and_its_reward_folds_from_its_log_to_the_same_state_and_views() {
                crate::register_all();
                let deck: Vec<&str> = vec![
                    ITD, "core-002", "core-005", "core-006", "core-008", "core-011", "core-012", "core-013",
                    "core-015", "core-016", "core-019", "core-020", "core-025", "core-026", "core-032",
                    "core-036", "core-043", "core-044", "core-053", "core-055", "core-001", "core-004", "core-009",
                    "core-010", "core-047",
                ];
                let other: Vec<&str> = deck.iter().map(|id| if *id == ITD { "core-003" } else { *id }).collect();
                let seed = "itd-replay";
                let mut log: Vec<Action> = Vec::new();
                let mut n: u32 = 0;
                fn act(state: &GameState, body: Value, n: &mut u32, log: &mut Vec<Action>) -> GameState {
                    *n += 1;
                    let mut action = body;
                    action["nonce"] = json!(format!("itd-{n}"));
                    let action: Action = json_as(action);
                    let result = reduce(state, &action);
                    if let Some(error) = result.error {
                        panic!("{error}");
                    }
                    log.push(action);
                    result.state
                }
                let mut state = begin_game(&create_game(&json_as(json!({ "seed": seed, "decks": [deck, other] })))).state;
                for player in [P1, P2] {
                    let keep: Vec<String> = state.players[player].hand.iter().map(|card| card.id.clone()).collect();
                    state = act(
                        &state,
                        json!({ "type": "mulligan", "keep": keep, "playerId": player }),
                        &mut n,
                        &mut log,
                    );
                }
                let card = must(
                    state.players.p1.hand.iter().find(|card| card.def_id == ITD).cloned(),
                    "In Too Deep in the opening hand",
                );
                state = act(
                    &state,
                    json!({ "type": "play", "instanceId": card.id, "playerId": "p1" }),
                    &mut n,
                    &mut log,
                );
                let mut turn = 0;
                while turn < 6 && state.pending.is_none() {
                    let active = state.active;
                    state = act(&state, json!({ "type": "endTurn", "playerId": active }), &mut n, &mut log);
                    turn += 1;
                }
                let pending = must(state.pending.clone(), "the reward prompt");
                assert_eq!(pending.kind, PromptKind::Reward);
                state = act(
                    &state,
                    json!({
                        "type": "answer",
                        "playerId": "p1",
                        "choiceId": pending.id,
                        "selection": [{ "pick": "mode", "option": "A" }],
                    }),
                    &mut n,
                    &mut log,
                );
                let itd = must(
                    state.players.p1.backrow.iter().flatten().find(|card| card.def_id == ITD).cloned(),
                    "ITD",
                );
                assert_eq!(must(subsystems::quest_memory_of(&itd), "the quest line").active, vec!["2"]);

                let replayed = fold(&json_as(json!({ "seed": seed, "decks": [deck, other], "log": log })));
                assert!(replayed.errors.is_empty());
                assert_eq!(hash_state(&replayed.state), hash_state(&state));
                for viewer in [P1, P2] {
                    assert_eq!(view_for(&replayed.state, viewer), view_for(&state, viewer));
                }
            }
        }

        mod radiant {
            use super::*;

            fn radiant_itd() -> Value {
                json!(card_spec(ITD, true))
            }

            #[test]
            fn r543_quest_1_grants_a_and_b_with_no_reward_prompt_b_still_asks_its_target_and_only_then_opens_quests_2_and_3() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [radiant_itd()], "hand": [STOCKPILE, TIMMY], "health": 15 })),
                    "p2": spare(json!({ "field": [VANILLA] })),
                }));
                on_quest(&mut s, "1", QUESTS.draws - 2, json!({}));
                s.play(STOCKPILE, json!({}));
                assert!(!prompt_opened_for_a_reward(s.events()));
                s.expect_health(P1, 26);
                assert_eq!(pending_kind(&s), Some(PromptKind::Target));
                assert!(active_of(&s).is_empty());
                let vanilla = must(s.unit(P2, 1), "Vanilla");
                s.answer(json!(vanilla.id));
                expect_line_matches(&s, json!({ "active": ["2", "3"], "done": ["1"] }));
                assert_eq!(open_ids(&s, P2), Some(strings(&["2", "3"])));
            }

            #[test]
            fn r404_a_quest_reached_by_two_paths_opens_once_and_a_reward_two_completed_quests_offer_d_is_granted_by_each() {
                let mut s = scenario(json!({
                    "p1": spare(json!({
                        "backrow": [radiant_itd(), MANA_WELL, GIFTED],
                        "field": [TIMMY, TOKEN_MAKER],
                        "graveyard": [MENACE, SPELL],
                    })),
                    "p2": spare(json!({ "field": [MENACE] })),
                }));
                set_line(&mut s, json!({ "active": ["2", "3"], "progress": { "2": QUESTS.kills }, "done": ["1"] }));
                any_action(&mut s);
                let foe = must(s.unit(P2, 1), "Menace");
                let mut placements = 0;
                while s.state().pending.is_some() {
                    assert_eq!(pending_kind(&s), Some(PromptKind::Target));
                    s.answer(json!(foe.id));
                    placements += 1;
                }
                // One prompt per D grant (R689): two answers, six counters.
                assert_eq!(placements, 2);
                assert_eq!(s.card(&foe).counters.plague, Some(6));
                assert_eq!(
                    s.events()
                        .iter()
                        .filter(|event| matches!(event, GameEvent::Buffed { .. }))
                        .count(),
                    1
                );
                let memory = must(line(&s), "the line");
                assert_eq!(memory.done, vec!["1", "2", "3"]);
                assert_eq!(memory.active, vec!["4", "5", "6"]);
            }

            #[test]
            fn r404_quest_5_grants_g_the_opponents_own_discard_and_h_then_opens_quests_8_and_9() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [radiant_itd()] })),
                    "p2": { "hand": [VANILLA, TIMMY, MENACE], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "5", QUESTS.damage, json!({ "done": ["1", "2"] }));
                any_action(&mut s);
                // R1279000: G waits, while H's draw landed and its quest opened at once.
                assert_no_prompt(&s);
                expect_line_matches(&s, json!({ "active": ["9"], "done": ["1", "2", "5"] }));
                s.end_turn();
                let pending = must(s.state().pending.clone(), "G's discard");
                assert_eq!((pending.kind, pending.player_id), (PromptKind::Hand, P2));
                let hand = s.hand(P2);
                let a = must(hand.first().cloned(), "a");
                let b = must(hand.get(1).cloned(), "b");
                s.answer(json!([a.id, b.id]));
                // The prompt opens in their turn's delayed stage; its draw comes after the discard (§2.2).
                let left = def_ids(&s.hand(P2));
                assert_eq!(left, vec![MENACE, VANILLA]);
                expect_line_matches(
                    &s,
                    json!({ "active": ["9", "8"], "done": ["1", "2", "5"], "progress": { "9": 0 } }),
                );
            }

            #[test]
            fn r1279000_r174_quest_4_s_f_bouncing_in_too_deep_itself_leaves_g_s_discard_waiting_and_its_quest_to_no_one() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [radiant_itd()], "mana": 10 })),
                    "p2": { "hand": [VANILLA, TIMMY, MENACE], "library": SPARE_LIBRARY },
                }));
                on_quest(&mut s, "4", 1, json!({}));
                any_action(&mut s);
                // F asks first, G's delays wait behind its answer: it bounced itself, so G's quest has
                // no stay to wait on (R174), while its discard is scheduled (R76).
                assert_eq!(pending_kind(&s), Some(PromptKind::Target));
                let itd = s.card(ITD).id.clone();
                s.answer(json!(itd));
                s.expect_in_zone(ITD, "hand");
                s.play(ITD, json!({}));
                assert_eq!(active_of(&s), strings(&["1"]));
                s.end_turn();
                let pending = must(s.state().pending.clone(), "G's discard");
                assert_eq!((pending.kind, pending.player_id), (PromptKind::Hand, P2));
                let hand = s.hand(P2);
                let a = must(hand.first().cloned(), "a");
                let b = must(hand.get(1).cloned(), "b");
                s.answer(json!([a.id, b.id]));
                assert_eq!(s.hand(P2).len(), 2);
                assert_eq!(active_of(&s), strings(&["1"]));
            }

            #[test]
            fn r404_quests_7_to_10_end_their_lines_quest_7_grants_j_and_opens_nothing() {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [radiant_itd()], "mana": 6 })),
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "7", 0, json!({}));
                s.end_turn();
                assert!(!prompt_opened_for_a_reward(s.events()));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, 100);
                expect_line_matches(&s, json!({ "active": [], "done": ["7"] }));
            }
        }
    }

    /// R767000: kept for replays of v0.5.11r and before, at the goals before #3042.
    mod v0_5_11o {
        use super::*;

        #[test]
        fn r3042000_r767000_the_kept_tree_asks_the_goals_through_v0_5_11o() {
            crate::register_all();
            let kept = super::super::script_v0_5_11o();
            for face in [&kept.base, &kept.radiant] {
                let book = must(face.quests.clone(), "the tree");
                let goal = |id: &str| -> QuestGoal {
                    must(book.quests.iter().find(|quest| quest.id == id).cloned(), "the quest").goal
                };
                assert_eq!(goal("1"), QuestGoal::Draws { count: 2 });
                assert_eq!(goal("2"), QuestGoal::EnemyPermanentsDestroyed { count: 2 });
                assert_eq!(goal("3"), QuestGoal::PermanentsControlled { count: 4 });
                assert_eq!(goal("4"), QuestGoal::UnspentManaAtTurnEnd { mana: 3 });
                assert_eq!(goal("5"), QuestGoal::DamageToEnemies { amount: 15 });
                assert_eq!(goal("6"), QuestGoal::UnitTotals { total: 13 });
                assert_eq!(goal("7"), QuestGoal::UnspentManaAtTurnEnd { mana: 5 });
                assert_eq!(goal("8"), QuestGoal::CardsExiled { count: 3 });
                assert_eq!(goal("10"), QuestGoal::UnitsInGraveyard { count: 6 });
            }
            crate::under_kept(ITD, kept.clone(), || {
                let mut s = scenario(json!({
                    "p1": spare(json!({ "backrow": [ITD], "hand": [STOCKPILE, TIMMY] })),
                    "p2": spare(json!({})),
                }));
                s.play(STOCKPILE, json!({}));
                assert_eq!(completed_in(s.last_events()), vec!["1"]);

                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [ITD],
                        "field": [TIMMY],
                        "graveyard": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, SPELL],
                        "hand": [HIT_JOB, SPELL],
                        "library": SPARE_LIBRARY,
                    },
                    "p2": spare(json!({})),
                }));
                on_quest(&mut s, "10", 0, json!({}));
                let timmy = must(s.unit(P1, 1), "Timmy");
                s.play(HIT_JOB, json!({ "targets": [instance_pick(&timmy.id)] }));
                assert_eq!(completed_in(s.last_events()), vec!["10"]);
            });
        }
    }

    /// R767000: kept for replays of v0.4.0f and before, at the old goals.
    mod v0_4_0f {
        use super::*;

        #[test]
        fn r404_r767000_the_kept_tree_asks_3_permanents_12_damage_and_totals_of_10() {
            crate::register_all();
            let kept = super::super::script_v0_4_0f();
            for face in [&kept.base, &kept.radiant] {
                let book = must(face.quests.clone(), "the tree");
                let goal = |id: &str| -> QuestGoal {
                    must(book.quests.iter().find(|quest| quest.id == id).cloned(), "the quest").goal
                };
                assert_eq!(goal("3"), QuestGoal::PermanentsControlled { count: 3 });
                assert_eq!(goal("5"), QuestGoal::DamageToEnemies { amount: 12 });
                assert_eq!(goal("6"), QuestGoal::UnitTotals { total: 10 });
            }
            crate::under_kept(ITD, kept.clone(), || {
                let mut s = scenario(json!({
                    "p1": { "backrow": [ITD], "field": [TIMMY], "hand": [VANILLA, SPELL], "library": SPARE_LIBRARY },
                    "p2": spare(json!({ "field": [MENACE, VANILLA] })),
                }));
                on_quest(&mut s, "3", 0, json!({}));
                s.play(VANILLA, json!({}));
                assert_eq!(completed_in(s.last_events()), vec!["3"]);
            });
        }
    }
}
