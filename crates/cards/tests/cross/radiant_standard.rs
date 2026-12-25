//! R275 and R276: the Radiant power standard (SPEC §5.2), catalog-wide.
//! R275's stat half is mechanical: a Radiant Unit's attack and health are each at least twice its base
//! face's, a 0 staying 0, and a token summoned X/X passes on its printed face because its summoner scales
//! X; a "[3X/3X]" face (B2.7) is held to the factor on its X multiples. The effect half is a judgement
//! recorded in docs/radiant-audit.md (#3111), and this file proves that document covers every entry.
//! R276: every entry's Radiant face changes it, so no Make Radiant is spent on a card it leaves as it was.
//! The audit is read at compile time (`include_str!`, SURFACE §3: a pure crate's tests read no files).

use jackioh_cards::CATALOG;
use jackioh_engine::{AttackHealth, CardDef, CardType, FaceKind, GLITCH_DEF_ID, SetName, fill_params};

fn entries() -> Vec<&'static CardDef> {
    CATALOG.values().collect()
}

/// R275: the factor a Radiant Unit's attack and health are held to.
const STAT_FACTOR: i32 = 2;

/// R275's named exceptions to the stat half, by id, with the reason.
const STAT_EXCEPTIONS: &[(&str, &str)] = &[
    (
        "puzzlebox-016",
        "R8364004: PB #16 The Puzzle Box's 0/6 on both faces: it wins as it dies, so more health would only be in its controller's way",
    ),
    (
        "stinkyscape-083",
        "R4285006: S #83 Halo's Radiant 6/1 on its 3/1 base, the designer's printed numbers (Stinkyscape+ Balance Changes IV)",
    ),
    (
        "felinorsvshumans-010",
        "R5263000: FvH #10 Shadow Judge's Radiant 6/4 on its 4/3, the designer's numbers; its Cry reaches the permanents beside",
    ),
    (
        "felinorsvshumans-016-2",
        "R5263000: FvH #16.2 Travertine Golem's 0/5 on both faces, the designer's numbers; its Radiant Float counts three times",
    ),
    (
        "felinorsvshumans-054",
        "R5263000: FvH #54 Intrepid initiate's Radiant 2/6 on its 2/3, the designer's numbers; it gains after every Spell",
    ),
    (
        "felinorsvshumans-074",
        "R5263000: FvH #74 Yile, Acceleration Supremist's 2/6 on both faces, the designer's numbers; its Cry and Death are Radiant",
    ),
    (
        "felinorsvshumans-107",
        "R5263000: FvH #107 KY, Himself's Radiant 2/3 on its 1/3, the designer's numbers; the cards it swaps in cost less",
    ),
    (
        "felinorsvshumans-112",
        "R5263000, R5262001: FvH #112 Jilliax Deluxe's 0/1 body on both faces, so it lives to its Cry; its Radiant Modules carry the face",
    ),
    (
        WEAKENED_SHRINKING_FELINOR,
        "R6510008: FvH #82.1 Weakened Shrinking Felinor's Radiant 13/13 on its 8/8, the designer's numbers (issue #6510)",
    ),
    (
        "vainglorious-097-1",
        "R7758000: VG #97.1 MOUSE's Radiant 1/4 on its 1/4, the designer's printed numbers (the complete list); its Radiant Death gives a Radiant Fruit",
    ),
    (
        "vainglorious-109",
        "R7758000: VG #109 Super Evil GIGAcorp's Radiant 0/20 on its 0/20, the designer's printed numbers (the complete list); its Radiant Activate summons Radiant Units",
    ),
    (
        "vainglorious-111",
        "R7758000: VG #111 Jacobi Trash Plebian's Radiant 4/4 on its 4/4, the designer's printed numbers (the complete list); its Radiant Cry casts Radiant Teleport Beans on its allies",
    ),
];

/// R6510008: FvH #82.1 Weakened Shrinking Felinor, The Last Meow's token since issue #6510.
const WEAKENED_SHRINKING_FELINOR: &str = "felinorsvshumans-082-1";

/// R5263000: the Felinors vs Humans Units that are exceptions to R275's stat half.
const FELINORS_VS_HUMANS_EXCEPTIONS: [&str; 6] = [
    "felinorsvshumans-010",
    "felinorsvshumans-016-2",
    "felinorsvshumans-054",
    "felinorsvshumans-074",
    "felinorsvshumans-107",
    "felinorsvshumans-112",
];

/// `docs/radiant-audit.md`, the record of R275's effect half.
const AUDIT: &str = include_str!("../../../../docs/radiant-audit.md");

/// The header of the audit's last table, where a card added since #3111 gets its row:
/// `| <id> | <name> | <verdict> | <reasoning> |`. `cargo jackioh names` writes the name cell.
const LATER_HEADER: &str = "| Id | Card | Verdict | Reasoning |";

/// The id-keyed rows under `LATER_HEADER` as four trimmed cells, the last holding any `|`; missing cells are empty.
fn later_rows(audit: &str) -> Vec<Vec<&str>> {
    let lines: Vec<&str> = audit.lines().collect();
    let Some(head) = lines.iter().position(|line| *line == LATER_HEADER) else {
        return Vec::new();
    };
    lines
        .get(head + 2..)
        .unwrap_or_default()
        .iter()
        .take_while(|line| line.starts_with("| "))
        .map(|line| {
            let inner = line.trim().strip_prefix('|').unwrap_or(line);
            let inner = inner.strip_suffix('|').unwrap_or(inner);
            let mut cells: Vec<&str> = inner.splitn(4, '|').map(str::trim).collect();
            cells.resize(4, "");
            cells
        })
        .collect()
}

/// R9249054: a Battlegrounds card whose Radiant face is its base face with every number doubled: the same
/// text and keywords, twice the stats and twice each declared number. The mode's rule is that a Radiant card
/// is double, so such a card needs no row of its own; any other Battlegrounds card does.
fn plainly_double(card: &CardDef) -> bool {
    let doubled = |base: Option<i32>, radiant: Option<i32>| radiant == base.map(|value| STAT_FACTOR * value);
    card.set == SetName::Battlegrounds
        && card.radiant.text == card.base.text
        && card.radiant.keywords == card.base.keywords
        && card.base.x_stats.is_none()
        && card.radiant.x_stats.is_none()
        && doubled(card.base.attack, card.radiant.attack)
        && doubled(card.base.health, card.radiant.health)
        && card.params.iter().flatten().all(|param| param.radiant == STAT_FACTOR * param.base)
}

/// R275: what keeps `audit` from covering the catalog, one line per gap: a card needs its row above
/// (`| <index> | <name> |`) or an id-keyed row in the last table holding a verdict and reasoning.
fn audit_gaps(audit: &str) -> Vec<String> {
    let later = later_rows(audit);
    let mut gaps: Vec<String> = Vec::new();
    for card in entries() {
        let covered = audit.contains(&format!("| {} | {} |", card.index, card.name))
            || later.iter().any(|row| row[0] == card.id)
            || plainly_double(card);
        if !covered {
            gaps.push(format!("{}: no row", card.id));
        }
    }
    for (at, row) in later.iter().enumerate() {
        let id = row[0];
        let Some(card) = CATALOG.get(id) else {
            gaps.push(format!("{id}: not a catalog id"));
            continue;
        };
        if later[..at].iter().any(|before| before[0] == id) {
            gaps.push(format!("{id}: two rows"));
        }
        if row[1] != card.name {
            gaps.push(format!(
                "{id}: card cell {:?}, catalog name {:?}: run cargo jackioh names",
                row[1], card.name
            ));
        }
        if row[2].is_empty() {
            gaps.push(format!("{id}: no verdict"));
        }
        if row[3].is_empty() {
            gaps.push(format!("{id}: no reasoning"));
        }
    }
    gaps
}

/// R7758000: the three Vainglorious Units whose Radiant stats the designer printed as their base's; each
/// Radiant face's text carries the rest.
const VAINGLORIOUS_EXCEPTIONS: [&str; 3] = ["vainglorious-097-1", "vainglorious-109", "vainglorious-111"];

fn is_exception(id: &str) -> bool {
    STAT_EXCEPTIONS.iter().any(|(exception, _)| *exception == id)
}

mod r275_the_radiant_power_standard_spec_5_2 {
    use super::*;

    #[test]
    fn r275_gives_every_radiant_unit_at_least_twice_its_base_attack_and_health_a_0_staying_0() {
        let mut short: Vec<String> = Vec::new();
        for card in entries() {
            if card.type_ != CardType::Unit || is_exception(&card.id) {
                continue;
            }
            let mut base =
                AttackHealth { attack: card.base.attack.unwrap_or(0), health: card.base.health.unwrap_or(0) };
            let mut radiant = AttackHealth {
                attack: card.radiant.attack.unwrap_or(0),
                health: card.radiant.health.unwrap_or(0),
            };
            // B2.7: a "[3X/3X]" face's stats are its X multiples.
            let base_x = card.base.x_stats;
            let radiant_x = card.radiant.x_stats;
            if base_x.is_some() || radiant_x.is_some() {
                base = base_x.unwrap_or_default();
                radiant = radiant_x.unwrap_or_default();
            }
            for (stat, base_value, radiant_value) in
                [("attack", base.attack, radiant.attack), ("health", base.health, radiant.health)]
            {
                if radiant_value < STAT_FACTOR * base_value {
                    short.push(format!(
                        "{} {}: radiant {stat} {radiant_value} < {STAT_FACTOR} × {base_value}",
                        card.id, card.name
                    ));
                }
            }
        }
        assert_eq!(short, Vec::<String>::new());
    }

    #[test]
    fn r275_names_its_exceptions_and_each_one_is_a_unit_that_really_is_below_the_stat_half() {
        for (id, reason) in STAT_EXCEPTIONS {
            let card = CATALOG.get(*id);
            assert_eq!(card.map(|card| card.type_), Some(CardType::Unit), "{id}: {reason}");
            let below = card.is_some_and(|card| {
                card.radiant.attack.unwrap_or(0) < STAT_FACTOR * card.base.attack.unwrap_or(0)
                    || card.radiant.health.unwrap_or(0) < STAT_FACTOR * card.base.health.unwrap_or(0)
            });
            assert!(below, "{id} is below the stat half, or it needs no exception");
        }
        assert_eq!(
            STAT_EXCEPTIONS.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [
                vec!["puzzlebox-016", "stinkyscape-083"],
                FELINORS_VS_HUMANS_EXCEPTIONS.to_vec(),
                vec![WEAKENED_SHRINKING_FELINOR],
                VAINGLORIOUS_EXCEPTIONS.to_vec(),
            ]
            .concat()
        );
    }

    /// R5263000: the six Felinors vs Humans Units below the stat half keep their printed stats: five are the
    /// designer's numbers, and #112 Jilliax Deluxe's 0/1 body (R5262001) takes its power from its Radiant Modules.
    #[test]
    fn r5263000_the_six_felinors_vs_humans_exceptions_keep_their_printed_stats_and_their_radiant_text_differs()
     {
        let printed: Vec<(&str, [Option<i32>; 4])> = FELINORS_VS_HUMANS_EXCEPTIONS
            .iter()
            .map(|id| {
                let card = CATALOG.get(*id).expect("a Felinors vs Humans exception");
                assert!(is_exception(id), "{id}");
                assert_eq!(card.type_, CardType::Unit, "{id}");
                assert_ne!(
                    fill_params(card, FaceKind::Radiant, None),
                    fill_params(card, FaceKind::Base, None),
                    "{id}: its Radiant face's text carries the rest"
                );
                let stats = [card.base.attack, card.base.health, card.radiant.attack, card.radiant.health];
                (*id, stats)
            })
            .collect();
        assert_eq!(
            printed,
            vec![
                ("felinorsvshumans-010", [Some(4), Some(3), Some(6), Some(4)]),
                ("felinorsvshumans-016-2", [Some(0), Some(5), Some(0), Some(5)]),
                ("felinorsvshumans-054", [Some(2), Some(3), Some(2), Some(6)]),
                ("felinorsvshumans-074", [Some(2), Some(6), Some(2), Some(6)]),
                ("felinorsvshumans-107", [Some(1), Some(3), Some(2), Some(3)]),
                ("felinorsvshumans-112", [Some(0), Some(1), Some(0), Some(1)]),
            ]
        );
    }

    /// R4440005: Noxious Rounds doubles both stats, 4/1 → 8/2, so it is no exception.
    #[test]
    fn r4440005_r7203003_noxious_rounds_is_no_exception_its_radiant_8_2_doubles_its_4_1() {
        let card = CATALOG.get("stinkyscapeplus-153").expect("Noxious Rounds");
        assert_eq!(
            (card.base.attack, card.base.health, card.radiant.attack, card.radiant.health),
            (Some(4), Some(1), Some(8), Some(2))
        );
        assert!(!is_exception(&card.id));
    }

    /// R4285006: Halo doubles its attack and keeps its health, 3/1 → 6/1, the one exception of the shipped sets.
    #[test]
    fn r4285006_halo_is_the_named_exception_a_6_1_on_a_3_1() {
        let card = CATALOG.get("stinkyscape-083").expect("Halo");
        assert_eq!(
            (card.base.attack, card.base.health, card.radiant.attack, card.radiant.health),
            (Some(3), Some(1), Some(6), Some(1))
        );
        assert!(is_exception(&card.id));
    }

    /// R6510008: The Last Meow's token is 8/8 and Radiant 13/13, the numbers issue #6510 prints.
    #[test]
    fn r6510008_weakened_shrinking_felinor_is_the_named_exception_a_13_13_on_an_8_8() {
        let card = CATALOG.get(WEAKENED_SHRINKING_FELINOR).expect("Weakened Shrinking Felinor");
        assert_eq!(
            (card.base.attack, card.base.health, card.radiant.attack, card.radiant.health),
            (Some(8), Some(8), Some(13), Some(13))
        );
        assert!(is_exception(&card.id));
    }

    #[test]
    fn r1149002_jlockeed_shredder_10_is_no_exception_since_issue_1219_its_radiant_8_12_doubles_its_4_6() {
        let card = CATALOG.get("core-013").expect("Jlockeed Shredder-10");
        assert_eq!((card.base.attack, card.radiant.attack), (Some(4), Some(8)));
        assert_eq!((card.base.health, card.radiant.health), (Some(6), Some(12)));
        assert!(!is_exception(&card.id));
    }

    #[test]
    fn r275_is_recorded_card_by_card_docs_radiant_audit_md_has_one_row_for_every_catalog_entry() {
        assert_eq!(audit_gaps(AUDIT), Vec::<String>::new());
    }

    #[test]
    fn r9249054_a_plainly_double_battlegrounds_card_needs_no_row_and_any_other_does() {
        let dummy = CATALOG.get("battlegrounds-001").expect("Plagiarized: Crash Test Dummy");
        assert!(plainly_double(dummy));
        let mut weaker = dummy.clone();
        weaker.params.as_mut().expect("params")[0].radiant = 3;
        assert!(!plainly_double(&weaker), "a number short of double");
        let mut other = dummy.clone();
        other.radiant.text = "Taunt".to_string();
        assert!(!plainly_double(&other), "another text");
        let mut elsewhere = dummy.clone();
        elsewhere.set = SetName::Core;
        assert!(!plainly_double(&elsewhere), "another set's card");
    }

    #[test]
    fn r275_a_card_with_no_row_fails_the_gate() {
        let gaps = audit_gaps("");
        let spared = CATALOG.values().filter(|card| plainly_double(card)).count();
        assert_eq!(gaps.len(), CATALOG.len() - spared);
        assert!(gaps.contains(&"core-001: no row".to_string()));
    }

    #[test]
    fn r275_an_id_keyed_row_covers_its_card_only_with_a_verdict_and_a_reasoning() {
        let table = |rows: &[&str]| {
            let mut text = format!("{LATER_HEADER}\n| --- | --- | --- | --- |\n");
            for row in rows {
                text.push_str(row);
                text.push('\n');
            }
            text
        };
        let gaps_of = |rows: &[&str]| -> Vec<String> {
            audit_gaps(&table(rows))
                .into_iter()
                .filter(|gap| gap.starts_with("core-001") || gap.starts_with("core-9999"))
                .collect()
        };
        let name = &CATALOG.get("core-001").expect("Big D-fender").name;

        let covered =
            format!("| core-001 | {name} | Meets | Its Aura is standing, so it is raised in scope. |");
        assert_eq!(gaps_of(&[covered.as_str()]), Vec::<String>::new());

        let no_verdict = format!("| core-001 | {name} |  | A reason. |");
        assert_eq!(gaps_of(&[no_verdict.as_str()]), vec!["core-001: no verdict".to_string()]);

        let no_reasoning = format!("| core-001 | {name} | Meets |  |");
        assert_eq!(gaps_of(&[no_reasoning.as_str()]), vec!["core-001: no reasoning".to_string()]);

        let cut_short = format!("| core-001 | {name} | Meets |");
        assert_eq!(gaps_of(&[cut_short.as_str()]), vec!["core-001: no reasoning".to_string()]);

        let wrong_name = "| core-001 | Old name | Meets | A reason. |";
        let gaps = gaps_of(&[wrong_name]);
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].starts_with("core-001: card cell"), "{gaps:?}");

        let unknown = "| core-9999 | Nobody | Meets | A reason. |";
        assert_eq!(
            gaps_of(&[unknown]),
            vec!["core-001: no row".to_string(), "core-9999: not a catalog id".to_string()]
        );

        let twice = [covered.as_str(), covered.as_str()];
        assert_eq!(gaps_of(&twice), vec!["core-001: two rows".to_string()]);

        let bare_header = LATER_HEADER;
        assert!(audit_gaps(bare_header).contains(&"core-001: no row".to_string()));
    }
}

mod r276_every_card_has_a_radiant_face_spec_5_2 {
    use super::*;

    #[test]
    fn r276_changes_every_card_by_making_it_radiant_text_stats_or_keywords_differ() {
        // R349: a card with no Radiant form (`radiantFallback`, the Ghoul Token) changes by doubling its
        // stats, its summoned X/X included, so its 0/0 reads alike on both faces (`t_ghoul.rs` proves it).
        // A face's text is read with its own `params` filled in (B3.4 rule 5).
        let unchanged: Vec<String> = entries()
            .into_iter()
            .filter(|card| {
                card.radiant_fallback != Some(true)
                    // R674: Glitch is blank on both faces, left as it was by a Make Radiant.
                    && card.id != GLITCH_DEF_ID
                    && fill_params(card, FaceKind::Radiant, None) == fill_params(card, FaceKind::Base, None)
                    && card.radiant.x_stats == card.base.x_stats
                    && card.radiant.attack == card.base.attack
                    && card.radiant.health == card.base.health
                    && card.radiant.keywords == card.base.keywords
            })
            .map(|card| format!("{} {}", card.id, card.name))
            .collect();
        assert_eq!(unchanged, Vec::<String>::new());
    }

    /// R5263001: FvH #47 Blazing Battlemage has a blank Radiant face and #66 Fuzzyfruit two alike: the
    /// Battlemage's prints its base Cry, which finds it Radiant already, and Fuzzyfruit's gives +2/+2 for +1/+1.
    #[test]
    fn r5263001_battlemage_s_radiant_face_prints_its_cry_and_fuzzyfruit_s_radiant_face_gives_2_2() {
        let battlemage = CATALOG.get("felinorsvshumans-047").expect("Blazing Battlemage");
        assert_eq!(battlemage.radiant.text, battlemage.base.text);
        assert_eq!(battlemage.radiant.text, "Cry: Make this Radiant.");
        assert_eq!((battlemage.radiant.attack, battlemage.radiant.health), (Some(3), Some(3)));
        let fuzzyfruit = CATALOG.get("felinorsvshumans-066").expect("Fuzzyfruit");
        assert_eq!(
            fill_params(fuzzyfruit, FaceKind::Base, None),
            "Summon a random (1) Cost Felinor and give it +1/+1."
        );
        assert_eq!(
            fill_params(fuzzyfruit, FaceKind::Radiant, None),
            "Summon a random (1) Cost Felinor and give it +2/+2."
        );
    }

    #[test]
    fn r276_gives_a_radiant_text_to_every_card_whose_base_face_has_one() {
        let blank: Vec<String> = entries()
            .into_iter()
            .filter(|card| !card.base.text.is_empty() && card.radiant.text.is_empty())
            .map(|card| card.id.clone())
            .collect();
        assert_eq!(blank, Vec::<String>::new());
    }
}

mod r5355001_a_radiant_face_names_every_card_of_a_list_radiant {
    use super::*;

    /// What may stand between two names of a list a face prints.
    const LIST_SEPARATORS: &[&str] = &[", and ", ", or ", ", ", " and ", " or "];
    const ARTICLES: &[&str] = &["a ", "an ", "the "];
    const RADIANT: &str = "Radiant ";

    /// The names `card` names (`refs`), longest first, so none reads as the start of a longer one.
    fn named(card: &CardDef) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = card
            .refs
            .iter()
            .flatten()
            .filter_map(|id| CATALOG.get(id.as_str()))
            .map(|entry| entry.name.as_str())
            .collect();
        names.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
        names.dedup();
        names
    }

    /// Each "Radiant <name>" of `text` that a list continues to another of `names` with no "Radiant".
    fn bare_lists(text: &str, names: &[&str]) -> Vec<String> {
        let name_at = |rest: &str| names.iter().copied().find(|name| rest.starts_with(name));
        let mut found = Vec::new();
        for (start, _) in text.match_indices(RADIANT) {
            let rest = &text[start + RADIANT.len()..];
            let Some(first) = name_at(rest) else { continue };
            let after = &rest[first.len()..];
            let Some(separator) = LIST_SEPARATORS.iter().copied().find(|sep| after.starts_with(sep)) else {
                continue;
            };
            let after = &after[separator.len()..];
            let after = ARTICLES.iter().find_map(|article| after.strip_prefix(article)).unwrap_or(after);
            if let Some(second) = name_at(after) {
                found.push(format!("{RADIANT}{first}{separator}{second}"));
            }
        }
        found
    }

    /// R5355001: "a Radiant X, Y and Z" read as only X Radiant, so a face making a list of named cards
    /// Radiant writes "Radiant" before each.
    #[test]
    fn r5355001_a_radiant_face_writes_radiant_before_every_named_card_of_a_list() {
        let bare: Vec<String> = entries()
            .into_iter()
            .flat_map(|card| {
                bare_lists(&card.radiant.text, &named(card))
                    .into_iter()
                    .map(move |list| format!("{} {}: \"{list}\"", card.id, card.name))
            })
            .collect();
        assert_eq!(bare, Vec::<String>::new());
    }

    #[test]
    fn r5355001_the_scan_finds_a_list_that_drops_radiant_and_passes_one_that_repeats_it() {
        let names = ["Tnack Trav", "Shockwave447", "iKwzki"];
        assert_eq!(
            bare_lists("Add a Radiant iKwzki, Shockwave447 and Tnack Trav to your hand.", &names),
            vec!["Radiant iKwzki, Shockwave447".to_string()]
        );
        assert_eq!(
            bare_lists("Add a Radiant iKwzki and a Tnack Trav to your hand.", &names),
            vec!["Radiant iKwzki and Tnack Trav".to_string()]
        );
        assert_eq!(
            bare_lists("Summon a random Radiant Shockwave447 or iKwzki.", &names),
            vec!["Radiant Shockwave447 or iKwzki".to_string()]
        );
        assert!(
            bare_lists(
                "Add a Radiant iKwzki, a Radiant Shockwave447 and a Radiant Tnack Trav to your hand.",
                &names
            )
            .is_empty()
        );
        // A name the card does not name, and a list of what is not a card's name, are not its lists.
        assert!(bare_lists("Add a Radiant iKwzki and a Coin to your hand.", &names).is_empty());
        assert!(bare_lists("Add a random Radiant Book, KY card and Legendary.", &names).is_empty());
    }
}
