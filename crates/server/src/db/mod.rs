//! Persistence (SURFACE §11.1, §11.2): the `Db`/`Tx` enums (`store`), Postgres (`pg`), the fake
//! (`fake`), which managed Postgres it is on (`kind`) and the migration runner (`migrate`), laid out by SURFACE §1. `store`'s types are
//! re-exported so `db::Db`, `db::Profile` and the rest resolve as SURFACE §11.2 writes them.

pub mod amplify;
pub mod copy;
pub mod fake;
pub mod jlore;
pub mod kept_bans;
pub mod kind;
pub mod migrate;
pub mod pg;
pub mod stats_files;
pub mod store;
pub mod token;

pub use store::*;
