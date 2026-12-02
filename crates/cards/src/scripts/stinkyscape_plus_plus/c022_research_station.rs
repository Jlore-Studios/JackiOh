//! Research Station (S++ #22): two Activates, add a Scanning Probe mk1 or mk2; one Durability.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-022";

const PROBE_MK1: &str = "stinkyscape-166";
const PROBE_MK2: &str = "stinkyscape-167";
const USES: i32 = 1;

fn add_probe(id: &str, label: &str, probe: &'static str, radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![add_to_hand(json_as(json!({ "defId": probe, "radiant": radiant })))]),
    }
}

fn station(radiant: bool) -> Script {
    let (mk1, mk2) = if radiant {
        (
            "Add a Radiant Scanning Probe mk1 to your hand",
            "Add a Radiant Scanning Probe mk2 to your hand",
        )
    } else {
        ("Add a Scanning Probe mk1 to your hand", "Add a Scanning Probe mk2 to your hand")
    };
    Script {
        activations: vec![
            add_probe("probeMk1", mk1, PROBE_MK1, radiant),
            add_probe("probeMk2", mk2, PROBE_MK2, radiant),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: station(false),
        radiant: station(true),
    }
}
