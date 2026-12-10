//! Pick N different entries of a list (Meditative #49.1 YileGPT Prime, MD-C23): Call to Chaos's Radiant draw
//! (R423) as a verb. N different entries (R60), rolled as the effect resolves, done in list order and named
//! first (R436); N at or past the length does all, drawing nothing.
//!
//! Rolling at resolution keeps a replay that stops on a prompt in step (§10.7). The picked indices are the
//! part's memo, so resuming rolls nothing twice; the announcement heads the part, so a resumed part never
//! repeats it (R436).

use serde_json::json;

use crate::resolve::lazy_part;
use crate::script::{Effect, EffectPart, Memo};
use crate::subsystems::call_to_chaos::announce_chaos;

/// One entry: the printed clause the roll names, and its effects.
#[derive(Clone)]
pub struct RandomEntry {
    pub label: String,
    pub effects: Vec<Effect>,
}

/// `doRandomEntries`' argument.
#[derive(Clone)]
pub struct DoRandomEntriesArgs {
    pub entries: Vec<RandomEntry>,
    pub count: i32,
}

/// A roll kept across a pause, read defensively (it came through JSON).
fn picked_indices(memo: &Memo) -> Option<Vec<usize>> {
    let list = memo.as_ref()?.as_array()?;
    Some(
        list.iter()
            .filter_map(|index| index.as_u64().map(|index| index as usize))
            .collect(),
    )
}

/// Do `count` different entries of `entries`.
pub fn do_random_entries(args: DoRandomEntriesArgs) -> Effect {
    lazy_part("doRandomEntries", move |ctx, memo| {
        let picked: Vec<usize> = match picked_indices(memo) {
            Some(indices) => indices
                .into_iter()
                .filter(|index| *index < args.entries.len())
                .collect(),
            None => {
                let len = args.entries.len();
                let n = args.count.max(0) as usize;
                if n >= len {
                    // MD-C23: every entry, no draw.
                    (0..len).collect()
                } else {
                    let mut left: Vec<usize> = (0..len).collect();
                    let mut drawn = Vec::with_capacity(n);
                    for _ in 0..n {
                        let at = ctx.sink.rng.int(left.len() as i32) as usize;
                        if at < left.len() {
                            drawn.push(left.remove(at));
                        }
                    }
                    drawn.sort();
                    drawn
                }
            }
        };
        // R436: announced first; R4707000: with the picks' places, unless all were done.
        let place = |at: usize| i32::try_from(at).unwrap_or(i32::MAX);
        let roll = (picked.len() < args.entries.len()).then(|| {
            (
                picked.iter().map(|at| place(*at)).collect(),
                place(args.entries.len()),
            )
        });
        let mut effects = vec![announce_chaos(
            "doRandomEntries:announce",
            picked
                .iter()
                .map(|index| args.entries[*index].label.clone())
                .collect(),
            roll,
        )];
        for index in &picked {
            effects.extend(args.entries[*index].effects.clone());
        }
        EffectPart {
            effects,
            memo: Some(json!(picked)),
        }
    })
}
