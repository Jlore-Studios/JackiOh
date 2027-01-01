//! The server's ported tests: the shared test support: `deps` (part 18; its test `App`, `test_app`, apart), `engine` and `socket` (part 19).
//! Written once by part 1 (SURFACE §1). `store` (#1491) holds the helpers every test file used to copy.

pub mod bg_puzzles;
pub mod common;
pub mod deps;
pub mod engine;
pub mod puzzles;
pub mod socket;
pub mod solved_puzzle;
pub mod store;
pub mod test_app;
pub mod turnstile;
