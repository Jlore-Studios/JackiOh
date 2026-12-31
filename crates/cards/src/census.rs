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
    /// Non-token cards, indexed 1..=cards but the `unused` numbers.
    pub cards: usize,
    /// R7758000: numbers in 1..=cards the designer left unused (Vainglorious #175), each no card.
    pub unused: &'static [usize],
    /// Non-token cards outside the set's numbers, indexed T-name (R1857001: Stinkyscape's Dormant
    /// Starship); each counts as a card.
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
        self.cards - self.unused.len() + self.shared_cards.len()
    }

    /// The numbers its non-token cards take, 1..=cards but the unused ones (R7758000).
    pub fn numbers(&self) -> impl Iterator<Item = usize> + '_ {
        (1..=self.cards).filter(|n| !self.unused.contains(n))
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
        cards: 100,
        unused: &[],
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
        cards: 90,
        unused: &[],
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
        cards: 78,
        unused: &[],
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
        cards: 102,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &[
            "19.1", "22.1", "28.1", "30.1", "39.1", "39.2", "39.3", "39.4", "39.5", "39.6", "45.1", "49.1",
            "49.2", "49.3", "70.1", "71.1", "91.1", "93.1", "93.2", "93.3", "95.1", "96.1", "97.1", "97.2",
            "97.3", "97.4", "97.5", "97.6", "97.7", "97.8", "97.9",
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
        cards: 26,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &["1.1", "1.2", "1.3", "1.4", "1.5", "1.6", "16.1", "20.1"],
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
        cards: 177,
        unused: &[],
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
            "T-drone-core-xxx",
            "T-map-to-the-ancient-fleet",
            "T-reknite",
            "T-korrelite",
            "T-gellium",
            "T-axnit",
            "T-narcor",
            "T-red-narcor",
            "T-anomaly-found",
            "T-cheap-contract",
            "T-professional-contract",
            "T-elite-contract",
            "T-supreme-contract",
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
        cards: 60,
        unused: &[],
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
        cards: 166,
        unused: &[],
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
            "T-warhero-token-tag",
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
            "T-terminus-starship-last-light",
            "T-terminus-starship-ashen-skiff",
            "T-terminus-starship-final-ferry",
            "T-terminus-starship-dusk-tender",
            "T-terminus-starship-cinder-barge",
            "T-terminus-starship-grave-horizon",
            "T-terminus-starship-long-goodbye",
            "T-terminus-starship-cold-sun",
            "T-terminus-starship-final-harvest",
            "T-terminus-starship-starless-hymn",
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
            ("Epic", 40),
            ("Legendary", 30),
            ("Mythic", 13),
        ],
    },
    // R1420, R5235000, R5222000: the Felinors vs Humans set (docs/felinors-vs-humans-set.md FV1, §8.14):
    // 197 cards (#116 to #197 the 82 Plagiarized reprints) and 36 tokens, after Stinkyscape+; #82.1 Weakened
    // Shrinking Felinor since #6510.
    SetCensus {
        set: "Felinors vs Humans",
        segment: "felinorsvshumans",
        cards: 197,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &[
            "16.1", "16.2", "19.1", "20.1", "49.1", "57.1", "57.2", "57.3", "57.4", "57.5", "57.6", "60.1",
            "60.2", "72.1", "72.2", "72.3", "74.1", "78.1", "82.1", "98.1", "98.2", "100.1", "100.2",
            "112.1", "112.2", "112.3", "112.4", "112.5", "112.6", "112.7", "112.8", "112.9", "112.10",
            "112.11", "112.12", "112.13",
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
    // 43 cards and two shared tokens, after Felinors vs Humans; #6.1 Tiny Spacemine since #6510 (R6510004).
    SetCensus {
        set: "Stinkyscape++",
        segment: "stinkyscapeplusplus",
        cards: 43,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &["6.1"],
        shared_tokens: &["T-water", "T-heavy-water"],
        rarities: &[
            ("Common", 11),
            ("Rare", 12),
            ("Epic", 9),
            ("Legendary", 10),
            ("Mythic", 1),
        ],
    },
    // R1420, R5865100, R7758000: the Vainglorious set, shipped since R8144000 (docs/vainglorious-set.md VG1): #175 unused.
    SetCensus {
        set: "Vainglorious",
        segment: "vainglorious",
        cards: 220,
        unused: &[175],
        shared_cards: &[],
        card_defined_tokens: &[
            "4.1", "4.2", "4.3", "4.4", "4.5", "13.1", "18.1", "54.1", "54.2", "62.1", "78.1", "78.2",
            "78.3", "79.1", "80.1", "80.2", "80.3", "80.4", "80.5", "80.6", "81.1", "81.2", "81.3", "81.4",
            "81.5", "87.1", "96.1", "96.2", "97.1", "97.2", "123.1", "151.1", "153.1", "180.1", "180.2",
            "180.3", "180.4", "191.1", "191.2", "192.1", "192.2", "215.1", "215.2", "215.3", "215.4",
            "215.5", "215.6", "215.7",
        ],
        shared_tokens: &[
            "T-cheap-covenant",
            "T-professional-covenant",
            "T-elite-covenant",
            "T-supreme-covenant",
        ],
        rarities: &[
            ("Common", 45),
            ("Rare", 76),
            ("Epic", 58),
            ("Legendary", 30),
            ("Mythic", 10),
        ],
    },
    // R9663000: the Vainglorious+ set (docs/vainglorious-plus-set.md VP1), wrapped into Vainglorious.
    SetCensus {
        set: "Vainglorious+",
        segment: "vaingloriousplus",
        cards: 22,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &["4.1", "4.2", "22.1", "22.2", "22.3", "22.4"],
        shared_tokens: &["T-smoke", "T-false-vacuum"],
        rarities: &[
            ("Common", 5),
            ("Rare", 3),
            ("Epic", 6),
            ("Legendary", 6),
            ("Mythic", 2),
        ],
    },
    // R4577000: the Infinite Assault (docs/infinite-assault.md IA11), single-player: in no total or tag count.
    SetCensus {
        set: "Infinite Assault",
        segment: "infiniteassault",
        cards: 240,
        unused: &[],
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
    // R8363000: the Puzzle Box, the puzzles' own set, single-player and held for good: in no total or tag count.
    SetCensus {
        set: "Puzzle Box",
        segment: "puzzlebox",
        cards: 38,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &[],
        shared_tokens: &[],
        rarities: &[
            ("Common", 8),
            ("Rare", 16),
            ("Epic", 13),
            ("Legendary", 0),
            ("Mythic", 1),
        ],
    },
    // R9249052: Battlegrounds' own cards are in no total or tag count.
    SetCensus {
        set: "Battlegrounds",
        segment: "battlegrounds",
        cards: 98,
        // #9965 took 70 to 83 of the numbers kept for it.
        unused: &[84, 85, 86, 87, 88, 89],
        shared_cards: &[],
        card_defined_tokens: &["39.1", "91.1"],
        shared_tokens: &[],
        rarities: &[
            ("Common", 31),
            ("Rare", 25),
            ("Epic", 24),
            ("Legendary", 10),
            ("Mythic", 2),
        ],
    },
    // R10370000: nor are Jlore Jlards' own.
    SetCensus {
        set: "Jlore Jlards",
        segment: "jlorejlards",
        cards: 40,
        unused: &[],
        shared_cards: &[],
        card_defined_tokens: &[],
        shared_tokens: &[],
        rarities: &[
            ("Common", 17),
            ("Rare", 15),
            ("Epic", 6),
            ("Legendary", 1),
            ("Mythic", 1),
        ],
    },
];

/// §5, §7, §8, B2.4: how many catalog entries carry each tag, tokens included (R278: Jlockeed is
/// Core #13 and #14's and the three Classic+ Jlockeed cards'), counted once its set ships (R1420,
/// R1178000, R1857000, R2194000); Token is the census's token total.
pub fn tag_count(tag: Tag) -> usize {
    match tag {
        // Meditative+ #7, #8, #10, #16 and #16.1. Stinkyscape #6, #14, #15, #17, #26, #37, #42, #45, #88,
        // #94, #96, #103, #109, #110, #111, #113, #114, #115, #137, #147 and #147.1. Training Grounds #1,
        // #2, #3, #5, #8, #9, #18, #25, #28, #32, #38 and Legacy #41, #43, #53, #54. Stinkyscape+ #4, #4.1,
        // #5, #6, #7 (Blood Bonder since #5865), #25, #26.1, #33, #34, #61, #75, #141, #162 and #163.
        // Felinors vs Humans #1, #2, #5, #6, #10, #12, #13, #18, #22, #35, #40, #41, #42, #46, #47, #48,
        // #49, #52, #53, #54, #59, #60, #63, #64, #67, #68, #69, #73, #74, #74.1, #75, #76, #78, #78.1, #79,
        // #83, #90, #95, #99, #100.2, #101, #103, #106, #107, #108, #109, #110 and #113 (R5222000; #15 left
        // in #5382).
        Tag::Human => {
            39 + shipped_count(SetName::Meditative, 16)
                + shipped_count(SetName::MeditativePlus, 5)
                + shipped_count(SetName::Stinkyscape, 21)
                + shipped_count(SetName::TrainingGrounds, 15)
                + shipped_count(SetName::StinkyscapePlus, 14)
                + shipped_count(SetName::FelinorsVsHumans, 48)
                + shipped_count(SetName::Vainglorious, 40)
                + shipped_count(SetName::VaingloriousPlus, 11)
        }
        // Not Core #62 nor Classic #32 (R1837000). Stinkyscape #87; Training Grounds #17, #22, #23, #33,
        // Legacy #44 and #51; Stinkyscape+ #4 and #4.1; Felinors vs Humans #44, #57.4, #57.5, #57.6, #62,
        // #65, #69, #70, #71, #81, #82.1 (since #6510), #83, #84, #88, #89, #94, #96, #97, #98, #98.1,
        // #100.1 and #105.
        Tag::Felinor => {
            9 + shipped_count(SetName::Meditative, 11)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::TrainingGrounds, 6)
                + shipped_count(SetName::StinkyscapePlus, 2)
                + shipped_count(SetName::FelinorsVsHumans, 22)
                + shipped_count(SetName::Vainglorious, 3)
                + shipped_count(SetName::VaingloriousPlus, 2)
        }
        // Meditative+ #20, #20.1, #25; Stinkyscape #4.2, #25; Felinors vs Humans #3, #4, #39, #91, #92, #107.
        Tag::Ky => {
            9 + shipped_count(SetName::Meditative, 6)
                + shipped_count(SetName::MeditativePlus, 3)
                + shipped_count(SetName::Stinkyscape, 2)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::FelinorsVsHumans, 6)
                + shipped_count(SetName::Vainglorious, 1)
        }
        // Meditative+ #21; Stinkyscape #142; Training Grounds #29; Felinors vs Humans #83.
        Tag::Cn => {
            7 + shipped_count(SetName::Meditative, 34)
                + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::TrainingGrounds, 1)
                + shipped_count(SetName::StinkyscapePlus, 2)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 2)
                + shipped_count(SetName::Vainglorious, 6)
                + shipped_count(SetName::VaingloriousPlus, 1)
        }
        // Meditative #4, #55, not C+ #61 nor Classic+ #63 and #68, the Field Spells that make Fruit
        // (R1837000). Meditative+ #23; Stinkyscape #21; Training Grounds #59; Felinors vs Humans #66.
        Tag::Fruit => {
            12 + shipped_count(SetName::Meditative, 2)
                + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::TrainingGrounds, 1)
                + shipped_count(SetName::StinkyscapePlus, 7)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 1)
        }
        // Meditative #95; Stinkyscape #150 and #151; Training Grounds #39; Felinors vs Humans #100;
        // Vainglorious #192 and #193.
        Tag::CallToChaos => {
            2 + shipped_count(SetName::Meditative, 1)
                + shipped_count(SetName::Stinkyscape, 2)
                + shipped_count(SetName::TrainingGrounds, 1)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::Vainglorious, 2)
        }
        // Not Core #84 nor Meditative #80. Meditative+ #1.
        // Stinkyscape #44, #116, #148 and #154. Training Grounds #40. Felinors vs Humans #73.
        Tag::Quickdraw => {
            4 + shipped_count(SetName::Meditative, 4)
                + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 4)
                + shipped_count(SetName::TrainingGrounds, 1)
                + shipped_count(SetName::StinkyscapePlus, 3)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 1)
                + shipped_count(SetName::Vainglorious, 6)
        }
        // Meditative #87 (every tribal tag, R1424), #97 and #97.9; Meditative+ #4.
        // Stinkyscape #124 to #130. Training Grounds Legacy #45 and #48.
        // Felinors vs Humans #17 and #80.
        Tag::Jlockeed => {
            6 + shipped_count(SetName::Meditative, 3)
                + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 7)
                + shipped_count(SetName::TrainingGrounds, 2)
                + shipped_count(SetName::StinkyscapePlus, 4)
                + shipped_count(SetName::FelinorsVsHumans, 2)
        }
        // Meditative+ #15. Stinkyscape #102.
        // Felinors vs Humans #23 to #29, the Books (not #30, which prints no tag).
        Tag::Book => {
            14 + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::FelinorsVsHumans, 7)
        }
        Tag::Pancake => 10,
        // Meditative+ #1.1 to #1.6, #1's helpers.
        // Stinkyscape's ten, T-AI-1 to T-AI-10.
        Tag::Ai => {
            10 + shipped_count(SetName::MeditativePlus, 6)
                + shipped_count(SetName::Stinkyscape, 10)
                + shipped_count(SetName::StinkyscapePlus, 7)
        }
        // Classic+ #7 and #39. Stinkyscape #40.
        Tag::Plague => 19 + shipped_count(SetName::Meditative, 2) + shipped_count(SetName::Stinkyscape, 1),
        // Meditative #45, #49, #91 and their Primes; Meditative+ #16; Stinkyscape #147; Stinkyscape+ #4;
        // Felinors vs Humans #74, #78, #98 (Catalyst) and their Primes.
        Tag::Catalyst => {
            2 + shipped_count(SetName::Meditative, 3)
                + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::FelinorsVsHumans, 3)
                + shipped_count(SetName::Vainglorious, 2)
        }
        Tag::Prime => {
            2 + shipped_count(SetName::Meditative, 3)
                + shipped_count(SetName::MeditativePlus, 1)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::FelinorsVsHumans, 3)
                + shipped_count(SetName::Vainglorious, 3)
        }
        // Meditative #49, #49.1, not #49.2 nor #49.3. Stinkyscape #6, #26, #37, #87, #88, #109 to #111, #115.
        // Stinkyscape+ #4, #5, #61, #4.1. Felinors vs Humans #74, #74.1, #107.
        Tag::Acclaimed => {
            2 + shipped_count(SetName::Meditative, 2)
                + shipped_count(SetName::Stinkyscape, 9)
                + shipped_count(SetName::StinkyscapePlus, 4)
                + shipped_count(SetName::FelinorsVsHumans, 3)
                + shipped_count(SetName::Vainglorious, 7)
                + shipped_count(SetName::VaingloriousPlus, 1)
        }
        // Meditative #8 and #20, the tag's only cards. Stinkyscape #148 and #148.1.
        // Felinors vs Humans #196, beside its Plagiarized (R5235001). Stinkyscape++ #39.
        Tag::Wincon => {
            shipped_count(SetName::Meditative, 2)
                + shipped_count(SetName::Stinkyscape, 2)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 1)
        }
        // Meditative+ #11 to #13, the Living Potions (R1178000). Felinors vs Humans #85 and #86.
        // Vainglorious #74, #75 and #77, and the tokens #78.1 to #78.3 (R8341007); #32 (R8341011).
        Tag::Potion => {
            shipped_count(SetName::MeditativePlus, 3)
                + shipped_count(SetName::FelinorsVsHumans, 2)
                + shipped_count(SetName::Vainglorious, 7)
        }
        // R1837000, ahead of Stinkyscape: Core #100, #26 to #29; Classic #90; Classic+ #32 to #32.3.
        // Stinkyscape #4.1 to #4.6, #7, #112, #10 to #12 and their nine tokens; Felinors vs Humans #82,
        // #57, #72 and their nine tokens; Stinkyscape++ #39.
        Tag::Terminus => {
            1 + shipped_count(SetName::Stinkyscape, 6)
                + shipped_count(SetName::StinkyscapePlus, 9)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 1)
                + shipped_count(SetName::Vainglorious, 1)
                + shipped_count(SetName::VaingloriousPlus, 1)
        }
        Tag::Quest => 1 + shipped_count(SetName::Stinkyscape, 2) + shipped_count(SetName::Vainglorious, 5),
        Tag::Otherworldly => {
            1 + shipped_count(SetName::Stinkyscape, 3)
                + shipped_count(SetName::FelinorsVsHumans, 2)
                + shipped_count(SetName::Vainglorious, 2)
                + shipped_count(SetName::VaingloriousPlus, 1)
        }
        Tag::OtherOrigins => {
            3 + shipped_count(SetName::Stinkyscape, 9)
                + shipped_count(SetName::FelinorsVsHumans, 9)
                + shipped_count(SetName::Vainglorious, 9)
                + shipped_count(SetName::VaingloriousPlus, 3)
        }
        // Training Grounds #27 and Legacy #50; Stinkyscape+ #69 (R5691005); Stinkyscape++ #25.
        Tag::JellyBean => {
            4 + shipped_count(SetName::TrainingGrounds, 2)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 1)
                + shipped_count(SetName::Vainglorious, 2)
        }
        // R1857000, Stinkyscape's two: #27 to #36; #50 to #61, #140 to #143.
        // R8566018: and T-drone-core-xxx.
        Tag::DroneCore => shipped_count(SetName::Stinkyscape, 11),
        Tag::Weapon => {
            shipped_count(SetName::Stinkyscape, 16)
                + shipped_count(SetName::StinkyscapePlus, 9)
                + shipped_count(SetName::StinkyscapePlusPlus, 6)
        }
        // R7619000, R8851000: no card carries one since issues #7619 and #8851; the variants stay for older snapshots.
        Tag::Swarm
        | Tag::AutomaAlpha
        | Tag::AutomaBeta
        | Tag::AutomaGamma
        | Tag::AutomaDelta
        | Tag::AutomaOmega
        | Tag::AutomaZeta
        | Tag::Faction
        | Tag::Paperclip
        | Tag::RollLock
        | Tag::WarDoctrine
        | Tag::Minion => 0,
        // R10226000: the animals and the monsters, listed in `docs/beast-and-fleet.md`; not the Battlegrounds set's
        // eleven, which never ship.
        Tag::Beast => {
            18 + shipped_count(SetName::Meditative, 3)
                + shipped_count(SetName::Stinkyscape, 2)
                + shipped_count(SetName::TrainingGrounds, 1)
                + shipped_count(SetName::StinkyscapePlus, 12)
                + shipped_count(SetName::FelinorsVsHumans, 6)
                + shipped_count(SetName::StinkyscapePlusPlus, 2)
                + shipped_count(SetName::Vainglorious, 15)
                + shipped_count(SetName::VaingloriousPlus, 2)
        }
        // R10226000: every Unit that prints Starship Piece, the ships and their drones, listed there too; not the
        // Battlegrounds set's five.
        Tag::Fleet => {
            shipped_count(SetName::Stinkyscape, 72)
                + shipped_count(SetName::StinkyscapePlus, 48)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 25)
                + shipped_count(SetName::Vainglorious, 1)
        }
        // R2511000: Training Grounds #41 to #60, its twenty Legacy cards.
        Tag::Legacy => shipped_count(SetName::TrainingGrounds, 20),
        // Stinkyscape's six Resources (T-reknite to T-red-narcor); S #89 Spice too (R5524000). S++ T-water, T-heavy-water.
        Tag::Resource => {
            shipped_count(SetName::Stinkyscape, 7)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::StinkyscapePlusPlus, 2)
        }
        // Jlore Jlards' own tags (§19): its cards count in no total.
        Tag::Currency | Tag::Valor => 0,
        // R3038000: the Dormant Starship, the tag's only card; the Drone Battleships are no Starships. The twenty
        // Terminus Starships (R6216004).
        Tag::Starship => shipped_count(SetName::Stinkyscape, 1) + shipped_count(SetName::StinkyscapePlus, 20),
        // R3535002: the Stinkyscape+ set's family tags (counts from SP6).
        Tag::Mindustrial => {
            shipped_count(SetName::StinkyscapePlus, 77) + shipped_count(SetName::StinkyscapePlusPlus, 1)
        }
        Tag::Mineral => shipped_count(SetName::StinkyscapePlus, 7),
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
        Tag::Plagiarized => shipped_count(SetName::FelinorsVsHumans, 82),
        Tag::RobloxTool => shipped_count(SetName::FelinorsVsHumans, 2),
        // R5382000: and the earlier sets' Golem tokens: Core #95.1, Classic+ #73.1, Meditative #95.1,
        // Stinkyscape #150.1, Training Grounds #39.1, Stinkyscape+ #142.1, #142.2.
        Tag::Golem => {
            2 + shipped_count(SetName::Meditative, 1)
                + shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::TrainingGrounds, 1)
                + shipped_count(SetName::StinkyscapePlus, 2)
                + shipped_count(SetName::FelinorsVsHumans, 2)
                + shipped_count(SetName::Vainglorious, 2)
        }
        // R5382000: Stinkyscape #4.4, Stinkyscape+ T-alnilam and FvH #82: they lose their controller
        // the game.
        Tag::Losecon => {
            shipped_count(SetName::Stinkyscape, 1)
                + shipped_count(SetName::StinkyscapePlus, 1)
                + shipped_count(SetName::FelinorsVsHumans, 1)
                + shipped_count(SetName::Vainglorious, 1)
        }
        // R5680001: S #62 to #66; S++ #13 to #18.
        Tag::Miner => shipped_count(SetName::Stinkyscape, 5) + shipped_count(SetName::StinkyscapePlusPlus, 6),
        // R5865100, R7758000: the Vainglorious Items, each with its kind, and its Heroes (VG1).
        Tag::Item => shipped_count(SetName::Vainglorious, 49),
        Tag::DefenseItem => shipped_count(SetName::Vainglorious, 9),
        Tag::PowerItem => shipped_count(SetName::Vainglorious, 11),
        Tag::CrystalItem => shipped_count(SetName::Vainglorious, 11),
        Tag::UtilityItem => shipped_count(SetName::Vainglorious, 10),
        Tag::ConsumableItem => shipped_count(SetName::Vainglorious, 8),
        Tag::Heroic => shipped_count(SetName::Vainglorious, 8) + shipped_count(SetName::VaingloriousPlus, 1),
        // R7758000: the complete list's tags (VG1); R7760010 is the Disciple tag.
        Tag::Disciple => {
            shipped_count(SetName::Vainglorious, 7) + shipped_count(SetName::VaingloriousPlus, 1)
        }
        Tag::Trace => shipped_count(SetName::Vainglorious, 5),
        // Every token of the sets that ship carries it, so its count is their tokens' sum (R1420).
        Tag::Token => CENSUS
            .iter()
            .filter(|census| census.ships())
            .map(SetCensus::token_count)
            .sum(),
    }
}

/// R1420, R1178000, R1857000, R2194000, R3535000, R5222000, R5235000, R5677000,
/// R5680000, R5865100: `count` once `set` ships, else 0.
fn shipped_count(set: SetName, count: usize) -> usize {
    if set_ships(set) { count } else { 0 }
}
