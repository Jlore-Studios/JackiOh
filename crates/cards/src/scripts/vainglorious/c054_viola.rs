//! SPEC §8.16 VG #54 Viola (R5865100, R5865020, R5865314, R5865400, R5865403, R5865454, R5865455, R5865456,
//! R9131002; §6.3, R453, R5237001, R767000).
//! Heroic; Mighty's premium discards the deck (the hand before #9131, `script_before_9131`). Cry: one of
//! each Note (Radiant: Radiant ones, at (0); R10742004), before #10742 3 at random (`script_before_10742`); before #9686 it first made her Immune until her
//! controller's next turn, a self-only cap of 0 (`script_before_9686`). Options, kept as her text: Melodious
//! Tune's Spell Damage counts Spells resolved; Harmony and Discord cast a base Note once a turn; Power Ballad
//! spends the last 3 Notes tracked on the song their Harmony count picks.

use std::sync::Arc;

use jackioh_engine::echo::{aura_echo, pending_echo_grant, printed_echo};
use jackioh_engine::effects::{TrackPlayArgs, clear_tracked_plays, remember, track_play, tracked_plays_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-054";

const HARMONY_NOTE: &str = "vainglorious-054-1";
const DISCORD_NOTE: &str = "vainglorious-054-2";

const MELODIOUS: &str = "melodiousTune";
const HARMONY: &str = "harmony";
const DISCORD: &str = "discord";
const BALLAD: &str = "powerBallad";
/// Mighty's premium, a `MightyTerms` flag: the deck, before #9131 the hand.
const DISCARD_DECK: &str = "discardDeck";
const DISCARD_HAND: &str = "discardHand";
const OPTIONS: [&str; 4] = [MELODIOUS, HARMONY, DISCORD, BALLAD];

/// Power Ballad's Notes, and the most she tracks.
const BALLAD_NOTES: i32 = 3;
/// A Radiant Note's Echo 2: three resolutions (#54.1, #54.2), read when the Note is no longer found.
const RADIANT_NOTE_RESOLUTIONS: i32 = 3;
/// R767000: the base Cry's Notes before #10742, where its definition has no `notes`.
const NOTES_BEFORE_10742: i32 = 3;
const IMMUNE_TURNS: i32 = 1;
const TUNE_STEP: i32 = 1;
/// R5865454: the per-hit cap of an Immune Unit.
const IMMUNE_CAP: i32 = 0;
const FLEETING_TURNS: i32 = 1;
const DISSONANCE_BURN: i32 = 5;
const LULLABY_TURNS: i32 = 2;

/// Memory: the turn count her Immune lasts below, and Melodious Tune's Spell Damage.
const IMMUNE_KEY: &str = "immuneUntil";
const TUNE_KEY: &str = "tune";
/// Memory: the announced Note and the one-shot Echo grants (R30) waiting for it, spent as it resolves.
const GRANT_KEY: &str = "noteEchoGrant";

fn memory_i32(card: &CardInstance, key: &str) -> i32 {
    card.memory.get(key).and_then(Value::as_i64).unwrap_or(0) as i32
}

fn immune_now(state: &GameState, card: &CardInstance) -> bool {
    turns_started_of(state, card.controller) < memory_i32(card, IMMUNE_KEY)
}

fn guard() -> HeroGuardHook {
    Arc::new(|args: HookArgs<'_>| {
        if immune_now(args.state, args.self_) {
            vec![HeroGuard { cap: Some(IMMUNE_CAP), self_only: Some(true), ..HeroGuard::default() }]
        } else {
            vec![]
        }
    })
}

fn option_keywords() -> ConditionalKeywordsHook {
    Arc::new(|args: HookArgs<'_>| {
        let tune = memory_i32(args.self_, TUNE_KEY);
        if has_option(args.self_, MELODIOUS) && tune > 0 {
            vec![Keyword::SpellDamage { n: tune }]
        } else {
            vec![]
        }
    })
}

fn add_note(def_id: &str, radiant: bool, cost: Option<i32>) -> Effect {
    let mut args = json!({ "defId": def_id, "radiant": radiant });
    if let Some(cost) = cost {
        args["costOverride"] = json!(cost);
    }
    add_to_hand(json_as(args))
}

/// R10742004: one of each Note, Radiant ones at `setCost` on the Radiant face.
fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let cost = radiant.then(|| param_or(&*ctx, "setCost", 0));
    let mut effects: Vec<Effect> =
        [HARMONY_NOTE, DISCORD_NOTE].into_iter().map(|note| add_note(note, radiant, cost)).collect();
    effects.extend(heroic_option_effects(ctx, &OPTIONS, |_| Vec::new()));
    effects
}

/// R767000: before #10742, `notes` at random, the Radiant face four.
fn cry_before_10742(ctx: &mut EffectContext<'_>, radiant: bool, immune: bool) -> Vec<Effect> {
    let mut effects = Vec::new();
    if immune {
        let until = turns_started_of(ctx.state, ctx.controller) + IMMUNE_TURNS;
        effects.push(remember(json_as(json!({ "key": IMMUNE_KEY, "value": until }))));
    }
    if radiant {
        let cost = param_or(&*ctx, "setCost", 0);
        for (def_id, radiant_note) in
            [(HARMONY_NOTE, false), (DISCORD_NOTE, false), (HARMONY_NOTE, true), (DISCORD_NOTE, true)]
        {
            effects.push(add_note(def_id, radiant_note, Some(cost)));
        }
    } else {
        for _ in 0..param_or(&*ctx, "notes", NOTES_BEFORE_10742) {
            let note = ctx.rng.pick(&[HARMONY_NOTE, DISCORD_NOTE]).copied().unwrap_or(HARMONY_NOTE);
            effects.push(add_note(note, false, None));
        }
    }
    effects.extend(heroic_option_effects(ctx, &OPTIONS, |_| Vec::new()));
    effects
}

fn own_resolution<'e>(ctx: &EffectContext<'_>, event: &'e GameEvent) -> Option<(&'e str, bool)> {
    match event {
        GameEvent::CardResolved { player, def_id, radiant, .. } if *player == ctx.controller => {
            Some((def_id.as_str(), *radiant == Some(true)))
        }
        _ => None,
    }
}

/// The Note `event` announces for her controller, if one.
fn announced_note<'e>(ctx: &EffectContext<'_>, event: &'e GameEvent) -> Option<&'e str> {
    match event {
        GameEvent::CardAnnounced { player, instance_id, def_id, .. }
            if *player == ctx.controller && (identity_of(def_id) == HARMONY_NOTE || identity_of(def_id) == DISCORD_NOTE) =>
        {
            Some(instance_id.as_str())
        }
        _ => None,
    }
}

/// R5865455: as a Note is announced, the grants its resolution will spend, read before they are spent.
fn note_grant_watcher() -> TriggerDef {
    TriggerDef::new("viola-note-grants", &[GameEventType::CardAnnounced], |ctx, event| {
        let Some(note) = announced_note(ctx, event) else {
            return vec![];
        };
        let grant = pending_echo_grant(ctx.state, ctx.controller);
        vec![remember(json_as(json!({ "key": GRANT_KEY, "value": { "id": note, "grant": grant } })))]
    })
    .with_when(|ctx, event| announced_note(ctx, event).is_some())
}

/// R5865455: how many times the Note resolved: once and its live Echo, printed (tuned), from auras and the
/// one-shot grants it spent.
fn resolutions(ctx: &EffectContext<'_>, event: &GameEvent, radiant: bool) -> i32 {
    let GameEvent::CardResolved { instance_id, .. } = event else {
        return 1;
    };
    let granted = ctx
        .live_self()
        .and_then(|card| card.memory.get(GRANT_KEY))
        .filter(|held| held.get("id").and_then(Value::as_str) == Some(instance_id.as_str()))
        .and_then(|held| held.get("grant").and_then(Value::as_i64))
        .unwrap_or(0) as i32;
    match find_instance(ctx.state, instance_id) {
        Some(note) => {
            1 + printed_echo(note, ctx.state) + aura_echo(ctx.state, ctx.controller, note) + granted
        }
        None if radiant => RADIANT_NOTE_RESOLUTIONS + granted,
        None => 1 + granted,
    }
}

/// R5865455: each Note her controller resolves (a Radiant one's Echo 2: three), and Melodious Tune's Spells.
fn listens(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some((def_id, _)) = own_resolution(ctx, event) else {
        return false;
    };
    let note = identity_of(def_id) == HARMONY_NOTE || identity_of(def_id) == DISCORD_NOTE;
    let tune = ctx.live_self().is_some_and(|card| has_option(card, MELODIOUS))
        && played_type_of(ctx.state, event) == Some(CardType::Spell);
    note || tune
}

fn on_resolution(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let Some((def_id, radiant)) = own_resolution(ctx, event) else {
        return vec![];
    };
    let mut effects = Vec::new();
    if identity_of(def_id) == HARMONY_NOTE || identity_of(def_id) == DISCORD_NOTE {
        for _ in 0..resolutions(ctx, event, radiant).min(BALLAD_NOTES) {
            effects.push(track_play(TrackPlayArgs {
                def_id: def_id.to_string(),
                radiant,
                keep: BALLAD_NOTES,
                instance_id: None,
            }));
        }
    }
    if let Some(card) = ctx.live_self()
        && has_option(card, MELODIOUS)
        && played_type_of(ctx.state, event) == Some(CardType::Spell)
    {
        let tune = memory_i32(card, TUNE_KEY) + param_or(&*ctx, "spellDamage", TUNE_STEP);
        effects.push(remember(json_as(json!({ "key": TUNE_KEY, "value": tune }))));
    }
    effects
}

fn watcher() -> TriggerDef {
    TriggerDef::new("viola-notes", &[GameEventType::CardResolved], on_resolution).with_when(listens)
}

fn cast_note(def_id: &'static str) -> Hook {
    hook(move |_ctx| {
        vec![cast_new(CastNewArgs {
            def: CastNewDef::Def(CastDef { def_id: def_id.to_string(), radiant: Some(false) }),
            radiant: None,
            how: CastHow::default(),
        })]
    })
}

fn note_activate(id: &'static str, label: &str, option: &'static str, note: &'static str) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: Some(granted_by(option)),
        run: cast_note(note),
    }
}

/// R5865456: the song the last 3 Notes' mix plays, by its count of Harmony Notes.
fn song(ctx: &EffectContext<'_>, harmonies: usize) -> Vec<Effect> {
    let allies: Vec<String> = active_units_of(ctx.state, ctx.controller)
        .into_iter()
        .map(|card| card.id.clone())
        .collect();
    let each_ally = |make: &dyn Fn(Value) -> Effect| -> Vec<Effect> {
        allies
            .iter()
            .map(|id| make(json!({ "of": "instance", "instanceId": id })))
            .collect()
    };
    match harmonies {
        3 => each_ally(&|target| {
            grant_for_turns(GrantForTurnsArgs {
                target: json_as(target),
                keywords: vec![Keyword::Indestructible, Keyword::ImmuneToSpells],
                attack: None,
                turns: FLEETING_TURNS,
            })
        }),
        2 => each_ally(&|target| {
            buff_this_turn(json_as(json!({
                "target": target,
                "keywords": [{ "kind": "First Strike" }, { "kind": "Rush" }, { "kind": "Frenzy" }],
            })))
        }),
        1 => vec![burn_all(json_as(json!({ "amount": DISSONANCE_BURN, "side": "enemy", "heroes": true })))],
        _ => vec![dormant_all(json_as(json!({ "scope": { "side": "enemy" }, "turns": LULLABY_TURNS })))],
    }
}

fn ballad(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(card) = ctx.live_self() else {
        return vec![];
    };
    let notes = tracked_plays_of(card);
    if notes.len() < BALLAD_NOTES as usize {
        return vec![];
    }
    let harmonies = notes.iter().filter(|note| identity_of(&note.def_id) == HARMONY_NOTE).count();
    let mut effects = vec![clear_tracked_plays()];
    effects.extend(song(ctx, harmonies));
    effects
}

fn ballad_activate() -> ActivationDecl {
    ActivationDecl {
        id: BALLAD.to_string(),
        label: "Spend your last 3 Notes on the song their mix plays".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: Some(Arc::new(|args: HookArgs<'_>| {
            has_option(args.self_, BALLAD) && tracked_plays_of(args.self_).len() >= BALLAD_NOTES as usize
        })),
        run: hook(ballad),
    }
}

type Cry = fn(&mut EffectContext<'_>, bool) -> Vec<Effect>;

fn face(radiant: bool, premium: &str, immune: bool, cry: Cry) -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": { premium: true } }))),
        hero_guard: immune.then(guard),
        conditional_keywords: Some(option_keywords()),
        triggers: vec![note_grant_watcher(), watcher()],
        activations: vec![
            note_activate(HARMONY, "Cast a Harmony Note", HARMONY, HARMONY_NOTE),
            note_activate(DISCORD, "Cast a Discord Note", DISCORD, DISCORD_NOTE),
            ballad_activate(),
        ],
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, DISCARD_DECK, false, cry),
        radiant: face(true, DISCARD_DECK, false, cry),
    }
}

/// R767000: 3 Notes at random, or four on the Radiant face.
pub fn script_before_10742() -> CardScripts {
    let cry: Cry = |ctx, radiant| cry_before_10742(ctx, radiant, false);
    CardScripts {
        base: face(false, DISCARD_DECK, false, cry),
        radiant: face(true, DISCARD_DECK, false, cry),
    }
}

fn immune_cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    cry_before_10742(ctx, radiant, true)
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, DISCARD_DECK, true, immune_cry),
        radiant: face(true, DISCARD_DECK, true, immune_cry),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, DISCARD_HAND, true, immune_cry),
        radiant: face(true, DISCARD_HAND, true, immune_cry),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::afflictions::{burn_on, hero_burn_of};
    use jackioh_engine::effects::tracked_plays_of;

    use super::*;

    const BRUISER: &str = "stand-in (1) 5/20 R5/20";

    fn board(radiant: bool, hand: Vec<Value>, theirs: Value) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand);
        let mut s = scenario(json!({
            "seed": "viola",
            "p1": { "hand": cards, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn viola(s: &Scenario) -> CardInstance {
        s.card(ID).clone()
    }

    fn abilities(s: &Scenario, card: &CardInstance) -> Vec<String> {
        s.activations_of(card)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Activate { ability, .. } => ability,
                _ => None,
            })
            .collect()
    }

    fn notes_in_hand(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == HARMONY_NOTE || card.def_id == DISCORD_NOTE)
            .collect()
    }

    fn held(s: &Scenario, def_id: &str) -> Vec<String> {
        s.hand(P1).into_iter().filter(|card| card.def_id == def_id).map(|card| card.id).collect()
    }

    fn hits_taken(radiant: bool, notes: usize) -> (i32, i32) {
        let mut s = board(radiant, vec![], json!([{ "def": BRUISER, "lane": 1 }]));
        s.play(ID, json!({ "modes": [HARMONY], "zone": 1 }));
        let me = viola(&s);
        assert_eq!(notes_in_hand(&s).len(), notes, "its Notes");
        s.end_turn();
        let bruiser = s.unit_at(P2, 1);
        s.attack(&bruiser, &me);
        let first = s.card(&me).damage;
        assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH, "her hero is not guarded");
        s.end_turn();
        s.end_turn();
        let bruiser = s.unit_at(P2, 1);
        s.attack(&bruiser, &me);
        (first, s.card(&me).damage - first)
    }

    #[test]
    fn she_is_not_immune() {
        let mut s = board(false, vec![], json!([{ "def": BRUISER, "lane": 1 }]));
        s.play(ID, json!({ "modes": [HARMONY], "zone": 1 }));
        let me = viola(&s);
        s.end_turn();
        let bruiser = s.unit_at(P2, 1);
        s.attack(&bruiser, &me);
        assert_eq!(s.card(&me).damage, 5);
        assert_eq!(hits_taken(true, 2), (5, 5));
    }

    /// R5865454, R767000: before #9686 a hit landed 0 on her until p1's next turn started.
    #[test]
    fn r5865454_an_older_game_has_her_immune_until_her_controllers_next_turn() {
        crate::under_kept(ID, script_before_9686(), || {
            for (radiant, notes) in [(false, 3), (true, 4)] {
                assert_eq!(hits_taken(radiant, notes), (0, 5), "radiant {radiant}");
            }
        });
    }

    /// R10742004: base Notes at (2); Radiant, Radiant ones at (0).
    #[test]
    fn r10742004_her_cry_adds_one_of_each_note() {
        for (radiant, cost) in [(false, 2), (true, 0)] {
            let mut s = board(radiant, vec![], json!([]));
            s.play(ID, json!({ "modes": [HARMONY] }));
            let notes: Vec<(String, bool, i32)> = notes_in_hand(&s)
                .iter()
                .map(|card| (card.def_id.clone(), card.radiant, effective_cost(s.state(), card, Default::default())))
                .collect();
            assert_eq!(
                notes,
                [(HARMONY_NOTE.to_string(), radiant, cost), (DISCORD_NOTE.to_string(), radiant, cost)]
            );
        }
    }

    #[test]
    fn r767000_before_10742_radiant_added_four_free_notes() {
        crate::under_kept(ID, script_before_10742(), || {
        let mut s = board(true, vec![], json!([]));
        s.play(ID, json!({ "modes": [HARMONY] }));
        let notes = notes_in_hand(&s);
        let mut faces: Vec<(String, bool)> = notes.iter().map(|card| (card.def_id.clone(), card.radiant)).collect();
        faces.sort();
        assert_eq!(
            faces,
            vec![
                (HARMONY_NOTE.to_string(), false),
                (HARMONY_NOTE.to_string(), true),
                (DISCORD_NOTE.to_string(), false),
                (DISCORD_NOTE.to_string(), true),
            ]
        );
        let mana = s.state().players[P1].mana.current;
        for note in &notes {
            s.play(note.id.as_str(), json!({}));
        }
        assert_eq!(s.state().players[P1].mana.current, mana, "they cost (0)");
        });
    }

    /// R453: once a turn; the Note is tracked.
    #[test]
    fn harmony_casts_a_harmony_note_she_tracks() {
        for radiant in [false, true] {
            let mut s = board(radiant, vec![], json!([]));
            s.state_mut().players[P1].hero.health = 20;
            s.play(ID, json!({ "modes": [HARMONY] }));
            let me = viola(&s);
            assert!(abilities(&s, &me).iter().all(|ability| ability != DISCORD && ability != BALLAD));
            s.activate(&me, json!({ "ability": HARMONY }));
            s.expect_health(P1, 22);
            assert_eq!(tracked_plays_of(&viola(&s)).len(), 1);
        }
    }

    /// R453, B-12: the Discord option's Activate casts a Discord Note at every enemy, once a turn, and she
    /// tracks it.
    #[test]
    fn discord_casts_a_discord_note_she_tracks() {
        for radiant in [false, true] {
            let mut s = board(radiant, vec![], json!([BRUISER]));
            s.play(ID, json!({ "modes": [DISCORD] }));
            let me = viola(&s);
            assert!(abilities(&s, &me).iter().all(|ability| ability != HARMONY && ability != BALLAD));
            s.activate(&me, json!({ "ability": DISCORD }));
            s.expect_health(P2, HERO_HEALTH - 2);
            assert_eq!(s.card(s.unit_at(P2, 1)).damage, 2);
            let tracked = tracked_plays_of(&viola(&s));
            assert_eq!(tracked.len(), 1);
            assert_eq!(tracked[0].def_id, DISCORD_NOTE);
            assert!(!abilities(&s, &me).iter().any(|ability| ability == DISCORD), "once a turn");
        }
    }

    /// R5865455, B-12: a Radiant Note's Echo 2 resolves it three times, three Notes she tracks, enough for
    /// a song.
    #[test]
    fn r5865455_a_radiant_note_is_tracked_as_three() {
        let mut s = board(false, vec![json!({ "def": HARMONY_NOTE, "radiant": true })], json!([]));
        let note = held(&s, HARMONY_NOTE);
        s.play(ID, json!({ "modes": [BALLAD] }));
        s.play(note[0].as_str(), json!({}));
        let tracked = tracked_plays_of(&viola(&s));
        assert_eq!(tracked.len(), 3);
        assert!(tracked.iter().all(|play| play.def_id == HARMONY_NOTE));
        let me = viola(&s);
        s.activate(&me, json!({ "ability": BALLAD }));
        assert!(s.stats(viola(&s)).keywords.contains(&Keyword::Indestructible), "Fleeting Song");
    }

    /// S+ #63 Overdrive Dome: awake, its controller's Spells resolve two more times (R3556001).
    const DOME: &str = "stinkyscapeplus-063";

    /// R5865455, B-16: she counts a Note's live Echo, not its face: a base Note under an Echo aura resolves
    /// three times and is tracked three times.
    #[test]
    fn r5865455_a_base_note_under_an_echo_aura_is_tracked_per_resolution() {
        let mut s = scenario(json!({
            "seed": "viola",
            "p1": {
                "hand": [ID, HARMONY_NOTE],
                "backrow": [{ "def": DOME, "faceUp": true }],
                "mana": 10,
                "library": filler(6),
            },
            "p2": { "hand": filler(1), "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let note = held(&s, HARMONY_NOTE);
        s.play(ID, json!({ "modes": [BALLAD] }));
        s.play(note[0].as_str(), json!({}));
        assert_eq!(tracked_plays_of(&viola(&s)).len(), 3);
    }

    fn ballad_after(notes: [&str; 3]) -> Scenario {
        let mut s = board(false, notes.iter().map(|note| json!(note)).collect(), json!([BRUISER, VANILLA]));
        let mut ids: Vec<String> = Vec::new();
        for note in [HARMONY_NOTE, DISCORD_NOTE] {
            ids.extend(held(&s, note));
        }
        s.play(ID, json!({ "modes": [BALLAD] }));
        let me = viola(&s);
        assert!(!abilities(&s, &me).iter().any(|ability| ability == BALLAD), "no song before 3 Notes");
        for id in &ids {
            s.state_mut().players[P1].mana.current = 10;
            s.play(id.as_str(), json!({}));
        }
        assert_eq!(tracked_plays_of(&viola(&s)).len(), 3);
        s.activate(&me, json!({ "ability": BALLAD }));
        assert!(tracked_plays_of(&viola(&s)).is_empty(), "the Notes are spent");
        s
    }

    /// R5865456: 3 Discord Notes play Lullaby: every enemy Unit Dormant.
    #[test]
    fn r5865456_three_discord_notes_play_lullaby() {
        let s = ballad_after([DISCORD_NOTE, DISCORD_NOTE, DISCORD_NOTE]);
        let enemies: Vec<CardInstance> =
            s.state().players[P2].units.iter().flatten().filter_map(|pile| pile.first().cloned()).collect();
        assert_eq!(enemies.len(), 1, "the 4/4 fell to the three Discord Notes");
        for unit in &enemies {
            assert!(unit.slumber.is_some(), "{} Dormant", unit.id);
        }
    }

    /// R5865456: 1 Harmony and 2 Discord play Dissonance: Burn 5 on every enemy.
    #[test]
    fn r5865456_one_harmony_two_discord_play_dissonance() {
        let s = ballad_after([HARMONY_NOTE, DISCORD_NOTE, DISCORD_NOTE]);
        assert_eq!(burn_on(&s.unit_at(P2, 1)), DISSONANCE_BURN);
    }

    /// R5865456: 3 Harmony Notes play Fleeting Song: her allies Indestructible and Immune to Spells.
    #[test]
    fn r5865456_three_harmony_notes_play_fleeting_song() {
        let s = ballad_after([HARMONY_NOTE, HARMONY_NOTE, HARMONY_NOTE]);
        let keywords = s.stats(viola(&s)).keywords;
        assert!(keywords.contains(&Keyword::Indestructible));
        assert!(keywords.contains(&Keyword::ImmuneToSpells));
    }

    /// R5865456: 2 Harmony and 1 Discord play Tempo: First Strike, Rush and Frenzy this turn.
    #[test]
    fn r5865456_two_harmony_one_discord_play_tempo() {
        let s = ballad_after([HARMONY_NOTE, HARMONY_NOTE, DISCORD_NOTE]);
        let keywords = s.stats(viola(&s)).keywords;
        for keyword in [Keyword::FirstStrike, Keyword::Rush, Keyword::Frenzy] {
            assert!(keywords.contains(&keyword), "{keyword:?}");
        }
    }

    /// R5865456 (B-18): Fleeting Song's grants hold through the opponent's turn and end as hers starts.
    #[test]
    fn r5865456_fleeting_song_holds_until_her_controllers_next_turn() {
        let mut s = ballad_after([HARMONY_NOTE, HARMONY_NOTE, HARMONY_NOTE]);
        s.end_turn();
        let keywords = s.stats(viola(&s)).keywords;
        assert!(keywords.contains(&Keyword::Indestructible), "through the opponent's turn");
        assert!(keywords.contains(&Keyword::ImmuneToSpells));
        s.end_turn();
        let keywords = s.stats(viola(&s)).keywords;
        assert!(!keywords.contains(&Keyword::Indestructible), "gone as her controller's turn starts");
        assert!(!keywords.contains(&Keyword::ImmuneToSpells));
    }

    /// R5865456 (B-18): Tempo's keywords last this turn only.
    #[test]
    fn r5865456_tempo_lasts_this_turn() {
        let mut s = ballad_after([HARMONY_NOTE, HARMONY_NOTE, DISCORD_NOTE]);
        s.end_turn();
        let keywords = s.stats(viola(&s)).keywords;
        for keyword in [Keyword::FirstStrike, Keyword::Rush, Keyword::Frenzy] {
            assert!(!keywords.contains(&keyword), "{keyword:?} ends with the turn");
        }
    }

    /// R5865456 (B-18): Lullaby's Dormant counts 2 and holds through the opponent's next turn.
    #[test]
    fn r5865456_lullaby_is_dormant_two() {
        let mut s = ballad_after([DISCORD_NOTE, DISCORD_NOTE, DISCORD_NOTE]);
        let survivor = s.unit_at(P2, 1);
        assert_eq!(s.card(&survivor).slumber.and_then(|slumber| slumber.turns), Some(LULLABY_TURNS));
        s.end_turn();
        assert!(s.card(&survivor).slumber.is_some(), "still Dormant on its controller's turn");
        assert!(s.attacks_of(&survivor).is_empty(), "a Dormant Unit makes no attack");
    }

    /// R5865456 (B-18): Dissonance Burns the enemy hero 5 too.
    #[test]
    fn r5865456_dissonance_burns_the_enemy_hero() {
        let s = ballad_after([HARMONY_NOTE, DISCORD_NOTE, DISCORD_NOTE]);
        assert_eq!(hero_burn_of(s.state(), P2), DISSONANCE_BURN);
        assert_eq!(hero_burn_of(s.state(), P1), 0, "never her own");
    }

    /// The base Cry's Notes (B-18): each is a Harmony or a Discord Note, half and half over many seeds.
    #[test]
    fn r767000_before_10742_the_base_cry_split_its_notes_evenly_over_seeds() {
        crate::under_kept(ID, script_before_10742(), || {
        const SEEDS: usize = 200;
        let mut harmonies = 0;
        let mut total = 0;
        for seed in 0..SEEDS {
            let mut s = scenario(json!({
                "seed": format!("viola-split-{seed}"),
                "p1": { "hand": [ID], "mana": 10, "library": filler(6) },
                "p2": { "hand": filler(1), "library": filler(6) },
            }));
            s.play(ID, json!({ "modes": [HARMONY] }));
            let notes = notes_in_hand(&s);
            assert_eq!(notes.len(), 3);
            assert!(notes.iter().all(|note| !note.radiant), "the base Cry's Notes are base");
            harmonies += notes.iter().filter(|note| note.def_id == HARMONY_NOTE).count();
            total += notes.len();
        }
        // 600 fair draws: the mean 300, a standard deviation about 12; 60 off is five of them.
        let half = total / 2;
        assert!(harmonies.abs_diff(half) <= 60, "{harmonies} Harmony Notes of {total}");
        });
    }

    /// Core #79 Twinspell: its Activate gives the next Spell Echo 1, a one-shot grant (R30, R3044000).
    const TWINSPELL: &str = "core-079";

    /// R5865455: a one-shot Echo grant the Note spends is seen: the Note resolves twice, tracked twice.
    #[test]
    fn r5865455_a_note_spending_a_one_shot_echo_grant_is_tracked_per_resolution() {
        let mut s = scenario(json!({
            "seed": "viola",
            "p1": {
                "hand": [ID, HARMONY_NOTE],
                "backrow": [{ "def": TWINSPELL, "faceUp": true }],
                "mana": 10,
                "library": filler(6),
            },
            "p2": { "hand": filler(1), "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let note = held(&s, HARMONY_NOTE);
        s.play(ID, json!({ "modes": [BALLAD] }));
        s.activate(TWINSPELL, json!({ "ability": "echo" }));
        s.play(note[0].as_str(), json!({}));
        assert_eq!(tracked_plays_of(&viola(&s)).len(), 2);
    }

    /// R5865455: Melodious Tune: +1 Spell Damage for each Spell her controller resolves after.
    #[test]
    fn r5865455_melodious_tune_counts_spells_resolved() {
        for radiant in [false, true] {
            let mut s = board(radiant, vec![json!(HARMONY_NOTE), json!(HARMONY_NOTE)], json!([]));
            let ids = held(&s, HARMONY_NOTE);
            s.play(ID, json!({ "modes": [MELODIOUS] }));
            for id in &ids {
                s.play(id.as_str(), json!({}));
            }
            assert!(s.stats(viola(&s)).keywords.contains(&Keyword::SpellDamage { n: 2 }));
        }
    }

    /// Mighty with two cards in hand and six in the deck; how many of the deck reach the graveyard, how many of
    /// the two are kept.
    fn mighty(radiant: bool, notes: usize) -> (Scenario, usize, usize) {
        let mut s = board(radiant, vec![json!(FILLER), json!(FILLER)], json!([]));
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(notes_in_hand(&s).len(), notes, "the Cry's Notes, added after");
        let me = viola(&s);
        let listed = abilities(&s, &me);
        assert!(listed.iter().any(|ability| ability == HARMONY));
        assert!(listed.iter().any(|ability| ability == DISCORD));
        let discarded = s.pile(P1, "graveyard").len();
        let kept = held(&s, FILLER).len();
        (s, discarded, kept)
    }

    /// R9131002, R5865400: Mighty discards the whole deck first, then runs every option; the hand stays.
    #[test]
    fn r9131002_mighty_discards_the_deck_and_keeps_the_hand_then_runs_every_option() {
        for radiant in [false, true] {
            let (s, discarded, kept) = mighty(radiant, 2);
            assert_eq!((discarded, kept), (6, 2));
            assert!(s.pile(P1, "library").is_empty());
            assert!(s.pile(P1, "exile").is_empty(), "discarded, not exiled");
        }
    }

    #[test]
    fn r9131002_an_empty_deck_still_lets_her_be_played_mighty() {
        let mut s = board(false, vec![json!(FILLER)], json!([]));
        s.state_mut().players[P1].library.clear();
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(s.count("discarded"), 0);
        assert_eq!(held(&s, FILLER).len(), 1);
    }

    /// R767000: before #9131 it discarded the hand, and the Cry's Notes stayed.
    #[test]
    fn r767000_the_kept_scripts_mighty_discards_the_hand() {
        crate::under_kept(ID, script_before_9131(), || {
            for radiant in [false, true] {
                let (s, discarded, kept) = mighty(radiant, if radiant { 4 } else { 3 });
                assert_eq!((discarded, kept), (2, 0));
                assert_eq!(s.pile(P1, "library").len(), 6);
            }
        });
    }
}
