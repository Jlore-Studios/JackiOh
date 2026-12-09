//! The census of every set the catalog holds (#2581), written once, here, and read by
//! `tests/cross/catalog.rs` and `cargo jackioh catalog check`: every total they hold the catalog to
//! is a sum of it.
//!
//! Every number is a literal transcribed from SPEC §1, §7 and §8 and the set briefs, never computed
//! from `catalog.json` (#108), so a card that drifts across a count in the catalog alone fails both.

use jackioh_engine::{SetName, Tag, set_ships};

pub struct SetCensus {
    /// The set's name, as `SetName::as_str` writes it.
    pub set: &'static str,
    /// B2.2: its id segment (`classicplus` holds no hyphen).
    pub segment: &'static str,
    /// The index of its first numbered card: 1, but the Vainglorious Sovereigns' 65, their #1 to #64 being
    /// encounters, not cards (R6063100).
    pub numbered_from: usize,
    /// Non-token cards, indexed `numbered_from` on, `cards` of them.
    pub cards: usize,
    /// Non-token cards outside the set's numbers, indexed T-name (R1857001: Stinkyscape's Dormant
    /// Starship) or N.k under an encounter's number (R6063100); each counts as a card.
    pub shared_cards: &'static [&'static str],
    /// Tokens a card defines, indexed N.k after card N.
    pub card_defined_tokens: &'static [&'static str],
    /// Tokens no one card defines, indexed T-name.
    pub shared_tokens: &'static [&'static str],
    /// The rarity distribution over its non-token cards.
    pub rarities: &'static [(&'static str, usize)],
}

impl SetCensus {
    pub const fn card_count(&self) -> usize {
        self.cards + self.shared_cards.len()
    }

    pub const fn token_count(&self) -> usize {
        self.card_defined_tokens.len() + self.shared_tokens.len()
    }

    /// R1420: whether the set ships; one that does not counts toward no total and no tag.
    pub fn ships(&self) -> bool {
        SetName::ALL
            .iter()
            .find(|set| set.as_str() == self.set)
            .is_some_and(|set| set_ships(*set))
    }
}

/// Every set the catalog holds, in the order `catalog check` prints them.
pub const CENSUS: &[SetCensus] = &[
    // §8 + §7: the Core indices, its cards' tokens and the named ones: shared tokens, The Coin (§2.1,
    // R244) and the Ghoul Token (R353).
    SetCensus {
        set: "Core",
        segment: "core",
        numbered_from: 1,
        cards: 100,
        shared_cards: &[],
        card_defined_tokens: &["51.1", "65.1", "90.1", "93.1", "95.1"],
        shared_tokens: &["T-rush", "T-sheep", "T-felinor", "T-bread", "T-coin", "T-ghoul"],
        rarities: &[
            ("Common", 32),
            ("Rare", 40),
            ("Epic", 16),
            ("Legendary", 7),
            ("Mythic", 5),
        ],
    },
    // B2.1, B2.5: its cards, the designer's rarities and the shared Glitch token, made only by R673's
    // roll (R674).
    SetCensus {
        set: "Classic",
        segment: "classic",
        numbered_from: 1,
        cards: 90,
        shared_cards: &[],
        card_defined_tokens: &[],
        shared_tokens: &["T-glitch"],
        rarities: &[
            ("Common", 35),
            ("Rare", 26),
            ("Epic", 18),
            ("Legendary", 10),
            ("Mythic", 1),
        ],
    },
    // B2.1, B2.3, B2.5, B8: its cards, their tokens and the AI generated cards.
    SetCensus {
        set: "Classic+",
        segment: "classicplus",
        numbered_from: 1,
        cards: 78,
        shared_cards: &[],
        card_defined_tokens: &[
            "12.1", "12.2", "12.3", "12.4", "12.5", "12.6", "12.7", "12.8", "19.1", "19.2", "19.3", "19.4",
            "19.5", "32.1", "32.2", "32.3", "36.1", "38.1", "42.1", "46.1", "65.1", "65.2", "65.3", "65.4",
            "65.5", "73.1", "75.1", "76.1",
        ],
        shared_tokens: &[
            "T-AI-1", "T-AI-2", "T-AI-3", "T-AI-4", "T-AI-5", "T-AI-6", "T-AI-7", "T-AI-8", "T-AI-9",
            "T-AI-10",
        ],
        rarities: &[
            ("Common", 13),
            ("Rare", 24),
            ("Epic", 25),
            ("Legendary", 13),
            ("Mythic", 3),
        ],
    },
    // R1420: the Meditative set (docs/meditative-set.md M2); gaps in the rarities filled by §8's rubric.
    SetCensus {
        set: "Meditative",
        segment: "meditative",
        numbered_from: 1,
        cards: 102,
        shared_cards: &[],
        card_defined_tokens: &[
            "19.1", "22.1", "28.1", "30.1", "39.1", "39.2", "39.3", "39.4", "39.5", "45.1", "49.1", "49.2",
            "49.3", "70.1", "71.1", "91.1", "93.1", "93.2", "93.3", "95.1", "96.1", "97.1", "97.2", "97.3",
            "97.4", "97.5", "97.6", "97.7", "97.8", "97.9",
        ],
        shared_tokens: &[],
        rarities: &[
            ("Common", 29),
            ("Rare", 29),
            ("Epic", 22),
            ("Legendary", 16),
            ("Mythic", 6),
        ],
    },
    // R1420, R1178000: the Meditative+ set (docs/meditative-plus-set.md MP2); #26 is a Mythic.
    SetCensus {
        set: "Meditative+",
        segment: "meditativeplus",
        numbered_from: 1,
        cards: 26,
        shared_cards: &[],
        card_defined_tokens: &["1.1", "1.2", "1.3", "1.4", "1.5", "16.1", "20.1"],
        shared_tokens: &[],
        rarities: &[
            ("Common", 5),
            ("Rare", 9),
            ("Epic", 9),
            ("Legendary", 1),
            ("Mythic", 2),
        ],
    },
    // R1420, R1857000, R1857001: the Stinkyscape set (docs/stinkyscape-set.md ST12); its Legendaries
    // count the Dormant Starship, #137 and #176.
    SetCensus {
        set: "Stinkyscape",
        segment: "stinkyscape",
        numbered_from: 1,
        cards: 177,
        shared_cards: &["T-dormant-starship"],
        card_defined_tokens: &[
            "4.1", "4.2", "4.3", "4.4", "4.5", "4.6", "8.1", "10.1", "10.2", "10.3", "11.1", "11.2", "11.3",
            "12.1", "12.2", "12.3", "18.1", "18.2", "18.3", "84.1", "112.1", "135.1", "137.1", "137.2",
            "137.3", "137.4", "147.1", "147.2", "148.1", "150.1",
        ],
        shared_tokens: &[
            "T-drone-interceptor",
            "T-drone-corvette",
            "T-shield-layer",
            "T-propagation-layer",
            "T-meltdown-layer",
            "T-reknite",
            "T-korrelite",
            "T-gellium",
            "T-axnit",
            "T-narcor",
            "T-red-narcor",
            "T-anomaly-found",
            "T-AI-1",
            "T-AI-2",
            "T-AI-3",
            "T-AI-4",
            "T-AI-5",
            "T-AI-6",
            "T-AI-7",
            "T-AI-8",
            "T-AI-9",
            "T-AI-10",
        ],
        rarities: &[
            ("Common", 41),
            ("Rare", 51),
            ("Epic", 43),
            ("Legendary", 31),
            ("Mythic", 12),
        ],
    },
    // R1420, R2194000: the Training Grounds set (docs/training-grounds-set.md TG2); Legacy cards keep Core rarities.
    SetCensus {
        set: "Training Grounds",
        segment: "traininggrounds",
        numbered_from: 1,
        cards: 60,
        shared_cards: &[],
        card_defined_tokens: &["39.1"],
        shared_tokens: &[],
        rarities: &[
            ("Common", 26),
            ("Rare", 19),
            ("Epic", 11),
            ("Legendary", 3),
            ("Mythic", 1),
        ],
    },
    // R1420, R3535000: the Stinkyscape+ set (docs/stinkyscape-plus-set.md SP1): 166 numbered cards (the
    // second card on a reused number moved to #161 to #166), 17 defined tokens (R4440004).
    SetCensus {
        set: "Stinkyscape+",
        segment: "stinkyscapeplus",
        numbered_from: 1,
        cards: 166,
        shared_cards: &[],
        card_defined_tokens: &[
            "4.1", "6.1", "6.2", "26.1", "27.1", "61.1", "69.1", "75.1", "76.1", "121.1", "133.1", "133.2",
            "133.3", "133.4", "133.5", "142.1", "142.2",
        ],
        shared_tokens: &[
            "T-tears-of-the-kwzki-tree",
            "T-supernova",
            "T-alnilam",
            "T-the-enigmata",
            "T-warhero-token",
            "T-terminus-starship-ark-of-ashes",
            "T-terminus-starship-dying-ember",
            "T-terminus-starship-heat-death-pilgrim",
            "T-terminus-starship-entropys-wake",
            "T-terminus-starship-red-giant-requiem",
            "T-terminus-starship-cold-exodus",
            "T-terminus-starship-omega-drift",
            "T-terminus-starship-farthest-shore",
            "T-terminus-starship-nightfall-covenant",
            "T-terminus-starship-vacuum-psalm",
            "T-AI-1",
            "T-AI-2",
            "T-AI-3",
            "T-AI-4",
            "T-AI-5",
            "T-AI-6",
            "T-AI-7",
        ],
        rarities: &[
            ("Common", 36),
            ("Rare", 47),
            // R5691005.
            ("Epic", 41),
            ("Legendary", 29),
            ("Mythic", 13),
        ],
    },
    // R1420, R5235000, R5222000: the Felinors vs Humans set (docs/felinors-vs-humans-set.md FV1, §8.14):
    // 197 cards (#116 to #197 the 82 Plagiarized reprints) and 35 tokens, after Stinkyscape+.
    SetCensus {
        set: "Felinors vs Humans",
        segment: "felinorsvshumans",
        numbered_from: 1,
        cards: 197,
        shared_cards: &[],
        card_defined_tokens: &[
            "16.1", "16.2", "19.1", "20.1", "49.1", "57.1", "57.2", "57.3", "57.4", "57.5", "57.6", "60.1",
            "60.2", "72.1", "72.2", "72.3", "74.1", "78.1", "98.1", "98.2", "100.1", "100.2", "112.1",
            "112.2", "112.3", "112.4", "112.5", "112.6", "112.7", "112.8", "112.9", "112.10", "112.11",
            "112.12", "112.13",
        ],
        shared_tokens: &[],
        rarities: &[
            ("Common", 54),
            ("Rare", 54),
            ("Epic", 49),
            ("Legendary", 28),
            ("Mythic", 12),
        ],
    },
    // R1420, R5680000, R5677000: the Stinkyscape++ set (§8.15), held while wave 1 built it, shipped by #5677:
    // 43 cards and two shared tokens, after Felinors vs Humans.
    SetCensus {
        set: "Stinkyscape++",
        segment: "stinkyscapeplusplus",
        numbered_from: 1,
        cards: 43,
        shared_cards: &[],
        card_defined_tokens: &[],
        shared_tokens: &["T-water", "T-heavy-water"],
        rarities: &[
            ("Common", 11),
            ("Rare", 12),
            ("Epic", 9),
            ("Legendary", 10),
            ("Mythic", 1),
        ],
    },
    // R4577000: the Infinite Assault (docs/infinite-assault.md IA11), single-player: in no total or tag count.
    SetCensus {
        set: "Infinite Assault",
        segment: "infiniteassault",
        numbered_from: 1,
        cards: 240,
        shared_cards: &[],
        card_defined_tokens: &[
            "4.1", "10.1", "25.1", "34.1", "35.1", "40.1", "41.1", "74.1", "78.1", "82.1", "143.1", "154.1",
            "200.1", "216.1", "235.1",
        ],
        shared_tokens: &[],
        rarities: &[
            ("Common", 82),
            ("Rare", 64),
            ("Epic", 50),
            ("Legendary", 30),
            ("Mythic", 14),
        ],
    },
    // R6063100: the Vainglorious Sovereigns (docs/vainglorious-sovereigns-set.md VS1, §8.16), held single-player:
    // the seven generic cards #65 to #71, the encounters' eight cards on their numbers and two tokens; in no
    // total or tag count.
    SetCensus {
        set: "Vainglorious Sovereigns",
        segment: "vainglorioussovereigns",
        numbered_from: 65,
        cards: 7,
        shared_cards: &["6.1", "8.2", "8.3", "8.4", "8.5", "8.6", "13.1", "17.1"],
        card_defined_tokens: &["1.1", "8.1"],
        shared_tokens: &[],
        rarities: &[("Common", 4), ("Rare", 5), ("Epic", 3), ("Legendary", 3)],
    },
];

/// R6063200: a set's Artifacts, counted apart from its cards and tokens: an Artifact is in no deck, so no card,
/// token or rarity count holds it.
pub struct ArtifactCensus {
    /// The set's name, as `SetName::as_str` writes it.
    pub set: &'static str,
    /// Its Artifacts' indices, as the set's brief numbers them.
    pub indices: &'static [&'static str],
    /// R6063400: those of `indices` no player can win or hold (the brief's Unobtainable ones): an enemy's alone.
    /// There is no Unobtainable rarity, so the census says it and the entry prints Common.
    pub unobtainable: &'static [&'static str],
}

/// Every set's Artifacts; a set it does not name holds none.
pub const ARTIFACT_CENSUS: &[ArtifactCensus] = &[
    // R6063400: the Vainglorious Sovereigns' (docs/vainglorious-sovereigns-set.md VS1, VS10, §8.16): the Boss
    // Auras #O1 to #O6 and the Regenerating Deck #O7, then the encounters' own under their numbers.
    ArtifactCensus {
        set: "Vainglorious Sovereigns",
        indices: &[
            "O1", "O2", "O3", "O4", "O5", "O6", "O7", "A1.1", "A1.2", "A6.1", "A6.2", "A8.1", "A11.1",
            "A12.1", "A12.2", "A13.1", "A13.2", "A14.1", "A17.1", "A17.2", "A18.1", "A18.2",
        ],
        unobtainable: &["O1", "O2", "O3", "O4", "O5", "O6", "O7", "A18.2"],
    },
];

/// R6063200: the indices of `set`'s Artifacts.
pub fn artifact_indices(set: &str) -> &'static [&'static str] {
    ARTIFACT_CENSUS
        .iter()
        .find(|census| census.set == set)
        .map_or(&[], |census| census.indices)
}

/// R6063400: whether the Artifact at `index` of `set` is Unobtainable, an enemy's alone; any other index, and every
/// index of a set the census does not name, is Obtainable.
pub fn is_unobtainable(set: &str, index: &str) -> bool {
    ARTIFACT_CENSUS
        .iter()
        .find(|census| census.set == set)
        .is_some_and(|census| census.unobtainable.contains(&index))
}

/// §5, §7, §8, B2.4: how many catalog entries carry each tag, tokens included (R278: Jlockeed is
/// Core #13 and #14's and the three Classic+ Jlockeed cards'), counted once its set ships (R1420,
/// R1178000, R1857000, R2194000); Token is the census's token total.
pub fn tag_count(tag: Tag) -> usize {
    match tag {
        // Meditative+ #7, #8, #10, #16 and #16.1. Stinkyscape #6, #14, #15, #17, #26, #37, #42, #45, #88,
        // #94, #96, #103, #109, #110, #111, #113, #114, #115, #137, #147 and #147.1. Training Grounds #1,
        // #2, #3, #5, #8, #9, #18, #25, #28, #32, #38 and Legacy #41, #43, #53, #54. Stinkyscape+ #61, #4.1.
        // Felinors vs Humans #1, #2, #5, #6, #10, #12, #13, #18, #22, #35, #40, #41, #42, #46, #47, #48,
        // #49, #52, #53, #54, #59, #60, #63, #64, #67, #68, #69, #73, #74, #74.1, #75, #76, #78, #78.1, #79,
        // #83, #90, #95, #99, #100.2, #101, #103, #106, #107, #108, #109, #110 and #113 (R5222000; #15 left
        // in #5382).
        Tag::Human => {
            39 + meditative(16)
                + meditative_plus(5)
                + stinkyscape(21)
                + training_grounds(15)
                + stinkyscape_plus(13)
                + felinors_vs_humans(48)
        }
        // Not Core #62 nor Classic #32 (R1837000). Stinkyscape #87; Training Grounds #17, #22, #23, #33,
        // Legacy #44 and #51; Stinkyscape+ #4 and #4.1; Felinors vs Humans #44, #57.4, #57.5, #57.6, #62,
        // #65, #69, #70, #71, #81, #83, #84, #88, #89, #94, #96, #97, #98, #98.1, #100.1 and #105.
        Tag::Felinor => {
            9 + meditative(11)
                + stinkyscape(1)
                + training_grounds(6)
                + stinkyscape_plus(2)
                + felinors_vs_humans(21)
        }
        // Meditative+ #20, #20.1, #25; Stinkyscape #4.2, #25; Felinors vs Humans #3, #4, #39, #91, #92, #107.
        Tag::Ky => {
            9 + meditative(6)
                + meditative_plus(3)
                + stinkyscape(2)
                + stinkyscape_plus(1)
                + felinors_vs_humans(6)
        }
        // Meditative+ #21; Stinkyscape #142; Training Grounds #29; Felinors vs Humans #83.
        Tag::Cn => {
            7 + meditative(33)
                + meditative_plus(1)
                + stinkyscape(1)
                + training_grounds(1)
                + stinkyscape_plus(2)
                + felinors_vs_humans(1)
                + stinkyscape_plus_plus(2)
        }
        // Meditative #4, #55, not C+ #61 nor Classic+ #63 and #68, the Field Spells that make Fruit
        // (R1837000). Meditative+ #23; Stinkyscape #21; Training Grounds #59; Felinors vs Humans #66.
        Tag::Fruit => {
            12 + meditative(2)
                + meditative_plus(1)
                + stinkyscape(1)
                + training_grounds(1)
                + stinkyscape_plus(7)
                + felinors_vs_humans(1)
                + stinkyscape_plus_plus(1)
        }
        // Meditative #95; Stinkyscape #150 and #151; Training Grounds #39; Felinors vs Humans #100.
        Tag::CallToChaos => {
            2 + meditative(1)
                + stinkyscape(2)
                + training_grounds(1)
                + stinkyscape_plus(1)
                + felinors_vs_humans(1)
        }
        // Not Core #84 nor Meditative #80. Meditative+ #1.
        // Stinkyscape #44, #116, #148 and #154. Training Grounds #40. Felinors vs Humans #73.
        Tag::Quickdraw => {
            4 + meditative(4)
                + meditative_plus(1)
                + stinkyscape(4)
                + training_grounds(1)
                + stinkyscape_plus(3)
                + felinors_vs_humans(1)
                + stinkyscape_plus_plus(1)
        }
        // Meditative #87 (every tribal tag, R1424), #97 and #97.9; Meditative+ #4.
        // Stinkyscape #124 to #130. Training Grounds Legacy #45 and #48.
        // Felinors vs Humans #17 and #80.
        Tag::Jlockeed => {
            6 + meditative(3)
                + meditative_plus(1)
                + stinkyscape(7)
                + training_grounds(2)
                + stinkyscape_plus(4)
                + felinors_vs_humans(2)
        }
        // Meditative+ #15. Stinkyscape #102.
        // Felinors vs Humans #23 to #29, the Books (not #30, which prints no tag).
        Tag::Book => 14 + meditative_plus(1) + stinkyscape(1) + felinors_vs_humans(7),
        Tag::Pancake => 10,
        // Meditative+ #1.1 to #1.5, #1's helpers.
        // Stinkyscape's ten, T-AI-1 to T-AI-10.
        Tag::Ai => 10 + meditative_plus(5) + stinkyscape(10) + stinkyscape_plus(7),
        // Classic+ #7 and #39. Stinkyscape #40.
        Tag::Plague => 19 + meditative(2) + stinkyscape(1),
        // Meditative #45, #49, #91 and their Primes; Meditative+ #16; Stinkyscape #147; Stinkyscape+ #4;
        // Felinors vs Humans #74, #78, #98 (Catalyst) and their Primes.
        Tag::Catalyst => {
            2 + meditative(3)
                + meditative_plus(1)
                + stinkyscape(1)
                + stinkyscape_plus(1)
                + felinors_vs_humans(3)
        }
        Tag::Prime => {
            2 + meditative(3)
                + meditative_plus(1)
                + stinkyscape(1)
                + stinkyscape_plus(1)
                + felinors_vs_humans(3)
        }
        // Meditative #49, #49.1, not #49.2 nor #49.3. Stinkyscape #6, #26, #37, #87, #88, #109 to #111, #115.
        // Stinkyscape+ #4, #5, #61, #4.1. Felinors vs Humans #74, #74.1, #107.
        Tag::Acclaimed => 2 + meditative(2) + stinkyscape(9) + stinkyscape_plus(4) + felinors_vs_humans(3),
        // Meditative #8 and #20, the tag's only cards. Stinkyscape #148 and #148.1.
        // Felinors vs Humans #196, beside its Plagiarized (R5235001). Stinkyscape++ #39.
        Tag::Wincon => {
            meditative(2)
                + stinkyscape(2)
                + stinkyscape_plus(1)
                + felinors_vs_humans(1)
                + stinkyscape_plus_plus(1)
        }
        // Meditative+ #11 to #13, the Living Potions (R1178000). Felinors vs Humans #85 and #86.
        Tag::Potion => meditative_plus(3) + felinors_vs_humans(2),
        // R1837000, ahead of Stinkyscape: Core #100, #26 to #29; Classic #90; Classic+ #32 to #32.3.
        // Stinkyscape #4.1 to #4.6, #7, #112, #10 to #12 and their nine tokens; Felinors vs Humans #82,
        // #57, #72 and their nine tokens; Stinkyscape++ #39.
        Tag::Terminus => {
            1 + stinkyscape(6) + stinkyscape_plus(9) + felinors_vs_humans(1) + stinkyscape_plus_plus(1)
        }
        Tag::Quest => 1 + stinkyscape(2),
        Tag::Otherworldly => 1 + stinkyscape(3) + felinors_vs_humans(2),
        Tag::OtherOrigins => 3 + stinkyscape(9) + felinors_vs_humans(9),
        // Training Grounds #27 and Legacy #50; Stinkyscape+ #69 (R5691005); Stinkyscape++ #25.
        Tag::JellyBean => 4 + training_grounds(2) + stinkyscape_plus(1) + stinkyscape_plus_plus(1),
        // R1857000, Stinkyscape's four: #27 to #36; #50 to #61, #140 to #143; the four #137 tokens; #91, #92.
        Tag::DroneCore => stinkyscape(10),
        Tag::Weapon => stinkyscape(16) + stinkyscape_plus(9) + stinkyscape_plus_plus(6),
        Tag::WarDoctrine => stinkyscape(4),
        // S01: C+ #49 gains the tag. Felinors vs Humans #111.
        // S+ #142.2 is Swarm, no longer Mindustrial (#5347).
        Tag::Swarm => 1 + stinkyscape(2) + stinkyscape_plus(16) + felinors_vs_humans(1),
        // R2511000: Training Grounds #41 to #60, its twenty Legacy cards.
        Tag::Legacy => training_grounds(20),
        // Stinkyscape's six Resources (T-reknite to T-red-narcor) and five Faction cards, #95 and #159
        // to #162; S #89 Spice too (R5524000). S++ T-water, T-heavy-water.
        Tag::Resource => stinkyscape(7) + stinkyscape_plus(1) + stinkyscape_plus_plus(2),
        Tag::Faction => stinkyscape(5),
        // R3038000: the Dormant Starship, the tag's only card; the Drone Battleships are no Starships.
        Tag::Starship => stinkyscape(1) + stinkyscape_plus(10),
        // R3535002: the Stinkyscape+ set's family tags (counts from SP6).
        Tag::Mindustrial => stinkyscape_plus(77) + stinkyscape_plus_plus(1),
        Tag::Mineral => stinkyscape_plus(7),
        Tag::AutomaAlpha => stinkyscape_plus(5),
        Tag::AutomaBeta => stinkyscape_plus(5),
        Tag::AutomaGamma => stinkyscape_plus(3),
        Tag::AutomaDelta => stinkyscape_plus(6),
        Tag::AutomaOmega => stinkyscape_plus(6),
        Tag::AutomaZeta => stinkyscape_plus(5),
        // S01: S #44 Great Paperclip Theory I gains the tag.
        Tag::Paperclip => stinkyscape(1) + stinkyscape_plus(2),
        // R4577001: the Infinite Assault's tags: its single-player cards count in no total, nor do
        // its `AI` tags (R4577000).
        Tag::Hallucination
        | Tag::Overclock
        | Tag::Batch
        | Tag::Recursion
        | Tag::Jailbreak
        | Tag::Firewall
        | Tag::Scraper
        | Tag::Singularity
        | Tag::Commander => 0,
        // R5235002: FvH's three new tags. Plagiarized is every reprint's, #116 to #197; Roblox-Tool
        // is #19 and #20; Golem #100.1 and #100.2 (not #16.2, which prints no Golem tag).
        Tag::Plagiarized => felinors_vs_humans(82),
        Tag::RobloxTool => felinors_vs_humans(2),
        // R5382000: and the earlier sets' Golem tokens: Core #95.1, Classic+ #73.1, Meditative #95.1,
        // Stinkyscape #150.1, Training Grounds #39.1, Stinkyscape+ #142.1, #142.2.
        Tag::Golem => {
            2 + meditative(1)
                + stinkyscape(1)
                + training_grounds(1)
                + stinkyscape_plus(2)
                + felinors_vs_humans(2)
        }
        // R5382000: Stinkyscape #4.4, Stinkyscape+ T-alnilam and FvH #82: they lose their controller
        // the game.
        Tag::Losecon => stinkyscape(1) + stinkyscape_plus(1) + felinors_vs_humans(1),
        // R5680001: S #62 to #66; S++ #13 to #18.
        Tag::Miner => stinkyscape(5) + stinkyscape_plus_plus(6),
        // Every token of the sets that ship carries it, so its count is their tokens' sum (R1420).
        Tag::Token => CENSUS
            .iter()
            .filter(|census| census.ships())
            .map(SetCensus::token_count)
            .sum(),
    }
}

/// R1420: counts toward the totals only once its set ships.
fn meditative(count: usize) -> usize {
    if set_ships(SetName::Meditative) { count } else { 0 }
}

/// R1420, R1178000: likewise.
fn meditative_plus(count: usize) -> usize {
    if set_ships(SetName::MeditativePlus) {
        count
    } else {
        0
    }
}

/// R1420, R1857000: likewise.
fn stinkyscape(count: usize) -> usize {
    if set_ships(SetName::Stinkyscape) { count } else { 0 }
}

/// R2194000: `count` once Training Grounds ships, else 0.
fn training_grounds(count: usize) -> usize {
    if set_ships(SetName::TrainingGrounds) {
        count
    } else {
        0
    }
}

/// R3535000: `count` once Stinkyscape+ ships, else 0.
fn stinkyscape_plus(count: usize) -> usize {
    if set_ships(SetName::StinkyscapePlus) {
        count
    } else {
        0
    }
}

/// R5235000, R5222000: `count` once Felinors vs Humans ships, else 0.
fn felinors_vs_humans(count: usize) -> usize {
    if set_ships(SetName::FelinorsVsHumans) {
        count
    } else {
        0
    }
}

/// R5680000, R5677000: `count` once Stinkyscape++ ships, else 0.
fn stinkyscape_plus_plus(count: usize) -> usize {
    if set_ships(SetName::StinkyscapePlusPlus) {
        count
    } else {
        0
    }
}
