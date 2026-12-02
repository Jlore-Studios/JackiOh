//! #492: an Embiggen card's two prices are offered exactly when both are affordable (SPEC §2.3, R81), and its owner's view
//! says what the embiggen price comes to. R81 puts the price in the `play` action `legalActions` lists: every play with
//! `embiggen: false`, and while B mana is there, again with `embiggen: true`. The client opens its price picker only off
//! that list (CLAUDE.md rule 7) and shows `embiggenCost`, which must be what the play charges: under Professor Curvature's
//! discount (R363), which reads the normal price A and so reaches B only with A (R5109000: B costs A's finished price plus
//! B − A), and AI Alignment Tax's surcharge (R455). The client half is `apps/web/src/game/embiggen-real.test.tsx`.

use std::sync::atomic::{AtomicU32, Ordering};

use jackioh_engine::config::GIGA_LANES;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::PlayerId::P1;
use jackioh_engine::zones::row_size;

use super::scenario;

fn embiggen_cards() -> Vec<(String, i32, i32)> {
    jackioh_cards::register_all();
    catalog::registered_catalog()
        .values()
        .filter_map(|def| match def.cost {
            CardCost::Embiggen { base, embiggen } => Some((def.id.clone(), base, embiggen)),
            _ => None,
        })
        .collect()
}

fn holding(def_id: &str, radiant: bool, mana: i32) -> Scenario {
    scenario(json!({
        "p1": { "hand": [{ "def": def_id, "radiant": radiant }], "mana": mana },
    }))
}

const CURVATURE: &str = "core-077";

const ALIGNMENT_TAX: &str = "classicplus-t-ai-07";

/// A Unit p1 can afford under the tax, so R82 never ends the taxed turn when the embiggen card's price passes `MAX_MANA` (R1857001).
const AFFORDABLE: &str = "core-008";

fn held(g: &Scenario, def_id: &str) -> String {
    g.hand(P1)
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id)
        .unwrap_or_else(|| panic!("p1 holds no {def_id}"))
}

fn offered(g: &Scenario, card: &str) -> Vec<(Option<ZoneChoice>, Option<bool>)> {
    plays_in(g.state(), P1, card)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { zone, embiggen, .. } => Some((zone, embiggen)),
            _ => None,
        })
        .collect()
}

fn zones_at(plays: &[(Option<ZoneChoice>, Option<bool>)], embiggened: bool) -> Vec<Option<ZoneChoice>> {
    plays
        .iter()
        .filter(|(_, price)| *price == Some(embiggened))
        .map(|(zone, _)| *zone)
        .collect()
}

/// R3546000: whether a GIGA card anchored at `zone` has its second lane in the row (`None` has no span to fit).
fn spans_fit(zone: Option<ZoneChoice>) -> bool {
    zone.is_none_or(|zone| zone.lane + GIGA_LANES - 1 <= row_size(zone.row))
}

static NONCE: AtomicU32 = AtomicU32::new(0);

fn listed_modes(g: &Scenario, card: &str) -> Option<Vec<String>> {
    plays_in(g.state(), P1, card)
        .into_iter()
        .find_map(|action| match action {
            ActionBody::Play { modes, .. } => Some(modes),
            _ => None,
        })
        .flatten()
}

/// The targets of the first play `legalActions` lists for p1's hand card (e.g. Stinkyscape+ #24's pick, R3557001).
fn listed_targets(g: &Scenario, card: &str) -> Option<Vec<Selection>> {
    plays_in(g.state(), P1, card)
        .into_iter()
        .find_map(|action| match action {
            ActionBody::Play { targets, .. } => Some(targets),
            _ => None,
        })
        .flatten()
}

fn play(g: &Scenario, card: &str, zone: Option<ZoneChoice>, embiggen: bool) -> ReduceResult {
    let nonce = NONCE.fetch_add(1, Ordering::Relaxed) + 1;
    let body = ActionBody::Play {
        instance_id: card.to_string(),
        zone,
        x: None,
        embiggen: Some(embiggen),
        equip: None,
        tributes: None,
        targets: listed_targets(g, card),
        modes: listed_modes(g, card),
        plague: None,
        face_down: None,
    };
    reduce(g.state(), &Action::new(body, P1, format!("embiggen-{nonce}")))
}

/// Whether playing `card` embiggened at `zone` lands it GIGA (R3546002; R3555001).
fn embiggens_into_giga(g: &Scenario, card: &str, zone: Option<ZoneChoice>) -> bool {
    let result = play(g, card, zone, true);
    result.error.is_none()
        && find_instance(&result.state, card).is_some_and(|instance| instance.giga == Some(true))
}

fn paid(result: &ReduceResult) -> Option<(i32, Option<bool>)> {
    result.events.iter().find_map(|event| match event {
        GameEvent::CardPlayed {
            cost_paid,
            embiggened,
            ..
        } => Some((*cost_paid, *embiggened)),
        _ => None,
    })
}

#[test]
fn r81_the_catalog_has_embiggen_cards_to_drive() {
    assert!(!embiggen_cards().is_empty());
}

#[test]
fn r81_with_mana_for_the_embiggen_price_every_embiggen_card_is_offered_at_both_prices_for_every_zone() {
    for (id, base, embiggen) in embiggen_cards() {
        for radiant in [false, true] {
            for mana in [embiggen, embiggen + 1] {
                let g = holding(&id, radiant, mana);
                let card = held(&g, &id);
                let plays = offered(&g, &card);
                let normal = zones_at(&plays, false);
                let bigger = zones_at(&plays, true);
                let what = format!("{id} (radiant {radiant}) with {mana} mana");
                assert!(!normal.is_empty(), "{what}: the normal price is offered");
                // R3546002, R3555001: a card that turns GIGA embiggened fills four zones, so its embiggen price is offered only where that span fits.
                let giga = bigger
                    .first()
                    .is_some_and(|zone| embiggens_into_giga(&g, &card, *zone));
                let expected: Vec<Option<ZoneChoice>> = normal
                    .iter()
                    .copied()
                    .filter(|zone| !giga || spans_fit(*zone))
                    .collect();
                assert_eq!(
                    bigger, expected,
                    "{what}: the embiggen price is offered for every zone the normal one is (GIGA: {giga})"
                );
                assert_eq!(
                    plays.len(),
                    normal.len() + bigger.len(),
                    "{what}: every play names its price"
                );

                let zone = normal[0];
                let small = play(&g, &card, zone, false);
                assert_eq!(small.error, None, "{what}: the normal play");
                assert_eq!(
                    paid(&small),
                    Some((base, Some(false))),
                    "{what}: the normal play pays A"
                );
                let big = play(&g, &card, zone, true);
                assert_eq!(big.error, None, "{what}: the embiggened play");
                assert_eq!(
                    paid(&big),
                    Some((embiggen, Some(true))),
                    "{what}: the embiggened play pays B"
                );
            }
        }
    }
}

#[test]
fn r81_with_mana_for_the_normal_price_only_every_embiggen_card_is_offered_at_that_price_alone() {
    for (id, base, embiggen) in embiggen_cards() {
        for radiant in [false, true] {
            for mana in base..embiggen {
                let g = holding(&id, radiant, mana);
                let card = held(&g, &id);
                let plays = offered(&g, &card);
                let what = format!("{id} (radiant {radiant}) with {mana} mana");
                assert!(!plays.is_empty(), "{what}: the normal price is offered");
                assert!(
                    plays.iter().all(|(_, embiggened)| *embiggened == Some(false)),
                    "{what}: only the normal price is offered, {plays:?}"
                );
                let zone = plays[0].0;
                assert!(
                    play(&g, &card, zone, true).error.is_some(),
                    "{what}: the embiggen price is refused"
                );
            }
        }
    }
}

#[test]
fn r81_without_mana_for_the_normal_price_no_embiggen_card_is_offered() {
    for (id, base, _) in embiggen_cards() {
        for radiant in [false, true] {
            let g = holding(&id, radiant, base - 1);
            assert!(
                offered(&g, &held(&g, &id)).is_empty(),
                "{id} (radiant {radiant}) with {} mana",
                base - 1
            );
        }
    }
}

fn shown(g: &Scenario, card: &str) -> (i32, Option<i32>) {
    let HandView::Cards(hand) = g.view(P1).you.hand else {
        panic!("p1 reads its own hand");
    };
    let view = hand
        .into_iter()
        .find(|view| view.instance_id == card)
        .expect("p1's view lists the card");
    (view.cost, view.embiggen_cost)
}

fn view_prices_are_charged(g: &Scenario, card: &str, normal: i32, embiggened: i32, what: &str) {
    assert_eq!(
        shown(g, card),
        (normal, Some(embiggened)),
        "{what}: the view's cost and embiggenCost"
    );
    let zone = zones_at(&offered(g, card), true)
        .first()
        .copied()
        .unwrap_or_else(|| panic!("{what}: the embiggen price is offered"));
    assert_eq!(
        paid(&play(g, card, zone, true)),
        Some((embiggened, Some(true))),
        "{what}: the embiggened play charges embiggenCost"
    );
    assert_eq!(
        paid(&play(g, card, zone, false)),
        Some((normal, Some(false))),
        "{what}: the normal play charges cost"
    );
}

/// Ends turns until p1's first turn after setup turn `from`; R82 may already have ended one, so it reads whose turn it is.
fn to_p1s_next_turn(g: &mut Scenario, from: i32) {
    while g.state().active != P1 || g.state().turn <= from {
        g.end_turn();
    }
}

#[test]
fn r81_every_embiggen_cards_view_shows_its_embiggen_price_as_it_stands_and_that_is_what_the_play_charges() {
    for (id, base, embiggen) in embiggen_cards() {
        for radiant in [false, true] {
            let what = format!("{id} (radiant {radiant}) unchanged");
            let g = holding(&id, radiant, embiggen);
            view_prices_are_charged(&g, &held(&g, &id), base, embiggen, &what);

            // The discount reaches the normal price (R65), floored at (0); R5109000: Embiggened is that plus the premium.
            let g = scenario(json!({
                "p1": { "hand": [{ "def": id, "radiant": radiant, "costMod": -1 }], "mana": embiggen },
            }));
            let what = format!("{id} (radiant {radiant}) at costMod -1");
            view_prices_are_charged(
                &g,
                &held(&g, &id),
                (base - 1).max(0),
                (base - 1).max(0) + (embiggen - base),
                &what,
            );
        }
    }
}

fn under_curvature(price: i32) -> i32 {
    if price >= 4 { price - 1 } else { price }
}

/// R363, R5109000: Curvature reads the normal price; A below (4) with B at (4)+ is discounted at neither.
#[test]
fn r363_r5109000_professor_curvature_reads_the_normal_price_and_the_embiggened_price_keeps_its_premium_and_the_view_says_so()
 {
    let cards = embiggen_cards();
    assert!(
        cards
            .iter()
            .any(|(_, base, embiggen)| *base < 4 && *embiggen >= 4),
        "the catalog holds an embiggen card with A below (4) and B at (4)+"
    );
    // Both prices are reached exactly when the normal one is (4)+, so M #81's (0) embiggen (2) is reached at neither.
    for (id, base, embiggen) in cards {
        for radiant in [false, true] {
            let mut g = scenario(json!({
                "p1": { "hand": [CURVATURE, { "def": id, "radiant": radiant }] },
            }));
            let from = g.state().turn;
            g.play(CURVATURE, json!({}));
            to_p1s_next_turn(&mut g, from);
            g.state_mut().players.p1.mana.current = embiggen;
            let what = format!("{id} (radiant {radiant}) under Professor Curvature");
            view_prices_are_charged(
                &g,
                &held(&g, &id),
                under_curvature(base),
                under_curvature(base) + embiggen - base,
                &what,
            );
        }
    }
}

#[test]
fn r455_ai_alignment_tax_raises_both_prices_and_the_view_says_so() {
    for (id, base, embiggen) in embiggen_cards() {
        for radiant in [false, true] {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "hand": [{ "def": id, "radiant": radiant }, AFFORDABLE] },
                "p2": { "hand": [ALIGNMENT_TAX] },
            }));
            let from = g.state().turn;
            g.play(ALIGNMENT_TAX, json!({}));
            to_p1s_next_turn(&mut g, from);
            g.state_mut().players.p1.mana.current = embiggen + 1;
            let what = format!("{id} (radiant {radiant}) under AI Alignment Tax");
            view_prices_are_charged(&g, &held(&g, &id), base + 1, embiggen + 1, &what);
        }
    }
}
