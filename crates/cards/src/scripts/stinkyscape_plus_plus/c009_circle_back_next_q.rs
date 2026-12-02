//! Circle Back Next Q (S++ #9): face-up permanents go Dormant.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-009";

fn circle_back(side: ScopeSide) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![dormant_all(DormantAllArgs {
                scope: BoardScope {
                    side: Some(side),
                    rows: Some(vec![Row::Units, Row::Backrow]),
                    ..BoardScope::default()
                },
                turns: param(&*ctx, "turns"),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: circle_back(ScopeSide::Any),
        radiant: circle_back(ScopeSide::Enemy),
    }
}
