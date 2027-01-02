//! Which network each account was last heard from (SPEC §9.11, R10638001), so a game between two players on one
//! network stays out of the card statistics. In memory only: the sign-up limits' keyed hash of the address (R190),
//! never the address, and never written down. Apart from `seats`' networks, which are visitors' alone (R10639000).

use std::sync::Mutex;

use indexmap::IndexMap;

use crate::api::http::{UNKNOWN_CLIENT_ADDRESS, lock};

struct Heard {
    network: String,
    at: i64,
}

/// One per `App`.
#[derive(Default)]
pub struct Networks {
    heard: Mutex<IndexMap<String, Heard>>,
}

impl Networks {
    /// `profile` was heard from `address`, in its `rate_limit_address` form, whose hash is `network`. An unknown
    /// address is no network: two of them are not one.
    pub fn hear(&self, profile: &str, address: &str, network: &str, at: i64) {
        if address == UNKNOWN_CLIENT_ADDRESS {
            return;
        }
        let network = network.to_string();
        lock(&self.heard).insert(profile.to_string(), Heard { network, at });
    }

    /// Whether both were last heard from one network; not when either has not been heard.
    pub fn shared(&self, one: &str, other: &str) -> bool {
        let heard = lock(&self.heard);
        match (heard.get(one), heard.get(other)) {
            (Some(one), Some(other)) => one.network == other.network,
            _ => false,
        }
    }

    /// Lets go of every account last heard before `before` that is not `playing`.
    pub fn forget_idle(&self, before: i64, playing: impl Fn(&str) -> bool) {
        lock(&self.heard).retain(|profile, heard| heard.at >= before || playing(profile));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r10638001_a_network_is_forgotten_once_idle_and_out_of_a_game() {
        let networks = Networks::default();
        for profile in ["idle", "playing", "fresh"] {
            let at = if profile == "fresh" { 100 } else { 99 };
            networks.hear(profile, "203.0.113.7", "home", at);
        }
        assert!(networks.shared("idle", "playing") && networks.shared("playing", "fresh"));
        networks.forget_idle(100, |profile| profile == "playing");
        assert!(!networks.shared("idle", "playing"));
        assert!(networks.shared("playing", "fresh"));
        networks.forget_idle(100, |_| false);
        assert!(!networks.shared("playing", "fresh"));
    }

    #[test]
    fn r10638001_an_account_is_on_the_network_it_was_last_heard_from() {
        let networks = Networks::default();
        networks.hear("a", "203.0.113.7", "home", 0);
        networks.hear("b", "203.0.113.7", "home", 0);
        networks.hear("b", "203.0.113.8", "phone", 1);
        assert!(!networks.shared("a", "b"));
        networks.hear("b", UNKNOWN_CLIENT_ADDRESS, "home", 2);
        assert!(!networks.shared("a", "b"), "an unknown address is not heard");
    }
}
