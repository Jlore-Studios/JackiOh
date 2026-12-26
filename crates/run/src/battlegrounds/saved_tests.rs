//! What a host may do with a state it saved: read it back, and ask whether this build still knows it all.

use super::testing::{Lobby, botted};
use super::{BgHeld, BgState, bg_knows};

/// A lobby some rounds in, its bots' boards, hands and augments in it.
fn grown() -> Lobby {
    let mut lobby = botted("saved", 4);
    while lobby.state.round < 5 {
        lobby.bot_step();
    }
    lobby
}

#[test]
fn a_state_missing_a_field_reads_it_as_its_default() {
    let lobby = grown();
    let whole = serde_json::to_value(&lobby.state).expect("json");
    assert_eq!(
        serde_json::from_value::<BgState>(whole.clone()).expect("a state"),
        lobby.state
    );
    for (at, _) in whole.as_object().expect("a state") {
        let mut older = whole.clone();
        older.as_object_mut().expect("a state").remove(at);
        serde_json::from_value::<BgState>(older).unwrap_or_else(|error| panic!("without {at}: {error}"));
    }
    for (at, _) in whole["seats"][0].as_object().expect("a seat") {
        let mut older = whole.clone();
        for seat in older["seats"].as_array_mut().expect("seats") {
            seat.as_object_mut().expect("a seat").remove(at);
        }
        serde_json::from_value::<BgState>(older).unwrap_or_else(|error| panic!("without {at}: {error}"));
    }
    // One a build before it lacked, and the rest untouched.
    let mut older = whole.clone();
    older["seats"][0]
        .as_object_mut()
        .expect("a seat")
        .remove("nextUid");
    let mut wanted = lobby.state.clone();
    wanted.seats[0].next_uid = 0;
    assert_eq!(serde_json::from_value::<BgState>(older).expect("a state"), wanted);
}

#[test]
fn a_host_asks_whether_this_build_still_has_what_a_lobby_holds() {
    let lobby = grown();
    let content = &lobby.content;
    assert!(bg_knows(&lobby.state, content));
    let gone = |change: &dyn Fn(&mut BgState)| {
        let mut state = lobby.state.clone();
        change(&mut state);
        assert!(!bg_knows(&state, content));
    };
    gone(&|state| state.seats[0].bot = Some(0));
    let unknown = || "bg-gone".to_string();
    gone(&|state| {
        state.pool.insert(unknown(), 1);
    });
    gone(&|state| state.seats[0].hero = Some(unknown()));
    gone(&|state| {
        state.seats[1].hero = None;
        state.seats[1].hero_offer = vec![unknown()];
    });
    gone(&|state| state.seats[1].shop.units[0].id = unknown());
    gone(&|state| state.seats[1].foe_units.push(unknown()));
    gone(&|state| {
        state.seats[0].augments.push(BgHeld {
            id: unknown(),
            ..BgHeld::default()
        });
    });
    // A count of a rule its augment no longer has.
    gone(&|state| {
        state.seats[0].augments.push(BgHeld {
            id: "bg-aug-extra-shelf".into(),
            counts: [(9, 1)].into(),
        });
    });
    gone(&|state| {
        let fielded = state.seats[2].fielded.as_mut().expect("it has fought");
        fielded.warband.units[0].card = unknown();
    });
    gone(&|state| {
        state.seats[3].next_combat.push(super::BgEffect::Add {
            card: unknown(),
            n: 1,
        });
    });
}
