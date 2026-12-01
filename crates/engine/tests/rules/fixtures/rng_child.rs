//! The rng child (BUILD M1-T2): `count` draws from (seed, cursor), proving a resumed cursor replays them.
//! Tests read no environment (SURFACE §3), so the child is a function of its arguments returning stdout.

use jackioh_engine::testkit::*;

/// Its stdout: `count` draws from `create_rng(seed, cursor)`, then the cursor.
pub fn rng_child(args: &[&str]) -> String {
    let seed = args.first().copied().unwrap_or("");
    let cursor_arg = args.get(1).copied().unwrap_or("0");
    let count_arg = args.get(2).copied().unwrap_or("1");
    let mut rng = create_rng(seed, number_of(cursor_arg) as u32);
    let draws: Vec<f64> = (0..number_of(count_arg) as usize).map(|_| rng.next()).collect();
    // By hand, to keep `draws` before `cursor`: serde_json's map would sort them.
    format!(
        "{{\"draws\":{},\"cursor\":{}}}",
        serde_json::to_string(&draws).expect("draws serialize"),
        rng.cursor()
    )
}

/// An argument as a whole number, else 0.
fn number_of(text: &str) -> f64 {
    match text.trim().parse::<f64>() {
        Ok(value) if value.is_finite() && value >= 0.0 => value.trunc(),
        _ => 0.0,
    }
}
