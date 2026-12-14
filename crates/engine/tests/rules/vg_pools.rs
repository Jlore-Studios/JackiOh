//! Vainglorious random pools on `vg-pool-` fixtures: the cards sharing a tag with a given card (B13,
//! R5865307).

use jackioh_engine::catalog::query_whole;
use jackioh_engine::query::{shares_a_tag_query, tags_of};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// Human and Felinor: the card the pool is drawn for (VG #87.1 Reforger's target).
const BOTH: &str = "vg-pool-both";
const HUMAN: &str = "vg-pool-human";
const FELINOR: &str = "vg-pool-felinor";
const FRUIT: &str = "vg-pool-fruit";
const TAGLESS: &str = "vg-pool-tagless";

fn card(index: u32, id: &str, tags: Value) -> CardDef {
    let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG pool fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": tags,
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn board() -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for (index, id, tags) in [
        (5865307, BOTH, json!(["Human", "Felinor"])),
        (5865308, HUMAN, json!(["Human"])),
        (5865309, FELINOR, json!(["Felinor"])),
        (5865310, FRUIT, json!(["Fruit"])),
        (5865311, TAGLESS, json!([])),
    ] {
        catalog.insert(id.to_string(), card(index, id, tags));
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_catalog(catalog);
    register_scripts(scripts);
    let mut s = scenario(json!({
        "seed": "vg-pool",
        "p1": { "field": [BOTH, TAGLESS, FRUIT] },
        "p2": {},
    }));
    s.state_mut().players[P2].auto_end_turn = Some(false);
    s
}

fn pool_for(s: &Scenario, def: &str) -> Option<Vec<String>> {
    let card = s.card(def);
    shares_a_tag_query(s.state(), &card).map(|query| {
        query_whole(&query)
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    })
}

mod r5865307_cards_sharing_a_tag {
    use super::*;

    #[test]
    fn r5865307_any_shared_tag_counts_and_the_card_itself_never() {
        let s = board();
        let pool = pool_for(&s, BOTH).expect("a tagged card has a pool");
        assert!(pool.contains(&HUMAN.to_string()));
        assert!(pool.contains(&FELINOR.to_string()));
        assert!(!pool.contains(&BOTH.to_string()));
        assert!(!pool.contains(&FRUIT.to_string()));
        assert!(!pool.contains(&TAGLESS.to_string()));
        let source = s.card(BOTH);
        for id in &pool {
            let def = registered_catalog().get(id).expect("in the catalog").clone();
            assert!(
                def.tags
                    .iter()
                    .any(|tag| tags_of(s.state(), &source).contains(tag)),
                "{id}"
            );
        }
    }

    #[test]
    fn r5865307_a_tagless_card_has_no_pool() {
        let s = board();
        assert_eq!(pool_for(&s, TAGLESS), None);
    }

    #[test]
    fn r5865307_a_given_tag_counts() {
        let mut s = board();
        let fruit = s.card(FRUIT).id.clone();
        if let Some(card) = jackioh_engine::state::find_instance_mut(s.state_mut(), &fruit) {
            card.granted_tags = Some(vec![json_as(json!("Human"))]);
        }
        let pool = pool_for(&s, FRUIT).expect("pooled");
        assert!(pool.contains(&HUMAN.to_string()));
        assert!(pool.contains(&BOTH.to_string()));
        assert!(!pool.contains(&FRUIT.to_string()));
    }
}
