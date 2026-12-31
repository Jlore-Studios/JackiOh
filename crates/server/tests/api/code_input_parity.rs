//! R191: the server reads a typed or pasted code as the client does, through the engine's one shared reading.

use serde_json::Value;

use jackioh_server::api::crypto::{is_well_formed_code, normalize_code};

#[test]
fn r191_the_server_reads_every_row_of_the_shared_table_as_the_client_does() {
    let table: Vec<Value> =
        serde_json::from_str(include_str!("../../../engine/tests/fixtures/code-input-cases.json"))
            .expect("the shared table is an array of rows");
    // The table's codes are all as long as its first row's.
    let length = table[0]["canonical"].as_str().expect("the first row holds a code").len();
    let mut read = 0;
    for row in &table {
        let normalized = normalize_code(row["input"].as_str().expect("an input"));
        match row["canonical"].as_str() {
            Some(canonical) => {
                assert_eq!(normalized, canonical, "{}", row["name"]);
                assert!(is_well_formed_code(&normalized, length), "{}", row["name"]);
                read += 1;
            }
            None => assert!(!is_well_formed_code(&normalized, length), "{}", row["name"]),
        }
    }
    assert!(read > 0 && read < table.len(), "both kinds of row: {read} of {}", table.len());
}
