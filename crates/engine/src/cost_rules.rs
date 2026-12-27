//! Cost rules (docs/classic-sets.md B5 E15, SPEC §6.3 Cost, R65, R363, R455): price rungs and bans.
//!
//! A `CostRule` comes from a player modifier (AI Alignment Tax's is R48's timing turned outward) or a field
//! aura (`Script.cost_aura`, Classic #68, #77), which Degrade and Upgrade move (B3.4). The ladder (R455):
//! flat changes (R65's first), thresholds (R363), "costs (N)" sets, floors, 0. A cast is never refused (R70).
//! `mana.rs` imports this, never the reverse.

use indexmap::IndexSet;

use crate::config::GLITCH_DEF_ID;
use crate::script::{CostAura, CostAuraWhose, HookArgs};
use crate::state::{CardInstance, CostRule, GameState, ModifierExpiry, ModifierKind, PlayerModifier};
use crate::wire::{CardType, Enchantment, PLAYER_IDS, PlayerId, opponent_of};

/// A `costRule` modifier: id, expiry, rule.
#[derive(Clone, Debug, PartialEq)]
pub struct CostRuleModifier {
    pub id: String,
    pub expiry: ModifierExpiry,
    pub rule: CostRule,
}

impl CostRuleModifier {
    /// The modifier as a `costRule` one, if it is.
    pub fn of(modifier: &PlayerModifier) -> Option<CostRuleModifier> {
        match &modifier.kind {
            ModifierKind::CostRule { rule } => Some(CostRuleModifier {
                id: modifier.id.clone(),
                expiry: modifier.expiry.clone(),
                rule: rule.clone(),
            }),
            _ => None,
        }
    }
}

/// `price_rules_for`'s answer: the live modifiers and aura rules reaching a card.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PriceRules {
    pub mods: Vec<CostRuleModifier>,
    pub auras: Vec<CostAura>,
}

/// `climb_price_rules`'s answer: the price and the modifiers that changed it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ClimbedPrice {
    pub price: i32,
    pub used: Vec<String>,
}

// Matching

/// Whether a rule reaches this card: its types (none: all), Created only if it says (R4577003).
pub fn rule_reaches(state: &GameState, rule: &CostRule, card: &CardInstance) -> bool {
    // R4577003: a Created-cards rule skips a dealt card.
    if rule.created == Some(true) && !crate::query::is_created(card) {
        return false;
    }
    // R4592002: likewise for cards from the opponent's deck.
    if rule.from_opponents_deck == Some(true) && !crate::origin::started_in_opponents_deck(card) {
        return false;
    }
    // R9686005: one card's rule, whichever copy of it.
    if let Some(def_id) = &rule.def_id
        && crate::catalog::identity_of(&card.def_id) != def_id
    {
        return false;
    }
    match &rule.types {
        None => true,
        Some(types) if types.is_empty() => true,
        Some(types) => types.contains(&crate::alt_play::priced_type_of(state, card)),
    }
}

/// Whether an aura `source` controls reaches a card `player` would play.
fn whose_reaches(whose: CostAuraWhose, source: PlayerId, player: PlayerId) -> bool {
    if whose == CostAuraWhose::All {
        return true;
    }
    if whose == CostAuraWhose::Yours {
        player == source
    } else {
        player == opponent_of(source)
    }
}

/// Field cards acting in R68's walk: pile tops, carried Units (R446, R1824000), backrow; none dormant under a
/// Stack (§3.2, R13) or face-down (R1487000), §10.4 layer 5.
fn acting_permanents_with(state: &GameState, feature: crate::texts::Feature) -> Vec<&CardInstance> {
    let order: [PlayerId; 2] = if state.active == PlayerId::P1 {
        PLAYER_IDS
    } else {
        [PLAYER_IDS[1], PLAYER_IDS[0]]
    };
    order
        .into_iter()
        .flat_map(|player| {
            crate::zones::acting_with(state, player, crate::zones::StandingAt::ItsLane, feature)
        })
        // R1487000: face-down text sleeps.
        .filter(|card| !crate::preview::lasting_text_off(state, card))
        .collect()
}

/// E15: the field's aura rules and bans reaching `player`, whatever the card, in R68's walk; Vanilla lays none
/// (§6.3, R115).
pub fn cost_auras_over(state: &GameState, player: PlayerId) -> impl Iterator<Item = CostAura> {
    acting_permanents_with(state, crate::texts::Feature::cost_aura)
        .into_iter()
        .flat_map(move |source| {
            let script = crate::scripts::script_of(state, source);
            let laid = script.cost_aura.as_ref().map(|hook| {
                hook(HookArgs {
                    state,
                    self_: source,
                    radiant: source.radiant,
                })
            });
            laid.into_iter()
                .flatten()
                .filter(move |aura| whose_reaches(aura.whose, source.controller, player))
        })
}

/// E15: `cost_auras_over` whose rule reaches `player`'s card.
pub fn cost_auras_for(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<CostAura> {
    cost_auras_over(state, player)
        .filter(|aura| rule_reaches(state, &aura.rule, card))
        .collect()
}

/// R455: a card's price rules, `player`'s live `costRule` modifiers and the field's auras; bans aside.
pub fn price_rules_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    live: impl Fn(&PlayerModifier) -> bool,
) -> PriceRules {
    let mods: Vec<CostRuleModifier> = state.players[player]
        .mods
        .iter()
        .filter(|modifier| match &modifier.kind {
            ModifierKind::CostRule { rule } => live(modifier) && rule_reaches(state, rule, card),
            _ => false,
        })
        .filter_map(CostRuleModifier::of)
        .collect();
    let auras: Vec<CostAura> = cost_auras_for(state, player, card)
        .into_iter()
        .filter(|aura| aura.ban != Some(true))
        .collect();
    PriceRules { mods, auras }
}

/// R455: climb the rungs past R65's discounts; return the price and the modifiers that changed it (a
/// threshold only when met). The caller applies R363's Curvature, being R65's.
pub fn climb_price_rules(price: i32, rules: &PriceRules, curvature: impl Fn(i32) -> i32) -> ClimbedPrice {
    let mut used: IndexSet<String> = IndexSet::new();
    let mut all: Vec<(&CostRule, Option<&str>)> = Vec::new();
    for modifier in &rules.mods {
        all.push((&modifier.rule, Some(modifier.id.as_str())));
    }
    for aura in &rules.auras {
        all.push((&aura.rule, None));
    }
    let mut cost = price;
    // Flat rungs: adds with no threshold or floor.
    for (rule, id) in &all {
        let Some(amount) = rule.amount else {
            continue;
        };
        if rule.min_cost.is_some() || rule.floor.is_some() {
            continue;
        }
        cost += amount;
        if let Some(id) = id {
            used.insert((*id).to_string());
        }
    }
    // Threshold rungs, each on what the flat rungs left (R363).
    let before = cost;
    cost -= curvature(before);
    for (rule, id) in &all {
        let (Some(min_cost), Some(amount)) = (rule.min_cost, rule.amount) else {
            continue;
        };
        if before < min_cost {
            continue;
        }
        cost += amount;
        if let Some(id) = id {
            used.insert((*id).to_string());
        }
    }
    // R4577003: floored rungs in walk order, so a second stops at the same floor; a price already below
    // stays.
    for (rule, id) in &all {
        let (Some(floor), Some(amount)) = (rule.floor, rule.amount) else {
            continue;
        };
        let after = (cost + amount).max(cost.min(floor));
        if after != cost
            && let Some(id) = id
        {
            used.insert((*id).to_string());
        }
        cost = after;
    }
    // "Costs (N)": the lowest set beats every add.
    let mut set: Option<i32> = None;
    for (rule, id) in &all {
        let Some(set_to) = rule.set_to else {
            continue;
        };
        if let Some(min_cost) = rule.min_cost
            && before < min_cost
        {
            continue;
        }
        set = Some(match set {
            None => set_to,
            Some(lowest) => lowest.min(set_to),
        });
        if let Some(id) = id {
            used.insert((*id).to_string());
        }
    }
    if let Some(set) = set {
        cost = set;
    }
    ClimbedPrice {
        price: cost,
        used: used.into_iter().collect(),
    }
}

// The floor a card carries (E39 via E15)

/// Classic+ #14's floor ("can't cost less than (N)"), after every discount (E15, R455); the highest holds,
/// else 0.
pub fn cost_floor_of(card: &CardInstance) -> i32 {
    card.enchantments
        .iter()
        .flatten()
        .fold(0, |floor, entry| match entry {
            Enchantment::ReturnAfterResolve { floor: own } => floor.max(*own),
            _ => floor,
        })
}

// Bans (E15, R455)

/// E15, R455: why this play at this price is banned. Classic #68 Radiant reads its finished price (X
/// included), so §10.5 step 1 refuses it; a cast is not asked (R70).
pub fn why_play_banned(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    price: i32,
) -> Result<(), crate::state::EngineError> {
    // R675: no rule forbids a play of Glitch.
    if crate::catalog::identity_of(&card.def_id) == GLITCH_DEF_ID {
        return Ok(());
    }
    // R7767000: a Trace's X is paid only as the card it becomes.
    if crate::trace::never_played(state, card) {
        return Err(crate::state::EngineError::new(
            "this card can't be played as itself".to_string(),
        ));
    }
    if crate::bind::bound_turns(card).is_some() {
        return Err(crate::state::EngineError::new(
            crate::bind::BOUND_REASON.to_string(),
        ));
    }
    for aura in cost_auras_for(state, player, card) {
        if aura.ban != Some(true) {
            continue;
        }
        let min_cost = aura.rule.min_cost.unwrap_or(0);
        if price >= min_cost {
            return Err(crate::state::EngineError::new(format!(
                "you can't play ({min_cost})+ Cost cards now"
            )));
        }
    }
    Ok(())
}

// What the badge says (R169, R432's "(N) Cost" noun, "costs (N)" verb)

fn types_text(types: Option<&[CardType]>, plural: bool) -> String {
    let types = match types {
        Some(types) if !types.is_empty() => types,
        _ => {
            return if plural {
                "cards".to_string()
            } else {
                "card".to_string()
            };
        }
    };
    // "Trap" covers "Field Trap", so a list of both says one word.
    let shown: Vec<CardType> = types
        .iter()
        .copied()
        .filter(|card_type| !(*card_type == CardType::FieldTrap && types.contains(&CardType::Trap)))
        .collect();
    let words: Vec<String> = shown
        .iter()
        .map(|card_type| {
            if plural {
                format!("{card_type}s")
            } else {
                card_type.to_string()
            }
        })
        .collect();
    if words.len() == 1 {
        return words[0].clone();
    }
    let last = words.last().cloned().unwrap_or_else(|| "undefined".to_string());
    let head = &words[..words.len().saturating_sub(1)];
    format!("{} or {}", head.join(", "), last)
}

/// A rule's sentence, for one card ("next") or every card it reaches.
pub fn cost_rule_text(rule: &CostRule, next: bool) -> String {
    let plural = !next;
    let threshold = match rule.min_cost {
        None => String::new(),
        Some(min_cost) => format!("({min_cost})+ Cost "),
    };
    let from_opp = if rule.from_opponents_deck == Some(true) {
        " that started in your opponent's deck"
    } else {
        ""
    };
    // R9686005: one card by its name.
    let named = rule
        .def_id
        .as_deref()
        .and_then(|def_id| crate::catalog::find_def(None, def_id))
        .map(|def| def.name.clone());
    let plural = plural && named.is_none();
    let subject = format!(
        "{}{}{}{}{}",
        if next { "Your next " } else { "Your " },
        threshold,
        if rule.created == Some(true) {
            "Created "
        } else {
            ""
        },
        named.unwrap_or_else(|| types_text(rule.types.as_deref(), plural)),
        from_opp
    );
    let verb = if plural { "cost" } else { "costs" };
    if let Some(set_to) = rule.set_to {
        return format!("{subject} {verb} ({set_to})");
    }
    let amount = rule.amount.unwrap_or(0);
    let floor = rule
        .floor
        .map(|floor| format!(", but not less than ({floor})"))
        .unwrap_or_default();
    if amount < 0 {
        return format!("{subject} {verb} ({}) less{floor}", -amount);
    }
    format!("{subject} {verb} ({amount}) more{floor}")
}

/// An `enchantNextSpell` modifier's badge caption.
pub fn enchant_next_spell_label(enchantment: &Enchantment) -> String {
    match enchantment {
        Enchantment::ReturnAfterResolve { floor } => format!(
            "Your next Spell returns to your hand after it resolves (it can't cost less than ({floor}))"
        ),
        Enchantment::CastOnDraw => "Your next Spell gains Cast on draw".to_string(),
        Enchantment::TargetEnemies => {
            "Your next Spell aims at enemies when it harms and at your side when it helps".to_string()
        }
        Enchantment::SwapsBook { .. } => {
            "Your next Spell becomes a different Book at the end of your turn".to_string()
        }
        Enchantment::Trace { rarity, .. } => {
            format!("Your next Spell becomes a random {rarity} card at the end of your turn")
        }
        Enchantment::CastOnDiscard => "Your next Spell gains Cast on Discard".to_string(),
        Enchantment::DisenchantDiscount { amount, .. } => {
            format!("Your next Spell has \"Disenchant: The others cost ({amount}) less\"")
        }
        Enchantment::Overload { amount } => format!("Your next Spell has Overload ({amount})"),
        Enchantment::Bind { turns } => format!("Your next Spell is Bound ({turns})"),
    }
}
