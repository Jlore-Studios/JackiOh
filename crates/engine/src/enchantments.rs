//! Enchantments riding a card (B5 E39): lasting instructions on the instance, kept in every zone and past
//! R78's reset. Readers: `returnAfterResolve` (play step 7, the cost floor E15), `castOnDraw` (the draw,
//! §2.4), `targetEnemies` (a random cast's targets, E12), `trace` (`trace.rs`, R7767001),
//! `castOnDiscard` (`discard_cast.rs`, R7767003) and `overload` (R8341006). `bind` is
//! the one that ends as its card leaves the hand (R9686001).

use std::borrow::Borrow;

use serde::{Deserialize, Serialize};

use crate::state::CardInstance;
use crate::wire::Enchantment;

/// `Enchantment["kind"]` as the wire writes it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EnchantmentKind {
    #[serde(rename = "returnAfterResolve")]
    ReturnAfterResolve,
    #[serde(rename = "castOnDraw")]
    CastOnDraw,
    #[serde(rename = "targetEnemies")]
    TargetEnemies,
    #[serde(rename = "swapsBook")]
    SwapsBook,
    #[serde(rename = "trace")]
    Trace,
    #[serde(rename = "castOnDiscard")]
    CastOnDiscard,
    #[serde(rename = "disenchantDiscount")]
    DisenchantDiscount,
    #[serde(rename = "overload")]
    Overload,
    #[serde(rename = "bind")]
    Bind,
}

pub fn enchantment_kind(entry: &Enchantment) -> EnchantmentKind {
    match entry {
        Enchantment::ReturnAfterResolve { .. } => EnchantmentKind::ReturnAfterResolve,
        Enchantment::CastOnDraw => EnchantmentKind::CastOnDraw,
        Enchantment::TargetEnemies => EnchantmentKind::TargetEnemies,
        Enchantment::SwapsBook { .. } => EnchantmentKind::SwapsBook,
        Enchantment::Trace { .. } => EnchantmentKind::Trace,
        Enchantment::CastOnDiscard => EnchantmentKind::CastOnDiscard,
        Enchantment::DisenchantDiscount { .. } => EnchantmentKind::DisenchantDiscount,
        Enchantment::Overload { .. } => EnchantmentKind::Overload,
        Enchantment::Bind { .. } => EnchantmentKind::Bind,
    }
}

pub fn enchantments_of(instance: &CardInstance) -> &[Enchantment] {
    instance.enchantments.as_deref().unwrap_or(&[])
}

pub fn has_enchantment(instance: &CardInstance, kind: EnchantmentKind) -> bool {
    enchantments_of(instance)
        .iter()
        .any(|entry| enchantment_kind(entry) == kind)
}

/// Equal when every field agrees (SURFACE §4.4.3), so none is given twice.
fn same_enchantment(a: &Enchantment, b: &Enchantment) -> bool {
    a == b
}

/// B5 E39: put an enchantment on a card, through every zone (R78's reset keeps it, `zones::reset_instance`).
/// A duplicate is not added; two differing of a kind (two floors) both stay for their reader. Returns whether
/// it was gained (Classic+ #14 Forever&).
pub fn add_enchantment(instance: &mut CardInstance, enchantment: &Enchantment) -> bool {
    let held: Vec<Enchantment> = instance.enchantments.clone().unwrap_or_default();
    if held.iter().any(|entry| same_enchantment(entry, enchantment)) {
        return false;
    }
    let mut next = held;
    next.push(enchantment.clone());
    instance.enchantments = Some(next);
    true
}

/// R443: a copy's or Fuse's enchantments: its sources', once each, in order; `None` when none. A Bind is the
/// hand card's own (R9686001).
pub fn united_enchantments<I>(instances: I) -> Option<Vec<Enchantment>>
where
    I: IntoIterator,
    I::Item: Borrow<CardInstance>,
{
    let mut out: Vec<Enchantment> = Vec::new();
    for instance in instances {
        for entry in enchantments_of(instance.borrow()) {
            let bind = matches!(entry, Enchantment::Bind { .. });
            if !bind && !out.iter().any(|held| same_enchantment(held, entry)) {
                out.push(entry.clone());
            }
        }
    }
    if out.is_empty() { None } else { Some(out) }
}
