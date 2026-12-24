//! What the AI may know (SPEC §9.9, R185; https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B9–B12; docs/v0.3.0/SURFACE.md §0, V11).
//!
//! `redact(state, seat)` is the only code that reads a true state; `determinize` turns what it leaves
//! into one concrete world. This file owns the redaction's proofs, which the `redact_*` files name: states
//! differing only in what the seat cannot see redact to one hash and one decision; a determinized world
//! shows the seat its true view; every readable card comes through untouched. The mutation property
//! generalises the fixed pair (B9, B11) to random real games: 150 cases from a seeded `Rng` (SURFACE §2).

use std::sync::OnceLock;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{
    AI, act, ai_options, ai_pool, card_by_id, clone, dealt_game, det, every_card, face_down_pool, is_legal,
    js, random_decks, random_policy_states, trap_pool,
};

fn p1_side() -> Value {
    json!({
        "hand": ["core-008", "core-035"],
        "field": ["core-011"],
        "library": ["core-020", "core-053", "core-025"],
    })
}

fn p2_a() -> Value {
    json!({
        "hand": ["core-002", "core-011"],
        "field": ["core-019"],
        "backrow": [{ "def": "core-041", "faceUp": false }],
        "library": ["core-005", "core-016", "core-047"],
        "health": 20,
    })
}

fn p2_b() -> Value {
    json!({
        "hand": ["core-053", "core-020"],
        "field": ["core-019"],
        "backrow": [{ "def": "core-060", "faceUp": false }],
        "library": ["core-063", "core-044", "core-072"],
        "health": 20,
    })
}

fn spread(base: Value, over: Value) -> Value {
    let mut out = base;
    if let (Some(target), Value::Object(extra)) = (out.as_object_mut(), over) {
        for (key, value) in extra {
            target.insert(key, value);
        }
    }
    out
}

fn build(seed: &str, p2: Value, p1: Value) -> GameState {
    jackioh_cards::register_all();
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn pair() -> (GameState, GameState) {
    let a = build("observe-a", p2_a(), p1_side());
    let mut b = clone(&build("observe-b", p2_b(), p1_side()));
    b.players[PlayerId::P1].library.reverse();
    (a, b)
}

fn ids_of(cards: &[CardInstance]) -> Vec<String> {
    cards.iter().map(|card| card.id.clone()).collect()
}

fn readable(card: &CardInstance) -> Value {
    json!({
        "id": card.id,
        "defId": card.def_id,
        "zone": card.zone,
        "radiant": card.radiant,
        "damage": card.damage,
        "buffs": card.buffs,
    })
}

fn is_hidden_backrow(state: &GameState, card: &CardInstance, seat: PlayerId) -> bool {
    card.controller != seat
        && card.face_up != Some(true)
        && def_of(Some(state), &card.def_id).type_ != CardType::FieldSpell
}

/// B9's mutation: rewrite what `seat` may not know and nothing else: the opponent's hand and library,
/// an unreadable backrow card (another Trap of the same shown cost, R351, its play counts moving with
/// it, R4804000), the seat's library order, seed, cursor, nonce log and the id counter, up (R4824000).
fn mutate_hidden(state: &GameState, seat: PlayerId, seed: i64) -> GameState {
    let mut out = clone(state);
    let mut rng = create_rng(&format!("observe-mutate:{seed}"), 0);
    let opp = seat.opponent();
    let pool = ai_pool();
    let traps = trap_pool();
    // A hand revealed to the seat is known to it (`hidden_instance_ids`), so only an unrevealed one changes;
    // R5865300, R7599000: so is a card revealed one at a time.
    let hand_hidden = !jackioh_engine::revealed_hand::hand_revealed_to(state, opp, seat);
    let revealed: Vec<String> = jackioh_engine::revealed_hand::revealed_hand_of(state, opp)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    {
        let side = &mut out.players[opp];
        let hand = side
            .hand
            .iter_mut()
            .filter(|card| hand_hidden && !revealed.contains(&card.id));
        for card in hand.chain(side.library.iter_mut()) {
            card.def_id = rng.pick(&pool).cloned().unwrap_or_default();
            card.radiant = rng.coin();
        }
    }
    for player in PLAYER_IDS {
        for lane in 0..out.players[player].backrow.len() {
            let Some(card) = out.players[player].backrow[lane].clone() else {
                continue;
            };
            if !is_hidden_backrow(state, &card, seat) {
                continue;
            }
            // R403, R602: a face-down trap with no reveal condition is live, so a same-cost swap can still
            // change what the seat reads (C #88 Siphon Squad's aura sleeps, R1149000).
            let shown = effective_cost(&out, &card, Default::default());
            let original = card.def_id.clone();
            let seen = view_without_events(&out, seat);
            let mut candidates = if traps.contains(&original) {
                traps.clone()
            } else {
                pool.clone()
            };
            if !candidates.contains(&original) {
                candidates.push(original.clone());
            }
            // The first of a random order the seat cannot tell apart is a uniform pick of those it cannot,
            // without a view for every candidate.
            let picked = rng.shuffle(&candidates).into_iter().find(|id| {
                let mut probe = card.clone();
                probe.def_id = id.clone();
                if effective_cost(&out, &probe, Default::default()) != shown {
                    return false;
                }
                if let Some(slot) = out.players[player].backrow[lane].as_mut() {
                    slot.def_id = id.clone();
                }
                let same = view_without_events(&out, seat) == seen;
                if let Some(slot) = out.players[player].backrow[lane].as_mut() {
                    slot.def_id = original.clone();
                }
                same
            });
            let picked = picked.unwrap_or_default();
            if player == opp
                && card.owner == opp
                && !picked.is_empty()
                && picked != original
                && find_def(Some(&out), &original).is_some()
            {
                recount_face_down_play(&mut out, opp, &card, &picked);
            }
            if let Some(slot) = out.players[player].backrow[lane].as_mut() {
                slot.def_id = picked;
            }
        }
    }
    // R7599000: a seen card shows at its place in the hand, so only the unseen ones trade places.
    if hand_hidden {
        let hand = &mut out.players[opp].hand;
        let unseen: Vec<usize> = (0..hand.len())
            .filter(|at| !revealed.contains(&hand[*at].id))
            .collect();
        let cards: Vec<CardInstance> = unseen.iter().map(|at| hand[*at].clone()).collect();
        for (at, card) in unseen.into_iter().zip(rng.shuffle(&cards)) {
            hand[at] = card;
        }
    }
    out.players[opp].library = rng.shuffle(&out.players[opp].library);
    out.players[seat].library = rng.shuffle(&out.players[seat].library);
    out.seed = format!("observe-mutated-{seed}");
    out.rng_cursor = rng.int(10_000) as u32;
    out.applied = Vec::new();
    out.next_id += 1 + rng.int(10) as u32;
    out
}

fn take_one<K: std::hash::Hash + Eq>(counts: &mut IndexMap<K, i32>, key: &K) {
    match counts.get_mut(key) {
        Some(count) if *count > 1 => *count -= 1,
        Some(_) => {
            counts.shift_remove(key);
        }
        None => {}
    }
}

/// R4804000: with the opponent's hidden backrow card `picked`, their counts hold its tags, set and type.
fn recount_face_down_play(out: &mut GameState, opp: PlayerId, card: &CardInstance, picked: &str) {
    let mut now = card.clone();
    now.def_id = picked.to_string();
    let was: IndexSet<Tag> = query::tags_of(out, card).into_iter().collect();
    let is: IndexSet<Tag> = query::tags_of(out, &now).into_iter().collect();
    let was_set = find_def(Some(&*out), &card.def_id).map(|def| def.set);
    let is_set = find_def(Some(&*out), picked)
        .map(|def| def.set)
        .filter(|set| SINGLE_PLAYER_SETS.contains(set) || HELD_SINGLE_PLAYER_SETS.contains(set));
    let was_type = faces::card_type_of(out, card);
    let is_type = faces::card_type_of(out, &now);
    let played_now = out.players[opp].turn_log.played_ids.contains(&card.id);
    let side = &mut out.players[opp];
    if let Some(log) = side.game_log.as_mut() {
        for tag in &was {
            take_one(&mut log.played_by_tag, tag);
        }
        for tag in is {
            *log.played_by_tag.entry(tag).or_insert(0) += 1;
        }
        if let (Some(set), Some(by_set)) = (was_set, log.played_by_set.as_mut()) {
            take_one(by_set, &set);
        }
        if log.played_by_set.as_ref().is_some_and(IndexMap::is_empty) {
            log.played_by_set = None;
        }
        if let Some(set) = is_set {
            *log.played_by_set
                .get_or_insert_with(IndexMap::new)
                .entry(set)
                .or_insert(0) += 1;
        }
    }
    if played_now
        && let Some(types) = side.turn_log.played_by_type.as_mut()
        && types.get(&was_type).is_some_and(|count| *count > 0)
    {
        take_one(types, &was_type);
        *types.entry(is_type).or_insert(0) += 1;
    }
}

/// viewFor without its event tail (B10, R8517001) and the match-made definitions only that tail names (R243).
fn view_without_events(state: &GameState, seat: PlayerId) -> Value {
    fn named(value: &Value, out: &mut IndexSet<String>) {
        match value {
            Value::String(text) => {
                out.insert(text.clone());
            }
            Value::Array(items) => items.iter().for_each(|item| named(item, out)),
            Value::Object(fields) => fields.values().for_each(|item| named(item, out)),
            _ => {}
        }
    }
    let mut view = js(view_for(state, seat));
    if let Some(map) = view.as_object_mut() {
        map.remove("events");
        map.remove("causes");
        let defs = map.remove("defs");
        let mut ids: IndexSet<String> = IndexSet::new();
        named(&Value::Object(map.clone()), &mut ids);
        if let Some(Value::Object(mut defs)) = defs {
            defs.retain(|id, _| ids.contains(id));
            if !defs.is_empty() {
                map.insert("defs".to_string(), Value::Object(defs));
            }
        }
    }
    view
}

fn real_states() -> &'static [GameState] {
    static REAL_STATES: OnceLock<Vec<GameState>> = OnceLock::new();
    REAL_STATES.get_or_init(|| {
        jackioh_cards::register_all();
        let mut states = random_policy_states("observe-real-1", 7, 600);
        states.extend(random_policy_states("observe-real-2", 9, 600));
        states.extend(random_policy_states("observe-real-3", 5, 400));
        states
    })
}

fn real_game(seed: &str) -> GameState {
    jackioh_cards::register_all();
    let created = create_game(&CreateGameArgs {
        seed: seed.to_string(),
        decks: random_decks(seed),
        ..Default::default()
    });
    begin_game(&created).state
}

fn sorted(mut items: Vec<String>) -> Vec<String> {
    items.sort();
    items
}

mod redact_b9 {
    use super::*;

    #[test]
    fn r185_b9_two_states_differing_only_in_p2s_hidden_hand_face_down_trap_library_p1s_library_order_and_the_seed_redact_to_one_hash()
     {
        let (a, b) = pair();
        assert_ne!(hash_state(&a), hash_state(&b));
        assert_eq!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }

    #[test]
    fn r185_b9_redact_does_not_mutate_its_input() {
        let (a, _) = pair();
        let before = serde_json::to_string(&a).expect("serializable");
        let _ = redact(&a, AI);
        assert_eq!(serde_json::to_string(&a).expect("serializable"), before);
    }

    /// R1956001: the opponent's Created cards' generators are no seat's to read.
    #[test]
    fn r1956001_redact_keeps_the_seats_own_generators_and_drops_the_opponents() {
        let (a, _) = pair();
        let hidden = a.players[PlayerId::P2].hand[0].id.clone();
        let own = a.players[AI].hand[0].id.clone();
        let mut own_only = a.clone();
        own_only.generators.insert(own.clone(), "core-019".to_string());
        let mut dressed = own_only.clone();
        dressed.generators.insert(hidden, "core-011".to_string());
        let public = redact(&dressed, AI);
        assert_eq!(public.generators.keys().collect::<Vec<_>>(), vec![&own]);
        assert_eq!(
            serde_json::to_value(&public).expect("serializable"),
            serde_json::to_value(redact(&own_only, AI)).expect("serializable")
        );
    }

    /// R4672001, R8748000: redact keeps the makers the seat is told, naming no other reader, and drops the rest
    #[test]
    fn r8748000_r4672001_redact_keeps_only_the_makers_the_seat_is_told() {
        let (a, _) = pair();
        let foe = AI.opponent();
        let own: Vec<String> = a.players[AI].hand.iter().map(|card| card.id.clone()).collect();
        let hidden = a.players[foe].hand[0].id.clone();
        let made_by = |readers: Vec<PlayerId>| MakerRecord {
            card: "core-019".to_string(),
            radiant: false,
            readers,
        };
        let mut made = a.clone();
        made.makers.insert(own[0].clone(), made_by(vec![foe]));
        made.makers.insert(hidden, made_by(vec![AI, foe]));
        made.makers.insert("ceased".to_string(), made_by(vec![AI]));
        assert_eq!(
            serde_json::to_value(redact(&made, AI)).expect("serializable"),
            serde_json::to_value(redact(&a, AI)).expect("serializable")
        );
        made.makers.insert(own[1].clone(), made_by(vec![AI, foe]));
        let kept = redact(&made, AI).makers;
        assert_eq!(kept.len(), 1);
        assert_eq!(kept.get(&own[1]), Some(&made_by(vec![AI])));
    }

    /// R7053001: held wins' cards are the game record's alone: redact drops every one
    #[test]
    fn r7053001_redact_drops_the_win_record() {
        let (a, _) = pair();
        let mut held = a.clone();
        held.win_cards
            .insert("wonByEffect:p2".to_string(), "meditative-008".to_string());
        held.win_cards
            .insert("m7".to_string(), "meditative-020".to_string());
        let public = redact(&held, AI);
        assert!(public.win_cards.is_empty());
        assert_eq!(
            serde_json::to_value(&public).expect("serializable"),
            serde_json::to_value(redact(&a, AI)).expect("serializable")
        );
    }

    #[test]
    fn r185_b9_the_hidden_set_is_the_opponents_hand_and_library_plus_the_backrow_the_seat_cannot_read() {
        let (a, _) = pair();
        let p2 = &a.players[PlayerId::P2];
        let expected: IndexSet<String> = ids_of(&p2.hand)
            .into_iter()
            .chain(ids_of(&p2.library))
            .chain(p2.backrow.iter().flatten().map(|card| card.id.clone()))
            .collect();
        let got: Vec<String> = hidden_instance_ids(&a, AI).into_iter().collect();
        assert_eq!(sorted(got), sorted(expected.into_iter().collect()));
    }

    #[test]
    fn r185_b9_hidden_cards_become_placeholders_every_public_field_the_seats_hand_and_the_seed_free_history_stay()
     {
        let (a, _) = pair();
        let public = redact(&a, AI);
        let hidden = hidden_instance_ids(&a, AI);

        assert_eq!(public.seed, "redacted");
        assert_eq!(public.rng_cursor, 0);
        assert!(public.applied.is_empty());
        for id in &hidden {
            let card = card_by_id(&public, id);
            assert!(card.is_some(), "{id}");
            assert_eq!(
                card.as_ref().map(|card| card.def_id.clone()),
                Some(HIDDEN_DEF_ID.to_string()),
                "{id}"
            );
            assert_eq!(card.as_ref().map(|card| card.radiant), Some(false), "{id}");
        }
        let hand_ids: Vec<i64> = public.players[PlayerId::P2]
            .hand
            .iter()
            .map(|card| card.id[1..].parse::<i64>().unwrap_or(i64::MAX))
            .collect();
        let mut ascending = hand_ids.clone();
        ascending.sort();
        assert_eq!(hand_ids, ascending);
        let def_ids = |cards: &[CardInstance]| -> Vec<String> {
            cards.iter().map(|card| card.def_id.clone()).collect()
        };
        assert_eq!(
            def_ids(&public.players[PlayerId::P1].hand),
            vec!["core-008", "core-035"]
        );
        let unit_defs = |player: PlayerId| -> Vec<String> {
            public.players[player]
                .units
                .iter()
                .flatten()
                .flatten()
                .map(|card| card.def_id.clone())
                .collect()
        };
        assert_eq!(unit_defs(PlayerId::P2), vec!["core-019"]);
        assert_eq!(unit_defs(PlayerId::P1), vec!["core-011"]);
        assert_eq!(public.players[PlayerId::P2].hero.health, 20);
        assert_eq!(public.players[PlayerId::P2].hand.len(), 2);
        assert_eq!(public.players[PlayerId::P2].library.len(), 3);
        assert_eq!(
            sorted(def_ids(&public.players[PlayerId::P1].library)),
            vec!["core-020", "core-025", "core-053"]
        );
    }

    #[test]
    fn r185_b9_with_nothing_in_the_opponents_hand_library_or_face_down_backrow_nothing_is_hidden() {
        let state = build(
            "observe-nothing-hidden",
            json!({ "field": ["core-019"], "graveyard": ["core-044"] }),
            json!({ "hand": ["core-008"] }),
        );
        assert_eq!(hidden_instance_ids(&state, AI).len(), 0);
        let public = redact(&state, AI);
        for card in every_card(&state) {
            let seen = card_by_id(&public, &card.id).expect("every card stays");
            assert_eq!(readable(seen), readable(card));
        }
    }

    #[test]
    fn r185_b9_the_seats_own_face_down_trap_is_not_hidden_from_it() {
        let state = build(
            "observe-own-trap",
            p2_a(),
            spread(
                p1_side(),
                json!({ "backrow": [{ "def": "core-041", "faceUp": false }] }),
            ),
        );
        let own = state.players[PlayerId::P1]
            .backrow
            .iter()
            .flatten()
            .next()
            .cloned();
        assert_eq!(
            own.as_ref().map(|card| card.def_id.clone()),
            Some("core-041".to_string())
        );
        let own = own.expect("p1's trap");
        assert!(!hidden_instance_ids(&state, AI).contains(&own.id));
        assert_eq!(
            card_by_id(&redact(&state, AI), &own.id).map(|card| card.def_id.clone()),
            Some("core-041".to_string())
        );
    }

    #[test]
    fn r185_b9_the_opponents_field_spell_is_public_even_when_it_is_not_flagged_face_up() {
        let state = build(
            "observe-field-spell",
            spread(
                p2_a(),
                json!({ "backrow": [{ "def": "core-006", "faceUp": false }] }),
            ),
            p1_side(),
        );
        let well = state.players[PlayerId::P2]
            .backrow
            .iter()
            .flatten()
            .next()
            .cloned()
            .expect("p2's Field Spell");
        assert_eq!(well.def_id, "core-006");
        assert!(!hidden_instance_ids(&state, AI).contains(&well.id));
        assert_eq!(
            card_by_id(&redact(&state, AI), &well.id).map(|card| card.def_id.clone()),
            Some("core-006".to_string())
        );
    }

    /// R2739000: a Choose one's options out of a public graveyard too.
    #[test]
    fn r185_r2739000_b9_the_opponents_open_prompt_reaches_the_seat_as_its_count_of_blank_options() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "observe-their-prompt",
            "active": "p2",
            "turn": 10,
            "p1": { "hand": ["core-008"] },
            "p2": { "hand": ["core-072"], "graveyard": ["core-044", "core-008"], "library": ["core-011"] },
        }));
        s.play("core-072", json!({}));
        let state = s.state().clone();
        assert_eq!(
            state.pending.as_ref().map(|pending| pending.player_id),
            Some(PlayerId::P2)
        );
        assert!(state.pending.as_ref().map_or(0, |pending| pending.options.len()) > 0);

        let public = redact(&state, AI);
        assert_eq!(
            public.pending.as_ref().map(|pending| pending.player_id),
            Some(PlayerId::P2)
        );
        let shown = jackioh_engine::view_for::other_seats_option_count(&state, AI);
        assert_eq!(shown, Some(2));
        let kept = public
            .pending
            .as_ref()
            .map_or_else(Vec::new, |pending| pending.options.clone());
        assert_eq!(i32::try_from(kept.len()).ok(), shown);
        let blank = json!({ "key": "", "label": "", "selection": { "pick": "mode", "option": "" } });
        assert!(kept.iter().all(|option| js(option) == blank), "{}", js(&kept));
        assert_eq!(
            js(redact(&state, PlayerId::P2)
                .pending
                .map(|pending| pending.options)),
            js(state.pending.as_ref().map(|pending| pending.options.clone()))
        );
    }

    #[test]
    fn r266_b9_while_both_mulligans_are_open_the_opponents_sealed_answer_and_its_options_reach_the_seat_as_nothing()
     {
        let dealt = dealt_game("observe-their-mulligan");
        let everything: Vec<String> = dealt.players[PlayerId::P2]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        let kept_all = act(&dealt, PlayerId::P2, &ActionBody::Mulligan { keep: everything });
        let kept_none = act(&dealt, PlayerId::P2, &ActionBody::Mulligan { keep: Vec::new() });

        assert_eq!(
            hash_state(&redact(&kept_none, AI)),
            hash_state(&redact(&kept_all, AI))
        );
        let public = redact(&kept_all, AI);
        assert_eq!(
            public.mulligan.as_ref().and_then(|open| open.p2.keep.clone()),
            Some(Vec::<String>::new())
        );
        assert_eq!(
            public.mulligan.as_ref().map(|open| open.p2.prompt.options.len()),
            Some(0)
        );
        assert_eq!(
            js(public
                .mulligan
                .as_ref()
                .map(|open| open.p1.prompt.options.clone())),
            js(kept_all
                .mulligan
                .as_ref()
                .map(|open| open.p1.prompt.options.clone()))
        );
        assert_eq!(
            decide(
                &kept_all,
                AI,
                &mut ai_options("observe-their-mulligan", AI_BUDGET)
            )
            .map(|decision| decision.reason),
            Some(DecisionReason::Mulligan)
        );
    }

    /// R266 B9.
    #[test]
    fn r266_b9_a_sealed_answer_owed_behind_the_seats_own_paused_resolution_reaches_it_as_keeping_everything()
    {
        // A cast-on-draw Spell that asks its caster (a fixture): p1's replacement draw casts it; p2's
        // sealed answer waits in setup's owed item (R224, R265).
        jackioh_cards::register_all();
        let asking = "ai-r266-cod-asks";
        let script = Script {
            static_flags: Some(StaticFlags {
                cast_on_draw: Some(true),
                ..Default::default()
            }),
            cry: Some(hook(|_ctx| {
                vec![effects::choose_mode(json_as(json!({
                    "options": ["ok"],
                    "step": "ok",
                    "prompt": "the cast's question",
                })))]
            })),
            resume: IndexMap::from_iter([("ok", hook(|_ctx| Vec::new()))]),
            ..Script::default()
        };
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            asking.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);
        let paused = |p2_keeps_all: bool| -> GameState {
            let mut dealt = dealt_game("observe-owed-mulligan");
            dealt.transient_defs.insert(
                asking.to_string(),
                json_as(json!({
                    "id": asking,
                    "index": asking,
                    "name": asking,
                    "set": "Core",
                    "type": "Spell",
                    "tags": [],
                    "rarity": "Common",
                    "token": false,
                    "cost": 0,
                    "base": { "keywords": [], "text": asking },
                    "radiant": { "keywords": [], "text": asking },
                })),
            );
            let card = new_instance(
                &mut dealt,
                asking,
                PlayerId::P1,
                Zone::Library { player: PlayerId::P1 },
            );
            dealt.players[PlayerId::P1].library.insert(0, card);
            let keep: Vec<String> = if p2_keeps_all {
                dealt.players[PlayerId::P2]
                    .hand
                    .iter()
                    .map(|card| card.id.clone())
                    .collect()
            } else {
                Vec::new()
            };
            let sealed = act(&dealt, PlayerId::P2, &ActionBody::Mulligan { keep });
            let keep_p1: Vec<String> = sealed.players[PlayerId::P1]
                .hand
                .iter()
                .skip(1)
                .map(|card| card.id.clone())
                .collect();
            act(&sealed, PlayerId::P1, &ActionBody::Mulligan { keep: keep_p1 })
        };
        let kept_all = paused(true);
        let kept_none = paused(false);
        assert_eq!(
            kept_all.pending.as_ref().map(|pending| pending.player_id),
            Some(AI)
        );
        assert!(!kept_all.work.is_empty());

        assert_eq!(
            hash_state(&redact(&kept_none, AI)),
            hash_state(&redact(&kept_all, AI))
        );
        assert_eq!(
            decide(&kept_none, AI, &mut ai_options("observe-owed", AI_BUDGET))
                .map(|decision| decision.action),
            decide(&kept_all, AI, &mut ai_options("observe-owed", AI_BUDGET)).map(|decision| decision.action),
        );
    }

    /// R185 B9, R73.
    #[test]
    fn r185_b9_a_card_in_the_seats_own_library_that_was_minted_for_the_opponents_deck_r73_is_hidden_too() {
        let mut state = clone(&real_game("observe-r73"));
        let mut moved: Vec<CardInstance> = state.players[PlayerId::P2].library.drain(..2).collect();
        for card in &mut moved {
            card.zone = Zone::Library { player: PlayerId::P1 };
        }
        state.players[PlayerId::P1].library.extend(moved.iter().cloned());
        let moved_ids = ids_of(&moved);

        let hidden = hidden_instance_ids(&state, AI);
        for id in &moved_ids {
            assert!(hidden.contains(id), "{id}");
        }
        for card in &state.players[PlayerId::P1].library {
            if moved_ids.contains(&card.id) {
                continue;
            }
            assert!(!hidden.contains(&card.id), "{} is p1's own card", card.id);
        }
        for card in &state.players[PlayerId::P1].hand {
            assert!(!hidden.contains(&card.id));
        }

        let public = redact(&state, AI);
        for id in &moved_ids {
            assert_eq!(
                card_by_id(&public, id).map(|card| card.def_id.clone()),
                Some(HIDDEN_DEF_ID.to_string())
            );
        }
    }

    /// R5344009: a card of the opponent's deck the seat stole (R12) and then openly put in its library
    /// (R311) is read as its record shows it, so a determinized world lists it as the view does; one
    /// still the opponent's stays hidden (R73).
    #[test]
    fn r5344009_a_card_of_the_opponents_deck_the_seat_made_its_own_and_put_in_openly_reads_as_its_view_shows_it()
     {
        let base = clone(&real_game("observe-r5344009"));
        let in_seats_library = |made_its_own: bool| {
            let mut state = clone(&base);
            let mut card = state.players[PlayerId::P2].library.remove(0);
            card.zone = Zone::Library { player: AI };
            if made_its_own {
                card.owner = AI;
                card.controller = AI;
            }
            jackioh_engine::own_library::show_to_owner(&mut card);
            let id = card.id.clone();
            state.players[AI].library.push(card);
            (state, id)
        };

        let (state, id) = in_seats_library(true);
        assert!(
            !hidden_instance_ids(&state, AI).contains(&id),
            "{id} is the seat's, shown to it"
        );
        let public = redact(&state, AI);
        let def_id = card_by_id(&state, &id).map(|card| card.def_id.clone());
        assert_eq!(card_by_id(&public, &id).map(|card| card.def_id.clone()), def_id);
        let world = det(&public, AI, &mut create_rng("observe-r5344009", 0));
        assert_eq!(
            view_without_events(&world, AI)["you"]["ownLibrary"],
            view_without_events(&state, AI)["you"]["ownLibrary"]
        );

        let (theirs, id) = in_seats_library(false);
        assert!(
            hidden_instance_ids(&theirs, AI).contains(&id),
            "{id} is still the opponent's"
        );
    }

    #[test]
    fn r312_a_card_in_the_seats_own_library_it_was_never_shown_is_hidden_so_what_it_is_cannot_move_a_decision()
     {
        let mut a = clone(&real_game("observe-r312"));
        // #83's library replacements (or #87's swap away and back), cut to two cards: p1 was never shown
        // them, so its `viewFor` counts them unknown (R312), and so must the AI.
        let replaced: Vec<String> = a.players[AI]
            .library
            .iter()
            .take(2)
            .map(|card| card.id.clone())
            .collect();
        for card in a.players[AI].library.iter_mut().take(2) {
            card.known_as = None;
        }
        let mut b = clone(&a);
        let legendary = "core-052";
        for card in b.players[AI].library.iter_mut().take(2) {
            card.def_id = legendary.to_string();
            card.radiant = true;
        }

        let hidden = hidden_instance_ids(&a, AI);
        for id in &replaced {
            assert!(hidden.contains(id), "{id}");
        }
        for card in a.players[AI].library.iter().skip(2) {
            assert!(!hidden.contains(&card.id), "{} is known", card.id);
        }
        assert_eq!(
            view_for(&a, AI).you.own_library.map(|library| library.unknown),
            Some(2)
        );
        assert_eq!(hash_state(&redact(&b, AI)), hash_state(&redact(&a, AI)));
        for id in &replaced {
            assert_eq!(
                card_by_id(&redact(&b, AI), id).map(|card| card.def_id.clone()),
                Some(HIDDEN_DEF_ID.to_string())
            );
        }
    }

    #[test]
    fn r185_b9_a_different_public_unit_on_the_opponents_field_changes_the_redacted_hash() {
        let a = build("observe-a", p2_a(), p1_side());
        let c = build(
            "observe-a",
            spread(p2_a(), json!({ "field": ["core-025"] })),
            p1_side(),
        );
        assert_ne!(hash_state(&redact(&c, AI)), hash_state(&redact(&a, AI)));
    }

    #[test]
    fn r185_b9_a_face_up_backrow_card_is_readable_so_its_identity_changes_the_redacted_hash() {
        let a = build(
            "observe-faceup",
            spread(
                p2_a(),
                json!({ "backrow": [{ "def": "core-041", "faceUp": true }] }),
            ),
            p1_side(),
        );
        let b = build(
            "observe-faceup",
            spread(
                p2_a(),
                json!({ "backrow": [{ "def": "core-060", "faceUp": true }] }),
            ),
            p1_side(),
        );
        assert_ne!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }

    #[test]
    fn r185_b9_the_seats_own_hand_is_known_so_a_different_own_hand_changes_the_redacted_hash() {
        let a = build("observe-a", p2_a(), p1_side());
        let b = build(
            "observe-a",
            p2_a(),
            spread(p1_side(), json!({ "hand": ["core-008", "core-044"] })),
        );
        assert_ne!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }

    #[test]
    fn r185_b9_the_seat_knows_its_own_librarys_contents_so_different_contents_change_the_redacted_hash() {
        let a = build("observe-a", p2_a(), p1_side());
        let b = build(
            "observe-a",
            p2_a(),
            spread(
                p1_side(),
                json!({ "library": ["core-020", "core-053", "core-019"] }),
            ),
        );
        assert_ne!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }

    #[test]
    fn r185_b9_the_opponents_hand_size_is_public_so_one_more_hidden_card_changes_the_redacted_hash() {
        let a = build("observe-a", p2_a(), p1_side());
        let b = build(
            "observe-a",
            spread(p2_a(), json!({ "hand": ["core-002", "core-011", "core-005"] })),
            p1_side(),
        );
        assert_ne!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }

    #[test]
    fn r185_b9_from_the_other_seat_the_same_two_states_are_not_alike_p2_reads_its_own_hand() {
        let (a, b) = pair();
        assert_ne!(
            hash_state(&redact(&a, PlayerId::P2)),
            hash_state(&redact(&b, PlayerId::P2))
        );
    }

    /// R7599000: a hand with one card seen, whatever a random game happens to show.
    #[test]
    fn r185_b9_a_seen_hand_card_keeps_its_place_while_the_unseen_ones_mutate() {
        let hand = json!(["core-002", "core-011", "core-005", "core-008", "core-020"]);
        let mut base = build("observe-seen", spread(p2_a(), json!({ "hand": hand })), p1_side());
        let opp = AI.opponent();
        let seen = base.players[opp].hand[2].id.clone();
        base.players[opp].revealed_hand_cards = Some(vec![seen.clone()]);
        let was = redact(&base, AI);
        let mut moved = 0;
        for mutation in 0..12 {
            let mutated = mutate_hidden(&base, AI, mutation);
            assert_eq!(mutated.players[opp].hand[2], base.players[opp].hand[2]);
            moved += usize::from(ids_of(&mutated.players[opp].hand) != ids_of(&base.players[opp].hand));
            let now = redact(&mutated, AI);
            assert_eq!(
                hash_state(&now),
                hash_state(&was),
                "mutation {mutation}: the redactions differ at {:?}",
                differences(&js(&was), &js(&now))
            );
        }
        assert!(moved > 0, "the unseen cards trade places");
    }

    #[test]
    fn r185_b9_property_any_mutation_of_what_the_seat_cannot_know_leaves_the_redacted_hash_unchanged() {
        let (fixed, _) = pair();
        let mut bases: Vec<(&GameState, Vec<PlayerId>)> = vec![(&fixed, vec![AI])];
        bases.extend(real_states().iter().map(|state| (state, PLAYER_IDS.to_vec())));
        let mut runs = create_rng("observe-property:185", 0);
        for _ in 0..150 {
            let base_at = runs.int(bases.len() as i32) as usize;
            let seat_at = runs.int(2) as usize;
            let mutation = i64::from(runs.int(i32::MAX)) - i64::from(runs.int(i32::MAX));
            let (base, seats) = &bases[base_at];
            let seat = seats[seat_at % seats.len()];
            let mutated = mutate_hidden(base, seat, mutation);
            assert_ne!(hash_state(&mutated), hash_state(base));
            let (was, now) = (redact(base, seat), redact(&mutated, seat));
            assert_eq!(
                hash_state(&now),
                hash_state(&was),
                "base {base_at}, seat {seat:?}, mutation {mutation}: the redactions differ at {:?}",
                differences(&js(&was), &js(&now))
            );
        }
    }
}

/// The first few JSON paths at which `a` and `b` differ, each with both values, so a failing property names
/// what leaked.
fn differences(a: &Value, b: &Value) -> Vec<String> {
    const SHOWN: usize = 8;
    fn walk(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
        if out.len() >= SHOWN || a == b {
            return;
        }
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for key in x.keys().chain(y.keys().filter(|key| !x.contains_key(*key))) {
                    let null = Value::Null;
                    walk(
                        x.get(key).unwrap_or(&null),
                        y.get(key).unwrap_or(&null),
                        &format!("{path}.{key}"),
                        out,
                    );
                }
            }
            (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
                for (at, (p, q)) in x.iter().zip(y).enumerate() {
                    walk(p, q, &format!("{path}[{at}]"), out);
                }
            }
            _ => out.push(format!("{path}: {a} vs {b}")),
        }
    }
    let mut out = Vec::new();
    walk(a, b, "$", &mut out);
    out
}

mod determinize_loses_nothing_the_seat_can_see_b10 {
    use super::*;

    #[test]
    fn r185_b10_view_for_of_a_determinized_redaction_equals_the_true_view_events_aside_from_both_seats() {
        let states = real_states();
        assert!(states.iter().filter(|state| state.result.is_none()).count() > 20);
        for (at, state) in states.iter().enumerate() {
            // R434: a finished game's view shows the opponent's hand in full, which a redaction cannot
            // keep; no seat acts in one, so it is never determinized.
            if state.result.is_some() {
                continue;
            }
            for seat in PLAYER_IDS {
                let world = det(
                    &redact(state, seat),
                    seat,
                    &mut create_rng(&format!("observe-b10:{at}:{seat}"), 0),
                );
                assert_eq!(
                    view_without_events(&world, seat),
                    view_without_events(state, seat),
                    "state {at}, seat {seat}"
                );
            }
        }
    }

    #[test]
    fn r185_b10_the_fixed_scenarios_view_survives_redaction_and_determinization() {
        let (a, _) = pair();
        let world = det(&redact(&a, AI), AI, &mut create_rng("observe-b10-fixed", 0));
        assert_eq!(view_without_events(&world, AI), view_without_events(&a, AI));
    }
}

mod decide_cannot_see_hidden_cards_b11 {
    use super::*;

    #[test]
    fn r185_b11_decide_gives_deep_equal_decisions_for_the_fixed_pair_under_the_same_ai_rng() {
        let (a, b) = pair();
        for k in ["observe-k1", "observe-k2", "observe-k3"] {
            let from_a = decide(&a, AI, &mut ai_options(k, AI_BUDGET));
            let from_b = decide(&b, AI, &mut ai_options(k, AI_BUDGET));
            assert!(from_a.is_some(), "{k}");
            assert_eq!(from_b, from_a, "{k}");
            let action = from_a.map(|decision| decision.action).expect("a decision");
            assert!(is_legal(&a, AI, &action), "{k}");
        }
    }

    #[test]
    fn r185_b11_decide_gives_deep_equal_decisions_for_random_mutations_of_real_states() {
        let candidates: Vec<&GameState> = real_states()
            .iter()
            .filter(|state| state.result.is_none() && seat_to_act(state) == Some(state.active))
            .take(4)
            .collect();
        assert!(!candidates.is_empty());
        for (at, state) in candidates.iter().enumerate() {
            let seat = seat_to_act(state).expect("a seat to act");
            let mutated = mutate_hidden(state, seat, at as i64 + 1);
            let rng_seed = format!("observe-b11-real-{at}");
            let original = decide(state, seat, &mut ai_options(&rng_seed, AI_BUDGET));
            assert_eq!(
                decide(&mutated, seat, &mut ai_options(&rng_seed, AI_BUDGET)),
                original,
                "state {at}"
            );
        }
    }
}

mod lethal_hint_r2102000 {
    use super::*;

    /// R2102000: the answer is the seat to move's.
    #[test]
    fn r2102000_the_lethal_hint_gives_one_answer_for_random_mutations_of_real_states() {
        let candidates: Vec<&GameState> = real_states()
            .iter()
            .filter(|state| state.result.is_none() && state.pending.is_none() && state.phase == Phase::Main)
            .take(8)
            .collect();
        assert!(!candidates.is_empty());
        for (at, state) in candidates.iter().enumerate() {
            let seat = state.active;
            let mutated = mutate_hidden(state, seat, at as i64 + 1);
            assert_ne!(hash_state(&mutated), hash_state(state), "state {at}");
            assert_eq!(
                lethal_hint(&mutated, seat, None),
                lethal_hint(state, seat, None),
                "state {at}"
            );
        }
    }
}

mod determinize_b12 {
    use super::*;

    /// R2691000: a card of `seat`'s own library reads as its owner was shown it, unless its prompt offers it.
    fn shown_to(state: &GameState, card: &CardInstance, seat: PlayerId) -> CardInstance {
        let mut shown = card.clone();
        let offered = state.pending.as_ref().is_some_and(|pending| {
            pending.player_id == seat
                && pending.options.iter().any(
                    |option| matches!(&option.selection, Selection::Instance { instance_id } if *instance_id == card.id),
                )
        });
        if card.zone == (Zone::Library { player: seat })
            && !offered
            && let Some(known) = &card.known_as
        {
            shown.def_id = known.def_id.clone();
            shown.radiant = known.radiant;
            shown.damage = 0;
            shown.buffs = AttackHealth { attack: 0, health: 0 };
        }
        shown
    }

    #[test]
    fn b12_every_card_the_seat_can_read_keeps_its_id_def_zone_radiant_flag_damage_and_buffs() {
        let (a, _) = pair();
        let hidden = hidden_instance_ids(&a, AI);
        let world = det(&redact(&a, AI), AI, &mut create_rng("observe-b12-readable", 0));
        for card in every_card(&a) {
            if hidden.contains(&card.id) {
                continue;
            }
            let after = card_by_id(&world, &card.id);
            assert!(after.is_some(), "{}", card.id);
            let after = after.expect("the card");
            assert_eq!(readable(after), readable(card), "{}", card.id);
        }
    }

    #[test]
    fn b12_readable_cards_survive_determinization_in_real_mid_game_states_from_both_seats() {
        for (at, state) in real_states().iter().take(12).enumerate() {
            for seat in PLAYER_IDS {
                let hidden = hidden_instance_ids(state, seat);
                let world = det(
                    &redact(state, seat),
                    seat,
                    &mut create_rng(&format!("observe-b12-real:{at}:{seat}"), 0),
                );
                for card in every_card(state) {
                    if hidden.contains(&card.id) {
                        continue;
                    }
                    let after = card_by_id(&world, &card.id);
                    assert!(after.is_some(), "{at} {seat} {}", card.id);
                    let after = after.expect("the card");
                    assert_eq!(
                        readable(after),
                        readable(&shown_to(state, card, seat)),
                        "{at} {seat} {}",
                        card.id
                    );
                }
            }
        }
    }

    /// R380 B12.
    #[test]
    fn r380_b12_every_hidden_card_gets_a_real_non_token_def_of_any_set_opponent_samples_are_distinct_and_unseen_face_down_ones_are_traps()
     {
        let (a, _) = pair();
        let hidden = hidden_instance_ids(&a, AI);
        let pool: IndexSet<String> = ai_pool().into_iter().collect();
        let traps: IndexSet<String> = face_down_pool().into_iter().collect();
        let opponent_public: IndexSet<String> = every_card(&a)
            .iter()
            .filter(|card| card.owner == PlayerId::P2 && !hidden.contains(&card.id))
            .map(|card| card.def_id.clone())
            .collect();
        let face_down_ids: IndexSet<String> = a.players[PlayerId::P2]
            .backrow
            .iter()
            .flatten()
            .map(|card| card.id.clone())
            .collect();

        for k in 0..40 {
            let world = det(
                &redact(&a, AI),
                AI,
                &mut create_rng(&format!("observe-b12-samples:{k}"), 0),
            );
            let mut samples: Vec<String> = Vec::new();
            for id in &hidden {
                let card = card_by_id(&world, id);
                assert!(card.is_some(), "{id}");
                let def_id = card.map(|card| card.def_id.clone()).unwrap_or_default();
                assert_ne!(def_id, HIDDEN_DEF_ID);
                assert!(pool.contains(&def_id), "{id} sampled {def_id}");
                if face_down_ids.contains(id) {
                    assert!(traps.contains(&def_id), "{id} sampled {def_id}");
                }
                samples.push(def_id);
            }
            let distinct: IndexSet<&String> = samples.iter().collect();
            assert_eq!(distinct.len(), samples.len(), "seed {k}: {}", samples.join(","));
            for def_id in &samples {
                assert!(!opponent_public.contains(def_id), "seed {k}: {def_id}");
            }
        }
    }

    /// R762 B12.
    #[test]
    fn r762_b12_each_face_down_card_takes_an_unseen_trap_of_the_cost_it_shows_with_none_of_that_cost_left_the_sampler_falls_back_to_the_trap_pool()
     {
        jackioh_cards::register_all();
        let face_down = ["core-018", "core-041", "core-060", "core-071", "core-085"];
        // Every card a hidden backrow card may be (a trap of any set, or one that prints Cloaked, R783009:
        // Cloaked Toe Cracker) is shown but four traps, leaving four unseen for five lanes.
        let unshown = ["core-018", "core-060", "core-071", "core-085"];
        let mut candidates = trap_pool();
        candidates.extend(jackioh_engine::alt_play::printed_cloaked_def_ids());
        let shown: Vec<String> = candidates
            .iter()
            .filter(|id| !unshown.contains(&id.as_str()))
            .cloned()
            .collect();
        let backrow: Vec<Value> = face_down
            .iter()
            .map(|def| json!({ "def": def, "faceUp": false }))
            .collect();
        let state = build(
            "observe-trap-exhaust",
            json!({ "backrow": backrow, "graveyard": shown }),
            p1_side(),
        );
        let lanes: Vec<Option<String>> = state.players[PlayerId::P2]
            .backrow
            .iter()
            .map(|card| card.as_ref().map(|card| card.id.clone()))
            .collect();
        assert!(lanes.iter().all(Option::is_some));
        let traps: IndexSet<String> = candidates.into_iter().collect();
        let costs: Vec<i32> = state.players[PlayerId::P2]
            .backrow
            .iter()
            .map(|card| {
                effective_cost(
                    &state,
                    card.as_ref().expect("a face-down card"),
                    Default::default(),
                )
            })
            .collect();
        assert_eq!(costs, vec![1, 1, 1, 1, 3]);

        for k in 0..20 {
            let world = det(
                &redact(&state, AI),
                AI,
                &mut create_rng(&format!("observe-trap-exhaust:{k}"), 0),
            );
            let samples: Vec<String> = lanes
                .iter()
                .map(|id| {
                    card_by_id(&world, id.as_deref().unwrap_or_default())
                        .map(|card| card.def_id.clone())
                        .unwrap_or_default()
                })
                .collect();
            for def_id in &samples {
                assert!(traps.contains(def_id), "seed {k}: {def_id}");
            }
            assert_eq!(
                sorted(samples[..3].to_vec()),
                vec!["core-018", "core-060", "core-071"],
                "seed {k}"
            );
            assert_eq!(samples[3], "core-085", "seed {k}");
        }
    }

    #[test]
    fn b12_with_more_hidden_cards_than_the_pool_every_card_is_used_before_any_repeat_and_nothing_throws() {
        jackioh_cards::register_all();
        let pool = ai_pool();
        let mut library = pool.clone();
        library.extend(["core-008", "core-011", "core-019"].map(String::from));
        let state = build("observe-pool-exhaust", json!({ "library": library }), json!({}));
        let excluded: IndexSet<String> = query(&Default::default())
            .iter()
            .filter(|def| AI_DETERMINIZE.exclude_def_ids.contains(&def.id.as_str()))
            .map(|def| def.id.clone())
            .collect();
        let world = det(
            &redact(&state, AI),
            AI,
            &mut create_rng("observe-pool-exhaust", 0),
        );
        let samples: Vec<String> = world.players[PlayerId::P2]
            .library
            .iter()
            .map(|card| card.def_id.clone())
            .collect();
        assert_eq!(samples.len(), pool.len() + 3);
        let pool_set: IndexSet<String> = pool.iter().cloned().collect();
        for def_id in &samples {
            assert!(pool_set.contains(def_id), "{def_id}");
        }
        let used: IndexSet<&String> = samples.iter().collect();
        for id in &pool {
            if excluded.contains(id) {
                continue;
            }
            assert!(used.contains(id), "{id} was never sampled");
        }
    }

    #[test]
    fn b12_a_state_with_nothing_hidden_comes_through_determinization_card_for_card() {
        let state = build(
            "observe-public-det",
            json!({ "field": ["core-019", "core-011"], "graveyard": ["core-044"] }),
            p1_side(),
        );
        assert_eq!(hidden_instance_ids(&state, AI).len(), 0);
        let world = det(&redact(&state, AI), AI, &mut create_rng("observe-public-det", 0));
        assert_eq!(every_card(&world).len(), every_card(&state).len());
        for card in every_card(&state) {
            let after = card_by_id(&world, &card.id).expect("every card stays");
            assert_eq!(readable(after), readable(card), "{}", card.id);
        }
    }

    #[test]
    fn b12_the_seats_own_library_keeps_its_contents_only_its_order_may_change() {
        let (a, _) = pair();
        let world = det(&redact(&a, AI), AI, &mut create_rng("observe-b12-own", 0));
        assert_eq!(
            sorted(ids_of(&world.players[PlayerId::P1].library)),
            sorted(ids_of(&a.players[PlayerId::P1].library))
        );
        let def_ids = |cards: &[CardInstance]| -> Vec<String> {
            cards.iter().map(|card| card.def_id.clone()).collect()
        };
        assert_eq!(
            sorted(def_ids(&world.players[PlayerId::P1].library)),
            sorted(def_ids(&a.players[PlayerId::P1].library))
        );
    }

    #[test]
    fn b12_the_determinized_seed_is_the_ais_own_never_the_matchs() {
        let (a, _) = pair();
        for k in 0..10 {
            let world = det(
                &redact(&a, AI),
                AI,
                &mut create_rng(&format!("observe-b12-seed:{k}"), 0),
            );
            assert_ne!(world.seed, a.seed);
            assert!(world.seed.starts_with("ai:"), "{}", world.seed);
            assert_eq!(world.rng_cursor, 0);
        }
    }

    #[test]
    fn b12_determinize_is_pure_given_its_rng_and_different_rngs_give_different_worlds() {
        let (a, _) = pair();
        let public = redact(&a, AI);
        let before = serde_json::to_string(&public).expect("serializable");
        let one = det(&public, AI, &mut create_rng("observe-b12-pure", 0));
        let two = det(&public, AI, &mut create_rng("observe-b12-pure", 0));
        assert_eq!(two, one);
        assert_eq!(serde_json::to_string(&public).expect("serializable"), before);

        let mut hands: IndexSet<String> = IndexSet::new();
        for k in 0..10 {
            let world = det(&public, AI, &mut create_rng(&format!("observe-b12-vary:{k}"), 0));
            let hand: Vec<&str> = world.players[PlayerId::P2]
                .hand
                .iter()
                .map(|card| card.def_id.as_str())
                .collect();
            hands.insert(hand.join(","));
        }
        assert!(hands.len() > 1);
    }

    /// B12, R43: #98's memory.
    #[test]
    fn b12_a_hidden_hand_or_library_slot_never_samples_an_excluded_card_98s_memory_r43() {
        let state = dealt_game("observe-b12-exclude");
        let excluded: IndexSet<String> = query(&Default::default())
            .iter()
            .filter(|def| AI_DETERMINIZE.exclude_def_ids.contains(&def.id.as_str()))
            .map(|def| def.id.clone())
            .collect();
        assert!(!excluded.is_empty());
        let p2 = &state.players[PlayerId::P2];
        let slots: Vec<String> = ids_of(&p2.hand).into_iter().chain(ids_of(&p2.library)).collect();
        assert!(slots.len() > 10);
        for k in 0..100 {
            let world = det(
                &redact(&state, AI),
                AI,
                &mut create_rng(&format!("observe-b12-exclude:{k}"), 0),
            );
            for id in &slots {
                let def_id = card_by_id(&world, id)
                    .map(|card| card.def_id.clone())
                    .unwrap_or_default();
                assert!(!excluded.contains(&def_id), "seed {k}: {id} sampled {def_id}");
            }
        }
    }
}

mod r923_placeholder_carries_no_granted_tag {
    use super::*;

    /// MD-B15, R923: rules read a granted tag, so a placeholder has none
    #[test]
    fn r923_a_placeholder_carries_no_granted_tag() {
        let (mut a, _) = pair();
        let hidden: Vec<String> = hidden_instance_ids(&a, AI).into_iter().collect();
        assert!(!hidden.is_empty());
        for id in &hidden {
            find_instance_mut(&mut a, id)
                .expect("the hidden card")
                .granted_tags = Some(vec![Tag::Cn]);
        }
        let public = redact(&a, AI);
        for id in &hidden {
            let placeholder = card_by_id(&public, id).expect("the placeholder");
            assert_eq!(placeholder.granted_tags, None, "{id}");
        }
    }
}

mod r1176000_placeholder_is_not_in_chinese {
    use super::*;

    /// R1176000: whether a hidden card is in Chinese goes with its face (R1301), so a placeholder is not:
    /// translating cards a seat cannot read changes nothing it may know.
    #[test]
    fn r1176000_a_placeholder_is_not_in_chinese() {
        let (mut a, _) = pair();
        let hidden: Vec<String> = hidden_instance_ids(&a, AI).into_iter().collect();
        assert!(!hidden.is_empty());
        for id in &hidden {
            find_instance_mut(&mut a, id).expect("the hidden card").chinese = Some(true);
        }
        let public = redact(&a, AI);
        for id in &hidden {
            let placeholder = card_by_id(&public, id).expect("the placeholder");
            assert_eq!(placeholder.chinese, None, "{id}");
        }
        let (b, _) = pair();
        assert_eq!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }
}

mod r1181003_placeholder_names_no_embiggened_price {
    use super::*;

    /// R1181003: the price of an embiggen card's Embiggened version alone (Meditative+ #23 Enormous
    /// Elderberry's (0)) is the card's.
    #[test]
    fn r1181003_a_placeholder_names_no_embiggened_price() {
        let (mut a, _) = pair();
        let hidden: Vec<String> = hidden_instance_ids(&a, AI).into_iter().collect();
        assert!(!hidden.is_empty());
        for id in &hidden {
            find_instance_mut(&mut a, id)
                .expect("the hidden card")
                .embiggen_cost_override = Some(0);
        }
        let public = redact(&a, AI);
        for id in &hidden {
            let placeholder = card_by_id(&public, id).expect("the placeholder");
            assert_eq!(placeholder.embiggen_cost_override, None, "{id}");
        }
        let (b, _) = pair();
        assert_eq!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }
}

mod r4350000_placeholder_names_no_embiggen_premium {
    use super::*;

    /// R4350000, R185: an embiggen card's no-premium mark (Elderberry's "no extra mana") is the card's.
    #[test]
    fn r4350000_a_placeholder_carries_no_embiggen_premium_mark() {
        let (mut a, _) = pair();
        let hidden: Vec<String> = hidden_instance_ids(&a, AI).into_iter().collect();
        assert!(!hidden.is_empty());
        for id in &hidden {
            find_instance_mut(&mut a, id)
                .expect("the hidden card")
                .no_embiggen_premium = Some(true);
        }
        let public = redact(&a, AI);
        for id in &hidden {
            let placeholder = card_by_id(&public, id).expect("the placeholder");
            assert_eq!(placeholder.no_embiggen_premium, None, "{id}");
        }
        let (b, _) = pair();
        assert_eq!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));
    }
}

mod r2691000_own_library_as_its_owner_was_shown {
    use super::*;

    fn offered_to(state: &GameState, seat: PlayerId) -> Vec<String> {
        state
            .pending
            .as_ref()
            .filter(|pending| pending.player_id == seat)
            .map(|pending| {
                pending
                    .options
                    .iter()
                    .filter_map(|option| match &option.selection {
                        Selection::Instance { instance_id } => Some(instance_id.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// R2691000: a card changed after it went in; one shown Radiant as it went in (a Created copy shuffled
    /// in) stays so.
    #[test]
    fn r2691000_a_known_own_library_card_redacts_to_the_face_its_owner_was_shown() {
        let mut a = clone(&real_game("observe-r2691000"));
        let secret = a.players[AI].library[0].id.clone();
        let open = a.players[AI].library[1].id.clone();
        {
            let card = find_instance_mut(&mut a, &secret).expect("the secret card");
            card.radiant = false;
            card.known_as = Some(KnownAs {
                def_id: card.def_id.clone(),
                radiant: false,
            });
            card.cost_mod = -1;
        }
        {
            let card = find_instance_mut(&mut a, &open).expect("the open card");
            card.radiant = true;
            card.created = Some(true);
            card.known_as = Some(KnownAs {
                def_id: card.def_id.clone(),
                radiant: true,
            });
        }
        let mut b = clone(&a);
        find_instance_mut(&mut b, &secret)
            .expect("the secret card")
            .radiant = true;

        let hidden = hidden_instance_ids(&b, AI);
        assert!(!hidden.contains(&secret) && !hidden.contains(&open));
        assert_ne!(hash_state(&a), hash_state(&b));
        assert_eq!(hash_state(&redact(&a, AI)), hash_state(&redact(&b, AI)));

        let known = card_by_id(&a, &secret).and_then(|card| card.known_as.clone());
        let public = redact(&b, AI);
        let shown = card_by_id(&public, &secret).expect("the secret card");
        assert!(!shown.radiant);
        assert_eq!(shown.cost_mod, 0);
        assert_eq!(shown.known_as, known);
        assert_eq!(Some(shown.def_id.clone()), known.map(|known| known.def_id));
        let kept = card_by_id(&public, &open).expect("the open card");
        assert!(kept.radiant);
        assert_eq!(kept.created, Some(true));
        assert_eq!(kept.known_as.as_ref().map(|known| known.radiant), Some(true));
    }

    /// R2691000: Selective Breeding (#42)'s rolls in the AI's own library, on a fixed seed.
    #[test]
    fn r2691000_after_selective_breeding_the_ais_decision_is_the_same_whatever_its_rolls_made_radiant() {
        jackioh_cards::register_all();
        let library = vec!["core-025"; 20];
        let mut s = scenario(json!({
            "seed": "observe-r2691000-selective-breeding",
            "p1": { "hand": ["core-042", "core-005"], "library": library },
            "p2": { "hand": ["core-005"] },
        }));
        s.play("core-042", json!({}));
        let rolled = s.state().clone();
        assert!(rolled.pending.is_none());
        assert_eq!(rolled.players[AI].library.len(), 20);
        let mut none = clone(&rolled);
        let mut all = clone(&rolled);
        for card in none.players[AI].library.iter_mut() {
            card.radiant = false;
        }
        for card in all.players[AI].library.iter_mut() {
            card.radiant = true;
        }
        assert!(
            all.players[AI]
                .library
                .iter()
                .all(|card| card.known_as.as_ref().is_some_and(|known| !known.radiant))
        );
        assert_ne!(hash_state(&none), hash_state(&all));
        assert_eq!(hash_state(&redact(&none, AI)), hash_state(&redact(&all, AI)));
        let from_none = decide(
            &none,
            AI,
            &mut ai_options("observe-r2691000-selective-breeding", AI_BUDGET),
        );
        assert!(from_none.is_some());
        assert_eq!(
            decide(
                &all,
                AI,
                &mut ai_options("observe-r2691000-selective-breeding", AI_BUDGET)
            ),
            from_none
        );
    }

    /// R2691000, §10.8: #51's prompt; a card it does not offer reads as its owner was shown it.
    #[test]
    fn r2691000_a_library_card_the_seats_own_prompt_offers_keeps_the_face_the_prompt_shows() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "observe-r2691000-tutor",
            "p1": {
                "hand": ["core-051"],
                "library": ["core-025", "core-025", "core-025", "core-008", "core-005"],
            },
            "p2": { "hand": ["core-005"] },
        }));
        s.play("core-051", json!({}));
        s.answer(json!("Unit"));
        s.answer(json!("4+"));
        let mut state = s.state().clone();
        let offered = offered_to(&state, AI);
        assert_eq!(offered.len(), 3);
        let vanilla = state.players[AI]
            .library
            .iter()
            .find(|card| card.def_id == "core-008")
            .map(|card| card.id.clone())
            .expect("Mr. Vanilla");
        for id in [&offered[0], &vanilla] {
            find_instance_mut(&mut state, id).expect("a library card").radiant = true;
        }
        let public = redact(&state, AI);
        assert_eq!(
            card_by_id(&public, &offered[0]).map(|card| card.radiant),
            Some(true)
        );
        assert_eq!(
            card_by_id(&public, &vanilla).map(|card| card.radiant),
            Some(false)
        );
    }
}

/// R73, R184: `redact` sorts the hidden piles by minted number (`c9` before `c10`), a non-minted id after
/// every minted one and by its text among them, so their order tells nothing of the true one (R185).
mod r73_hidden_piles_sort_by_minted_number {
    use super::*;

    fn opponent_hand_after_redact(ids: &[&str]) -> Vec<String> {
        let mut state = clone(&build("observe-r73-order", p2_a(), p1_side()));
        let opp = AI.opponent();
        let hand = &mut state.players[opp].hand;
        hand.truncate(ids.len());
        assert_eq!(hand.len(), ids.len());
        for (card, id) in hand.iter_mut().zip(ids) {
            card.id = (*id).to_string();
        }
        ids_of(&redact(&state, AI).players[opp].hand)
    }

    #[test]
    fn r73_minted_ids_sort_by_number_not_by_text() {
        assert_eq!(opponent_hand_after_redact(&["c1000", "c900"]), ["c900", "c1000"]);
    }

    #[test]
    fn r73_two_ids_that_are_not_minted_sort_by_their_text() {
        assert_eq!(opponent_hand_after_redact(&["zeta", "alpha"]), ["alpha", "zeta"]);
    }

    /// `c5e0` reads as 5 to a float parser, but only digits make a minted number: it sorts last.
    #[test]
    fn r73_an_id_with_more_than_digits_after_its_c_sorts_after_the_minted_ones() {
        assert_eq!(opponent_hand_after_redact(&["c5e0", "c900"]), ["c900", "c5e0"]);
    }

    /// R73, R184: the seat's library card of the opponent's deck stays hidden; P2's deck is minted
    /// `c{n1+1}..c{n1+n2}`, so neither the last of P1's ids nor one past P2's is P2's.
    #[test]
    fn r73_p2s_minted_range_starts_after_p1s_last_id_and_ends_at_the_two_decks() {
        let library = json!({ "library": ["core-020", "core-053", "core-025", "core-008", "core-005"] });
        let mut state = clone(&build("observe-r73-range", p2_a(), spread(p1_side(), library)));
        let n1 = handicap_of(&state.players[PlayerId::P1]).deck_size;
        let n2 = handicap_of(&state.players[PlayerId::P2]).deck_size;
        let ids = [n1, n1 + 1, n1 + n2, n1 + n2 + 1].map(|n| format!("c{n}"));
        let library = &mut state.players[AI].library;
        assert!(library.len() >= ids.len());
        for (card, id) in library.iter_mut().zip(&ids) {
            card.id = id.clone();
            card.owner = AI.opponent();
            card.known_as = Some(KnownAs {
                def_id: card.def_id.clone(),
                radiant: card.radiant,
            });
        }
        let hidden = hidden_instance_ids(&state, AI);
        let verdicts: Vec<bool> = ids.iter().map(|id| hidden.contains(id)).collect();
        assert_eq!(verdicts, [false, true, true, false]);
    }

    /// R177, §10.8: the seat's own prompt offers a card it was never shown (R312), not one face-down to it,
    /// so the card is the seat's to read in full.
    #[test]
    fn r177_an_offered_card_that_is_not_face_down_to_the_seat_is_not_hidden() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "observe-r177-offered",
            "p1": {
                "hand": ["core-051"],
                "library": ["core-025", "core-025", "core-025", "core-008", "core-005"],
            },
            "p2": { "hand": ["core-005"] },
        }));
        s.play("core-051", json!({}));
        s.answer(json!("Unit"));
        s.answer(json!("4+"));
        let mut state = s.state().clone();
        let offered = state
            .pending
            .as_ref()
            .and_then(|pending| {
                pending.options.iter().find_map(|option| match &option.selection {
                    Selection::Instance { instance_id } => Some(instance_id.clone()),
                    _ => None,
                })
            })
            .expect("an offered library card");
        find_instance_mut(&mut state, &offered)
            .expect("the offered card")
            .known_as = None;
        assert!(!hidden_instance_ids(&state, AI).contains(&offered));
        let shown = card_by_id(&redact(&state, AI), &offered).map(|card| card.def_id.clone());
        assert_eq!(shown.as_deref(), Some("core-025"));
    }
}

mod r7599000_seen_hand_cards {
    use super::*;

    #[test]
    fn r7599000_a_card_the_seat_saw_stays_unredacted_and_keeps_its_place() {
        let mut a = build(
            "r7599000-observe",
            spread(p2_a(), json!({ "hand": ["core-002", "core-011", "core-005"] })),
            p1_side(),
        );
        let opp = PlayerId::P2;
        // Highest id first, so the sort would move it.
        a.players[opp].hand.reverse();
        assert!(a.players[opp].hand.len() >= 3, "a hand to sort around");
        let seen = a.players[opp].hand[0].clone();
        a.players[opp].revealed_hand_cards = Some(vec![seen.id.clone()]);
        assert!(!hidden_instance_ids(&a, AI).contains(&seen.id));
        let public = redact(&a, AI);
        let hand = &public.players[opp].hand;
        assert_eq!(hand[0].id, seen.id, "the seen card keeps its place");
        assert_eq!(hand[0].def_id, seen.def_id, "and its face");
        let rest: Vec<i64> = hand[1..]
            .iter()
            .map(|card| {
                assert_eq!(card.def_id, HIDDEN_DEF_ID);
                card.id[1..].parse::<i64>().unwrap_or(i64::MAX)
            })
            .collect();
        let mut ascending = rest.clone();
        ascending.sort();
        assert_eq!(rest, ascending, "the unseen cards sort into the places left");
        assert_eq!(
            hash_state(&redact(&public, AI)),
            hash_state(&public),
            "a second pass is a no-op"
        );
    }

    #[test]
    fn r7599000_the_seat_never_learns_which_of_its_cards_the_opponent_saw() {
        let (a, _) = pair();
        let mut seen = a.clone();
        seen.players[AI].revealed_hand_cards = Some(vec![a.players[AI].hand[0].id.clone()]);
        let public = redact(&seen, AI);
        assert_eq!(public.players[AI].revealed_hand_cards, None);
        assert_eq!(hash_state(&public), hash_state(&redact(&a, AI)));
    }
}
