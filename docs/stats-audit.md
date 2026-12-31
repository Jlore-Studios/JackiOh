# The Extended stats audit

2026-12-25 · issue #8856 (SPEC §9.11, R8856000–R8856002), over #8850 (R8850000–R8850003) and #9123
(R9123000).

Every card, held to one standard: Extended stats lists what its script can choose, roll and pay, and
nothing it cannot. Two tests keep it so:

- `crates/cards/tests/cross/stats_audit.rs` plays every card on both faces in simulated games and compares
  what its plays record with what it declares, both ways. Its two short lists excuse a card, each with a
  reason.
- `crates/scans/tests/acceptance.rs` reads every card script and fails for one that draws from the match rng,
  reports no roll and has no row below.

A new card that rolls a chance it prints reports it (`report_chance`, `report_then` or `report_hit`, `crates/engine/src/chance.rs`) and joins
`CHANCE_DEF_IDS`. A new card that only draws a random card, Unit or place gets a row here.

## What was wrong

| id | card | what |
|---|---|---|
| classic-024 | Book of Knowledge | A printed chance or range that no event told of, so Outcomes stayed empty. A fixed count since #9280, so it declares no chance now. |
| classic-042 | Transmutable Toxins | A printed chance or range that no event told of, so Outcomes stayed empty. |
| classicplus-040 | Appropriations | A printed chance or range that no event told of, so Outcomes stayed empty. |
| classicplus-053 | Book of Tokens | A printed chance or range that no event told of, so Outcomes stayed empty. |
| classicplus-054 | Book of Books | A printed chance or range that no event told of, so Outcomes stayed empty. A fixed count since #9280, so it declares no chance now. |
| core-023 | Reoccurring Dream | A printed chance or range that no event told of, so Outcomes stayed empty. |
| core-042 | Selective Breeding | A printed chance or range that no event told of, so Outcomes stayed empty. |
| felinorsvshumans-025 | Book of Jade | A printed chance or range that no event told of, so Outcomes stayed empty. |
| felinorsvshumans-154 | Plagiarized: Patch Tuesday Exploit | A printed chance or range that no event told of, so Outcomes stayed empty. A fixed count since #9686, so it declares no chance now. |
| infiniteassault-025-1 | Figment | A printed chance or range that no event told of, so Outcomes stayed empty. |
| infiniteassault-047 | Unreal Estate | Its die was recorded, but no Outcomes section was declared. |
| meditative-021 | API Key Fishing | A printed chance or range that no event told of, so Outcomes stayed empty. |
| meditative-036 | CN Peptides | A printed chance or range that no event told of, so Outcomes stayed empty. |
| meditative-039-1 | Auspicious Rock | A printed chance or range that no event told of, so Outcomes stayed empty. |
| meditative-049-1 | YileGPT Prime | Its drawn list was recorded, but no Outcomes section was declared. |
| meditative-081 | Deadman's Hand | A printed chance or range that no event told of, so Outcomes stayed empty. |
| meditative-097-2 | Wishing Well | A printed chance or range that no event told of, so Outcomes stayed empty. |
| meditative-097-8 | Prison | A printed chance or range that no event told of, so Outcomes stayed empty. |
| meditative-102 | Catboy Maid SSR+ | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-007 | The Greatest Heist | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-022 | Gatinsir | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-039 | The Narcor Project | Its chance of a Red Narcor came with #9131, told as #8856 landed. |
| stinkyscape-046 | Circadian Halfcycler | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-102 | Book of No-No Words | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-112 | Job Application | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-112-1 | Paycheck | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-142 | Jade Launcher | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-145 | Fortify Flesh | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-153 | Stimmycheck | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-158 | Stratos Swarm | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-164 | The Syndicate | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-166 | Scanning Probe mk1 | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-167 | Scanning Probe mk2 | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscape-174 | Aerelret | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscapeplus-020 | B-Patch | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscapeplus-052 | Airblast Drill | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscapeplus-053 | Laser Drill | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscapeplus-054 | Pneumatic Drill | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscapeplus-055 | Thorium Reactor | A printed chance or range that no event told of, so Outcomes stayed empty. |
| stinkyscapeplus-059 | Mass Driver | Its Minerals or Resources are drawn at a chance since #9280, told as the Laser Drill's are (S+ #53). |
| stinkyscapeplus-132 | Great Paperclip Theory II | A printed chance or range that no event told of, so Outcomes stayed empty. |
| traininggrounds-049 | Legacy: Reoccurring Dream | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-051 | GIGA Drake | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-074 | Unstable Potion | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-082 | DC Glitch | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-170 | Gachaholics Anonymous | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-182 | Minion Wave | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-190 | Deal with the Devil | A random deal that no event told of. Since #9131 the deal is always chosen, so it declares no Outcomes. |
| vainglorious-192 | Call to Chaos (Vain Edition) | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-206 | Crackle | A printed chance or range that no event told of, so Outcomes stayed empty. |
| vainglorious-038 | Miho | Mighty was recorded as an Embiggen, so it had an Embiggened table. |
| vainglorious-044 | Catherine | Mighty was recorded as an Embiggen, so it had an Embiggened table. |
| vainglorious-054 | Viola | Mighty was recorded as an Embiggen, so it had an Embiggened table. |
| vainglorious-069 | Yates | Mighty was recorded as an Embiggen, so it had an Embiggened table. |
| vainglorious-096-1 | The Last Hero | Mighty was recorded as an Embiggen, so it had an Embiggened table. |
| vainglorious-106 | Lyra | Mighty was recorded as an Embiggen, so it had an Embiggened table. |
| vainglorious-177 | Malene | Mighty was recorded as an Embiggen, so it had an Embiggened table. |

Choices needed no change: the cards #8850 listed as recording none (The Power to Punish, The Power to Thrive,
Megabase, Icecream Vendor, Icy Heart, The Gauntlet, Tylannt, Bonesaw, Flood, Twisting Nether) record theirs
since #9123, and the simulated games fill each. Manifestor's secret pick and Anguish Amulet's choice each
turn stay unrecorded, as the test's list says.

## Scripts that draw and report no roll

### The card, Unit, place or order drawn is the record's own

What was drawn shows as an Output, a play or a board change; no outcome has a name of its own.

| id | card |
|---|---|
| battlegrounds-054 | My Pawn |
| battlegrounds-059 | Freeze Ray |
| battlegrounds-060 | Hit Job |
| battlegrounds-061 | Surprise Audit |
| battlegrounds-096 | Soul Mirror |
| battlegrounds-097 | Plagiarized: Social Engineer |
| battlegrounds-098 | Normalization Module |
| classic-010 | Exile |
| classic-022 | Mid Runner |
| classic-035 | Prep |
| classic-037 | Last Hurrah |
| classic-040 | MC Tech |
| classicplus-008 | Withering Storm |
| classicplus-012-7 | Legion of the Hungry |
| classicplus-025 | Soul Shot |
| classicplus-037 | Wardrum |
| core-043 | Big Felinor |
| felinorsvshumans-045 | Subject 9 |
| felinorsvshumans-051 | Scavenger's Ingenuity |
| felinorsvshumans-056 | Pressure Plate |
| felinorsvshumans-060-2 | Tools of Cremation |
| felinorsvshumans-071 | Felinor Reanimator |
| felinorsvshumans-079 | Post Human Aesthetist |
| felinorsvshumans-093 | Twin Tyrant |
| felinorsvshumans-102 | Diving Gryphon |
| felinorsvshumans-105 | Maddened Felinor |
| felinorsvshumans-121 | Plagiarized: Compute Shard |
| felinorsvshumans-123 | Plagiarized: Doppelganger Protocol |
| felinorsvshumans-125 | Plagiarized: Fingerprinter |
| felinorsvshumans-163 | Plagiarized: Scrape the Graveyard |
| felinorsvshumans-180 | Plagiarized: Rollback Point |
| felinorsvshumans-181 | Plagiarized: Social Engineer |
| felinorsvshumans-186 | Plagiarized: Clone Vat |
| infiniteassault-028 | Doppelganger Protocol |
| infiniteassault-099 | Recall |
| infiniteassault-110 | Infinite Loop |
| infiniteassault-127 | Bad Prompt |
| infiniteassault-138 | Social Engineer |
| infiniteassault-174 | Scrape the Graveyard |
| infiniteassault-175 | Fingerprinter |
| infiniteassault-189 | Clone Vat |
| infiniteassault-194 | Compute Shard |
| infiniteassault-211 | Grey Goo |
| infiniteassault-215 | The Optimizer |
| infiniteassault-224 | Rollback Point |
| infiniteassault-225 | Root Kit, the Exploiter |
| meditative-001 | Disruptive Disruptor |
| meditative-008 | Reach the Summit |
| meditative-062 | Small Time Recruits |
| meditative-064 | Traitorous Blood |
| meditative-076 | Do or Die |
| meditative-085 | Playtester |
| stinkyscape-004-5 | 1v1 Final Destination |
| stinkyscape-011-2 | Arcane Missiles |
| stinkyscape-018-3 | CASPER |
| stinkyscape-125 | Jlockeed's Spacerace Propaganda |
| stinkyscape-087 | Siva 1 |
| stinkyscapeplus-006 | Wines McCheese |
| stinkyscapeplus-025 | Snom Bunny |
| stinkyscapeplus-076 | Ayys LMAO |
| stinkyscapeplus-098 | Doomed Ship |
| stinkyscapeplus-099 | Big Time Recruits |
| stinkyscapeplus-121 | Toxopid |
| stinkyscapeplus-137 | The Perfect Pair |
| stinkyscapeplus-141 | Stinky 1x Engineer |
| vaingloriousplus-022-4 | It That Betrays |
| jlorejlards-029 | Mother Witch |
| vainglorious-038 | Miho |
| vainglorious-054 | Viola |
| vainglorious-059 | Frostburn |
| vainglorious-091 | Coronation |
| vainglorious-096 | Hero's Journey |
| vainglorious-129 | 5v5 ARAM |
| vainglorious-161 | Ocean Tracenami |
| vainglorious-177 | Malene |
| vainglorious-197 | Tempo Discard |
| vainglorious-200 | In Pursuit of Arcane Dust |
| vainglorious-215-6 | Hrimthurr |
| vainglorious-215-7 | Fimbulwinter |

### A rare roll the card does not print

A row would tell of it.

| id | card |
|---|---|
| felinorsvshumans-057-3 | Felinor Companion |
| stinkyscape-044 | Great Paperclip Theory I |
| stinkyscape-147-2 | Wardrum Blob |
| meditative-039-1 | Auspicious Rock |

### Fixed when the card is made, or chosen unless a cast makes it

| id | card |
|---|---|
| vainglorious-075 | Stable Potion |
| vainglorious-080-3 | Mechanic Break mk1 |
| vainglorious-080-5 | Mechanic Break mk3 |
| stinkyscape-006 | Tylannt |

### An offer or a question drawn

The player's answer is the choice recorded.

| id | card |
|---|---|
| core-082 | KY's Trial |
| felinorsvshumans-081 | Old-Timer Catboy |
| stinkyscape-018-1 | MELCHIOR |
| stinkyscape-004-2 | KY's Last Exam |

### One entry of a list that is itself reported

| id | card |
|---|---|
| vainglorious-193 | Call to Chaos (Glorious Edition) |
| stinkyscape-t-anomaly-found | Anomaly Found! |

### A script kept for old replays

Today's script draws nothing of the kind.

| id | card |
|---|---|
| classicplus-007 | The House |
| classicplus-019-2 | Jungle Loser |
| meditative-032 | Spiritually 中国 |
