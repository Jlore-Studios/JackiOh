//! VG #191 Vain Crystal's Infusion level (SPEC §8.16 VG #191, R2206000): the memory key its Cry writes,
//! the levels it holds, and a summon of a Crystal at a level without its Cry, so no Health is lost (VG #192's
//! first entry).

use jackioh_engine::prelude::*;

/// The Crystal's definition.
pub const VAIN_CRYSTAL: &str = "vainglorious-191";
/// The memory key of the Crystal's level, an index: `NONE`, `FORTY`, `EIGHTY` or `ALL`. A Crystal that
/// remembers none stands at `NONE`.
pub const INFUSION: &str = "infusion";
/// The four levels, in the Crystal's printed order.
pub const NONE: usize = 0;
pub const FORTY: usize = 1;
pub const EIGHTY: usize = 2;
pub const ALL: usize = 3;

/// A Vain Crystal summoned at `level` (leftmost free zone, R64), its Cry not run, so its controller
/// loses no Health; Radiant when `radiant`.
pub fn summon_crystal_at(level: usize, radiant: bool) -> Effect {
    summon(SummonArgs {
        def_id: Some(VAIN_CRYSTAL.to_string()),
        radiant: radiant.then_some(true),
        memory: Some(IndexMap::from([(INFUSION.to_string(), json!(level))])),
        ..SummonArgs::default()
    })
}
