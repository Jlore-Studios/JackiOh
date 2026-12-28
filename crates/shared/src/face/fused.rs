//! What a fused definition is made of, for how its face reads (R3045000, issue #3045). The engine's Fuse
//! (`crates/engine/src/subsystems/fuse.rs` `build_def`) names a card something was fused into for that card
//! (R9157000), its text the ingredients' joined; its face prints the kept card's own text and lists what went
//! in (`equipped_of`). A card fused together is a Fused token and prints the joined text (R9157001).
//! Presentation only (CLAUDE.md rule 7). The web's art code (`apps/web/src/cards/fused.ts`) walks an id the
//! same way.

use std::str::FromStr;

use indexmap::IndexMap;
use jackioh_engine::catalog::{fused_head_len, fused_id_specs, identity_of};
use jackioh_engine::wire::{CardDef, FusedIngredient, KeywordKind, Tag};

use crate::config::keyword_line_rank;

/// The Dormant Starship's catalog id (Stinkyscape, R1852000); `tests/face.rs` holds both to the catalog's.
pub const DORMANT_STARSHIP_ID: &str = "stinkyscape-t-dormant-starship";
pub const DORMANT_STARSHIP_NAME: &str = "Dormant Starship";

/// What the Fuse joins its ingredients' texts with (`fuse.rs` `fused_face`), and a Chinese face its table's.
pub(crate) const FUSED_LINE: &str = "\n";

/// The part a language's template for a Fused token's name fills (R9596000).
pub(crate) const FUSED_NAME: &str = "word";

/// The catalog cards a definition is made of, in ingredient order, a fusion of fusions walked to its leaves:
/// `[id]` for a card that is no fusion. `listed` answers the ingredient ids a definition the reader holds
/// lists (R468); one it does not hold (the view carries the definitions its cards name, R243, not those
/// inside them) is read from its readable id (R179). `None` when a digest hides some (R468), or a definition
/// lists itself.
pub fn fused_parts(
    id: &str,
    listed: &dyn Fn(&str) -> Option<Vec<String>>,
    inside: &[String],
) -> Option<Vec<String>> {
    let marked =
        |id: &str| listed(id).map(|ingredients| ingredients.into_iter().map(|id| (id, false)).collect());
    let leaves = leaves_in(id, false, &marked, inside)?;
    Some(leaves.into_iter().map(|leaf| leaf.def_id).collect())
}

/// R469, R5049000: the ingredients a held definition lists, each with its Radiant mark (`CardDef.ingredients`).
pub type MarkedListing<'a> = &'a dyn Fn(&str) -> Option<Vec<(String, bool)>>;

/// R469, R5049000: one catalog card a fused definition is made of, and whether it went in on its Radiant
/// face: marked so itself, or inside a fused ingredient that was (`fuse.rs` `fused_face`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedLeaf {
    pub def_id: String,
    pub radiant: bool,
}

/// R469, R5049000: `fused_parts` with each leaf's Radiant mark.
pub fn fused_leaves(id: &str, listed: MarkedListing<'_>) -> Option<Vec<FusedLeaf>> {
    leaves_in(id, false, listed, &[])
}

/// R5049000: the leaves of the definition `def`, the ones inside it read from `lookup` (the definitions the
/// view carries, R243) or from the ids they spell (R179).
pub fn leaves_of(def: &CardDef, lookup: &dyn Fn(&str) -> Option<CardDef>) -> Option<Vec<FusedLeaf>> {
    let listed = |id: &str| -> Option<Vec<(String, bool)>> {
        let ingredients = if id == def.id {
            def.ingredients.clone()
        } else {
            lookup(id)?.ingredients
        }?;
        Some(
            ingredients
                .into_iter()
                .map(|ingredient| (ingredient.def_id, ingredient.radiant == Some(true)))
                .collect(),
        )
    };
    fused_leaves(&def.id, &listed)
}

fn leaves_in(
    id: &str,
    radiant: bool,
    listed: MarkedListing<'_>,
    inside: &[String],
) -> Option<Vec<FusedLeaf>> {
    let ingredients = match listed(id).filter(|ingredients| !ingredients.is_empty()) {
        Some(ingredients) => Some(ingredients),
        None if fused_head_len(id).is_some() => fused_id_specs(None, id).map(|specs| {
            specs
                .into_iter()
                .map(|spec| (spec.def_id, spec.radiant == Some(true)))
                .collect()
        }),
        None => {
            return Some(vec![FusedLeaf {
                def_id: id.to_string(),
                radiant,
            }]);
        }
    };
    let ingredients = ingredients?;
    if inside.iter().any(|seen| seen == id) {
        return None;
    }
    let mut deeper = inside.to_vec();
    deeper.push(id.to_string());
    let mut leaves = Vec::new();
    for (ingredient, marked) in &ingredients {
        leaves.extend(leaves_in(ingredient, radiant || *marked, listed, &deeper)?);
    }
    Some(leaves)
}

/// R3045000, R9157000: whether `def` is a Dormant Starship a piece was fused into, however many since. The
/// hull alone is no fusion.
pub fn holds_dormant_starship(def: &CardDef) -> bool {
    is_fused(&def.id) && identity_of(&def.id) == DORMANT_STARSHIP_ID
}

/// R3045000, R5050000: the Stinkyscape Miners, Miner mk1 to mk5, gear that prints no Weapon tag;
/// `tests/face.rs` holds them to the catalog's.
pub const MINER_IDS: [&str; 5] = [
    "stinkyscape-062",
    "stinkyscape-063",
    "stinkyscape-064",
    "stinkyscape-065",
    "stinkyscape-066",
];

/// R5482006: FvH #112 Jilliax Deluxe's thirteen Modules, #112.1 to #112.13, gear that prints no Weapon tag:
/// its Cry Equips two into it. `tests/face.rs` holds the list to the catalog's.
pub const JILLIAX_MODULE_IDS: [&str; 13] = [
    "felinorsvshumans-112-1",
    "felinorsvshumans-112-2",
    "felinorsvshumans-112-3",
    "felinorsvshumans-112-4",
    "felinorsvshumans-112-5",
    "felinorsvshumans-112-6",
    "felinorsvshumans-112-7",
    "felinorsvshumans-112-8",
    "felinorsvshumans-112-9",
    "felinorsvshumans-112-10",
    "felinorsvshumans-112-11",
    "felinorsvshumans-112-12",
    "felinorsvshumans-112-13",
];

/// R5050000, R9157000: a card others were fused into: the card it still is, and the catalog cards that went
/// in, oldest first, each with R469's mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equipped {
    pub host: String,
    pub list: Vec<FusedLeaf>,
}

/// R3045000, R5050000, R5482006: whether the catalog card `id` is gear: a Miner, a Weapon, or a Module of
/// Jilliax Deluxe.
pub fn is_gear(id: &str, def: Option<&CardDef>) -> bool {
    MINER_IDS.contains(&id)
        || JILLIAX_MODULE_IDS.contains(&id)
        || def.is_some_and(|def| def.tags.contains(&Tag::Weapon))
}

/// R5050000, R9157000: `def` as a card others were fused into (§6.1 Equip, §6.3 Fuse). `None` for any other
/// definition: no fusion, a card fused together (R9157001), a Dormant Starship (its pieces are its own list,
/// R2249000), or one a digest hides (R468).
pub fn equipped_of(def: &CardDef, lookup: &dyn Fn(&str) -> Option<CardDef>) -> Option<Equipped> {
    let host = identity_of(&def.id);
    if host == def.id || host == DORMANT_STARSHIP_ID {
        return None;
    }
    let specs_of = |id: &str| -> Option<Vec<FusedIngredient>> {
        let held = if id == def.id {
            def.ingredients.clone()
        } else {
            lookup(id).and_then(|def| def.ingredients)
        };
        held.or_else(|| fused_id_specs(None, id))
    };
    let listed = |id: &str| {
        let specs = specs_of(id)?;
        Some(
            specs
                .into_iter()
                .map(|spec| (spec.def_id, spec.radiant == Some(true)))
                .collect(),
        )
    };
    // Outermost fusion first, each one's own list in order.
    let mut fusions: Vec<Vec<FusedLeaf>> = Vec::new();
    let mut id = def.id.clone();
    while id != host {
        let mut inside = None;
        let mut leaves = Vec::new();
        for spec in specs_of(&id)? {
            if spec.kept == Some(true) {
                inside = Some(spec.def_id);
            } else {
                leaves.extend(leaves_in(&spec.def_id, spec.radiant == Some(true), &listed, &[])?);
            }
        }
        fusions.push(leaves);
        id = inside?;
    }
    Some(Equipped {
        host: host.to_string(),
        list: fusions.into_iter().rev().flatten().collect(),
    })
}

/// R5050000: whether everything `equipped` lists is gear (`is_gear`), which its face heads Equipped rather
/// than Fused.
pub fn is_all_gear(equipped: &Equipped, lookup: &dyn Fn(&str) -> Option<CardDef>) -> bool {
    equipped
        .list
        .iter()
        .all(|leaf| is_gear(&leaf.def_id, lookup(&leaf.def_id).as_ref()))
}

/// R3941002: whether `id` names a fused definition (`t-<n>:…`, R179).
pub fn is_fused(id: &str) -> bool {
    fused_head_len(id).is_some()
}

/// R3941002: an item of a keyword line: a keyword kind's label, numbered or not ("Armor 3", "Armor X"), or a
/// Tribute or Echo count (R366).
fn is_keyword_item(item: &str) -> bool {
    let counted = item.rsplit_once(' ').filter(|(_, n)| {
        let digits = n.strip_prefix('+').unwrap_or(*n);
        *n == "X" || (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
    });
    let name = counted.map_or(item, |(name, _)| name);
    jackioh_engine::KEYWORD_KINDS
        .iter()
        .any(|kind| kind.as_str() == item || kind.as_str() == name)
        || (counted.is_some() && (name == "Tribute" || name == "Echo"))
}

/// R3941002: whether `line` is a keyword line.
fn is_keyword_line(line: &str) -> bool {
    !line.is_empty() && line.split(", ").all(is_keyword_item)
}

/// R4747000: an item's place in the merged line: Tribute counts, Echo counts, then keyword kinds in line
/// order.
fn merged_item_rank(item: &str) -> (u8, usize) {
    let counted = item.rsplit_once(' ').filter(|(_, n)| {
        let digits = n.strip_prefix('+').unwrap_or(*n);
        *n == "X" || (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
    });
    let name = counted.map_or(item, |(name, _)| name);
    if counted.is_some() {
        if name == "Tribute" {
            return (0, 0);
        }
        if name == "Echo" {
            return (1, 0);
        }
    }
    match KeywordKind::from_str(name) {
        Ok(kind) => (2, keyword_line_rank(kind)),
        // Unreachable: only items of keyword lines are ranked, and `is_keyword_line` checked them.
        Err(_) => (2, usize::MAX),
    }
}

/// R5359005: the items whose counts a fused keyword line adds up (R5359002: Armor, Lucky, Unlucky and
/// Durability; R5359003: Tribute X).
const SUMMED_ITEMS: [&str; 5] = ["Tribute", "Armor", "Lucky", "Unlucky", "Durability"];

/// R5359005: an item's name and plain count, when it is one of `SUMMED_ITEMS` ("Armor 7"; never "Armor X").
fn summed_item(item: &str) -> Option<(&str, i32)> {
    let (name, n) = item.rsplit_once(' ')?;
    if !SUMMED_ITEMS.contains(&name) || n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((name, n.parse().ok()?))
}

/// R3941002 (issue #3941): a fused text with its ingredients' keyword lines as one, at its head. Each
/// ingredient's text opens with its own keyword line (R366) and a fusion joins the texts (R77, R102), so
/// keywords printed again on lines of their own. The items print once each, in line order (R4747000), and
/// every other line keeps its place after them; a counted Tribute, Armor, Lucky, Unlucky or Durability prints
/// once with the counts added up (R5359005). A text with fewer than two keyword lines is unchanged. The
/// keywords are their union already (R77): only the words change.
pub fn merged_keyword_lines(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.iter().filter(|line| is_keyword_line(line)).count() < 2 {
        return text.to_string();
    }
    let mut items: Vec<String> = Vec::new();
    let mut sums: IndexMap<&str, (usize, i32)> = IndexMap::new();
    for line in lines.iter().filter(|line| is_keyword_line(line)) {
        for item in line.split(", ") {
            if let Some((name, n)) = summed_item(item) {
                match sums.get_mut(name) {
                    Some((_, sum)) => *sum += n,
                    None => {
                        sums.insert(name, (items.len(), n));
                        items.push(item.to_string());
                    }
                }
            } else if !items.iter().any(|held| held == item) {
                items.push(item.to_string());
            }
        }
    }
    for (name, (at, sum)) in &sums {
        items[*at] = format!("{name} {sum}");
    }
    items.sort_by_key(|item| merged_item_rank(item));
    let merged = items.join(", ");
    std::iter::once(merged.as_str())
        .chain(lines.iter().copied().filter(|line| !is_keyword_line(line)))
        .collect::<Vec<&str>>()
        .join("\n")
}

/// R3941002: `def` with its faces' keyword lines merged when it is fused; any other as it is.
pub fn with_merged_keyword_lines(mut def: CardDef) -> CardDef {
    if is_fused(&def.id) {
        def.base.text = merged_keyword_lines(&def.base.text);
        def.radiant.text = merged_keyword_lines(&def.radiant.text);
    }
    def
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(table: Vec<(&'static str, Vec<&'static str>)>) -> impl Fn(&str) -> Option<Vec<String>> {
        move |id| {
            table
                .iter()
                .find(|(key, _)| *key == id)
                .map(|(_, list)| list.iter().map(ToString::to_string).collect())
        }
    }

    fn parts(id: &str, listed: &dyn Fn(&str) -> Option<Vec<String>>) -> Option<Vec<String>> {
        fused_parts(id, listed, &[])
    }

    fn strings(ids: &[&str]) -> Option<Vec<String>> {
        Some(ids.iter().map(ToString::to_string).collect())
    }

    /// R3941002: a fusion's keyword lines print as one at its head, each item once. R4747000: in line order.
    #[test]
    fn r3941002_a_fused_text_prints_its_ingredients_keyword_lines_as_one() {
        assert_eq!(
            merged_keyword_lines(
                "Rush, Pierce\nCry: Deal 2 damage.\nStarship Piece, Equip, Pierce\nDamage also Burns 2."
            ),
            "Equip, Starship Piece, Rush, Pierce\nCry: Deal 2 damage.\nDamage also Burns 2."
        );
        assert_eq!(
            merged_keyword_lines("Tribute 1, Armor 3\nTaunt, Spell Damage +1, Armor X, Can't Defend"),
            "Tribute 1, Spell Damage +1, Can't Defend, Taunt, Armor 3, Armor X"
        );
        assert_eq!(
            merged_keyword_lines("Rush\nCry: Draw 1 card."),
            "Rush\nCry: Draw 1 card."
        );
        assert_eq!(
            merged_keyword_lines("Taunt\nDeal 2 damage.\nTaunt, Rush loses."),
            "Taunt\nDeal 2 damage.\nTaunt, Rush loses."
        );
        assert!(is_fused("t-1:core-001+core-002"));
        assert!(!is_fused("core-001"));
    }

    /// R5359005: a fused keyword line prints each counted keyword once, its counts added up (R5359002,
    /// R5359003), at the first one's place.
    #[test]
    fn r5359005_a_fused_keyword_line_sums_tribute_armor_lucky_and_durability() {
        assert_eq!(
            merged_keyword_lines("Tribute 1, Lucky 1\nA\nTribute 1, Lucky 1\nB"),
            "Tribute 2, Lucky 2\nA\nB"
        );
        assert_eq!(merged_keyword_lines("Armor 7\nArmor 7"), "Armor 14");
        assert_eq!(merged_keyword_lines("Durability 2\nDurability 1"), "Durability 3");
        assert_eq!(merged_keyword_lines("Unlucky 1\nUnlucky 2"), "Unlucky 3");
        assert_eq!(
            merged_keyword_lines("Tribute 2, Taunt\nTribute 1, Taunt"),
            "Tribute 3, Taunt"
        );
        // An X is no count to add, nor is a signed Spell Damage (R3941002).
        assert_eq!(merged_keyword_lines("Armor 3\nArmor X"), "Armor 3, Armor X");
        assert_eq!(
            merged_keyword_lines("Spell Damage +1\nSpell Damage +1"),
            "Spell Damage +1"
        );
    }

    #[test]
    fn r3045000_a_card_that_is_no_fusion_is_its_own_part_known_or_not() {
        let none = held(vec![]);
        assert_eq!(parts("core-020", &none), strings(&["core-020"]));
        assert_eq!(parts("core-999", &none), strings(&["core-999"]));
    }

    #[test]
    fn r3045000_a_fusion_of_fusions_is_walked_to_its_leaves_from_the_definitions_or_the_ids_they_spell() {
        let inner = "t-1:stinkyscape-050+core-020";
        let outer = "t-2:stinkyscape-063+(t-1:stinkyscape-050+core-020)";
        let want = strings(&["stinkyscape-063", "stinkyscape-050", "core-020"]);
        let outer_held = held(vec![(outer, vec!["stinkyscape-063", inner])]);
        assert_eq!(parts(outer, &outer_held), want);
        assert_eq!(parts(outer, &held(vec![])), want);
        assert_eq!(
            parts(inner, &held(vec![])),
            strings(&["stinkyscape-050", "core-020"])
        );
    }

    #[test]
    fn r3045000_a_radiant_mark_on_a_spelled_ingredient_is_not_part_of_its_id() {
        let none = held(vec![]);
        assert_eq!(
            parts("t-4:stinkyscape-050*+core-020", &none),
            strings(&["stinkyscape-050", "core-020"])
        );
        assert_eq!(
            parts("t-5:stinkyscape-063+(t-4:stinkyscape-050*+core-020)*", &none),
            strings(&["stinkyscape-063", "stinkyscape-050", "core-020"])
        );
    }

    #[test]
    fn r3045000_a_digest_id_hides_what_it_fuses_unless_its_definition_is_held() {
        let digest = "t-6:#0123456789abcdef";
        assert_eq!(parts(digest, &held(vec![])), None);
        let own = held(vec![(digest, vec!["stinkyscape-050", "core-020"])]);
        assert_eq!(parts(digest, &own), strings(&["stinkyscape-050", "core-020"]));
        let outer = held(vec![("t-7:x", vec!["stinkyscape-063", digest])]);
        assert_eq!(parts("t-7:x", &outer), None);
    }

    /// R179: a fused ingredient's parentheses close where they open.
    #[test]
    fn r3045000_a_spelled_fusion_first_in_an_id_closes_before_the_next_ingredient() {
        assert_eq!(
            parts(
                "t-9:(t-1:stinkyscape-050+core-020)+stinkyscape-063",
                &held(vec![])
            ),
            strings(&["stinkyscape-050", "core-020", "stinkyscape-063"])
        );
    }

    /// R3045000: the Dormant Starship itself holds no hull; only a fusion of it is named for it.
    #[test]
    fn r3045000_the_dormant_starship_alone_is_no_fusion_holding_its_hull() {
        jackioh_cards::register_all();
        let hull = jackioh_cards::CATALOG
            .get(DORMANT_STARSHIP_ID)
            .expect("the Dormant Starship");
        assert!(
            hull.ingredients.is_none(),
            "PREMISE: the catalog's Starship fuses nothing"
        );
        assert!(!holds_dormant_starship(hull));
    }

    #[test]
    fn r3045000_a_definition_that_lists_itself_ends_the_walk() {
        let looped = held(vec![("t-8:loop", vec!["t-8:loop", "core-020"])]);
        assert_eq!(parts("t-8:loop", &looped), None);
    }

    #[test]
    fn r3045000_a_fused_id_head_is_t_dash_digits_colon() {
        assert_eq!(fused_head_len("t-12:a+b"), Some(5));
        assert_eq!(fused_head_len("t-:a"), None);
        assert_eq!(fused_head_len("t-1a:a"), None);
        assert_eq!(fused_head_len("core-020"), None);
    }
}
