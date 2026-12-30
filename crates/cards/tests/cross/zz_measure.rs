use super::scenario;
use jackioh_engine::testkit::*;
use std::time::Instant;
#[test]
fn zz_measure() {
    jackioh_cards::register_all();
    let mut handles = vec![];
    for seed in std::env::var("SEEDS").unwrap().split(',').map(|s| s.parse::<u32>().unwrap()) {
        handles.push(std::thread::spawn(move || {
        let lib: Vec<&str> = vec!["core-008"; 40];
        let s = scenario(json!({"seed": format!("measure-{seed}"),
            "p1": {"hand": ["stinkyscapeplus-t-the-enigmata"], "library": lib, "mana": 5, "health": 30},
            "p2": {"library": lib, "health": 30}}));
        let mut state = s.state().clone();
        let mut worst;
        let mut action = Some(Action::new(legal_actions(&state, PlayerId::P1).into_iter().find(|b| matches!(b, ActionBody::Play{..})).unwrap(), PlayerId::P1, "m0".to_string()));
        let mut n = 0;
        while let Some(a) = action.take() {
            let t = Instant::now();
            let plain = jackioh_engine::reduce(&state, &a);
            let t_plain = t.elapsed().as_millis();
            let t = Instant::now();
            let w = jackioh_engine::reduce_watched(&state, &a, &PLAYER_IDS[..std::env::var("SEATS").unwrap().parse().unwrap()]);
            let t_w = t.elapsed().as_millis();
            assert!(w.error.is_none(), "{:?} {n}", w.error);
            
            let t = Instant::now();
            let view = jackioh_engine::view_for(&w.state, PlayerId::P1);
            let t_v = t.elapsed().as_millis();
            let bytes = serde_json::to_string(&view.trail).unwrap().len();
            let all = serde_json::to_string(&view).unwrap().len();
            let casts = w.events.iter().filter(|e| matches!(e, GameEvent::CardResolved{..})).count();
            if w.events.len() >= 30 { worst = (w.events.len(), view.trail.len(), casts, t_plain, t_w, bytes, t_v); 
              eprintln!("seed {seed}: events {} steps {} casts {} plain {}ms watched {}ms trail {}B of {}B view {}ms", worst.0, worst.1, worst.2, worst.3, worst.4, worst.5, all, worst.6);
              std::fs::write(format!("/tmp/k/trail-{seed}.json"), serde_json::to_string(&view.trail).unwrap()).unwrap();
            }
            state = w.state;
            n += 1;
            if n > 60 || state.result.is_some() { break; }
            if let Some(p) = &state.pending {
                let who = p.player_id;
                let body = legal_actions(&state, who).into_iter().next().unwrap();
                action = Some(Action::new(body, who, format!("m{n}")));
            }
        }
        }));
    }
    for h in handles { h.join().unwrap(); }
}
