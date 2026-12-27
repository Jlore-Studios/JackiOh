//! What a host may do with a state it saved: read it back, and ask whether this build still knows it all.

use jackioh_engine::state::StarshipPieceRecord;

use super::testing::{Lobby, botted};
use super::{
    BgCard, BgFind, BgFindTo, BgHeld, BgLater, BgPace, BgState, bg_content_version, bg_knows, bg_resumes,
};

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
    // Saved before a lobby had a pace and a bot could say it is one (R9258001, R9258002).
    let mut slow = whole;
    slow["pace"] = "slow".into();
    slow["seats"][0]["saysBot"] = true.into();
    let read = serde_json::from_value::<BgState>(slow.clone()).expect("a state");
    assert_eq!((read.pace, read.seats[0].says_bot), (BgPace::Slow, true));
    slow.as_object_mut().expect("a state").remove("pace");
    slow["seats"][0]
        .as_object_mut()
        .expect("a seat")
        .remove("saysBot");
    assert_eq!(
        serde_json::from_value::<BgState>(slow).expect("a state"),
        lobby.state
    );
}

#[test]
fn a_fight_saved_without_its_parts_still_loads() {
    let mut lobby = grown();
    while !lobby.state.fights.iter().any(|fight| fight.parts.is_some()) {
        lobby.bot_step();
    }
    let mut older = serde_json::to_value(&lobby.state).expect("json");
    let mut wanted = lobby.state.clone();
    for fight in older["fights"].as_array_mut().expect("fights") {
        fight.as_object_mut().expect("a fight").remove("parts");
    }
    for fight in &mut wanted.fights {
        fight.parts = None;
    }
    assert_eq!(serde_json::from_value::<BgState>(older).expect("a state"), wanted);
}

#[test]
fn r9255004_an_older_save_reads_a_find_as_one_for_the_hand() {
    let mut lobby = Lobby::new("older-find", 2);
    lobby.give(0, "bg-runt");
    lobby.with(|table| {
        let options = vec![table.take(0, "bg-runt")];
        let to = BgFindTo::Shop;
        table.seat_mut(0).finds = vec![BgFind { options, to }];
    });
    let mut older = serde_json::to_value(&lobby.state).expect("json");
    let seat = &mut older["seats"][0];
    assert!(
        seat["finds"][0]
            .as_object_mut()
            .expect("a find")
            .remove("to")
            .is_some()
    );
    assert!(
        seat["hand"][0].get("vanilla").is_none(),
        "nothing is written of what is not so"
    );
    let read = serde_json::from_value::<BgState>(older).expect("a state");
    assert_eq!(read.seats[0].finds[0].to, BgFindTo::Hand);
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
    gone(&|state| {
        state.seats[1].shop.units[0].worn.push(super::BgWorn {
            id: unknown(),
            ..super::BgWorn::default()
        });
    });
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
        let card = state.seats[2].board.iter_mut().flatten().next().expect("a Unit");
        card.eaten = Some(super::BgMeal {
            id: unknown(),
            radiant: false,
        });
    });
    gone(&|state| {
        let fielded = state.seats[2].fielded.as_mut().expect("it has fought");
        fielded.warband.starship.push(StarshipPieceRecord {
            def_id: unknown(),
            ..StarshipPieceRecord::default()
        });
    });
    gone(&|state| {
        state.seats[3].next_combat.push(super::BgEffect::Add {
            card: unknown(),
            n: 1,
        });
    });
}

#[test]
fn r9256003_a_changed_content_resumes_only_a_lobby_that_counts_nothing() {
    let lobby = grown();
    let content = &lobby.content;
    let version = bg_content_version(content);
    assert_eq!(
        version,
        bg_content_version(&super::bg_content()),
        "one content, one name"
    );
    let mut changed = content.clone();
    changed
        .spells
        .values_mut()
        .next()
        .expect("a spell")
        .text
        .push('!');
    assert_ne!(version, bg_content_version(&changed));

    let mut plain = lobby.state.clone();
    for seat in &mut plain.seats {
        seat.power_counts.clear();
        seat.later.clear();
        seat.next_combat.clear();
        for held in &mut seat.augments {
            held.counts.clear();
        }
        for card in seat
            .hand
            .iter_mut()
            .chain(seat.board.iter_mut().flatten())
            .chain(seat.backrow.iter_mut().flatten())
            .chain(&mut seat.shop.units)
        {
            card.counts.clear();
        }
    }
    assert!(bg_resumes(&plain, &version, content));
    assert!(bg_resumes(&plain, "another", content), "nothing held by place");

    let counted = content
        .units
        .values()
        .find_map(|unit| {
            let at = unit
                .rules
                .iter()
                .position(|rule| rule.every.is_some() || rule.once.is_some())?;
            Some(BgCard {
                uid: 999,
                id: unit.id.clone(),
                counts: [(at, 1)].into(),
                ..BgCard::default()
            })
        })
        .expect("a Unit that counts");
    let holds = |change: &dyn Fn(&mut BgState)| {
        let mut state = plain.clone();
        change(&mut state);
        assert!(bg_resumes(&state, &version, content), "the same content");
        assert!(!bg_resumes(&state, "another", content), "another content");
    };
    holds(&|state| state.seats[1].hand.push(counted.clone()));
    holds(&|state| state.seats[2].later.push(BgLater::default()));
    holds(&|state| {
        state.seats[3]
            .next_combat
            .push(super::BgEffect::NextCombat { effects: Vec::new() });
    });

    // What this build lacks voids it whatever the version says.
    let mut gone = plain.clone();
    gone.seats[0].hero = Some("bg-gone".into());
    assert!(!bg_resumes(&gone, &version, content));
}

#[test]
fn r9249005_a_fight_saved_without_who_attacked_reads_as_nobody() {
    let mut fought = grown();
    while fought.state.fights.is_empty() {
        assert!(fought.bot_step());
    }
    let mut older = serde_json::to_value(&fought.state).expect("json");
    for fight in older["fights"].as_array_mut().expect("fights") {
        fight.as_object_mut().expect("a fight").remove("attacked");
    }
    let read = serde_json::from_value::<BgState>(older).expect("a state");
    assert_eq!(read.fights[0].attacked, <[Vec<i32>; 2]>::default());
}
