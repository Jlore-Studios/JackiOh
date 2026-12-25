//! Battlegrounds: the eight-player auto-battler. `combat` is one round's fight between two boards, played by
//! the engine alone (`jackioh_engine::skirmish`).

pub mod combat;

#[cfg(test)]
mod combat_tests;
