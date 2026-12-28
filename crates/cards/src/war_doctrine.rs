//! The text S #137 Starfleet Commander's Cry and S #176 Preemptive Strike share (SPEC §8.10 rows 137
//! and 176; R70, R113, R1839002, R1852003, R1852006, R1857002, R1859006, R3869001, R5106000): launch
//! a Dormant Starship, Discover a War Doctrine, cast it. Each script builds its faces from these.
//!
//! R5106000: the Dormant Starship is read once, as the text begins (`for_each_card`'s memo, R113),
//! and the launch and Discover are one part rebuilt from that read, so a fused Cry that asks during
//! the launch (S #40 Poison Capsule's placement) is answered and the Discover follows.
//! `Read::EachBuild` (each card's `script_before_launch_read_once`, R767000) re-reads on each rebuild,
//! which found the Starship launched and lost the Discover. The text lives here so neither card
//! crosses the complicated line count (R1846000, R2173001). R5382011: the Discover offers all four
//! War Doctrines (`WAR_DOCTRINES`); each card's `script_before_5382` (R767000) offers three.

use jackioh_engine::prelude::*;

/// The resume step the Discover's answer comes back to (§10.6).
pub(crate) const PICKED: &str = "picked";

pub(crate) const WAR_DOCTRINES: i32 = 4;

#[derive(Clone, Copy)]
pub(crate) enum Read {
    Once,
    EachBuild,
}

pub(crate) fn doctrine_text(radiant: bool) -> &'static str {
    if radiant {
        "a Radiant War Doctrine"
    } else {
        "a War Doctrine"
    }
}

/// The text, the Discover asking `prompt` and answering at `PICKED` (R1852006, R1859006); `every`
/// offers all four War Doctrines (R5382011), else three, `radiant` drawn Radiant (R9722000). With no
/// Dormant Starship, nothing.
pub(crate) fn launch_then_discover(
    ctx: &EffectContext<'_>,
    prompt: String,
    radiant: bool,
    read: Read,
    every: bool,
) -> Vec<Effect> {
    match read {
        Read::Once => vec![for_each_card(ForEachCardArgs {
            cards: Arc::new(|at: &mut EffectContext<'_>| -> Vec<String> {
                dormant_starship_of(&*at.state, at.controller)
                    .map(|ship| ship.id.clone())
                    .into_iter()
                    .collect()
            }),
            each: Arc::new(move |ship: &str| {
                let ship = ship.to_string();
                let prompt = prompt.clone();
                jackioh_engine::lazy_part("launchThenDiscover", move |_ctx, _memo| EffectPart {
                    effects: launch_and_discover(&ship, &prompt, radiant, every),
                    memo: None,
                })
            }),
        })],
        Read::EachBuild => match dormant_starship_of(&*ctx.state, ctx.controller) {
            Some(ship) => launch_and_discover(&ship.id, &prompt, radiant, every),
            None => vec![],
        },
    }
}

/// `awaken` the Starship `ship`, launching it for nothing (R1839002, R1852003, R1852006), then the
/// Discover of the War Doctrine pool (R1857002, R3869001): all four with `every` (R5382011), else three.
fn launch_and_discover(ship: &str, prompt: &str, radiant: bool, every: bool) -> Vec<Effect> {
    let mut discover = json!({
        "step": PICKED,
        "query": crate::query::war_doctrines(),
        "prompt": prompt,
        "radiant": radiant,
    });
    if every {
        discover["count"] = json!(WAR_DOCTRINES);
    }
    vec![
        awaken(json_as(
            json!({ "target": { "of": "instance", "instanceId": ship } }),
        )),
        discover_from_catalog(json_as(discover)),
    ]
}

/// The resume step at `PICKED`: the pick cast free and counted as played (R70).
pub(crate) fn cast_the_pick(radiant: bool) -> Hook {
    hook(move |ctx| {
        let Some(picked) = chosen_options(ctx).into_iter().next() else {
            return vec![];
        };
        vec![cast_new(json_as(json!({ "def": picked, "radiant": radiant })))]
    })
}
