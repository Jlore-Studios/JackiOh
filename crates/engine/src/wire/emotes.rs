//! Emotes and hero portraits (SPEC §9.4 D5, §9.5, §10.10, §10.11, R641–R645; MN03's dealt hand, #545,
//! R1340–R1345).
//!
//! Cosmetic except while a card hears emotes: an emote is never an `ActionBody`, never reaches `reduce`, the
//! log, the replay hash or a game record, and a portrait or emote hand is never in `PlayerView` (R643, R1342;
//! R1127: an `Emote` action exists exactly while a card with `StaticFlags.hears_emotes` acts). Both wire ends
//! read here what they must agree on (the id lists, the portrait roster the deck save checks (D5, R641), the
//! dealt hand (R1341), the rate limit (R643)), as `apps/web` and the server may not import each other (§9.2);
//! the numbers are `config.rs`'s (CLAUDE.md rule 9), re-exported. The AI's persona config lives in the web
//! client (R645). SURFACE §4.1, §10.4: the web's TS copy is `apps/web/src/wire/emotes.ts`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rng::Rng;
use crate::wire::catalog_types::PlayerId;
use crate::wire::string_union;

string_union! {
    /// The pool as the wire spells it (R643): the twenty-four every account has (R1340), five voice lines then
    /// nineteen shared emoji, then the emoji accounts collect (R10041002), each a lower-case slug, so its
    /// cosmetic is `emote-<id>`.
    pub enum EmoteId {
        Greetings = "greetings",
        WellPlayed = "wellPlayed",
        Oops = "oops",
        Thanks = "thanks",
        Threaten = "threaten",
        Sob = "sob",
        Yawn = "yawn",
        Laugh = "laugh",
        Angry = "angry",
        WahWah = "wahWah",
        Wave = "wave",
        Clap = "clap",
        ThumbsUp = "thumbsUp",
        Facepalm = "facepalm",
        Shrug = "shrug",
        Thinking = "thinking",
        Heart = "heart",
        Fire = "fire",
        Skull = "skull",
        Sweat = "sweat",
        Cool = "cool",
        Gasp = "gasp",
        Salute = "salute",
        Party = "party",
        Popcorn = "popcorn",
        Coffee = "coffee",
        Dice = "dice",
        MindBlown = "mind-blown",
        Clover = "clover",
        Melting = "melting",
        Snail = "snail",
        VanillaNod = "vanilla-nod",
        GaryWink = "gary-wink",
        TimmyDash = "timmy-dash",
        DfenderBlock = "dfender-block",
        ShredderBeep = "shredder-beep",
        Crown = "crown",
        Treasure = "treasure",
        FelinorsPurr = "felinors-purr",
        SilasJuggle = "silas-juggle",
        FienderPounce = "fiender-pounce",
        WagtoggleRoar = "wagtoggle-roar",
        BigMaxBoom = "big-max-boom",
        TyrantGlare = "tyrant-glare",
        StarshipLaunch = "starship-launch",
        DoomsayerDoom = "doomsayer-doom",
        VoidStare = "void-stare",
        YilegptThink = "yilegpt-think",
    }
}

/// The five voice lines (R643).
pub const VOICE_EMOTE_IDS: &[EmoteId] = &[
    EmoteId::Greetings,
    EmoteId::WellPlayed,
    EmoteId::Oops,
    EmoteId::Thanks,
    EmoteId::Threaten,
];
/// The nineteen emoji a deal draws from (R643, R1340): v0.2.X's five, then MN03's fourteen. R10041002: a
/// collected emoji never joins them, or every hand dealt from a seed would move, a watcher's too.
pub const DEALT_EMOJI_EMOTE_IDS: &[EmoteId] = &[
    EmoteId::Sob,
    EmoteId::Yawn,
    EmoteId::Laugh,
    EmoteId::Angry,
    EmoteId::WahWah,
    EmoteId::Wave,
    EmoteId::Clap,
    EmoteId::ThumbsUp,
    EmoteId::Facepalm,
    EmoteId::Shrug,
    EmoteId::Thinking,
    EmoteId::Heart,
    EmoteId::Fire,
    EmoteId::Skull,
    EmoteId::Sweat,
    EmoteId::Cool,
    EmoteId::Gasp,
    EmoteId::Salute,
    EmoteId::Party,
];
/// R10041002: the emoji an account collects, each the account cosmetic `emote-<id>`.
pub const COLLECTED_EMOTE_IDS: &[EmoteId] = &[
    EmoteId::Popcorn,
    EmoteId::Coffee,
    EmoteId::Dice,
    EmoteId::MindBlown,
    EmoteId::Clover,
    EmoteId::Melting,
    EmoteId::Snail,
    EmoteId::VanillaNod,
    EmoteId::GaryWink,
    EmoteId::TimmyDash,
    EmoteId::DfenderBlock,
    EmoteId::ShredderBeep,
    EmoteId::Crown,
    EmoteId::Treasure,
    EmoteId::FelinorsPurr,
    EmoteId::SilasJuggle,
    EmoteId::FienderPounce,
    EmoteId::WagtoggleRoar,
    EmoteId::BigMaxBoom,
    EmoteId::TyrantGlare,
    EmoteId::StarshipLaunch,
    EmoteId::DoomsayerDoom,
    EmoteId::VoidStare,
    EmoteId::YilegptThink,
];
/// The whole pool (R1340, R10041002): the voice lines, the emoji a deal draws from, the collected ones.
pub const EMOTE_IDS: &[EmoteId] = EmoteId::ALL;

/// Whether `value` is a string naming a pool id.
pub fn is_emote_id(value: &Value) -> bool {
    match value.as_str() {
        Some(text) => EMOTE_IDS.iter().any(|id| id.as_str() == text),
        None => false,
    }
}

/// R10041002: whether `emote` is one an account must own to bring; every other is everybody's.
pub fn is_collected_emote(emote: EmoteId) -> bool {
    COLLECTED_EMOTE_IDS.contains(&emote)
}

pub fn is_voice_emote(emote: EmoteId) -> bool {
    VOICE_EMOTE_IDS.contains(&emote)
}

// The emote hand (R1341): eight of the pool per seat per game, from the match seed; its size and voice lines
// are the engine config's (R1341, CLAUDE.md rule 9).

pub use crate::config::{EMOTE_HAND_SIZE, EMOTE_HAND_VOICE};

/// A seat's own emote stream seed (R1341), so the deal never draws from `state.rng` and no state, log, replay
/// hash or golden trace moves.
pub fn emote_hand_stream(seed: &str, seat: PlayerId) -> String {
    format!("{seed}:emotes:{seat}")
}

/// R1341: `seat`'s hand in the match seeded `seed`: `EMOTE_HAND_VOICE` voice lines and the rest of
/// `EMOTE_HAND_SIZE` emoji, drawn without repeats (Fisher–Yates on `emote_hand_stream`), in pool order. Pure
/// in `(seed, seat)`, so the server (at match start and after a restart), hotseat and practice (through
/// WASM), a reconnect and a replay all see the same eight.
pub fn deal_emote_hand(seed: &str, seat: PlayerId) -> Vec<EmoteId> {
    let mut rng = Rng::new(&emote_hand_stream(seed, seat), 0);
    let voices = rng.shuffle(VOICE_EMOTE_IDS);
    let emoji = rng.shuffle(DEALT_EMOJI_EMOTE_IDS);
    let dealt: Vec<EmoteId> = voices
        .into_iter()
        .take(EMOTE_HAND_VOICE)
        .chain(emoji.into_iter().take(EMOTE_HAND_SIZE - EMOTE_HAND_VOICE))
        .collect();
    in_pool_order(&dealt)
}

fn in_pool_order(hand: &[EmoteId]) -> Vec<EmoteId> {
    EMOTE_IDS.iter().copied().filter(|id| hand.contains(id)).collect()
}

/// R10041000: the hand `ids` name, in the pool's order: `EMOTE_HAND_SIZE` distinct ids of the pool,
/// `EMOTE_HAND_VOICE` of them voice lines, a dealt hand's shape. `None` for anything else. Who owns them is the
/// caller's question.
pub fn picked_emote_hand<'a>(ids: impl IntoIterator<Item = &'a str>) -> Option<Vec<EmoteId>> {
    let named: Vec<EmoteId> = ids.into_iter().map(|id| id.parse().ok()).collect::<Option<_>>()?;
    let hand = in_pool_order(&named);
    let voices = hand.iter().filter(|id| is_voice_emote(**id)).count();
    (named.len() == EMOTE_HAND_SIZE && hand.len() == EMOTE_HAND_SIZE && voices == EMOTE_HAND_VOICE)
        .then_some(hand)
}

/// R1342: the relay's check before it admits a send.
pub fn hand_holds(hand: &[EmoteId], emote: EmoteId) -> bool {
    hand.contains(&emote)
}

// Hero portraits (R641)

string_union! {
    /// A portrait's id; a deck naming none saves `null` and reads back `vanilla` (R641).
    pub enum PortraitId {
        Vanilla = "vanilla",
        Gary = "gary",
        Timmy = "timmy",
        Dfender = "dfender",
        Felinors = "felinors",
        Shredder = "shredder",
        Silas = "silas",
        Zoomerbin = "zoomerbin",
        Drakebreeder = "drakebreeder",
        Jazakus = "jazakus",
        Jlease = "jlease",
        Pancake = "pancake",
        Zephrys = "zephrys",
        Freshjack = "freshjack",
        Yates = "yates",
        Wagtoggle = "wagtoggle",
        Ky = "ky",
        Yile = "yile",
    }
}

pub const PORTRAIT_IDS: &[PortraitId] = PortraitId::ALL;

/// The portraits a seed deals (R642, R10040001): the first six, whatever the roster gains, so an old seed, a
/// ladder bot's deck and a Tower fight deal the heroes they always did and no rare hero is dealt for free.
pub const DEALT_PORTRAIT_IDS: [PortraitId; 6] = [
    PortraitId::Vanilla,
    PortraitId::Gary,
    PortraitId::Timmy,
    PortraitId::Dfender,
    PortraitId::Felinors,
    PortraitId::Shredder,
];

pub const DEFAULT_PORTRAIT: PortraitId = PortraitId::Vanilla;

/// Whether `value` is a string naming a portrait.
pub fn is_portrait_id(value: &Value) -> bool {
    match value.as_str() {
        Some(text) => PORTRAIT_IDS.iter().any(|id| id.as_str() == text),
        None => false,
    }
}

/// `null` means `vanilla` (R641) for the column, the deck view and imports.
pub fn portrait_or_default(portrait: Option<&str>) -> PortraitId {
    match portrait {
        Some(text) => PORTRAIT_IDS
            .iter()
            .copied()
            .find(|id| id.as_str() == text)
            .unwrap_or(DEFAULT_PORTRAIT),
        None => DEFAULT_PORTRAIT,
    }
}

/// A uniform pick over the dealt portraits (R642, R10040001).
pub fn pick_portrait(mut rng: impl FnMut() -> f64) -> PortraitId {
    let len = DEALT_PORTRAIT_IDS.len();
    let drawn = (rng() * len as f64).floor();
    // `Math.min(length - 1, Math.floor(...))`; a negative draw (none occurs) lands on 0.
    let index = if drawn < 0.0 {
        0
    } else {
        (drawn as usize).min(len - 1)
    };
    DEALT_PORTRAIT_IDS.get(index).copied().unwrap_or(DEFAULT_PORTRAIT)
}

/// A deterministic hash to [0,1) for seeded portrait deals.
fn hash_unit(seed: &str) -> f64 {
    let mut h = crate::replay::fnv1a32_utf16_u32(seed);
    // Avalanche (MurmurHash3's fmix32): FNV-1a left `${seed}:portrait:p1` and `:p2` in the same bucket ~95%
    // of the time instead of R642's ~1/6; the finalizer spreads one-character differences over all 32 bits.
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    f64::from(h) / 4_294_967_296.0
}

/// All Random's deal (R642): uniform and independent per seat, seeded `${seed}:portrait:<seat>` so it needs
/// no extra entropy and a test can reproduce it.
pub fn pick_portrait_from_seed(seed: &str) -> PortraitId {
    pick_portrait(|| hash_unit(seed))
}

// The rate limit (R643), enforced at both ends; its numbers are the engine config's (R643, CLAUDE.md rule 9).

pub use crate::config::{EMOTE_COOLDOWN_MS, EMOTE_WINDOW_MAX, EMOTE_WINDOW_MS};

/// `retry_after_ms` is `Some` exactly when `ok` is false.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EmoteGate {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub retry_after_ms: Option<i64>,
    /// Milliseconds, a JS `number` (ts-rs would write an `i64` as `bigint`).
    #[cfg_attr(feature = "ts", ts(type = "Array<number>"))]
    pub sent_at: Vec<i64>,
}

/// A rate limit (R643): the cooldown, the rolling window and the most sends in it. A seat's is
/// `SEAT_EMOTE_LIMITS`, a watcher's the server's stricter one (R2990002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmoteLimits {
    pub cooldown_ms: i64,
    pub window_ms: i64,
    pub window_max: usize,
}

/// R643: a seat's limit.
pub const SEAT_EMOTE_LIMITS: EmoteLimits = EmoteLimits {
    cooldown_ms: EMOTE_COOLDOWN_MS,
    window_ms: EMOTE_WINDOW_MS,
    window_max: EMOTE_WINDOW_MAX,
};

/// Whether `sent_at` (the player's recent emotes, oldest first) admits one more at `now` under a seat's
/// limit, returned pruned to the window. Pure and total, so the server's drop and the client's grey-out agree
/// (R643).
pub fn emote_gate(sent_at: &[i64], now: i64) -> EmoteGate {
    emote_gate_within(sent_at, now, SEAT_EMOTE_LIMITS)
}

/// `emote_gate` under `limits`: a watcher's emotes meet the server's numbers by a seat's rule (R2990002).
pub fn emote_gate_within(sent_at: &[i64], now: i64, limits: EmoteLimits) -> EmoteGate {
    let kept: Vec<i64> = sent_at
        .iter()
        .copied()
        .filter(|at| now - at < limits.window_ms)
        .collect();
    if let Some(&last) = kept.last()
        && now - last < limits.cooldown_ms
    {
        return EmoteGate {
            ok: false,
            retry_after_ms: Some(limits.cooldown_ms - (now - last)),
            sent_at: kept,
        };
    }
    if kept.len() >= limits.window_max {
        let oldest = kept.first().copied().unwrap_or(now);
        return EmoteGate {
            ok: false,
            retry_after_ms: Some(limits.window_ms - (now - oldest)),
            sent_at: kept,
        };
    }
    EmoteGate {
        ok: true,
        retry_after_ms: None,
        sent_at: kept,
    }
}

// Tests (SPEC §9.4 D5, §9.5, §10.10, R641–R643, R1340, R1341): both ends read the ids, roster, deal and limit
// from here (R643, R1341); the deck save's D5 check reads the same roster through the caller's `is_portrait`
// (proved in the validator's drafts tests, "R641 …").
#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::{IndexMap, IndexSet};
    use serde_json::json;

    fn ids(list: &[EmoteId]) -> Vec<&'static str> {
        list.iter().map(|id| id.as_str()).collect()
    }

    fn portrait_ids(list: &[PortraitId]) -> Vec<&'static str> {
        list.iter().map(|id| id.as_str()).collect()
    }

    mod r643_r1340_the_pool_of_emote_ids_the_wire_spells {
        use super::*;

        #[test]
        fn r1340_admits_exactly_the_twenty_four_ids_the_five_voice_lines_then_the_nineteen_emoji() {
            assert_eq!(
                ids(VOICE_EMOTE_IDS),
                vec!["greetings", "wellPlayed", "oops", "thanks", "threaten"]
            );
            assert_eq!(
                ids(DEALT_EMOJI_EMOTE_IDS),
                vec![
                    "sob", "yawn", "laugh", "angry", "wahWah", "wave", "clap", "thumbsUp", "facepalm",
                    "shrug", "thinking", "heart", "fire", "skull", "sweat", "cool", "gasp", "salute",
                    "party",
                ]
            );
            let both: Vec<EmoteId> = VOICE_EMOTE_IDS
                .iter()
                .chain(DEALT_EMOJI_EMOTE_IDS.iter())
                .chain(COLLECTED_EMOTE_IDS.iter())
                .copied()
                .collect();
            assert_eq!(EMOTE_IDS.to_vec(), both);
            // MN03's floor: at least 24 in all, at least 14 of them new beside R643's ten.
            assert_eq!(VOICE_EMOTE_IDS.len() + DEALT_EMOJI_EMOTE_IDS.len(), 24);
            assert!(DEALT_EMOJI_EMOTE_IDS.len() - 5 >= 14);
            let distinct: IndexSet<EmoteId> = EMOTE_IDS.iter().copied().collect();
            assert_eq!(distinct.len(), EMOTE_IDS.len());
            for id in EMOTE_IDS {
                assert!(is_emote_id(&json!(id.as_str())), "{id}");
            }
        }

        #[test]
        fn r643_r1340_keeps_the_ten_ids_of_patch_v0_2_x_first_and_spelt_as_they_were() {
            assert_eq!(
                ids(&EMOTE_IDS[..10]),
                vec![
                    "greetings",
                    "wellPlayed",
                    "oops",
                    "thanks",
                    "threaten",
                    "sob",
                    "yawn",
                    "laugh",
                    "angry",
                    "wahWah",
                ]
            );
        }

        #[test]
        fn r643_refuses_an_id_the_wire_does_not_spell_and_anything_that_is_not_a_string() {
            for bad in [
                "",
                "GREETINGS",
                "greetings ",
                " emote",
                "sobbing",
                "wahWah!",
                "Wave",
                "thumbs_up",
            ] {
                assert!(!is_emote_id(&json!(bad)), "{bad:?}");
            }
            // TS's `undefined` and `null` are both `Value::Null` here.
            for not_string in [
                json!(null),
                json!(0),
                json!(5),
                json!(true),
                json!({}),
                json!([]),
                json!(["greetings"]),
            ] {
                assert!(!is_emote_id(&not_string), "{not_string}");
            }
        }

        #[test]
        fn r643_sorts_every_emote_into_a_voice_line_or_an_emoji_never_both_never_neither() {
            for id in VOICE_EMOTE_IDS {
                assert!(is_voice_emote(*id), "{id}");
            }
            for id in DEALT_EMOJI_EMOTE_IDS.iter().chain(COLLECTED_EMOTE_IDS) {
                assert!(!is_voice_emote(*id), "{id}");
            }
            let voices: Vec<EmoteId> = EMOTE_IDS
                .iter()
                .copied()
                .filter(|id| is_voice_emote(*id))
                .collect();
            assert_eq!(voices, VOICE_EMOTE_IDS.to_vec());
        }
    }

    mod r641_the_launch_portrait_roster_a_deck_may_carry {
        use super::*;

        #[test]
        fn r641_holds_exactly_the_six_issue_portraits() {
            assert_eq!(
                portrait_ids(&PORTRAIT_IDS[..6]),
                vec!["vanilla", "gary", "timmy", "dfender", "felinors", "shredder"]
            );
        }

        #[test]
        fn r641_takes_vanilla_as_the_default_and_reads_null_undefined_and_unknown_ids_as_it() {
            assert_eq!(DEFAULT_PORTRAIT.as_str(), "vanilla");
            assert_eq!(PORTRAIT_IDS[0], DEFAULT_PORTRAIT);
            for id in PORTRAIT_IDS {
                assert!(is_portrait_id(&json!(id.as_str())), "{id}");
                assert_eq!(portrait_or_default(Some(id.as_str())), *id, "{id}");
            }
            assert_eq!(portrait_or_default(None), DEFAULT_PORTRAIT);
            assert_eq!(portrait_or_default(Some("bogus")), DEFAULT_PORTRAIT);
            assert_eq!(portrait_or_default(Some("")), DEFAULT_PORTRAIT);
        }

        #[test]
        fn r641_knows_the_roster_and_nothing_else_no_other_string_nothing_that_is_not_a_string() {
            for bad in ["", "Vanilla", "vanilla ", "gary1", "portrait", "null"] {
                assert!(!is_portrait_id(&json!(bad)), "{bad:?}");
            }
            for not_string in [json!(null), json!(0), json!(true), json!({}), json!([])] {
                assert!(!is_portrait_id(&not_string));
            }
        }
    }

    mod r642_a_match_s_portrait_picks_land_on_the_roster {
        use super::*;

        #[test]
        fn r10040001_the_deal_draws_only_the_original_six() {
            assert_eq!(DEALT_PORTRAIT_IDS.as_slice(), &PORTRAIT_IDS[..6]);
            // As each seed dealt before the roster grew.
            for (seed, hero) in [
                ("portrait-seed:portrait:p1", PortraitId::Gary),
                ("portrait-seed:portrait:p2", PortraitId::Shredder),
                ("room-portraits:portrait:p1", PortraitId::Felinors),
                ("room-portraits:portrait:p2", PortraitId::Vanilla),
                ("bot-deck", PortraitId::Timmy),
                ("match-42:portrait:p1", PortraitId::Felinors),
            ] {
                assert_eq!(pick_portrait_from_seed(seed), hero, "{seed}");
            }
        }

        #[test]
        fn r642_pick_portrait_maps_the_bounds_of_rng_onto_the_roster_s_ends() {
            let last = *DEALT_PORTRAIT_IDS.last().expect("a roster");
            assert_eq!(pick_portrait(|| 0.0).as_str(), "vanilla");
            assert_eq!(pick_portrait(|| 0.999_999), last);
            // A draw of exactly 1 (never Math.random's, but a foreign rng's) clamps on-roster.
            assert_eq!(pick_portrait(|| 1.0), last);
        }

        #[test]
        fn r642_pick_portrait_deals_every_roster_member_over_a_sweep_of_draws_and_nothing_else() {
            let mut dealt: IndexSet<PortraitId> = IndexSet::new();
            for i in 0..1000 {
                let draw = f64::from(i) / 1000.0;
                let pick = pick_portrait(|| draw);
                assert!(is_portrait_id(&json!(pick.as_str())), "draw {draw}");
                dealt.insert(pick);
            }
            assert_eq!(dealt.len(), DEALT_PORTRAIT_IDS.len());
        }

        #[test]
        fn r642_pick_portrait_from_seed_is_deterministic_and_deals_each_seat_a_roster_id() {
            assert_eq!(
                pick_portrait_from_seed("match-42:portrait:p1"),
                pick_portrait_from_seed("match-42:portrait:p1")
            );
            let mut differ = 0;
            for i in 0..60 {
                let p1 = pick_portrait_from_seed(&format!("match-{i}:portrait:p1"));
                let p2 = pick_portrait_from_seed(&format!("match-{i}:portrait:p2"));
                assert!(is_portrait_id(&json!(p1.as_str())), "match-{i} p1");
                assert!(is_portrait_id(&json!(p2.as_str())), "match-{i} p2");
                if p1 != p2 {
                    differ += 1;
                }
            }
            // Independent per seat (R642): the draws disagree on some matches.
            assert!(differ > 0);
        }

        #[test]
        fn r642_deals_the_two_all_random_seats_independently_p1_p2_agree_about_one_match_in_six() {
            // Fixed strings, no RNG: a hash with no avalanche dealt the seats the same portrait ~95% of the
            // time. Six hundred matches put the ~1/6 agreement at 100 ± 27 (3σ), so [50, 200] proves
            // independence.
            let matches = 600;
            let mut same = 0;
            for i in 0..matches {
                if pick_portrait_from_seed(&format!("seed-{i}:portrait:p1"))
                    == pick_portrait_from_seed(&format!("seed-{i}:portrait:p2"))
                {
                    same += 1;
                }
            }
            assert!(same >= 50, "p1/p2 agree on {same} of {matches}");
            assert!(same <= 200, "p1/p2 agree on {same} of {matches}");
        }
    }

    mod r1341_the_hand_each_seat_is_dealt {
        use super::*;
        use crate::wire::catalog_types::PlayerId::{P1, P2};

        fn seeds(count: usize) -> impl Iterator<Item = String> {
            (0..count).map(|i| format!("{i:032x}"))
        }

        #[test]
        fn r1341_deals_eight_distinct_pool_ids_three_voice_lines_and_five_emoji() {
            assert_eq!(EMOTE_HAND_SIZE, 8);
            assert_eq!(EMOTE_HAND_VOICE, 3);
            for seed in seeds(300) {
                for seat in [P1, P2] {
                    let hand = deal_emote_hand(&seed, seat);
                    assert_eq!(hand.len(), EMOTE_HAND_SIZE, "{seed} {seat}");
                    let distinct: IndexSet<EmoteId> = hand.iter().copied().collect();
                    assert_eq!(distinct.len(), EMOTE_HAND_SIZE, "{seed} {seat}: {hand:?}");
                    let voices = hand.iter().filter(|id| is_voice_emote(**id)).count();
                    assert_eq!(voices, EMOTE_HAND_VOICE, "{seed} {seat}: {hand:?}");
                    assert!(hand.iter().all(|id| EMOTE_IDS.contains(id)));
                }
            }
        }

        #[test]
        fn r1341_lists_a_hand_in_the_pools_order_so_the_menu_reads_the_same_whatever_the_draw() {
            for seed in seeds(100) {
                let hand = deal_emote_hand(&seed, P1);
                let positions: Vec<usize> = hand
                    .iter()
                    .map(|id| EMOTE_IDS.iter().position(|pool| pool == id).unwrap_or(usize::MAX))
                    .collect();
                assert!(
                    positions.windows(2).all(|pair| pair[0] < pair[1]),
                    "{seed}: {hand:?}"
                );
            }
        }

        #[test]
        fn r1341_is_a_pure_function_of_the_seed_and_the_seat_the_same_on_every_call() {
            for seed in seeds(50) {
                for seat in [P1, P2] {
                    assert_eq!(deal_emote_hand(&seed, seat), deal_emote_hand(&seed, seat));
                }
            }
            // Pinned, so a reconnect, restart and replay see these eight, and a change to the deal is meant.
            assert_eq!(
                ids(&deal_emote_hand("seed-actor", P1)),
                PINNED_SEED_ACTOR_P1.to_vec()
            );
        }

        /// `deal_emote_hand("seed-actor", p1)`, as dealt when the deal was written (R1341).
        const PINNED_SEED_ACTOR_P1: [&str; EMOTE_HAND_SIZE] = [
            "greetings",
            "thanks",
            "threaten",
            "laugh",
            "wahWah",
            "wave",
            "thumbsUp",
            "party",
        ];

        #[test]
        fn r10041002_the_deal_reads_the_first_twenty_four_only() {
            // Dealt before the pool grew: a match begun or recorded then holds these.
            for (seed, seat, hand) in [
                (
                    "seed-actor",
                    P2,
                    "greetings thanks threaten laugh thumbsUp shrug fire party",
                ),
                (
                    "r10041-a",
                    P1,
                    "wellPlayed oops threaten laugh facepalm shrug fire skull",
                ),
                (
                    "r10041-a",
                    P2,
                    "greetings thanks threaten thinking skull sweat gasp party",
                ),
                (
                    "r10041-b",
                    P1,
                    "greetings wellPlayed threaten yawn wave cool salute party",
                ),
                (
                    "r10041-b",
                    P2,
                    "greetings thanks threaten wahWah wave thumbsUp skull cool",
                ),
                (
                    "r10041-c",
                    P1,
                    "wellPlayed thanks threaten yawn laugh wahWah thumbsUp salute",
                ),
                (
                    "r10041-c",
                    P2,
                    "greetings wellPlayed oops wahWah thumbsUp shrug thinking skull",
                ),
            ] {
                assert_eq!(ids(&deal_emote_hand(seed, seat)).join(" "), hand, "{seed} {seat}");
            }
            for seed in seeds(400) {
                let hand = deal_emote_hand(&seed, P1);
                assert!(!hand.iter().any(|id| is_collected_emote(*id)), "{seed}: {hand:?}");
            }
        }

        #[test]
        fn r10041000_a_hand_is_three_lines_and_five_emoji_distinct() {
            let picked = |hand: &str| picked_emote_hand(hand.split(' ')).map(|hand| ids(&hand).join(" "));
            assert_eq!(
                picked("void-stare oops party thanks sob greetings popcorn wave").as_deref(),
                Some("greetings oops thanks sob wave party popcorn void-stare"),
                "in the pool's order"
            );
            for bad in [
                "",
                "greetings oops thanks sob wave party popcorn",
                "greetings oops thanks sob wave party popcorn popcorn",
                "greetings oops thanks sob wave party popcorn void-stare void-stare",
                "greetings oops thanks threaten wave party popcorn void-stare",
                "greetings oops thanks sob wave party popcorn nope",
            ] {
                assert_eq!(picked(bad), None, "{bad:?}");
            }
            for seed in seeds(50) {
                let dealt = deal_emote_hand(&seed, P1);
                assert_eq!(picked_emote_hand(ids(&dealt)), Some(dealt));
            }
        }

        #[test]
        fn r1341_draws_from_the_seats_own_stream_never_the_match_rng() {
            assert_eq!(emote_hand_stream("match-42", P1), "match-42:emotes:p1");
            assert_eq!(emote_hand_stream("match-42", P2), "match-42:emotes:p2");
            // The match rng is `Rng::new(seed, cursor)` on the bare seed; the hand's stream is its own
            // string, so dealing moves no cursor.
            assert_ne!(emote_hand_stream("match-42", P1), "match-42");
        }

        #[test]
        fn r1341_deals_the_two_seats_independently_they_almost_never_hold_the_same_eight() {
            // C(5,3) x C(19,5) = 116,280 hands, so two seats agreeing is ~1 in 10^5.
            let same = seeds(400)
                .filter(|seed| deal_emote_hand(seed, P1) == deal_emote_hand(seed, P2))
                .count();
            assert!(same <= 1, "p1 and p2 held the same hand in {same} of 400 matches");
        }

        #[test]
        fn r1341_deals_every_id_and_each_at_its_share_three_in_five_voice_lines_five_in_nineteen_emoji() {
            // 4000 hands. A voice line is in 3/5 (2400 ± 31), an emoji in 5/19 (1053 ± 28): the bounds are
            // past 12σ.
            let mut counts: IndexMap<EmoteId, usize> = VOICE_EMOTE_IDS
                .iter()
                .chain(DEALT_EMOJI_EMOTE_IDS)
                .map(|id| (*id, 0))
                .collect();
            for seed in seeds(2000) {
                for seat in [P1, P2] {
                    for id in deal_emote_hand(&seed, seat) {
                        *counts.entry(id).or_insert(0) += 1;
                    }
                }
            }
            for (id, count) in &counts {
                if is_voice_emote(*id) {
                    assert!((2000..=2800).contains(count), "{id}: {count}");
                } else {
                    assert!((850..=1250).contains(count), "{id}: {count}");
                }
            }
        }

        #[test]
        fn r1341_hand_holds_answers_for_exactly_the_dealt_eight() {
            let hand = deal_emote_hand("seed-holds", P2);
            for id in EMOTE_IDS {
                assert_eq!(hand_holds(&hand, *id), hand.contains(id), "{id}");
            }
            assert_eq!(
                EMOTE_IDS.iter().filter(|id| hand_holds(&hand, **id)).count(),
                EMOTE_HAND_SIZE
            );
        }
    }

    mod r643_the_one_rate_limit_both_ends_enforce {
        use super::*;

        #[test]
        fn r643_fixes_1_5_s_between_a_player_s_emotes_and_at_most_five_in_a_rolling_20_s() {
            assert_eq!(EMOTE_COOLDOWN_MS, 1500);
            assert_eq!(EMOTE_WINDOW_MS, 20_000);
            assert_eq!(EMOTE_WINDOW_MAX, 5);
        }

        #[test]
        fn r643_admits_the_first_emote_a_player_sends() {
            assert_eq!(
                emote_gate(&[], 1_000),
                EmoteGate {
                    ok: true,
                    retry_after_ms: None,
                    sent_at: vec![]
                }
            );
            assert_eq!(
                serde_json::to_value(emote_gate(&[], 1_000)).expect("json"),
                json!({ "ok": true, "sentAt": [] })
            );
        }

        #[test]
        fn r643_rejects_an_emote_inside_the_cooldown_with_the_time_left_to_wait() {
            assert_eq!(
                emote_gate(&[10_000], 10_500),
                EmoteGate {
                    ok: false,
                    retry_after_ms: Some(EMOTE_COOLDOWN_MS - 500),
                    sent_at: vec![10_000]
                },
            );
        }

        #[test]
        fn r643_admits_an_emote_exactly_at_the_cooldown_boundary() {
            assert_eq!(
                emote_gate(&[10_000], 10_000 + EMOTE_COOLDOWN_MS),
                EmoteGate {
                    ok: true,
                    retry_after_ms: None,
                    sent_at: vec![10_000]
                },
            );
        }

        #[test]
        fn r643_admits_five_spaced_emotes_inside_a_window_and_refuses_the_sixth() {
            let mut sent_at: Vec<i64> = Vec::new();
            // Two seconds apart: past the cooldown each time, all five inside the rolling window.
            for now in [0, 2_000, 4_000, 6_000, 8_000] {
                let gate = emote_gate(&sent_at, now);
                assert!(gate.ok, "emote at {now}");
                sent_at = gate.sent_at;
                sent_at.push(now);
            }
            assert_eq!(sent_at.len(), EMOTE_WINDOW_MAX);

            let sixth = emote_gate(&sent_at, 10_000);
            assert!(!sixth.ok);
            // The wait lasts until the window's oldest ages out.
            let retry = sixth.retry_after_ms.expect("a refusal carries the wait");
            assert_eq!(
                retry,
                EMOTE_WINDOW_MS - (10_000 - sent_at.first().copied().unwrap_or(0))
            );
            assert!(retry > 0);
            assert_eq!(sixth.sent_at, sent_at);
        }

        #[test]
        fn r643_prunes_emotes_older_than_the_window_from_the_returned_rolling_list() {
            // At t = EMOTE_WINDOW_MS the t = 0 emote is exactly a window old: the boundary drops it.
            assert_eq!(
                emote_gate(&[0, 18_000], 20_000),
                EmoteGate {
                    ok: true,
                    retry_after_ms: None,
                    sent_at: vec![18_000]
                },
            );
        }

        #[test]
        fn r2990002_emote_gate_within_reads_the_limits_it_is_handed() {
            // A watcher's numbers (R2990002), stricter than a seat's.
            let watcher = EmoteLimits {
                cooldown_ms: 3_000,
                window_ms: 30_000,
                window_max: 3,
            };
            // 2 999 ms after the last is inside the handed cooldown, though past a seat's.
            assert_eq!(
                emote_gate_within(&[10_000], 12_999, watcher),
                EmoteGate {
                    ok: false,
                    retry_after_ms: Some(1),
                    sent_at: vec![10_000]
                }
            );
            assert!(emote_gate(&[10_000], 12_999).ok);
            // Three spaced sends fill the handed window; a fourth is refused until the oldest ages out,
            // though a seat's cap of five would admit it.
            let mut sent_at: Vec<i64> = Vec::new();
            for now in [0, 3_000, 6_000] {
                let gate = emote_gate_within(&sent_at, now, watcher);
                assert!(gate.ok, "emote at {now}");
                sent_at = gate.sent_at;
                sent_at.push(now);
            }
            let fourth = emote_gate_within(&sent_at, 9_000, watcher);
            assert!(!fourth.ok);
            assert_eq!(fourth.retry_after_ms, Some(30_000 - 9_000));
            assert!(emote_gate(&sent_at, 9_000).ok);
            assert!(emote_gate_within(&sent_at, 30_000, watcher).ok);
            // `emote_gate` is `emote_gate_within` at a seat's limits.
            for (history, now) in [
                (vec![], 0),
                (vec![10_000], 10_500),
                (vec![0, 2_000, 4_000, 6_000, 8_000], 10_000),
                (vec![1_000, 16_000, 18_000, 20_000, 22_000], 24_000),
            ] {
                assert_eq!(
                    emote_gate(&history, now),
                    emote_gate_within(&history, now, SEAT_EMOTE_LIMITS)
                );
            }
            assert_eq!(
                SEAT_EMOTE_LIMITS,
                EmoteLimits {
                    cooldown_ms: EMOTE_COOLDOWN_MS,
                    window_ms: EMOTE_WINDOW_MS,
                    window_max: EMOTE_WINDOW_MAX,
                }
            );
        }

        #[test]
        fn r643_does_not_count_emotes_outside_the_window_toward_the_cap() {
            // Five recorded, the oldest aged out: four in the window, so the send is admitted.
            let gate = emote_gate(&[1_000, 16_000, 18_000, 20_000, 22_000], 24_000);
            assert_eq!(
                gate,
                EmoteGate {
                    ok: true,
                    retry_after_ms: None,
                    sent_at: vec![16_000, 18_000, 20_000, 22_000]
                }
            );
        }
    }
}
