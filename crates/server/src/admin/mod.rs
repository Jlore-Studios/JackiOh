//! The dev dashboard (SPEC §14.10, §14.13; issue #3074): what only a dev account may use and,
//! on a strict server, only with the two-step code (R3074000). Its app is gone and nothing public
//! reaches `api::admin`'s routes, which stay (R9312000); `api::dev`'s are the Dev tools panel's. This
//! module holds what both keep: [`store`], the audit of every dev and admin action (R3074000), the
//! hand-set ratings and their ledger (R3074001) and the news posts (R3074003), migration 0080's; and [`daily`], the
//! figures by day (R6026000), migration 0111's, [`peaks`] (R6081000) and [`accounts`], the newest accounts and
//! the synthetic mark (R9898000), migration 0140's.

pub mod accounts;
pub mod daily;
pub mod peaks;
pub mod store;
