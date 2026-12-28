//! SPEC §8.10 Stinkyscape 89 Spice (R4410000, R5524000, R5524001, R1840005, R4154206, R4440001, R5347011,
//! R5347012, R1861000, R1853003, R7203006, R767000, R9455000). No Resource (`paysCredits`), the tag a label no rule
//! reads: played or discarded from hand it pays its quote in Credits as a Resource does (R2250001), the
//! Marketplace's while it is open (R1853002), else one draw in `HAND_SALE_PRICE`, braced in hand while open
//! (R3047004); an effect's cast pays nothing. Played, it Discovers (§6.3) a non-token card of any Stinkyscape
//! set (R7203006; `script_before_7203` keeps the first set alone): the pool names the sets, so R1420's gate
//! would not empty it (R380), and the Discover never offers its own card (R387). The pick goes to the hand
//! (§2.4's cap burning it), Radiant on the Radiant face. The Credits come first, after `cardPlayed`, then the
//! Discover (§10.5 step 4).

use jackioh_engine::effects::{add_to_hand, discover_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-089";

/// The one resume step: the Discover's answer comes back here (§10.6).
const PICKED: &str = "spice";

struct Pool {
    sets: &'static [&'static str],
    prompts: [&'static str; 2],
}

const POOL: Pool = Pool {
    sets: &["Stinkyscape", "Stinkyscape+", "Stinkyscape++"],
    prompts: [
        "Discover a Stinkyscape, Stinkyscape+ or Stinkyscape++ card",
        "Discover a Radiant Stinkyscape, Stinkyscape+ or Stinkyscape++ card",
    ],
};
const POOL_BEFORE_7203: Pool = Pool {
    sets: &["Stinkyscape"],
    prompts: ["Discover a Stinkyscape card", "Discover a Radiant Stinkyscape card"],
};

fn face(radiant: bool, pool: &'static Pool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            pays_credits: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| {
            let discover: DiscoverFromCatalogArgs = json_as(json!({
                "step": PICKED,
                "query": { "set": pool.sets },
                "prompt": pool.prompts[usize::from(radiant)],
                "radiant": radiant,
            }));
            vec![discover_from_catalog(discover)]
        })),
        resume: IndexMap::from([(
            PICKED,
            // A Discover's pick arrives as a `mode` selection carrying a catalog id (§10.6).
            hook(move |ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(
                    json!({ "defId": picked, "radiant": radiant }),
                ))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, &POOL),
        radiant: face(true, &POOL),
    }
}

/// R767000: before #7203 it Discovered from the first Stinkyscape set alone.
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: face(false, &POOL_BEFORE_7203),
        radiant: face(true, &POOL_BEFORE_7203),
    }
}

// S 89 Spice — SPEC §8.10 row 89, BUILD M12 row S 89 (R4410000).
#[cfg(test)]
mod tests {
    use jackioh_engine::effects::{cast, discard, discard_random, gain_market_credits};
    use crate::testing::*;

    use super::{ID, script_before_7203};

    const OPENING_CREDITS: i32 = 10;
    /// A Rare Resource, for comparing ranges (R1861000).
    const GELLIUM: &str = "stinkyscape-t-gellium";

    fn spice(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
            "p2": idle(),
        }))
    }

    fn spice_id(s: &Scenario) -> String {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("Spice in hand")
            .id
    }

    fn sales_listed(s: &Scenario) -> Vec<String> {
        legal_actions(s.state(), P1)
            .into_iter()
            .filter_map(|body| match body {
                ActionBody::MarketSell { instance_id } => Some(instance_id),
                _ => None,
            })
            .collect()
    }

    /// P1 gains `OPENING_CREDITS`, which opens the Marketplace (R1853000).
    fn open_marketplace(s: &mut Scenario) {
        run_as(
            s,
            gain_market_credits(json_as(json!({ "amount": OPENING_CREDITS }))),
            P1,
        );
    }

    /// The braces on Spice in P1's hand (R3047004).
    fn braces_on_spice(s: &Scenario) -> Option<Vec<PreviewValue>> {
        let id = spice_id(s);
        match s.view(P1).you.hand {
            HandView::Cards(cards) => cards
                .into_iter()
                .find(|card| card.instance_id == id)
                .expect("Spice in the view")
                .preview,
            HandView::Count { .. } => panic!("the owner reads their hand"),
        }
    }

    fn in_range(price: ResourcePrice, credits: i32) -> bool {
        (price.sell_min..=price.sell_max).contains(&credits)
    }

    /// Where the first event of `kind` sits among the last action's events.
    fn position_of(s: &Scenario, kind: GameEventType) -> usize {
        let kinds: Vec<GameEventType> = s.last_events().iter().map(GameEvent::event_type).collect();
        kinds
            .iter()
            .position(|each| *each == kind)
            .unwrap_or_else(|| panic!("no {kind:?} in {kinds:?}"))
    }

    /// The open prompt is shown to its caster and offers only cards (every option a Mode).
    fn assert_discover_of_cards(s: &Scenario) {
        let pending = s.state().pending.as_ref().expect("the Discover is open");
        assert_eq!(pending.player_id, P1, "shown to its caster");
        assert_eq!(s.prompt_modes().len(), pending.options.len(), "a Discover offers cards");
    }

    #[test]
    fn r7203006_discovers_among_three_cards_of_any_stinkyscape_set_never_spice() {
        let stinky = [SetName::Stinkyscape, SetName::StinkyscapePlus, SetName::StinkyscapePlusPlus];
        let mut later_sets = false;
        for seed in (0..10).map(|n| format!("spice-discover-{n}")) {
            let mut s = spice(&seed, false);
            s.play(ID, json!({}));
            assert_discover_of_cards(&s);
            let options = s.prompt_modes();
            assert_eq!(options.len(), 3, "{seed}");
            for id in &options {
                let def = card_def(id);
                assert!(stinky.contains(&def.set), "{seed}: {id}");
                later_sets |= def.set != SetName::Stinkyscape;
                assert!(!def.token, "{seed}: {id} is no token");
                assert_ne!(id, ID, "{seed}: never Spice");
            }
            s.answer(json!(options[0].clone()));
            let hand = s.hand(P1);
            assert_eq!(
                hand.last().map(|card| card.def_id.clone()),
                Some(options[0].clone())
            );
            assert!(!hand.last().expect("the pick").radiant);
        }
        assert!(later_sets, "some seed offers a Stinkyscape+ or Stinkyscape++ card");
    }

    #[test]
    fn r767000_the_kept_script_discovers_from_the_first_set_alone() {
        crate::under_kept(ID, script_before_7203(), || {
            for seed in (0..6).map(|n| format!("spice-kept-{n}")) {
                let mut s = spice(&seed, false);
                s.play(ID, json!({}));
                for id in s.prompt_modes() {
                    assert_eq!(card_def(&id).set, SetName::Stinkyscape, "{seed}: {id}");
                }
            }
        });
    }

    #[test]
    fn r4410000_r1861000_played_with_the_marketplace_open_it_pays_its_quote_then_discovers() {
        let mut s = spice("spice-play-open", false);
        open_marketplace(&mut s);
        let shown = braces_on_spice(&s).expect("its quote in braces");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].label, SELL_QUOTE_LABEL);
        let quote = shown[0].value;
        assert!(in_range(HAND_SALE_PRICE, quote), "{quote}");
        s.play(ID, json!({}));
        assert_eq!(market_credits_of(s.state(), P1), OPENING_CREDITS + quote);
        assert!(
            position_of(&s, GameEventType::CardPlayed) < position_of(&s, GameEventType::MarketCreditsChanged),
            "paid as the play is made"
        );
        assert_discover_of_cards(&s);
    }

    #[test]
    fn r4410000_closed_its_play_pays_a_draw_in_range() {
        for seed in (0..5).map(|n| format!("spice-play-closed-{n}")) {
            let mut s = spice(&seed, false);
            assert!(s.state().marketplace.is_none(), "{seed}");
            assert_eq!(braces_on_spice(&s), None, "{seed}: no quote while closed");
            s.play(ID, json!({}));
            let paid = market_credits_of(s.state(), P1);
            assert!(in_range(HAND_SALE_PRICE, paid), "{seed}: {paid}");
            assert!(s.state().marketplace.is_some(), "{seed}: the Credits opened it");
            assert_discover_of_cards(&s);
        }
    }

    #[test]
    fn r4410000_discarded_from_the_hand_it_pays_its_quote() {
        let mut s = spice("spice-discard", false);
        open_marketplace(&mut s);
        let quote = braces_on_spice(&s).expect("its quote")[0].value;
        let id = spice_id(&s);
        s.state_mut().players[P1].hand.retain(|card| card.def_id == ID);
        let events = run_as(&mut s, discard_random(json_as(json!({ "count": 1 }))), P1);
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::Discarded { instance_id, .. } if *instance_id == id
        )));
        assert_eq!(market_credits_of(s.state(), P1), OPENING_CREDITS + quote);
        assert!(s.pile(P1, "graveyard").iter().any(|card| card.id == id));
    }

    #[test]
    fn r4410000_radiant_it_pays_the_radiant_quote() {
        // Open: the Radiant face's quote, in its range.
        let mut s = spice("spice-radiant-open", true);
        open_marketplace(&mut s);
        let quote = braces_on_spice(&s).expect("its quote")[0].value;
        assert!(in_range(HAND_SALE_RADIANT_PRICE, quote), "{quote}");
        s.play(ID, json!({}));
        assert_eq!(market_credits_of(s.state(), P1), OPENING_CREDITS + quote);
        // Closed: a draw in the Radiant range.
        for seed in (0..5).map(|n| format!("spice-radiant-closed-{n}")) {
            let mut s = spice(&seed, true);
            s.play(ID, json!({}));
            let paid = market_credits_of(s.state(), P1);
            assert!(in_range(HAND_SALE_RADIANT_PRICE, paid), "{seed}: {paid}");
        }
    }

    #[test]
    fn r4410000_cast_by_an_effect_it_pays_nothing() {
        let mut s = spice("spice-cast", false);
        open_marketplace(&mut s);
        let id = spice_id(&s);
        let events = run_as(
            &mut s,
            cast(json_as(
                json!({ "target": { "of": "instance", "instanceId": id } }),
            )),
            P1,
        );
        assert!(
            events
                .iter()
                .any(|event| event.event_type() == GameEventType::CardPlayed),
            "it was cast"
        );
        assert_eq!(market_credits_of(s.state(), P1), OPENING_CREDITS, "a cast pays nothing");
    }

    #[test]
    fn r4410000_r1853003_it_is_never_sold_and_is_no_resource() {
        let mut s = spice("spice-no-sale", false);
        open_marketplace(&mut s);
        let id = spice_id(&s);
        assert!(sales_listed(&s).is_empty(), "no sale is listed");
        s.expect_refused_with(
            |s| {
                s.act(
                    ActionBody::MarketSell {
                        instance_id: id.clone(),
                    },
                    P1,
                    "sell the Spice",
                )
            },
            NOTHING_SELLS,
        );
        let card = s.hand(P1).into_iter().find(|card| card.id == id).expect("still in hand");
        assert!(!is_resource_card(s.state(), &card), "no Resource");
        assert!(!resource_def_ids().contains(&ID.to_string()), "no Resource roll gives it");
        let def = card_def(ID);
        assert_eq!(def.cost, CardCost::Fixed(1));
        assert_eq!(def.rarity, Rarity::Rare);
    }

    /// `percent` of `credits`, rounded to the nearest Credit, a half up (R4154206, R4440001).
    fn raised(credits: i32, percent: i32) -> i32 {
        (credits * percent + 50) / 100
    }

    /// R4154206, R4440001, R5347011: the range rose 25%, 15%, then 40% at each end, rounded to the nearest
    /// Credit, a half up: 3 to 10 (Radiant 6 to 20), 4 to 13, 5 to 15, 7 to 21 (Radiant 13 to 41).
    #[test]
    fn r5347011_r4440001_r4154206_it_pays_40_percent_more_than_issue_4440s_range() {
        let gellium = card_def(GELLIUM).resource.expect("Gellium's prices");
        let ends = |price: ResourcePrice| [price.sell_min, price.sell_max];
        let quarter = |price: ResourcePrice| ends(price).map(|end| raised(end, 125));
        assert_eq!(quarter(gellium.base), [4, 13]);
        assert_eq!(quarter(gellium.radiant), [8, 25]);
        let fifteen = |price: ResourcePrice| quarter(price).map(|end| raised(end, 115));
        assert_eq!(fifteen(gellium.base), [5, 15]);
        assert_eq!(fifteen(gellium.radiant), [9, 29]);
        assert_eq!(ends(HAND_SALE_PRICE), fifteen(gellium.base).map(|end| raised(end, 140)));
        assert_eq!(fifteen(gellium.radiant).map(|end| raised(end, 140)), [13, 41]);
        assert_eq!(ends(HAND_SALE_PRICE), [7, 21]);
    }

    /// R5524001: the Radiant face pays twice the base range, 14 to 42; the base keeps 7 to 21.
    #[test]
    fn r5524001_radiant_spice_pays_twice_the_base_range() {
        let ends = |price: ResourcePrice| [price.sell_min, price.sell_max];
        let doubled = ends(HAND_SALE_PRICE).map(|end| end * 2);
        assert_eq!(ends(HAND_SALE_RADIANT_PRICE), doubled);
        assert_eq!(ends(HAND_SALE_RADIANT_PRICE), [14, 42]);
    }

    /// R5524000: Spice carries the Resource tag, a label no rule reads: still no Resource, so no roll gives it.
    #[test]
    fn r5524000_it_carries_the_resource_tag_and_is_still_no_resource() {
        let def = card_def(ID);
        assert_eq!(def.tags, vec![Tag::Resource]);
        assert!(def.resource.is_none(), "no `resource` block");
        let rolled = resource_def_ids();
        assert!(!rolled.contains(&ID.to_string()), "no Resource roll gives it");
    }

    #[test]
    fn radiant_the_pick_is_radiant() {
        let mut s = spice("spice-radiant", true);
        s.play(ID, json!({}));
        assert_discover_of_cards(&s);
        let options = s.prompt_modes();
        s.answer(json!(options[0].clone()));
        let pick = s.hand(P1).last().cloned().expect("the pick");
        assert_eq!(pick.def_id, options[0]);
        assert!(pick.radiant);
    }

    /// Its quote in hand, and what `how` pays, with the Marketplace open.
    fn quoted_and_paid(radiant: bool, fused: bool, discarded: bool) -> (i32, i32) {
        let mut s = spice("spice-fused", radiant);
        run_as(&mut s, gain_market_credits(json_as(json!({ "amount": 10 }))), P1);
        let id = s.card(ID).id.clone();
        if fused {
            assert_ne!(s.fuse_in(id.as_str(), MENACE).def_id, ID);
        }
        let shown = preview_seen(&s, P1, &id);
        let quote = shown.iter().find(|(label, ..)| label == SELL_QUOTE_LABEL).expect("its quote").1;
        let held = market_credits_of(s.state(), P1);
        if discarded {
            let target = json!({ "target": { "of": "instance", "instanceId": id } });
            run_as(&mut s, discard(json_as(target)), P1);
        } else {
            s.play(id.as_str(), json!({}));
        }
        (quote, market_credits_of(s.state(), P1) - held)
    }

    #[test]
    fn r9455000_fused_it_pays_when_played_and_discarded_and_shows_its_quote() {
        for radiant in [false, true] {
            let plain = quoted_and_paid(radiant, false, false);
            assert!(plain.0 > 0 && plain.0 == plain.1, "{plain:?}");
            for discarded in [false, true] {
                let fused = quoted_and_paid(radiant, true, discarded);
                assert_eq!(fused, plain, "radiant {radiant}, discarded {discarded}");
            }
        }
    }
}
