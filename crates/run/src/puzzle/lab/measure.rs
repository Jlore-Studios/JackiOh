use super::*;
use crate::config::*;
use crate::puzzle::Goal;
use crate::puzzle::generate::{GoalFamily, generate};
use crate::puzzle::Tier;
#[test]
#[ignore = "measure"]
fn measure() {
    jackioh_cards::register_all();
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let tier = match var("TIER").as_str() { "easy" => Tier::Easy, "medium" => Tier::Medium, "hof" => Tier::HallOfFame, _ => Tier::Hard };
    let family = match var("GOAL").as_str() { "lethal" => GoalFamily::Lethal, "clearBoard" => GoalFamily::ClearBoard, "clearAll" => GoalFamily::ClearAll, _ => GoalFamily::Win };
    let from: u32 = var("FROM").parse().unwrap(); let n: u32 = var("N").parse().unwrap();
    for i in from..from + n {
        let at = std::time::Instant::now();
        let made = generate(&format!("v9-{i}"), tier, family, jackioh_engine::catalog::catalog_version());
        let ms = at.elapsed().as_millis();
        match made {
            Ok(made) => println!("ROW {}", serde_json::json!({"ms": ms, "generated": made})),
            Err(refused) => println!("ROW {}", serde_json::json!({"ms": ms, "refused": refused.reason, "dropped": refused.dropped, "nodes": refused.nodes})),
        }
    }
}
