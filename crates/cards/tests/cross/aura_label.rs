//! R5039000: "Aura:" labels standing text that works while its card acts face-up on the field and reaches
//! beyond the card, and nothing else (§6.2's Aura row). The measure goes by what each face's script sets: a
//! standing hook prints a line starting "Aura:" and vice versa; the exceptions are listed with reasons.
//!
//! Not counted as standing hooks: the card's own text, printed bare as a keyword (`conditional_keywords`,
//! `set_stat`, `stat_line_when`, `plague_multiplier`, `targeting_discards`, `combat_keywords_follow`), and
//! text labeled or timed by its own words (the trigger lists, `tribute_when`, `evolves_when`,
//! `radiant_at_keywords`, `would_counter`, `would_allure`, `activations`, `quests`, `stages`).
//!
//! A new static flag fails until sorted into `AURA_FLAGS` or `NOT_AURA_FLAGS`.

use jackioh_cards::{CATALOG, card_def, scripts_of};
use jackioh_engine::{CardDef, CardType, FaceKind, FlagOrCount, ReplacementWhere, Script, StaticFlags};

use super::radiant_stats::{CATALOG_NOTE, TABLE_HEADER};

const AURA_FLAGS: &[&str] = &[
    "antiOneshot",
    // Issue #8566: SS+ #63 Overdrive Dome's Activates used more times a turn.
    "activateUsesAura",
    // R8566014: VG #200 Arcane Dust's leftmost token Disenchantable.
    "disenchantsUnitTokens",
    // R5865311: VG #80.6 Fusatron-3000's exile aura.
    "exilesCostingAtMost",
    "heroArmor",
    "infiniteReserves",
    "giftedProgram",
    "quickstriker",
    "manaPerTurn",
    "radiantPlaysTagged",
    "noNaturalMana",
    "fengShui",
    "randomTargets",
    "creditLine",
    "creditInstalments",
    "doublesHealing",
    "spellDamageAura",
    "embiggenGarden",
    "unitsNeverDefense",
    "pilotsActions",
    "pilotsTurn",
    "destroyedExiled",
    "enemyDestroyedExiled",
    "hintsPlays",
    "gauntlet",
    "warheroDraws",
    "damagePool",
    "spellEchoAura",
    "faceDownWard",
    "faceDownIndestructible",
    "randomOpponentSpellTargets",
    "opponentAttackLimit",
    "revealsOpponentsHand",
    // R5235000: FvH #92's binary-digit counts, every card's.
    "log2Utility",
    // R5865200 to R5865206: the Vainglorious Items' standing pieces.
    "hitCapPercent",
    "heroDamageCutPercent",
    "heroHealthAura",
    "heroImmuneToSpells",
    "healBonusPercent",
    // R5865211, R5865212, R5865217: Vainglorious #28, #42 and #61's.
    // R8389007: VG #61's enemy chain since issue #8389 (`chainsEnemies` its kept script's alone).
    "spreadsEnemies",
    "chainsAllies",
    "firstAttackRider",
    // R7772002, R7772005: VG #162 Joule's near-attack Armor and #196 Certified Throwcon's play replacement.
    "nearAttackArmor",
    // R9663010: VG+ #22.3 Vigor's taking of its friends' damage.
    "takesFriendlyDamage",
    "replacesPlays",
    // R10742018: and the Stack, Flexible and Two-Man-R it gives its player's Traps and Field Spells.
    "flexesBackrow",
    // R7769003: VG #120 Rivershop's Marketplace.
    "marketShape",
    // R9983001: PB #27 Weighted Coin's coins.
    "weighsCoins",
    // R10343024: VG+ #8's Burn on an enemy Unit in a pair with a Smoke.
    "burnsDuosOf",
];

const KEYWORD: &str = "a keyword or play-time rule, printed as one (§6)";
const OWN: &str = "the card's own text (R5039000)";
const TRAP: &str = "a Trap's firing (§5.2)";
const TRIGGER: &str = "a trigger's: its line names its moment";
const ELSEWHERE: &str = "works off the field: a Spell's, a hand's or a deck's";

const NOT_AURA_FLAGS: &[(&str, &str)] = &[
    ("castOnDraw", KEYWORD),
    // R9280004: VG #70 Windmill's "Can be Tributed like a Unit".
    ("tributedLikeAUnit", KEYWORD),
    // R9663143: VG+ #16 Wastes Titan's own price, which says who may pay it.
    ("tributeBackrow", KEYWORD),
    ("castOnDiscard", KEYWORD),
    ("quickdraw", KEYWORD),
    ("tribute", KEYWORD),
    ("tributeWorth", KEYWORD),
    ("echo", KEYWORD),
    ("slumber", KEYWORD),
    ("starshipHull", KEYWORD),
    ("noHandLaunch", KEYWORD),
    ("starshipYard", KEYWORD),
    ("revealChance", KEYWORD),
    // R5238002: FvH #42 Big Billy's "Can be played on either side.", a play-time rule.
    ("playsOnEitherSide", KEYWORD),
    // R10343007: S+ #89 Animosity's own "While this is in your hand or deck".
    ("deckCastFromHand", OWN),
    ("tributeEnemies", OWN),
    ("enemyTributeHandsOver", OWN),
    ("tributeCheap", OWN),
    ("attackFromHand", OWN),
    ("bounceAttacker", OWN),
    ("attackedOnlyFromLane", OWN),
    ("neverBerserk", OWN),
    ("neverDefense", OWN),
    ("immuneToTribalHate", OWN),
    // R9131000: M #80 and the five #81 Field Spells, Immutable with their printed Indestructible.
    ("indestructibleIsImmutable", OWN),
    ("tuneMultiplier", OWN),
    ("stackBase", OWN),
    ("stackBaseBuffs", OWN),
    ("laneMultiplier", OWN),
    ("stacksOnTarget", OWN),
    ("lendsEquip", OWN),
    ("fusesCarried", OWN),
    ("reflectsDamage", OWN),
    ("reflectsToAttacker", OWN),
    ("damageAlsoBurns", OWN),
    ("freezesDamaged", OWN),
    // R7759003: VG #44 Catherine's own count of her controller's Freezes and Vanillas.
    ("countsSubdued", OWN),
    // R9652003: S+ #80 No Turning Back's own count of its controller's launches.
    ("countsLaunches", OWN),
    // R9663050: VG+ #11 Jafka's own count of the hits her controller's cards deal.
    ("countsHits", OWN),
    // R9686002: VG #195 Black Hands' own count of the Units each turn summons, which its trigger reads.
    ("countsSummons", TRIGGER),
    // R9983002, R9983004: where PB #31 Seesaw's dead stood, and the enemy attacks PB #30 The Floor Is Lava hears.
    ("tellsDeathPlaces", TRIGGER),
    ("hearsEnemyAttacks", TRIGGER),
    // R9234000: TG #25 Trigor's name its death is counted under.
    ("deathName", OWN),
    // R7781010, R7781000: VG #96.2's "Can't be exiled" and #215.6 Hrimthurr's "Can't be Frozen".
    ("cantBeExiled", OWN),
    ("cantBeFrozen", OWN),
    // R7772000: VG #194 Diamond Hands' "The first time each of your Units would fall below half".
    ("holdsAtHalf", TRIGGER),
    ("sweepLane", OWN),
    ("sweepAdjacent", OWN),
    ("attacksOnlyAcross", OWN),
    ("immuneToToxic", OWN),
    // R3550001, R5865213, R5865214, R5865218: Vainglorious #66, #67 and #72's.
    ("attacksPerTurn", OWN),
    ("delaysAttackDamage", OWN),
    ("chainsAttackDamage", OWN),
    ("critsFreeze", OWN),
    // R5235000: FvH #100.1, #100.2's tribe immunity and #112.12's Radiant Toxic, each its own card's (#88
    // Cattail's `harmIgnoresTags`: a script kept for v0.7.0, R5382008).
    ("immuneToTag", OWN),
    ("damageAlsoToxic", OWN),
    ("healToDamage", TRAP),
    ("ownTurnRedirect", TRAP),
    ("countersRanged", TRAP),
    ("countersRangedAll", TRAP),
    ("scoutsPlays", TRAP),
    ("attackJoiners", TRIGGER),
    ("judgesPlays", TRIGGER),
    ("hearsEmotes", TRIGGER),
    ("exilesOnDamage", TRIGGER),
    ("infiniteMana", TRIGGER),
    ("creditLapses", TRIGGER),
    ("countsPlays", ELSEWHERE),
    // R7767000, R7767009: VG #155 to #159's Trace never played as itself, and VG #150's growth in hand.
    ("unplayable", OWN),
    ("handGrowth", OWN),
    // R7619003: S+ #163 Accelerationist's play-discount log, a count its own "Has" line reads.
    ("readsPlayDiscounts", ELSEWHERE),
    // R9663070: VG+ #14 J-lease V-Vain EX-plorer's log of the Costs played, read by its own Cry.
    ("readsPlayedCosts", ELSEWHERE),
    // R7780006: VG #98 ICE's play log, read by its own Cry.
    ("readsPlayBefore", ELSEWHERE),
    ("returnKeepsPrice", ELSEWHERE),
    ("copiesLastSpell", ELSEWHERE),
    ("copyFallback", ELSEWHERE),
    ("paysCredits", ELSEWHERE),
    ("answersTargetedSpells", ELSEWHERE),
    // R5239006: FvH #112.1 Recursion Module's graveyard play by Flashback, which runs no Cry.
    ("flashbackWithoutCry", ELSEWHERE),
    // R9253000: BG #31 Starfleet Commander's and BG #43 Keel Layer's say in a waiting Starship.
    ("launchesStarshipAt", TRIGGER),
    ("keepsPieceGains", TRIGGER),
    // R5482005: FvH #112 Jilliax Deluxe's "X can be 0", read as it is played from a hand.
    // R7203032: S #86 Prototype-X2's "Tribute X", chosen as it is played from a hand.
    ("tributeX", KEYWORD),
    // R5865207, R5865202: VG #4.1's line is its own; Lifespring's record serves its end of turn.
    ("attackableOnlyBy", OWN),
    ("readsDamageTurns", TRIGGER),
    ("affectedBySpellDamage", OWN),
    // R5865400, R5865401: a Heroic face's Mighty terms, a play-time rule.
    ("mighty", KEYWORD),
    // R7770001, R7770003 to R7770005: VG #151.1, #153.1, #188 and #189's lane and stack rules.
    ("playsInLanes", KEYWORD),
    ("stackBaseDamage", OWN),
    ("stackedAttackedBurn", TRIGGER),
    ("endOfEachTurn", TRIGGER),
];

/// Cards whose script sets a standing hook while no line starts "Aura:".
const SCRIPTED_BARE: &[(&str, &str)] = &[
    ("classic-069", "Plague Charger's aura raises its own Attack (R5039000)"),
    ("classic-074", "Corpse Plantation's graveyard permission is its Activate's (R454)"),
    ("classic-090", "In Too Deep's aura and graveyard permission are its quest rewards (R404)"),
    ("infiniteassault-080", "Hive Ganger's aura raises its own Attack (R5039000)"),
    ("stinkyscapeplus-002", "Lone Drifter's aura raises its own stats while its row is full (R7619001)"),
    ("stinkyscapeplus-087", "Frontier Flora's aura gives itself its stat line (R5039000)"),
    ("stinkyscapeplus-163", "Accelerationist's aura raises its own stats (R5039000)"),
    (
        "felinorsvshumans-016-2",
        "Living Travertine's aura sets its own Attack and Armor from last turn's Float (R5039000)",
    ),
    ("felinorsvshumans-069", "Cosplayer's aura raises its own stats (R5039000)"),
    ("vainglorious-052", "its aura raises its own stats (R5039000, R8716000)"),
    ("vainglorious-162", "Joule's near Armor is her own (R5039000, R8716000)"),
    ("vainglorious-103", "Crystal Hoarder's aura raises its own stats (R7773001)"),
    ("battlegrounds-090", "Anime Armor guards itself alone (R9966003)"),
    ("battlegrounds-093", "Hired Shrimp's Poisonous is its own strike's (R9966004)"),
];

/// Cards that print "Aura:" while their script sets no standing hook.
const PRINTED_UNSCRIPTED: &[(&str, &str)] = &[
    ("classic-087", "Plague Chalice counters plays by a field trigger (R667)"),
    ("meditative-011", "Double Header's line is a field trigger on plays (R826)"),
    ("stinkyscape-037", "Kwzka Allures by a field trigger (R1876004)"),
    ("stinkyscapeplus-074", "Galaxia's line is a field trigger on plays (R3568000)"),
    ("stinkyscape-148", "the engine gives Alteran Reach's travel (R1847001)"),
    ("felinorsvshumans-037", "Old Grum's Aura is its own summoning sickness, Script.stays_sick (R5237004)"),
    ("vainglorious-037", "R5865706: the designer labels its own conditional Indestructible an Aura"),
    ("vainglorious-093", "Crystal Infusion copies a Spell by a field trigger on plays (R7773002)"),
    ("vainglorious-126", "R7777001: its Cry Locks the zones and its Death opens them"),
    ("vainglorious-195", "R7772004: a Field Trap whose Aura is its trigger's later firings"),
];

fn flag_keys(script: &Script) -> Vec<String> {
    match serde_json::to_value(script.flags()) {
        Ok(serde_json::Value::Object(map)) => map.keys().cloned().collect(),
        other => panic!("StaticFlags serialize to an object: {other:?}"),
    }
}

/// What a face's script reads while on the field and reaching beyond the card. A Trap's replacement is its
/// firing, so it is not counted on a Trap's face.
fn standing_hooks(script: &Script, trap: bool) -> Vec<String> {
    let fields = [
        ("aura", script.aura.is_some()),
        ("cost_aura", script.cost_aura.is_some()),
        ("hero_guard", script.hero_guard.is_some()),
        ("draw_limit", script.draw_limit.is_some()),
        ("discard_guard", script.discard_guard.is_some()),
        ("attack_mods", script.attack_mods.is_some()),
        ("graveyard_play", script.graveyard_play.is_some()),
        ("reveal_echo", script.reveal_echo.is_some()),
        ("turn_hook_extra", script.turn_hook_extra.is_some()),
        ("cry_death_extra", script.cry_death_extra.is_some()),
        ("death_extra", script.death_extra.is_some()),
        ("reborn_extra", script.reborn_extra.is_some()),
        ("evolve_extra", script.evolve_extra.is_some()),
        ("hand_buff_extra", script.hand_buff_extra.is_some()),
        ("trades_per_turn", script.trades_per_turn.is_some()),
        ("exile_auras", !script.exile_auras.is_empty()),
        ("resolves_set_spells", script.resolves_set_spells),
        // R7771000: a ranked Field Spell's Aura-labeled rules (VG #209, #210, #212); its BOOST is printed bare.
        ("ranks", script.ranks.is_some_and(|text| text.fight || text.bonus || text.memory.is_some())),
    ];
    let mut hooks: Vec<String> =
        fields.into_iter().filter(|(_, set)| *set).map(|(name, _)| name.to_string()).collect();
    let field_replacement = script
        .replacements
        .iter()
        .any(|replacement| matches!(replacement.where_, None | Some(ReplacementWhere::Field)));
    if !trap && field_replacement {
        hooks.push("replacements".to_string());
    }
    hooks.extend(flag_keys(script).into_iter().filter(|key| AURA_FLAGS.contains(&key.as_str())));
    hooks
}

fn prints_aura(text: &str) -> bool {
    text.split('\n').any(|line| line.starts_with("Aura:"))
}

struct Face {
    id: String,
    face: FaceKind,
    hooks: Vec<String>,
    printed: bool,
    flags: Vec<String>,
}

fn measured() -> Vec<Face> {
    let scripts = scripts_of();
    let mut faces = Vec::new();
    for (id, def) in CATALOG.iter() {
        let Some(card) = scripts.get(id) else {
            panic!("{id} has no script (CLAUDE.md rule 6)");
        };
        for (face, script) in [(FaceKind::Base, &card.base), (FaceKind::Radiant, &card.radiant)] {
            let printed_face = def.face(face);
            let trap =
                matches!(printed_face.type_.unwrap_or(def.type_), CardType::Trap | CardType::FieldTrap);
            faces.push(Face {
                id: id.clone(),
                face,
                hooks: standing_hooks(script, trap),
                printed: prints_aura(&printed_face.text),
                flags: flag_keys(script),
            });
        }
    }
    faces
}

fn listed(list: &[(&str, &str)], id: &str) -> bool {
    list.iter().any(|(listed_id, _)| *listed_id == id)
}

#[test]
fn r5039000_every_face_whose_script_sets_a_standing_hook_prints_aura_and_every_aura_face_sets_one() {
    let mut problems = Vec::new();
    for face in measured() {
        let (id, side) = (&face.id, face.face.as_str());
        if !face.hooks.is_empty() && !face.printed && !listed(SCRIPTED_BARE, id) {
            problems
                .push(format!("{id} {side}: its script sets {:?} but no line starts \"Aura:\"", face.hooks));
        }
        if face.printed && face.hooks.is_empty() && !listed(PRINTED_UNSCRIPTED, id) {
            problems.push(format!("{id} {side}: prints \"Aura:\" but its script sets no standing hook"));
        }
    }
    assert!(
        problems.is_empty(),
        "R5039000: every face whose script sets a standing hook prints a line that starts \"Aura:\", and \
         every face that prints one sets one (§6.2, Aura); print the label, take it off, or list the card \
         in SCRIPTED_BARE or PRINTED_UNSCRIPTED with its reason:\n{}",
        problems.join("\n")
    );
}

#[test]
fn r5039000_every_static_flag_a_card_sets_is_sorted_once_with_its_reason() {
    let faces = measured();
    let mut problems = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for face in &faces {
        for key in &face.flags {
            if seen.contains(&key.as_str()) {
                continue;
            }
            seen.push(key);
            let aura = AURA_FLAGS.contains(&key.as_str());
            let not_aura = NOT_AURA_FLAGS.iter().any(|(listed, _)| listed == key);
            if aura == not_aura {
                problems.push(format!(
                    "{key} (set by {} {}) is in {} of AURA_FLAGS and NOT_AURA_FLAGS",
                    face.id,
                    face.face.as_str(),
                    if aura { "both" } else { "neither" }
                ));
            }
        }
    }
    let listed_keys = AURA_FLAGS.iter().copied().chain(NOT_AURA_FLAGS.iter().map(|(key, _)| *key));
    for key in listed_keys {
        if !seen.contains(&key) {
            problems.push(format!("{key} is listed but no card's script sets it"));
        }
    }
    assert!(
        problems.is_empty(),
        "R5039000: every static flag a card sets is an aura or not, said once:\n{}",
        problems.join("\n")
    );
}

#[test]
fn r5039000_every_listed_face_still_needs_its_entry() {
    let faces = measured();
    let mut problems = Vec::new();
    for (id, reason) in SCRIPTED_BARE {
        if !faces.iter().any(|face| face.id == *id && !face.hooks.is_empty() && !face.printed) {
            problems.push(format!(
                "{id} is in SCRIPTED_BARE ({reason}) but no face of it sets a standing hook and prints no \"Aura:\""
            ));
        }
    }
    for (id, reason) in PRINTED_UNSCRIPTED {
        if !faces.iter().any(|face| face.id == *id && face.hooks.is_empty() && face.printed) {
            problems.push(format!(
                "{id} is in PRINTED_UNSCRIPTED ({reason}) but no face of it prints \"Aura:\" and sets no standing hook"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "R5039000: every allowlisted card still differs from the measure:\n{}",
        problems.join("\n")
    );
}

#[test]
fn r5039000_the_measure_flags_a_bare_aura_and_passes_own_text() {
    let armor = Script {
        static_flags: Some(StaticFlags {
            hero_armor: Some(FlagOrCount::Flag(true)),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    assert_eq!(standing_hooks(&armor, false), vec!["heroArmor".to_string()]);
    let burns = Script {
        static_flags: Some(StaticFlags { burns_on_damage: Some(2), ..StaticFlags::default() }),
        ..Script::default()
    };
    assert!(standing_hooks(&burns, false).is_empty(), "its own damage burning is its own text");
    assert!(standing_hooks(&Script::default(), false).is_empty());

    assert!(prints_aura("Cry: Draw 1.\nAura: X."));
    assert!(!prints_aura("Has 2. Aura: X."), "the label starts its line");

    let big_d = &scripts_of()["core-001"].base;
    assert!(!standing_hooks(big_d, false).is_empty(), "Big D-fender's aura is a standing hook");
    let unlabeled = card_def("core-001").base.text.replacen("Aura: ", "", 1);
    assert!(!prints_aura(&unlabeled), "Big D-fender without its label prints no \"Aura:\"");
}

/// A row's trimmed cells; an empty one stays, `\|` is no divider.
fn row_cells(line: &str) -> Vec<String> {
    let inner = line.trim().strip_prefix('|').unwrap_or(line);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner
        .replace("\\|", "\u{0}")
        .split('|')
        .map(|cell| cell.replace('\u{0}', "\\|").trim().to_string())
        .collect()
}

/// One §8 row: its catalog id and entry, and its Base and Radiant effect cells.
pub(super) struct SectionEightRow {
    pub(super) id: &'static str,
    pub(super) def: &'static CardDef,
    pub(super) base: String,
    pub(super) radiant: String,
}

/// `note`'s §8 rows, and the problems of the rows that match no entry.
pub(super) fn section_eight_rows(note: &str) -> (Vec<SectionEightRow>, Vec<String>) {
    let header = row_cells(TABLE_HEADER);
    let index_at = header.iter().position(|cell| cell == "#").unwrap();
    let name_at = header.iter().position(|cell| cell == "Name").unwrap();
    let base_at = header.iter().position(|cell| cell == "Base effect").unwrap();
    let radiant_at = header.iter().position(|cell| cell == "Radiant effect").unwrap();
    let same_name = |name: &str| name.replace('’', "'");
    let mut rows = Vec::new();
    let mut problems = Vec::new();
    let mut in_table = false;
    for line in note.lines() {
        if line == TABLE_HEADER {
            in_table = true;
            continue;
        }
        if !line.starts_with('|') {
            in_table = false;
            continue;
        }
        if !in_table || line.starts_with("| ---") {
            continue;
        }
        let cells = row_cells(line);
        let (Some(index), Some(name), Some(base), Some(radiant)) =
            (cells.get(index_at), cells.get(name_at), cells.get(base_at), cells.get(radiant_at))
        else {
            problems.push(format!("a row too short to read: {line}"));
            continue;
        };
        let Some((id, def)) =
            CATALOG.iter().find(|(_, def)| def.index == *index && same_name(&def.name) == same_name(name))
        else {
            problems.push(format!("#{index} {name}: no catalog entry has this index and name"));
            continue;
        };
        rows.push(SectionEightRow { id: id.as_str(), def, base: base.clone(), radiant: radiant.clone() });
    }
    (rows, problems)
}

/// Rows of `note`'s §8 tables whose Base cell says "Aura:" where the base face prints none, or the reverse
/// (`<id>: …`), and rows naming no catalog entry; the label may stand anywhere in the cell.
fn section_eight_mismatches(note: &str) -> Vec<String> {
    let (rows, mut problems) = section_eight_rows(note);
    for row in rows {
        let SectionEightRow { id, def, base, .. } = &row;
        let printed = prints_aura(&def.base.text);
        if printed != base.contains("Aura:") {
            problems.push(format!(
                "{id}: the catalog's base face {} \"Aura:\" but its §8 row's Base effect cell {} (\"{base}\")",
                if printed { "prints" } else { "prints no" },
                if printed { "does not" } else { "does" },
            ));
        }
    }
    problems
}

#[test]
fn r5039000_every_section_eight_row_says_aura_where_its_card_prints_it() {
    let problems = section_eight_mismatches(CATALOG_NOTE);
    assert!(
        problems.is_empty(),
        "§8 rows that disagree with catalog.json on \"Aura:\":\n{}",
        problems.join("\n")
    );
}

#[test]
fn r5039000_a_drone_row_left_with_its_old_aura_fails_the_section_eight_check() {
    let row = CATALOG_NOTE
        .lines()
        .find(|line| line.starts_with("| T-drone-interceptor |"))
        .expect("§8.10 has the Drone Interceptor's row");
    let old = row.replacen("Ranged, Flying. Has 1", "Ranged, Flying. Aura: has 1", 1);
    assert_ne!(old, row, "the row prints its keywords line bare");
    let problems = section_eight_mismatches(&format!("{TABLE_HEADER}\n| --- |\n{old}"));
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("stinkyscape-t-drone-interceptor: "), "{problems:?}");
}
