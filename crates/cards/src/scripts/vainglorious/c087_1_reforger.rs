//! SPEC §8.16 VG #87.1 Reforger (R81, R5865307, R5865930, R9994003).
//! A declared hand card (R81) `transform`s into a card of `shares_a_tag_query`'s pool (R5865307): at
//! random, or by a Discover on the Radiant face, keeping its face and place (R5865930). A card with no tags
//! transforms, on either face, into a random card of the default pool, never its own definition (R8389008);
//! `script_before_balance_vg_i` keeps the card left as it was for replays (R767000). Since #9994 the new
//! card is Buffed (R9994003), the declared `buffs` times since #10343 (R10343003); `script_before_10343` Buffs it
//! once and `script_before_9994` never.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-087-1";

const REFORGED: &str = "reforger-pick";
const CARD: &str = "instanceId";
/// The declared `buffs`, read as the Cry begins (R78).
const TIMES: &str = "buffs";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::hand(1, 1, json!({ "of": ["hand"], "excludeSelf": true }))]
}

fn chosen_in_hand(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let card = instance_of(ctx, &TargetSpec::Chosen { index: None })?;
    matches!(card.zone, Zone::Hand { .. }).then_some(card)
}

/// How often the new card is Buffed.
#[derive(Clone, Copy)]
enum Buffs {
    /// The declared `buffs`.
    Declared,
    /// A fixed count, as before #10343.
    Fixed(i32),
}

impl Buffs {
    fn read(self, ctx: &EffectContext<'_>) -> i32 {
        match self {
            Self::Declared => param(ctx, "buffs"),
            Self::Fixed(count) => count,
        }
    }
}

const BUFFS_BEFORE_10343: i32 = 1;

fn reforge(card: &CardInstance, def_id: &str, buffs: i32) -> Effect {
    transform(json_as(json!({
        "instanceId": card.id,
        "defId": def_id,
        "radiant": card.radiant,
        "upgrade": buffs,
    })))
}

fn tagless_pool(state: &GameState, card: &CardInstance) -> Option<CatalogQueryArgs> {
    shares_a_tag_query(state, card).is_none().then(|| CatalogQueryArgs {
        exclude_def_id: Some(OneOrMany::One(card.def_id.clone())),
        ..CatalogQueryArgs::default()
    })
}

fn reforge_at_random(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    args: &CatalogQueryArgs,
    buffs: i32,
) -> Vec<Effect> {
    let pool = crate::query::query_whole(args);
    let Some(pick) = pick_unique(&mut *ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
        return vec![];
    };
    vec![reforge(card, &pick.id, buffs)]
}

fn base(tagless: bool, buffs: Buffs) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(card) = chosen_in_hand(ctx) else {
                return vec![];
            };
            let args = match shares_a_tag_query(ctx.state, &card) {
                Some(args) => args,
                None if tagless => match tagless_pool(ctx.state, &card) {
                    Some(args) => args,
                    None => return vec![],
                },
                None => return vec![],
            };
            let buffs = buffs.read(ctx);
            reforge_at_random(ctx, &card, &args, buffs)
        })),
        ..Script::default()
    }
}

fn radiant(tagless: bool, buffs: Buffs) -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(
        REFORGED,
        hook(move |ctx| {
            let Some(picked) = discovered_card(ctx) else {
                return vec![];
            };
            let Some(id) = ctx.data.get(CARD).and_then(Value::as_str) else {
                return vec![];
            };
            let Some(card) = find_instance(ctx.state, id).filter(|card| matches!(card.zone, Zone::Hand { .. })) else {
                return vec![];
            };
            let times = ctx.data.get(TIMES).and_then(Value::as_i64).and_then(|times| i32::try_from(times).ok());
            vec![reforge(card, &picked, times.unwrap_or(BUFFS_BEFORE_10343))]
        }),
    );
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(card) = chosen_in_hand(ctx) else {
                return vec![];
            };
            let Some(args) = shares_a_tag_query(ctx.state, &card) else {
                if !tagless {
                    return vec![];
                }
                return match tagless_pool(ctx.state, &card) {
                    Some(args) => {
                        let buffs = buffs.read(ctx);
                        reforge_at_random(ctx, &card, &args, buffs)
                    }
                    None => vec![],
                };
            };
            let mut data = json!({ CARD: card.id });
            if !matches!(buffs, Buffs::Fixed(BUFFS_BEFORE_10343)) {
                data[TIMES] = json!(buffs.read(ctx));
            }
            vec![discover_from_catalog(json_as(json!({
                "step": REFORGED,
                "query": args,
                "prompt": "Discover a card to reforge it into",
                "data": data,
            })))]
        })),
        resume,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(true, Buffs::Declared),
        radiant: radiant(true, Buffs::Declared),
    }
}

pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: base(true, Buffs::Fixed(BUFFS_BEFORE_10343)),
        radiant: radiant(true, Buffs::Fixed(BUFFS_BEFORE_10343)),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: base(true, Buffs::Fixed(0)),
        radiant: radiant(true, Buffs::Fixed(0)),
    }
}

pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: base(false, Buffs::Fixed(0)),
        radiant: radiant(false, Buffs::Fixed(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const FLARE: &str = "vainglorious-031";

    fn reforger(radiant: bool, kept: Value, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, kept], "library": filler(6) },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn the_other(s: &Scenario) -> CardInstance {
        s.hand(P1).into_iter().find(|card| card.def_id != ID).expect("the reforged card")
    }

    fn shares_a_tag(before: &str, after: &str) -> bool {
        let tags = &crate::card_def(before).tags;
        crate::card_def(after).tags.iter().any(|tag| tags.contains(tag))
    }

    #[test]
    fn r5865930_base_transforms_the_chosen_card_into_one_that_shares_a_tag_keeping_its_face_and_place() {
        for (seed, radiant_card) in [("reforge-a", false), ("reforge-b", true)] {
            let mut s = reforger(false, json!({ "def": FLARE, "radiant": radiant_card }), seed);
            let before = the_other(&s);
            let targets = pick::targets(pick::card(&s, FLARE));
            s.play(ID, targets);
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1, "the Reforger is spent, the card stays");
            let after = &hand[0];
            assert_ne!(after.def_id, FLARE, "never its own definition");
            assert_ne!(after.id, before.id, "a new card");
            assert!(shares_a_tag(FLARE, &after.def_id), "{} shares a tag with VG Flare", after.def_id);
            assert_eq!(after.radiant, radiant_card, "it keeps its face");
        }
    }

    #[test]
    fn r8389008_a_card_with_no_tag_transforms_into_a_random_card_on_either_face() {
        for radiant in [false, true] {
            let mut s = reforger(radiant, json!(SPELL), &format!("reforge-none-{radiant}"));
            let targets = pick::targets(pick::card(&s, SPELL));
            s.play(ID, targets);
            assert!(s.state().pending.is_none(), "radiant {radiant}: no Discover without a tag");
            let after = the_other(&s);
            assert_ne!(after.def_id, SPELL, "radiant {radiant}: transformed");
            assert!(!crate::card_def(&after.def_id).is_token(), "radiant {radiant}: {}", after.def_id);
        }
    }

    /// Reforges VG Flare, taking the first option of a Discover, and counts the Buffs on the new card.
    fn buffs_on_the_new_card(radiant: bool, seed: &str) -> usize {
        let mut s = reforger(radiant, json!(FLARE), seed);
        let targets = pick::targets(pick::card(&s, FLARE));
        s.play(ID, targets);
        if let Some(pending) = s.state().pending.clone() {
            s.answer(json!(pending.options[0].key.clone()));
        }
        let after = the_other(&s).id;
        let buffed = |event: &&GameEvent| matches!(event, GameEvent::Upgraded { instance_id, .. } if *instance_id == after);
        s.events().iter().filter(buffed).count()
    }

    #[test]
    fn r9994003_r10343003_the_card_it_makes_is_buffed_3_times_on_either_face() {
        for radiant in [false, true] {
            let seed = format!("reforge-buff-{radiant}");
            assert_eq!(buffs_on_the_new_card(radiant, &seed), 3, "radiant {radiant}");
            crate::under_kept(ID, script_before_10343(), || {
                assert_eq!(buffs_on_the_new_card(radiant, &seed), 1, "R767000: radiant {radiant}");
            });
            crate::under_kept(ID, script_before_9994(), || {
                assert_eq!(buffs_on_the_new_card(radiant, &seed), 0, "R767000: radiant {radiant}");
            });
        }
    }

    #[test]
    fn r81_it_cannot_choose_itself() {
        let s = reforger(false, json!(SPELL), "reforge-self");
        let me = s.card(ID).id.clone();
        assert!(s.play_targets(ID).iter().all(|selection| !pick::instance_ids(std::slice::from_ref(selection)).contains(&me)));
    }

    #[test]
    fn r5865307_radiant_discovers_one_that_shares_a_tag_and_transforms_the_card_into_the_pick() {
        let mut s = reforger(true, json!({ "def": FLARE, "radiant": true }), "reforge-radiant");
        let targets = pick::targets(pick::card(&s, FLARE));
        s.play(ID, targets);
        let pending = must(s.state().pending.clone(), "an open Discover");
        assert_eq!(pending.kind, PromptKind::Discover);
        let options = pending.options.clone();
        assert!(!options.is_empty() && options.len() <= 3);
        let first = options[0].clone();
        s.answer(json!(first.key.clone()));
        let after = the_other(&s);
        assert_ne!(after.def_id, FLARE);
        assert!(shares_a_tag(FLARE, &after.def_id), "{} shares a tag with VG Flare", after.def_id);
        assert!(after.radiant, "it keeps its Radiant face");
    }
}
