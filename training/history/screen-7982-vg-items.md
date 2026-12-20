# Screen record, #7982: the Vainglorious wave 2 Items group's six watched or banned cards, swept again

**Not a report of record.** `cargo jackioh sweep --write` reads only the reports `crates/ai/src/shadow_ban.rs`'s
header names, and this one is not among them: the shadow ban stays as `sweep-2026-12-19.md` wrote it (R8388000).
This is the evidence behind #7982's pull request (R7982000 to R7982005).

- **Cards**: VG #14 Teleport Beans, #41 Flare Gun, #42 Storm Crown, #43 Shiversteel, #56 Healing Flask and
  #89 Eternal Forge, the six of the group's ten that the record banned or watched. #15, #31, #32 and #70 it
  cleared, so they were not swept again.
- **Tree**: `main` at `2d72b1a41d2c` with the branch's changes, none of which reaches `crates/ai/src/`'s play
  (only two waiver reasons in `config.rs` changed), built `--release`.
- **How it ran**: as `.github/workflows/sweep.yml` runs it, one card per process in three lanes on a 4-core
  machine: pass 1 `jackioh sweep --json <id>` (06:30 to 06:58 UTC), pass 2 `jackioh sweep --pass2 <the six
  pass-1 files> <id>` (06:58 to 08:02 UTC), then `jackioh sweep --report <pass-1 files> <pass-2 files>`.
- **Verdicts**: #41 banned (`error` at Easy Radiant in `sweep2:easy:vainglorious-041:radiant:15`, the record's
  own failing game, with R8388000's `ai:hidden` panic; `neverPlayed` at Hard base, 0 plays in 32 playable
  turns); #14, #42 and #43 watched (each pass-1 at-risk mark cleared by pass 2 at its tier but #43's Easy
  Radiant, 1 play in 42 playable turns); #56 and #89 cleared. On `main` with R7985001 (#8469) the error is
  gone and #41 is banned for its `neverPlayed` alone (the last section below).

## The sweep's own report

The report as `jackioh sweep --report` printed it, its headings one level down.

## AI shadow-ban sweep

Run 2026-12-20 (UTC): pass 1 over 6 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 6 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}; 1 banned, 3 watched, 0 unswept, 13 suspect line(s).

### Pass 1 flags (a `neverPlayed`, `selfHarm` or `selfKill` here only puts a card at risk)

| id | name | tier | face | flags | drawn/games | affordable turns | draw-cast games | playable turns | plays | uses | landed uses | errors | timeouts | raw timeouts | mean eval delta |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vainglorious-014 | Teleport Beans | hard | base | neverPlayed | 1/8 | 6 | 0 | 6 | 0 | 0 | 0 | 0 | 0 | 32 | n/a |
| vainglorious-043 | Shiversteel | hard | radiant | neverPlayed | 2/8 | 7 | 0 | 7 | 0 | 0 | 0 | 0 | 0 | 4 | n/a |

### At risk (424): pass 1 at half strength, SHADOW_BAN and SHADOW_WATCH

classic-015 Nose Hunter, classic-018 Glitch in the System, classic-026 Rapid Draw, classic-037 Last Hurrah, classic-038 Jackiestan Auctioneer, classic-043 Plague Nuke, classic-044 Back from the GY, classic-050 Voidwalker, classic-055 Book of Wildfire, classic-065 Ace in the Hole, classic-066 EU Striker, classic-070 Book of Plague, classic-074 Corpse Plantation, classic-089 Paul Allen's Ghost, classicplus-003 Second Amendment Snake, classicplus-009 Silence, classicplus-014 Forever&, classicplus-017 Conjure Rush Token++, classicplus-022 Blood Moon, classicplus-029 Portal to the Past, classicplus-031 Fusion Lab, classicplus-034 Memory Leak, classicplus-036 Conjure Bones, classicplus-041 KY's Constant, classicplus-042 KY's Test, classicplus-044 Simplicity Audit, classicplus-045 Complexity Audit, classicplus-063 Fruit Tree, classicplus-065 Two Grapes, classicplus-066 Vine of Grapes, classicplus-078 Claude's Datacenter, core-001 Big D-fender, core-005 Stockpile, core-006 Mana Well, core-007 Jewelosco Scarab, core-016 Hit Job, core-017 Flood, core-026 Glowy Jelly Bean, core-034 Collateral Damage, core-048 5pek Controller, core-057 Conjure KY, core-059 Unbiased Immigration, core-078 /fullsend, core-083 Transmogulate, core-086 "Miss" Mrow, core-087 Pocket Chaos, core-090 Super-Virus Injection, core-092 Felinor Fiender, core-094 Genn's Greed, core-099 Craft a Card, felinorsvshumans-002 M.O.T.H.E.R, felinorsvshumans-003 KY's Pocket Galaxy, felinorsvshumans-004 KY's Unification Mandate, felinorsvshumans-006 Overpaid Intern, felinorsvshumans-008 Joy!, felinorsvshumans-009 Whimsy and Joy!, felinorsvshumans-016 Travertine, felinorsvshumans-019 Trowel, felinorsvshumans-020 Bomb, felinorsvshumans-024 Book of Starflight, felinorsvshumans-025 Book of Jade, felinorsvshumans-027 Book of Monstruo, felinorsvshumans-030 Big Book, felinorsvshumans-032 Refreshable Shop, felinorsvshumans-034 Half-True Craft a Card, felinorsvshumans-036 Heartrock, felinorsvshumans-038 Short Term Loan, felinorsvshumans-039 Whisperer of KY, felinorsvshumans-051 Scavenger's Ingenuity, felinorsvshumans-052 Ace Hunter Jay, felinorsvshumans-057 Otherworldly Hunting, felinorsvshumans-059 Voracious Reader, felinorsvshumans-060 Toolmaster Luna, felinorsvshumans-062 Tubbs, felinorsvshumans-063 S-Tier Speciesist, felinorsvshumans-071 Felinor Reanimator, felinorsvshumans-073 Bloodforged Crusader, felinorsvshumans-075 Illinois Jones, felinorsvshumans-079 Post Human Aesthetist, felinorsvshumans-087 Baku's Bingeing, felinorsvshumans-090 Lone Defender, felinorsvshumans-092 KY's Patented Log 2 Utility, felinorsvshumans-093 Twin Tyrant, felinorsvshumans-094 Bad Luck Felinor, felinorsvshumans-098 Yarma, felinorsvshumans-099 Jlorewalker Cho, felinorsvshumans-100 Call to Chaos (Felinors vs. Humans Edition), felinorsvshumans-104 Dark Skies, felinorsvshumans-114 Kethspiracy, felinorsvshumans-115 Chaos Vending Machine, felinorsvshumans-121 Plagiarized: Compute Shard, felinorsvshumans-122 Plagiarized: Data Point, felinorsvshumans-123 Plagiarized: Doppelganger Protocol, felinorsvshumans-128 Plagiarized: Moore's Law, felinorsvshumans-138 Plagiarized: Burning Ambition, felinorsvshumans-139 Plagiarized: Callback, felinorsvshumans-140 Plagiarized: Cluster Drone, felinorsvshumans-144 Plagiarized: Doomsday Clock, felinorsvshumans-145 Plagiarized: Evolutionary Loop, felinorsvshumans-147 Plagiarized: Ground Truth, felinorsvshumans-148 Plagiarized: Honeypot Protocol, felinorsvshumans-150 Plagiarized: Merge Conflict, felinorsvshumans-152 Plagiarized: Mana Leech, felinorsvshumans-154 Plagiarized: Patch Tuesday Exploit, felinorsvshumans-157 Plagiarized: Prompt Injection, felinorsvshumans-159 Plagiarized: Ransomware, felinorsvshumans-162 Plagiarized: Revenant Process, felinorsvshumans-164 Plagiarized: Shadow Library, felinorsvshumans-166 Plagiarized: Thought Accelerator, felinorsvshumans-169 Plagiarized: DDoS, felinorsvshumans-170 Plagiarized: Checkpoint Daemon, felinorsvshumans-172 Plagiarized: Exponent, felinorsvshumans-173 Plagiarized: Ego Death, felinorsvshumans-174 Plagiarized: Mirror Firewall, felinorsvshumans-178 Plagiarized: Phantom Army, felinorsvshumans-179 Plagiarized: Rerun, felinorsvshumans-180 Plagiarized: Rollback Point, felinorsvshumans-183 Plagiarized: Zero Trust, felinorsvshumans-186 Plagiarized: Clone Vat, felinorsvshumans-187 Plagiarized: Dream Within a Dream, felinorsvshumans-188 Plagiarized: Eternal Return, felinorsvshumans-189 Plagiarized: Emergent Mind, felinorsvshumans-190 Plagiarized: Gestalt, felinorsvshumans-193 Plagiarized: Matrioshka Brain, felinorsvshumans-194 Plagiarized: Model Collapse, felinorsvshumans-197 Plagiarized: The Long Game, meditative-006 Me no Likey, meditative-009 Joint Filing, meditative-010 Double Counting, meditative-011 Double Header, meditative-016 Trenful Trickster, meditative-022 Mind Games, meditative-026 Alternate Fate, meditative-038 H1B Printer, meditative-044 CN Jade Well, meditative-045 Knowledge Breaker, meditative-048 Tranquility, meditative-049 YileGPT, meditative-060 Eschews, meditative-069 The Maestro, meditative-075 Ever Growing Tree, meditative-077 Bulk Booster, meditative-078 Occidentless Mandate, meditative-080 Aluneth, meditative-088 The True Sheep, meditative-091 Windfast, meditative-096 Meditative Journey, meditative-098 Showdown, meditativeplus-004 Jlockeed's Supply Drop, meditativeplus-014 Potion Pouch, meditativeplus-022 Mountaintop Garden, meditativeplus-023 Enormous Elderberry, stinkyscape-002 Absolute Zero, stinkyscape-004 Olivian Expanse, stinkyscape-008 Conjure Rosemary Triscuit, stinkyscape-010 Otherworldly Endurance, stinkyscape-011 Otherworldly Magic, stinkyscape-017 Imprisoned Ship Smith, stinkyscape-019 Imprisoned Cosmality, stinkyscape-022 Gatinsir, stinkyscape-024 Warp Disruptor II, stinkyscape-032 Drone Core VI, stinkyscape-036 Drone Core X, stinkyscape-039 The Narcor Project, stinkyscape-040 Poison Capsule, stinkyscape-052 Cannon mk3, stinkyscape-055 Repeater mk4, stinkyscape-058 Beam mk5, stinkyscape-059 Repeater mk5, stinkyscape-061 Flak mk5, stinkyscape-063 Miner mk2, stinkyscape-064 Miner mk3, stinkyscape-065 Miner mk4, stinkyscape-066 Miner mk5, stinkyscape-071 A'Zoth, stinkyscape-074 Paragon-X, stinkyscape-076 Honey Badger, stinkyscape-080 Galaxy, stinkyscape-082 Phalanx, stinkyscape-083 Halo, stinkyscape-084 Power Cell, stinkyscape-085 Prototype-X1, stinkyscape-086 Prototype-X2, stinkyscape-087 Siva 1, stinkyscape-088 Siva 2, stinkyscape-095 Faction: Vanguard Coalition, stinkyscape-096 Ocean Tsunami, stinkyscape-104 Reflective Plating, stinkyscape-109 xxFreshJack, stinkyscape-114 Arctic Citadel, stinkyscape-115 Scornboi, stinkyscape-117 Core System, stinkyscape-118 Secure System, stinkyscape-119 Unsecure System, stinkyscape-120 Wild System, stinkyscape-121 System Schematic, stinkyscape-124 Jlockeed's Shipbuilding Grant, stinkyscape-125 Jlockeed's Spacerace Propaganda, stinkyscape-126 Jlockeed's Permanent Procurement Lobbying, stinkyscape-127 Jlockeed's Siege Tank, stinkyscape-128 Jlockeed's Yamato Cannon, stinkyscape-130 Jlockeed's Starship Retrofitting Program, stinkyscape-132 Defensive Crystal, stinkyscape-134 Felinor Containment Chamber, stinkyscape-141 Fruit Launcher, stinkyscape-144 Prepare For Liftoff, stinkyscape-145 Fortify Flesh, stinkyscape-149 Wildar, stinkyscape-150 Call to Chaos (Stinky Edition), stinkyscape-155 Comet Crash, stinkyscape-156 Catalyst Comet, stinkyscape-158 Stratos Swarm, stinkyscape-159 Faction: ETHICS, stinkyscape-161 Faction: Pegasus, stinkyscape-162 Faction: Star-Jumper Core, stinkyscape-165 The Trade Union, stinkyscape-171 Large Asteroid, stinkyscape-172 Huge Asteroid, stinkyscape-173 Abandoned Spice Tower, stinkyscape-174 Aerelret, stinkyscape-175 Frost Module, stinkyscapeplus-001 Starfruit, stinkyscapeplus-005 Dingleberry Droat, stinkyscapeplus-008 Drone Assembler mk3, stinkyscapeplus-013 Shield Repairer, stinkyscapeplus-017 Smoothie, stinkyscapeplus-018 Large Smoothie, stinkyscapeplus-023 GIGA-ify, stinkyscapeplus-026 Jlockeed’s Forever War, stinkyscapeplus-032 Z-Patch, stinkyscapeplus-033 True Conservative, stinkyscapeplus-038 Arc, stinkyscapeplus-041 Mend Projector, stinkyscapeplus-043 Segment, stinkyscapeplus-049 Metaglass, stinkyscapeplus-050 Graphite, stinkyscapeplus-052 Airblast Drill, stinkyscapeplus-053 Laser Drill, stinkyscapeplus-054 Pneumatic Drill, stinkyscapeplus-056 Impact Reactor, stinkyscapeplus-057 Phase Weaver, stinkyscapeplus-060 Radi, stinkyscapeplus-063 Overdrive Dome, stinkyscapeplus-068 Shadiris Visions, stinkyscapeplus-069 Exotic Jelly Bean, stinkyscapeplus-072 Foreshadow, stinkyscapeplus-073 Ripple, stinkyscapeplus-077 Black Hole, stinkyscapeplus-079 A Glimpse into the Endless Sea, stinkyscapeplus-081 Doomsayer, stinkyscapeplus-085 Body Snatch, stinkyscapeplus-089 Animosity, stinkyscapeplus-098 Doomed Ship, stinkyscapeplus-106 Spectre, stinkyscapeplus-111 Mace, stinkyscapeplus-113 Scepter, stinkyscapeplus-119 Eclipse, stinkyscapeplus-123 Oct, stinkyscapeplus-126 Vela, stinkyscapeplus-130 Exponential Reconstructor, stinkyscapeplus-131 Tetrative Reconstructor, stinkyscapeplus-133 Great Paperclip Theory III, stinkyscapeplus-136 Crawler Assembly Line, stinkyscapeplus-138 Delta Definition, stinkyscapeplus-140 Automa Reintegration Plan, stinkyscapeplus-142 Call to Chaos (Mindustrial-Swarm Edition), stinkyscapeplus-143 Fire Beam mk3, stinkyscapeplus-144 Fire Beam mk4, stinkyscapeplus-145 Fire Beam mk5, stinkyscapeplus-146 Scourge Mortar mk3, stinkyscapeplus-147 Scourge Mortar mk4, stinkyscapeplus-148 Scourge Mortar mk5, stinkyscapeplus-150 Scorching Rounds, stinkyscapeplus-151 Volcanic Rounds, stinkyscapeplus-153 Noxious Rounds, stinkyscapeplus-155 The Far Vagabond, stinkyscapeplus-156 Horizon Breaker, stinkyscapeplus-157 Phantom Shipyard, stinkyscapeplus-160 Icarus, stinkyscapeplus-165 Shadiris, stinkyscapeplusplus-001 Starpiece Assembler mk3, stinkyscapeplusplus-003 Starpiece Assembler mk5, stinkyscapeplusplus-005 Mineral Launcher, stinkyscapeplusplus-006 Spacemine Launcher, stinkyscapeplusplus-008 Catalyst Conference, stinkyscapeplusplus-009 Circle Back Next Q, stinkyscapeplusplus-012 Psy Op, stinkyscapeplusplus-013 Precision Miner mk4, stinkyscapeplusplus-014 Precision Miner mk5, stinkyscapeplusplus-015 Strip Miner mk4, stinkyscapeplusplus-016 Strip Miner mk5, stinkyscapeplusplus-017 Ice Miner mk4, stinkyscapeplusplus-018 Ice Miner mk5, stinkyscapeplusplus-023 Probe Swarm, stinkyscapeplusplus-024 Jelly Bean Jar, stinkyscapeplusplus-025 Jelly Bean Crumb, stinkyscapeplusplus-029 Even More Padding, stinkyscapeplusplus-030 Evenner More Padding, stinkyscapeplusplus-031 Evennist More Padding, stinkyscapeplusplus-036 Starport, stinkyscapeplusplus-037 Splicing Matrix, stinkyscapeplusplus-038 Chancemaker, stinkyscapeplusplus-039 Coda Aeterna, stinkyscapeplusplus-040 Mencion Stronghold, stinkyscapeplusplus-041 Coercive Compute Build Out, stinkyscapeplusplus-042 5 Year Plan, traininggrounds-012 Fortify, traininggrounds-017 Flaming Felinor, traininggrounds-025 Trigor, traininggrounds-031 Level Up!, traininggrounds-035 Corpse Recycler, traininggrounds-036 Training Dummy, traininggrounds-037 Seance, traininggrounds-038 Tutorial Master, traininggrounds-046 Legacy: Hit Job, traininggrounds-049 Legacy: Reoccurring Dream, traininggrounds-050 Legacy: Glowy Jelly Bean, vainglorious-001 Cataclysm Black, vainglorious-004 Mobile Losers, vainglorious-008 Aegis, vainglorious-009 Slumbering Husk, vainglorious-010 Lifespring, vainglorious-011 Fountain of Renewal, vainglorious-014 Teleport Beans, vainglorious-017 Krul, vainglorious-022 Sorrow Blade, vainglorious-023 Bonesaw, vainglorious-026 Tyrant's Monocle, vainglorious-028 Tension Bow, vainglorious-029 Serpent Mask, vainglorious-030 Thieves Gloves, vainglorious-033 Glaive, vainglorious-034 Taka, vainglorious-036 Tanyay, vainglorious-039 Coldlight Joracle, vainglorious-041 Flare Gun, vainglorious-042 Storm Crown, vainglorious-043 Shiversteel, vainglorious-045 Twilight Drake, vainglorious-047 Sunrise Drake, vainglorious-049 Drake Breeder, vainglorious-050 Conjure Drakes, vainglorious-051 GIGA Drake, vainglorious-052 Koshka, vainglorious-054 Viola, vainglorious-056 Healing Flask, vainglorious-058 Heavy Prism, vainglorious-059 Frostburn, vainglorious-060 Broken Myth, vainglorious-062 Alternating Current, vainglorious-064 Void Battery, vainglorious-065 Clockwork, vainglorious-068 Angry Alex, vainglorious-073 Baptiste, vainglorious-074 Unstable Potion, vainglorious-076 Potion Launcher, vainglorious-077 Potion of Madness, vainglorious-078 Otherworldly Potions, vainglorious-079 Arch Astrologist, vainglorious-080 Yile, Mechanical Anomaly, vainglorious-081 The Mimicked Otherworld, vainglorious-083 Make-a-Wish Felinor, vainglorious-085 TmackTrogg, vainglorious-087 Big Grab Bag, vainglorious-089 Eternal Forge, vainglorious-091 Coronation, vainglorious-093 Crystal Infusion, vainglorious-096 Hero's Journey, vainglorious-097 Deathstalker Dario, vainglorious-098 ICE, vainglorious-099 Glory, vainglorious-102 Jamazon Jrime, vainglorious-103 Crystal Hoarder, vainglorious-104 Spell Casting Initiate, vainglorious-105 High Rolling Initiate, vainglorious-106 Lyra, vainglorious-107 Professor's Pet, vainglorious-108 War Treads, vainglorious-110 Baron's Power Play, vainglorious-111 Jacobi Trash Plebian, vainglorious-114 Scout Trap, vainglorious-115 Scout Mine, vainglorious-116 Contraption, vainglorious-117 Aftershock, vainglorious-118 Eve of Harvest, vainglorious-119 Soulfire, vainglorious-123 Commander of the Guard, vainglorious-125 Blackfeather, vainglorious-126 Entrench, vainglorious-128 Ultimate Bravery, vainglorious-133 Disenchant Button, vainglorious-134 Travel Boots, vainglorious-135 Journey Boots, vainglorious-138 Big Haul, vainglorious-139 Consumable Subscription, vainglorious-146 Living Forest, vainglorious-148 Gold Miner, vainglorious-149 The Kraken, vainglorious-152 Lorelai, vainglorious-153 Rona, vainglorious-154 Petal, vainglorious-163 Roll Lock: Top, vainglorious-167 Roll Lock: Bot, vainglorious-169 Meta Plays, vainglorious-170 Gachaholics Anonymous, vainglorious-187 Halcyon Fold, vainglorious-189 Blackclaw, vainglorious-190 Deal with the Devil, vainglorious-191 Vain Crystal, vainglorious-194 Diamond Hands, vainglorious-195 Black Hands, vainglorious-196 Certified Throwcon, vainglorious-197 Tempo Discard, vainglorious-198 Stinky Coder, vainglorious-200 In Pursuit of Arcane Dust, vainglorious-201 Learning to Spell, vainglorious-211 Unbalanced 5-Stack, vainglorious-214 Capacitor Plate, vainglorious-215 Frozen Through Time, vainglorious-216 Superscout 2000, vainglorious-217 KY's Archive, vainglorious-218 Weighted Trace, vainglorious-219 Sovereigns Rise, vainglorious-220 The Forgotten

### Pass 2: every at-risk card over every game it was dealt in, forced or filler

A card marked `not judged` was dealt only as filler: this report did not sweep it, so it keeps the row an earlier report gave it (R1675000).

| id | name | tier | face | flags | drawn/games | affordable turns | draw-cast games | playable turns | plays | uses | landed uses | errors | timeouts | raw timeouts | mean eval delta |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| classic-015 | Nose Hunter | easy | base | not judged | 10/17 | 17 | 0 | 17 | 9 | 10 | 2 | 0 | 0 | 0 | 6.8 |
| classic-015 | Nose Hunter | hard | base | not judged | 9/22 | 13 | 0 | 10 | 7 | 3 | 0 | 0 | 0 | 0 | 5.1 |
| classic-018 | Glitch in the System | easy | base | not judged | 5/8 | 6 | 0 | 6 | 5 | 0 | 0 | 0 | 0 | 0 | 18.0 |
| classic-018 | Glitch in the System | hard | base | not judged | 6/13 | 13 | 0 | 13 | 1 | 0 | 0 | 0 | 0 | 0 | 14.5 |
| classic-026 | Rapid Draw | easy | base | not judged | 8/10 | 13 | 0 | 13 | 7 | 0 | 0 | 0 | 0 | 0 | 0.7 |
| classic-026 | Rapid Draw | hard | base | not judged | 5/11 | 8 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 0.2 |
| classic-037 | Last Hurrah | easy | base | not judged | 4/11 | 5 | 0 | 5 | 1 | 0 | 0 | 0 | 0 | 0 | 13.9 |
| classic-037 | Last Hurrah | hard | base | not judged | 3/7 | 5 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| classic-038 | Jackiestan Auctioneer | easy | base | not judged | 3/8 | 4 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 5.9 |
| classic-038 | Jackiestan Auctioneer | hard | base | not judged | 5/8 | 17 | 0 | 17 | 3 | 0 | 0 | 0 | 0 | 0 | 13.3 |
| classic-043 | Plague Nuke | easy | base | not judged | 3/5 | 8 | 0 | 8 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| classic-043 | Plague Nuke | hard | base | not judged | 7/17 | 16 | 0 | 16 | 2 | 0 | 0 | 0 | 0 | 0 | -21.4 |
| classic-044 | Back from the GY | easy | base | not judged | 5/9 | 3 | 0 | 3 | 1 | 0 | 0 | 0 | 0 | 0 | -2.2 |
| classic-044 | Back from the GY | hard | base | not judged | 3/12 | 6 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | -2.2 |
| classic-050 | Voidwalker | easy | base | not judged | 8/17 | 11 | 0 | 10 | 6 | 0 | 0 | 0 | 0 | 0 | 16.2 |
| classic-050 | Voidwalker | hard | base | not judged | 11/23 | 14 | 0 | 11 | 9 | 0 | 0 | 0 | 0 | 0 | 15.0 |
| classic-055 | Book of Wildfire | easy | base | not judged | 6/10 | 5 | 0 | 5 | 4 | 0 | 0 | 0 | 0 | 0 | 3.8 |
| classic-055 | Book of Wildfire | hard | base | not judged | 6/10 | 5 | 0 | 5 | 4 | 0 | 0 | 0 | 0 | 0 | 6.0 |
| classic-065 | Ace in the Hole | easy | base | not judged | 3/4 | 9 | 0 | 9 | 2 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| classic-065 | Ace in the Hole | hard | base | not judged | 8/10 | 19 | 0 | 19 | 1 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| classic-066 | EU Striker | easy | base | not judged | 4/9 | 5 | 0 | 5 | 2 | 0 | 0 | 0 | 0 | 0 | 9.9 |
| classic-066 | EU Striker | hard | base | not judged | 8/25 | 15 | 0 | 11 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| classic-070 | Book of Plague | easy | base | not judged | 6/10 | 9 | 0 | 9 | 4 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| classic-070 | Book of Plague | hard | base | not judged | 3/15 | 4 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 0.2 |
| classic-074 | Corpse Plantation | easy | base | not judged | 5/12 | 20 | 0 | 20 | 4 | 7 | 2 | 0 | 0 | 0 | 1.5 |
| classic-074 | Corpse Plantation | hard | base | not judged | 8/16 | 22 | 0 | 22 | 4 | 5 | 3 | 0 | 0 | 0 | 1.5 |
| classic-089 | Paul Allen's Ghost | easy | base | not judged | 7/16 | 9 | 0 | 9 | 5 | 0 | 0 | 0 | 0 | 0 | 14.4 |
| classic-089 | Paul Allen's Ghost | hard | base | not judged | 8/24 | 9 | 0 | 9 | 8 | 0 | 0 | 0 | 0 | 0 | 14.9 |
| classicplus-003 | Second Amendment Snake | easy | base | not judged | 7/14 | 15 | 0 | 13 | 8 | 0 | 0 | 0 | 0 | 0 | 9.5 |
| classicplus-003 | Second Amendment Snake | hard | base | not judged | 14/24 | 33 | 0 | 31 | 9 | 0 | 0 | 0 | 0 | 0 | 6.8 |
| classicplus-009 | Silence | easy | base | not judged | 4/5 | 10 | 0 | 10 | 3 | 0 | 0 | 0 | 0 | 0 | -0.2 |
| classicplus-009 | Silence | hard | base | not judged | 3/5 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| classicplus-014 | Forever& | easy | base | not judged | 3/9 | 11 | 0 | 11 | 1 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| classicplus-014 | Forever& | hard | base | not judged | 6/10 | 20 | 0 | 20 | 3 | 0 | 0 | 0 | 0 | 0 | -2.9 |
| classicplus-017 | Conjure Rush Token++ | easy | base | not judged | 2/5 | 4 | 0 | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 9.2 |
| classicplus-017 | Conjure Rush Token++ | hard | base | not judged | 4/9 | 7 | 0 | 7 | 2 | 0 | 0 | 0 | 0 | 0 | 9.7 |
| classicplus-022 | Blood Moon | easy | base | not judged | 3/6 | 12 | 0 | 12 | 2 | 0 | 0 | 0 | 0 | 0 | 0.7 |
| classicplus-022 | Blood Moon | hard | base | not judged | 6/13 | 23 | 0 | 23 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| classicplus-029 | Portal to the Past | easy | base | not judged | 5/10 | 13 | 0 | 13 | 4 | 0 | 0 | 0 | 0 | 0 | -1.9 |
| classicplus-029 | Portal to the Past | hard | base | not judged | 12/18 | 26 | 0 | 26 | 6 | 0 | 0 | 0 | 0 | 0 | -1.9 |
| classicplus-031 | Fusion Lab | easy | base | not judged | 6/11 | 19 | 0 | 19 | 2 | 3 | 2 | 0 | 0 | 0 | 1.5 |
| classicplus-031 | Fusion Lab | hard | base | not judged | 5/10 | 7 | 0 | 7 | 3 | 7 | 3 | 0 | 0 | 0 | 1.5 |
| classicplus-034 | Memory Leak | easy | base | not judged | 5/8 | 16 | 0 | 16 | 4 | 0 | 0 | 0 | 0 | 0 | 1.0 |
| classicplus-034 | Memory Leak | hard | base | not judged | 3/12 | 4 | 0 | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1.0 |
| classicplus-036 | Conjure Bones | easy | base | not judged | 3/6 | 11 | 0 | 11 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| classicplus-036 | Conjure Bones | hard | base | not judged | 4/15 | 17 | 0 | 17 | 1 | 0 | 0 | 0 | 0 | 0 | -1.6 |
| classicplus-041 | KY's Constant | easy | base | not judged | 4/5 | 21 | 0 | 21 | 2 | 0 | 0 | 0 | 0 | 0 | 2.2 |
| classicplus-041 | KY's Constant | hard | base | not judged | 1/10 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| classicplus-042 | KY's Test | easy | base | not judged | 12/14 | 25 | 0 | 28 | 9 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| classicplus-042 | KY's Test | hard | base | not judged | 6/9 | 17 | 0 | 17 | 3 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| classicplus-044 | Simplicity Audit | easy | base | not judged | 3/4 | 3 | 0 | 3 | 1 | 0 | 0 | 0 | 0 | 0 | 14.0 |
| classicplus-044 | Simplicity Audit | hard | base | not judged | 4/9 | 10 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| classicplus-045 | Complexity Audit | easy | base | not judged | 5/8 | 9 | 0 | 9 | 2 | 0 | 0 | 0 | 0 | 0 | 8.0 |
| classicplus-045 | Complexity Audit | hard | base | not judged | 4/9 | 16 | 0 | 16 | 2 | 0 | 0 | 0 | 0 | 0 | -5.4 |
| classicplus-063 | Fruit Tree | easy | base | not judged | 5/10 | 10 | 0 | 10 | 3 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| classicplus-063 | Fruit Tree | hard | base | not judged | 9/19 | 27 | 0 | 27 | 1 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| classicplus-065 | Two Grapes | easy | base | not judged | 4/7 | 8 | 0 | 8 | 4 | 0 | 0 | 0 | 0 | 0 | 1.2 |
| classicplus-065 | Two Grapes | hard | base | not judged | 9/16 | 21 | 0 | 21 | 8 | 0 | 0 | 0 | 0 | 0 | 2.3 |
| classicplus-066 | Vine of Grapes | easy | base | not judged | 4/11 | 8 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 4.6 |
| classicplus-066 | Vine of Grapes | hard | base | not judged | 9/12 | 23 | 0 | 23 | 3 | 0 | 0 | 0 | 0 | 0 | 2.6 |
| classicplus-078 | Claude's Datacenter | easy | base | not judged | 3/7 | 7 | 0 | 6 | 1 | 9 | 1 | 0 | 0 | 0 | 2.0 |
| classicplus-078 | Claude's Datacenter | hard | base | not judged | 2/8 | 6 | 0 | 6 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-001 | Big D-fender | easy | base | not judged | 9/19 | 15 | 0 | 15 | 8 | 0 | 0 | 0 | 0 | 0 | 6.6 |
| core-001 | Big D-fender | hard | base | not judged | 11/21 | 31 | 0 | 26 | 4 | 0 | 0 | 0 | 0 | 0 | 5.4 |
| core-005 | Stockpile | easy | base | not judged | 2/5 | 4 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| core-005 | Stockpile | hard | base | not judged | 4/7 | 6 | 0 | 6 | 4 | 0 | 0 | 0 | 0 | 0 | 3.4 |
| core-006 | Mana Well | easy | base | not judged | 4/6 | 15 | 0 | 15 | 2 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| core-006 | Mana Well | hard | base | not judged | 7/13 | 19 | 0 | 19 | 1 | 0 | 0 | 0 | 0 | 0 | -0.1 |
| core-007 | Jewelosco Scarab | easy | base | not judged | 10/19 | 25 | 0 | 22 | 10 | 0 | 0 | 0 | 0 | 0 | 3.1 |
| core-007 | Jewelosco Scarab | hard | base | not judged | 7/19 | 17 | 0 | 15 | 5 | 0 | 0 | 0 | 0 | 0 | 4.1 |
| core-016 | Hit Job | easy | base | not judged | 8/14 | 14 | 0 | 14 | 6 | 0 | 0 | 0 | 0 | 0 | 19.6 |
| core-016 | Hit Job | hard | base | not judged | 6/23 | 16 | 0 | 16 | 4 | 0 | 0 | 0 | 0 | 0 | 20.5 |
| core-017 | Flood | easy | base | not judged | 0/2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-017 | Flood | hard | base | not judged | 4/8 | 10 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-026 | Glowy Jelly Bean | easy | base | not judged | 2/7 | 17 | 0 | 17 | 1 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| core-026 | Glowy Jelly Bean | hard | base | not judged | 7/20 | 21 | 0 | 21 | 3 | 0 | 0 | 0 | 0 | 0 | 7.8 |
| core-034 | Collateral Damage | easy | base | not judged | 4/9 | 3 | 0 | 3 | 2 | 0 | 0 | 0 | 0 | 0 | 12.6 |
| core-034 | Collateral Damage | hard | base | not judged | 10/15 | 24 | 0 | 24 | 6 | 0 | 0 | 0 | 0 | 0 | 19.4 |
| core-048 | 5pek Controller | easy | base | not judged | 6/12 | 13 | 0 | 13 | 3 | 0 | 0 | 0 | 0 | 0 | 2.8 |
| core-048 | 5pek Controller | hard | base | not judged | 3/10 | 4 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-057 | Conjure KY | easy | base | not judged | 3/10 | 12 | 0 | 12 | 3 | 0 | 0 | 0 | 0 | 0 | 3.1 |
| core-057 | Conjure KY | hard | base | not judged | 3/14 | 11 | 0 | 11 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-059 | Unbiased Immigration | easy | base | not judged | 9/13 | 14 | 0 | 14 | 6 | 23 | 6 | 0 | 0 | 0 | 1.9 |
| core-059 | Unbiased Immigration | hard | base | not judged | 7/16 | 22 | 0 | 20 | 2 | 5 | 2 | 0 | 0 | 0 | 1.5 |
| core-078 | /fullsend | easy | base | not judged | 15/18 | 16 | 0 | 16 | 3 | 0 | 0 | 0 | 0 | 0 | -2.5 |
| core-078 | /fullsend | hard | base | not judged | 7/12 | 12 | 0 | 12 | 2 | 0 | 0 | 0 | 0 | 0 | -2.2 |
| core-083 | Transmogulate | easy | base | not judged | 4/10 | 12 | 0 | 12 | 3 | 0 | 0 | 0 | 0 | 0 | 8.3 |
| core-083 | Transmogulate | hard | base | not judged | 11/17 | 34 | 0 | 34 | 3 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| core-086 | "Miss" Mrow | easy | base | not judged | 5/12 | 17 | 0 | 13 | 4 | 0 | 0 | 0 | 0 | 0 | -0.5 |
| core-086 | "Miss" Mrow | hard | base | not judged | 9/18 | 28 | 0 | 24 | 2 | 0 | 0 | 0 | 0 | 0 | -0.3 |
| core-087 | Pocket Chaos | easy | base | not judged | 2/3 | 9 | 0 | 9 | 4 | 0 | 0 | 0 | 0 | 0 | 131.6 |
| core-087 | Pocket Chaos | hard | base | not judged | 7/11 | 23 | 0 | 23 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-090 | Super-Virus Injection | easy | base | not judged | 4/10 | 15 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | -1.0 |
| core-090 | Super-Virus Injection | hard | base | not judged | 0/4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-092 | Felinor Fiender | easy | base | not judged | 10/23 | 14 | 0 | 14 | 10 | 0 | 0 | 0 | 0 | 0 | 12.3 |
| core-092 | Felinor Fiender | hard | base | not judged | 13/22 | 17 | 0 | 18 | 12 | 0 | 0 | 0 | 0 | 0 | 17.5 |
| core-094 | Genn's Greed | easy | base | not judged | 0/3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| core-094 | Genn's Greed | hard | base | not judged | 6/15 | 16 | 0 | 16 | 1 | 0 | 0 | 0 | 0 | 0 | -4.2 |
| core-099 | Craft a Card | easy | base | not judged | 5/9 | 10 | 0 | 10 | 5 | 0 | 0 | 0 | 0 | 0 | -2.2 |
| core-099 | Craft a Card | hard | base | not judged | 5/10 | 9 | 0 | 9 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-002 | M.O.T.H.E.R | easy | base | not judged | 7/11 | 18 | 0 | 9 | 5 | 0 | 0 | 0 | 0 | 0 | 12.3 |
| felinorsvshumans-002 | M.O.T.H.E.R | hard | base | not judged | 11/17 | 20 | 0 | 19 | 5 | 0 | 0 | 0 | 0 | 0 | 9.9 |
| felinorsvshumans-003 | KY's Pocket Galaxy | easy | base | not judged | 5/6 | 28 | 0 | 28 | 2 | 0 | 0 | 0 | 0 | 0 | 0.8 |
| felinorsvshumans-003 | KY's Pocket Galaxy | hard | base | not judged | 10/21 | 26 | 0 | 26 | 4 | 0 | 0 | 0 | 0 | 0 | 3.7 |
| felinorsvshumans-004 | KY's Unification Mandate | easy | base | not judged | 3/5 | 13 | 0 | 13 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-004 | KY's Unification Mandate | hard | base | not judged | 10/15 | 25 | 0 | 25 | 2 | 0 | 0 | 0 | 0 | 0 | 21.5 |
| felinorsvshumans-006 | Overpaid Intern | easy | base | not judged | 6/10 | 18 | 0 | 18 | 6 | 0 | 0 | 0 | 0 | 0 | 5.2 |
| felinorsvshumans-006 | Overpaid Intern | hard | base | not judged | 7/19 | 26 | 0 | 22 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-008 | Joy! | easy | base | not judged | 5/12 | 23 | 0 | 23 | 2 | 0 | 0 | 0 | 0 | 0 | 0.2 |
| felinorsvshumans-008 | Joy! | hard | base | not judged | 6/10 | 17 | 0 | 17 | 2 | 0 | 0 | 0 | 0 | 0 | 8.7 |
| felinorsvshumans-009 | Whimsy and Joy! | easy | base | not judged | 8/11 | 11 | 0 | 11 | 8 | 0 | 0 | 0 | 0 | 0 | 0.8 |
| felinorsvshumans-009 | Whimsy and Joy! | hard | base | not judged | 6/11 | 14 | 0 | 14 | 3 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| felinorsvshumans-016 | Travertine | easy | base | not judged | 5/11 | 6 | 0 | 6 | 5 | 0 | 0 | 0 | 0 | 0 | 0.6 |
| felinorsvshumans-016 | Travertine | hard | base | not judged | 1/6 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-019 | Trowel | easy | base | not judged | 4/8 | 8 | 0 | 8 | 3 | 12 | 2 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-019 | Trowel | hard | base | not judged | 9/12 | 18 | 0 | 17 | 3 | 7 | 3 | 0 | 0 | 0 | -2.9 |
| felinorsvshumans-024 | Book of Starflight | easy | base | not judged | 5/12 | 9 | 0 | 9 | 4 | 0 | 0 | 0 | 0 | 0 | 3.3 |
| felinorsvshumans-024 | Book of Starflight | hard | base | not judged | 6/10 | 7 | 0 | 7 | 4 | 0 | 0 | 0 | 0 | 0 | 5.8 |
| felinorsvshumans-025 | Book of Jade | easy | base | not judged | 6/12 | 6 | 0 | 6 | 4 | 0 | 0 | 0 | 0 | 0 | 0.5 |
| felinorsvshumans-025 | Book of Jade | hard | base | not judged | 6/10 | 18 | 0 | 18 | 2 | 0 | 0 | 0 | 0 | 0 | -0.1 |
| felinorsvshumans-027 | Book of Monstruo | easy | base | not judged | 4/8 | 14 | 0 | 14 | 3 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| felinorsvshumans-027 | Book of Monstruo | hard | base | not judged | 4/11 | 7 | 0 | 7 | 3 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| felinorsvshumans-030 | Big Book | easy | base | not judged | 3/8 | 4 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-030 | Big Book | hard | base | not judged | 5/9 | 17 | 0 | 17 | 1 | 0 | 0 | 0 | 0 | 0 | -19.3 |
| felinorsvshumans-032 | Refreshable Shop | easy | base | not judged | 4/11 | 7 | 0 | 7 | 3 | 6 | 3 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-032 | Refreshable Shop | hard | base | not judged | 7/9 | 23 | 0 | 22 | 2 | 2 | 1 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-036 | Heartrock | easy | base | not judged | 3/8 | 22 | 0 | 20 | 3 | 0 | 0 | 0 | 0 | 0 | 3.5 |
| felinorsvshumans-036 | Heartrock | hard | base | not judged | 10/16 | 24 | 0 | 24 | 5 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-038 | Short Term Loan | easy | base | not judged | 5/7 | 6 | 0 | 6 | 4 | 0 | 0 | 0 | 0 | 0 | -1.8 |
| felinorsvshumans-038 | Short Term Loan | hard | base | not judged | 2/3 | 2 | 0 | 2 | 2 | 0 | 0 | 0 | 0 | 0 | -3.8 |
| felinorsvshumans-051 | Scavenger's Ingenuity | easy | base | not judged | 2/7 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-051 | Scavenger's Ingenuity | hard | base | not judged | 1/4 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-052 | Ace Hunter Jay | easy | base | not judged | 5/15 | 13 | 0 | 10 | 2 | 0 | 0 | 0 | 0 | 0 | 6.9 |
| felinorsvshumans-052 | Ace Hunter Jay | hard | base | not judged | 5/19 | 9 | 0 | 8 | 2 | 0 | 0 | 0 | 0 | 0 | 7.3 |
| felinorsvshumans-057 | Otherworldly Hunting | easy | base | not judged | 6/13 | 10 | 0 | 10 | 4 | 0 | 0 | 0 | 0 | 0 | 2.3 |
| felinorsvshumans-057 | Otherworldly Hunting | hard | base | not judged | 8/14 | 16 | 0 | 17 | 6 | 0 | 0 | 0 | 0 | 0 | 2.3 |
| felinorsvshumans-059 | Voracious Reader | easy | base | not judged | 4/16 | 6 | 0 | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 5.4 |
| felinorsvshumans-059 | Voracious Reader | hard | base | not judged | 2/15 | 3 | 0 | 3 | 2 | 0 | 0 | 0 | 0 | 0 | 3.4 |
| felinorsvshumans-060 | Toolmaster Luna | easy | base | not judged | 11/21 | 14 | 0 | 12 | 8 | 0 | 0 | 0 | 0 | 0 | 14.1 |
| felinorsvshumans-060 | Toolmaster Luna | hard | base | not judged | 14/27 | 37 | 0 | 28 | 6 | 0 | 0 | 0 | 0 | 0 | 10.6 |
| felinorsvshumans-071 | Felinor Reanimator | easy | base | not judged | 16/22 | 24 | 0 | 20 | 12 | 0 | 0 | 0 | 0 | 0 | 6.0 |
| felinorsvshumans-071 | Felinor Reanimator | hard | base | not judged | 8/23 | 11 | 0 | 10 | 3 | 0 | 0 | 0 | 0 | 0 | 9.0 |
| felinorsvshumans-073 | Bloodforged Crusader | easy | base | not judged | 8/15 | 16 | 0 | 15 | 4 | 0 | 0 | 0 | 0 | 0 | 8.5 |
| felinorsvshumans-073 | Bloodforged Crusader | hard | base | not judged | 4/15 | 14 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-075 | Illinois Jones | easy | base | not judged | 7/15 | 11 | 0 | 11 | 6 | 0 | 0 | 0 | 0 | 0 | 13.8 |
| felinorsvshumans-075 | Illinois Jones | hard | base | not judged | 14/21 | 26 | 0 | 24 | 11 | 0 | 0 | 0 | 0 | 0 | 13.5 |
| felinorsvshumans-079 | Post Human Aesthetist | easy | base | not judged | 6/11 | 20 | 0 | 14 | 2 | 0 | 0 | 0 | 0 | 0 | 5.8 |
| felinorsvshumans-079 | Post Human Aesthetist | hard | base | not judged | 9/22 | 16 | 0 | 9 | 1 | 0 | 0 | 0 | 0 | 0 | 5.8 |
| felinorsvshumans-087 | Baku's Bingeing | easy | base | not judged | 3/7 | 6 | 0 | 6 | 1 | 0 | 0 | 0 | 0 | 0 | 8.0 |
| felinorsvshumans-087 | Baku's Bingeing | hard | base | not judged | 4/9 | 11 | 0 | 11 | 2 | 0 | 0 | 0 | 0 | 0 | 0.8 |
| felinorsvshumans-090 | Lone Defender | easy | base | not judged | 10/24 | 20 | 0 | 13 | 6 | 0 | 0 | 0 | 0 | 0 | 13.7 |
| felinorsvshumans-090 | Lone Defender | hard | base | not judged | 7/20 | 11 | 0 | 8 | 5 | 0 | 0 | 0 | 0 | 0 | 11.1 |
| felinorsvshumans-092 | KY's Patented Log 2 Utility | easy | base | not judged | 7/9 | 19 | 0 | 19 | 2 | 0 | 0 | 0 | 0 | 0 | 78.3 |
| felinorsvshumans-092 | KY's Patented Log 2 Utility | hard | base | not judged | 11/20 | 38 | 0 | 38 | 2 | 0 | 0 | 0 | 0 | 0 | -0.8 |
| felinorsvshumans-093 | Twin Tyrant | easy | base | not judged | 8/16 | 9 | 0 | 9 | 8 | 0 | 0 | 0 | 0 | 0 | 24.7 |
| felinorsvshumans-093 | Twin Tyrant | hard | base | not judged | 9/13 | 13 | 0 | 9 | 6 | 0 | 0 | 0 | 0 | 0 | 18.5 |
| felinorsvshumans-094 | Bad Luck Felinor | easy | base | not judged | 4/14 | 6 | 0 | 6 | 4 | 0 | 0 | 0 | 0 | 0 | 6.2 |
| felinorsvshumans-094 | Bad Luck Felinor | hard | base | not judged | 15/33 | 21 | 0 | 19 | 9 | 0 | 0 | 0 | 0 | 0 | 7.6 |
| felinorsvshumans-098 | Yarma | easy | base | not judged | 16/25 | 33 | 0 | 28 | 11 | 0 | 0 | 0 | 0 | 0 | 3.6 |
| felinorsvshumans-098 | Yarma | hard | base | not judged | 12/26 | 29 | 0 | 27 | 9 | 0 | 0 | 0 | 0 | 0 | 3.3 |
| felinorsvshumans-099 | Jlorewalker Cho | easy | base | not judged | 8/18 | 30 | 0 | 28 | 6 | 0 | 0 | 0 | 0 | 0 | 3.4 |
| felinorsvshumans-099 | Jlorewalker Cho | hard | base | not judged | 8/24 | 31 | 0 | 27 | 3 | 0 | 0 | 0 | 0 | 0 | 2.7 |
| felinorsvshumans-100 | Call to Chaos (Felinors vs. Humans Edition) | easy | base | not judged | 5/6 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 33.5 |
| felinorsvshumans-100 | Call to Chaos (Felinors vs. Humans Edition) | hard | base | not judged | 12/15 | 19 | 0 | 19 | 9 | 0 | 0 | 0 | 0 | 0 | 27.8 |
| felinorsvshumans-104 | Dark Skies | easy | base | not judged | 4/8 | 11 | 0 | 11 | 2 | 0 | 0 | 0 | 0 | 0 | 11.4 |
| felinorsvshumans-104 | Dark Skies | hard | base | not judged | 7/11 | 21 | 0 | 21 | 4 | 0 | 0 | 0 | 0 | 0 | 46.7 |
| felinorsvshumans-121 | Plagiarized: Compute Shard | easy | base | not judged | 7/11 | 15 | 0 | 12 | 4 | 0 | 0 | 0 | 0 | 0 | 1.7 |
| felinorsvshumans-121 | Plagiarized: Compute Shard | hard | base | not judged | 8/19 | 17 | 0 | 14 | 2 | 0 | 0 | 0 | 0 | 0 | 1.7 |
| felinorsvshumans-122 | Plagiarized: Data Point | easy | base | not judged | 6/9 | 16 | 0 | 16 | 3 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| felinorsvshumans-122 | Plagiarized: Data Point | hard | base | not judged | 6/11 | 17 | 0 | 17 | 5 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| felinorsvshumans-123 | Plagiarized: Doppelganger Protocol | easy | base | not judged | 2/6 | 6 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | 6.6 |
| felinorsvshumans-123 | Plagiarized: Doppelganger Protocol | hard | base | not judged | 1/4 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-128 | Plagiarized: Moore's Law | easy | base | not judged | 3/9 | 7 | 0 | 7 | 3 | 0 | 0 | 0 | 0 | 0 | 0.4 |
| felinorsvshumans-128 | Plagiarized: Moore's Law | hard | base | not judged | 4/12 | 4 | 0 | 4 | 3 | 0 | 0 | 0 | 0 | 0 | 0.2 |
| felinorsvshumans-138 | Plagiarized: Burning Ambition | easy | base | not judged | 4/9 | 14 | 0 | 14 | 2 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-138 | Plagiarized: Burning Ambition | hard | base | not judged | 5/10 | 15 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-139 | Plagiarized: Callback | easy | base | not judged | 10/22 | 29 | 0 | 27 | 5 | 0 | 0 | 0 | 0 | 0 | 7.1 |
| felinorsvshumans-139 | Plagiarized: Callback | hard | base | not judged | 12/24 | 24 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 7.3 |
| felinorsvshumans-140 | Plagiarized: Cluster Drone | easy | base | not judged | 6/12 | 11 | 0 | 10 | 5 | 0 | 0 | 0 | 0 | 0 | 6.0 |
| felinorsvshumans-140 | Plagiarized: Cluster Drone | hard | base | not judged | 12/23 | 30 | 0 | 27 | 4 | 0 | 0 | 0 | 0 | 0 | 9.8 |
| felinorsvshumans-144 | Plagiarized: Doomsday Clock | easy | base | not judged | 12/18 | 21 | 0 | 18 | 11 | 0 | 0 | 0 | 0 | 0 | 6.7 |
| felinorsvshumans-144 | Plagiarized: Doomsday Clock | hard | base | not judged | 11/21 | 20 | 0 | 19 | 9 | 0 | 0 | 0 | 0 | 0 | 6.8 |
| felinorsvshumans-145 | Plagiarized: Evolutionary Loop | easy | base | not judged | 6/15 | 9 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 4.5 |
| felinorsvshumans-145 | Plagiarized: Evolutionary Loop | hard | base | not judged | 12/20 | 26 | 0 | 19 | 6 | 0 | 0 | 0 | 0 | 0 | 4.8 |
| felinorsvshumans-147 | Plagiarized: Ground Truth | easy | base | not judged | 5/15 | 20 | 0 | 19 | 2 | 0 | 0 | 0 | 0 | 0 | 9.0 |
| felinorsvshumans-147 | Plagiarized: Ground Truth | hard | base | not judged | 8/18 | 15 | 0 | 11 | 4 | 0 | 0 | 0 | 0 | 0 | 12.2 |
| felinorsvshumans-148 | Plagiarized: Honeypot Protocol | easy | base | not judged | 4/5 | 15 | 0 | 15 | 2 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-148 | Plagiarized: Honeypot Protocol | hard | base | not judged | 4/9 | 15 | 0 | 15 | 2 | 0 | 0 | 0 | 0 | 0 | 0.7 |
| felinorsvshumans-150 | Plagiarized: Merge Conflict | easy | base | not judged | 5/7 | 17 | 0 | 9 | 1 | 0 | 0 | 0 | 0 | 0 | -0.8 |
| felinorsvshumans-150 | Plagiarized: Merge Conflict | hard | base | not judged | 2/7 | 3 | 0 | 3 | 1 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| felinorsvshumans-152 | Plagiarized: Mana Leech | easy | base | not judged | 7/13 | 28 | 0 | 22 | 3 | 0 | 0 | 0 | 0 | 0 | 5.5 |
| felinorsvshumans-152 | Plagiarized: Mana Leech | hard | base | not judged | 6/25 | 15 | 0 | 11 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-154 | Plagiarized: Patch Tuesday Exploit | easy | base | not judged | 9/15 | 25 | 0 | 25 | 4 | 0 | 0 | 0 | 0 | 0 | -0.5 |
| felinorsvshumans-154 | Plagiarized: Patch Tuesday Exploit | hard | base | not judged | 9/14 | 27 | 0 | 27 | 2 | 0 | 0 | 0 | 0 | 0 | 0.4 |
| felinorsvshumans-157 | Plagiarized: Prompt Injection | easy | base | not judged | 5/6 | 12 | 0 | 12 | 4 | 0 | 0 | 0 | 0 | 0 | -0.5 |
| felinorsvshumans-157 | Plagiarized: Prompt Injection | hard | base | not judged | 5/8 | 19 | 0 | 19 | 1 | 0 | 0 | 0 | 0 | 0 | -0.8 |
| felinorsvshumans-159 | Plagiarized: Ransomware | easy | base | not judged | 3/5 | 6 | 0 | 6 | 1 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| felinorsvshumans-159 | Plagiarized: Ransomware | hard | base | not judged | 6/16 | 12 | 0 | 10 | 2 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-162 | Plagiarized: Revenant Process | easy | base | not judged | 7/15 | 11 | 0 | 11 | 7 | 0 | 0 | 0 | 0 | 0 | 10.2 |
| felinorsvshumans-162 | Plagiarized: Revenant Process | hard | base | not judged | 7/19 | 11 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 8.2 |
| felinorsvshumans-164 | Plagiarized: Shadow Library | easy | base | not judged | 4/7 | 7 | 0 | 7 | 3 | 0 | 0 | 0 | 0 | 0 | 1.0 |
| felinorsvshumans-164 | Plagiarized: Shadow Library | hard | base | not judged | 4/12 | 13 | 0 | 13 | 1 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| felinorsvshumans-166 | Plagiarized: Thought Accelerator | easy | base | not judged | 7/15 | 28 | 0 | 28 | 8 | 0 | 0 | 0 | 0 | 0 | 6.3 |
| felinorsvshumans-166 | Plagiarized: Thought Accelerator | hard | base | not judged | 10/23 | 19 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | 28.1 |
| felinorsvshumans-169 | Plagiarized: DDoS | easy | base | not judged | 5/6 | 17 | 0 | 17 | 3 | 0 | 0 | 0 | 0 | 0 | 12.1 |
| felinorsvshumans-169 | Plagiarized: DDoS | hard | base | not judged | 6/12 | 16 | 0 | 16 | 2 | 0 | 0 | 0 | 0 | 0 | 8.8 |
| felinorsvshumans-170 | Plagiarized: Checkpoint Daemon | easy | base | not judged | 9/19 | 18 | 0 | 8 | 5 | 0 | 0 | 0 | 0 | 0 | 8.0 |
| felinorsvshumans-170 | Plagiarized: Checkpoint Daemon | hard | base | not judged | 11/26 | 30 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 7.6 |
| felinorsvshumans-172 | Plagiarized: Exponent | easy | base | not judged | 11/20 | 23 | 0 | 21 | 10 | 0 | 0 | 0 | 0 | 0 | 6.8 |
| felinorsvshumans-172 | Plagiarized: Exponent | hard | base | not judged | 6/20 | 9 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 5.3 |
| felinorsvshumans-174 | Plagiarized: Mirror Firewall | easy | base | not judged | 10/16 | 25 | 0 | 16 | 9 | 0 | 0 | 0 | 0 | 0 | 13.1 |
| felinorsvshumans-174 | Plagiarized: Mirror Firewall | hard | base | not judged | 12/18 | 24 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 9.9 |
| felinorsvshumans-178 | Plagiarized: Phantom Army | easy | base | not judged | 5/7 | 21 | 0 | 21 | 2 | 0 | 0 | 0 | 0 | 0 | 3.6 |
| felinorsvshumans-178 | Plagiarized: Phantom Army | hard | base | not judged | 6/13 | 17 | 0 | 17 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-179 | Plagiarized: Rerun | easy | base | not judged | 6/10 | 32 | 0 | 32 | 2 | 0 | 0 | 0 | 0 | 0 | 14.6 |
| felinorsvshumans-179 | Plagiarized: Rerun | hard | base | not judged | 8/16 | 21 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 59.0 |
| felinorsvshumans-180 | Plagiarized: Rollback Point | easy | base | not judged | 2/5 | 5 | 0 | 5 | 2 | 0 | 0 | 0 | 0 | 0 | 112.4 |
| felinorsvshumans-180 | Plagiarized: Rollback Point | hard | base | not judged | 10/19 | 31 | 0 | 31 | 3 | 0 | 0 | 0 | 0 | 0 | 36.7 |
| felinorsvshumans-186 | Plagiarized: Clone Vat | easy | base | not judged | 1/2 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-186 | Plagiarized: Clone Vat | hard | base | not judged | 4/10 | 9 | 0 | 9 | 2 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| felinorsvshumans-187 | Plagiarized: Dream Within a Dream | easy | base | not judged | 3/4 | 5 | 0 | 5 | 3 | 0 | 0 | 0 | 0 | 0 | 9.2 |
| felinorsvshumans-187 | Plagiarized: Dream Within a Dream | hard | base | not judged | 9/13 | 16 | 0 | 16 | 2 | 0 | 0 | 0 | 0 | 0 | 29.8 |
| felinorsvshumans-188 | Plagiarized: Eternal Return | easy | base | not judged | 2/4 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-188 | Plagiarized: Eternal Return | hard | base | not judged | 3/9 | 7 | 0 | 7 | 1 | 0 | 0 | 0 | 0 | 0 | 5.3 |
| felinorsvshumans-189 | Plagiarized: Emergent Mind | easy | base | not judged | 6/13 | 11 | 0 | 9 | 1 | 0 | 0 | 0 | 0 | 0 | 8.9 |
| felinorsvshumans-189 | Plagiarized: Emergent Mind | hard | base | not judged | 16/29 | 31 | 0 | 28 | 8 | 0 | 0 | 0 | 0 | 0 | 8.0 |
| felinorsvshumans-190 | Plagiarized: Gestalt | easy | base | not judged | 1/6 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-190 | Plagiarized: Gestalt | hard | base | not judged | 11/21 | 28 | 0 | 18 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| felinorsvshumans-194 | Plagiarized: Model Collapse | easy | base | not judged | 6/11 | 7 | 0 | 7 | 4 | 0 | 0 | 0 | 0 | 0 | 18.8 |
| felinorsvshumans-194 | Plagiarized: Model Collapse | hard | base | not judged | 9/24 | 14 | 0 | 12 | 9 | 0 | 0 | 0 | 0 | 0 | 18.7 |
| felinorsvshumans-197 | Plagiarized: The Long Game | easy | base | not judged | 6/17 | 7 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 7.7 |
| felinorsvshumans-197 | Plagiarized: The Long Game | hard | base | not judged | 9/24 | 13 | 0 | 9 | 6 | 0 | 0 | 0 | 0 | 0 | 7.7 |
| meditative-006 | Me no Likey | easy | base | not judged | 3/6 | 5 | 0 | 5 | 1 | 0 | 0 | 0 | 0 | 0 | -16.9 |
| meditative-006 | Me no Likey | hard | base | not judged | 4/11 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | -7.2 |
| meditative-010 | Double Counting | easy | base | not judged | 10/15 | 33 | 0 | 33 | 4 | 15 | 4 | 0 | 0 | 0 | 2.0 |
| meditative-010 | Double Counting | hard | base | not judged | 11/17 | 39 | 0 | 39 | 2 | 2 | 0 | 0 | 0 | 0 | 2.0 |
| meditative-011 | Double Header | easy | base | not judged | 0/4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-011 | Double Header | hard | base | not judged | 3/7 | 3 | 0 | 2 | 1 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| meditative-022 | Mind Games | easy | base | not judged | 8/10 | 24 | 0 | 24 | 3 | 0 | 0 | 0 | 0 | 0 | -3.2 |
| meditative-022 | Mind Games | hard | base | not judged | 7/12 | 16 | 0 | 16 | 3 | 0 | 0 | 0 | 0 | 0 | -3.7 |
| meditative-026 | Alternate Fate | easy | base | not judged | 2/7 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| meditative-026 | Alternate Fate | hard | base | not judged | 7/17 | 19 | 0 | 19 | 1 | 0 | 0 | 0 | 0 | 0 | 7.7 |
| meditative-038 | H1B Printer | easy | base | not judged | 6/10 | 28 | 0 | 26 | 3 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| meditative-038 | H1B Printer | hard | base | not judged | 11/25 | 22 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 2.1 |
| meditative-044 | CN Jade Well | easy | base | not judged | 6/9 | 23 | 0 | 23 | 2 | 2 | 1 | 0 | 0 | 0 | 2.0 |
| meditative-044 | CN Jade Well | hard | base | not judged | 13/18 | 29 | 0 | 27 | 3 | 6 | 3 | 0 | 0 | 0 | 2.0 |
| meditative-045 | Knowledge Breaker | easy | base | not judged | 11/17 | 19 | 0 | 19 | 8 | 1 | 0 | 0 | 0 | 0 | 2.6 |
| meditative-045 | Knowledge Breaker | hard | base | not judged | 13/36 | 26 | 0 | 25 | 9 | 1 | 0 | 0 | 0 | 0 | 6.1 |
| meditative-048 | Tranquility | easy | base | not judged | 2/5 | 10 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-048 | Tranquility | hard | base | not judged | 4/10 | 8 | 0 | 8 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-049 | YileGPT | easy | base | not judged | 15/26 | 40 | 0 | 32 | 7 | 0 | 0 | 0 | 0 | 0 | 4.2 |
| meditative-049 | YileGPT | hard | base | not judged | 13/36 | 32 | 0 | 29 | 7 | 0 | 0 | 0 | 0 | 0 | 5.4 |
| meditative-060 | Eschews | easy | base | not judged | 3/6 | 7 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| meditative-060 | Eschews | hard | base | not judged | 6/10 | 8 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| meditative-069 | The Maestro | easy | base | not judged | 4/12 | 10 | 0 | 8 | 2 | 0 | 0 | 0 | 0 | 0 | 7.6 |
| meditative-069 | The Maestro | hard | base | not judged | 8/21 | 25 | 0 | 19 | 2 | 0 | 0 | 0 | 0 | 0 | 8.6 |
| meditative-075 | Ever Growing Tree | easy | base | not judged | 6/8 | 11 | 0 | 11 | 3 | 3 | 3 | 0 | 0 | 0 | 2.5 |
| meditative-075 | Ever Growing Tree | hard | base | not judged | 2/8 | 5 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-077 | Bulk Booster | easy | base | not judged | 2/5 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 9.0 |
| meditative-077 | Bulk Booster | hard | base | not judged | 9/17 | 30 | 0 | 30 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-078 | Occidentless Mandate | easy | base | not judged | 2/5 | 4 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-078 | Occidentless Mandate | hard | base | not judged | 7/15 | 15 | 0 | 15 | 2 | 0 | 0 | 0 | 0 | 0 | -25.5 |
| meditative-080 | Aluneth | easy | base | not judged | 4/10 | 7 | 0 | 7 | 3 | 0 | 0 | 0 | 0 | 0 | 2.9 |
| meditative-080 | Aluneth | hard | base | not judged | 8/15 | 18 | 0 | 18 | 5 | 0 | 0 | 0 | 0 | 0 | 4.0 |
| meditative-088 | The True Sheep | easy | base | not judged | 9/16 | 26 | 0 | 23 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-088 | The True Sheep | hard | base | not judged | 14/26 | 36 | 0 | 27 | 1 | 0 | 0 | 0 | 0 | 0 | 0.0 |
| meditative-091 | Windfast | easy | base | not judged | 8/21 | 42 | 0 | 30 | 5 | 0 | 0 | 0 | 0 | 0 | -2.0 |
| meditative-091 | Windfast | hard | base | not judged | 18/37 | 49 | 0 | 39 | 7 | 0 | 0 | 0 | 0 | 0 | 0.3 |
| meditative-096 | Meditative Journey | easy | base | not judged | 3/5 | 18 | 0 | 18 | 2 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| meditative-096 | Meditative Journey | hard | base | not judged | 6/9 | 16 | 0 | 16 | 2 | 0 | 0 | 0 | 0 | 0 | -1.5 |
| meditative-098 | Showdown | easy | base | not judged | 3/8 | 16 | 0 | 9 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditative-098 | Showdown | hard | base | not judged | 3/6 | 8 | 0 | 7 | 1 | 0 | 0 | 0 | 0 | 0 | 0.3 |
| meditativeplus-004 | Jlockeed's Supply Drop | easy | base | not judged | 3/7 | 3 | 0 | 3 | 3 | 0 | 0 | 0 | 0 | 0 | -2.1 |
| meditativeplus-004 | Jlockeed's Supply Drop | hard | base | not judged | 3/8 | 9 | 0 | 9 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| meditativeplus-014 | Potion Pouch | easy | base | not judged | 1/6 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| meditativeplus-014 | Potion Pouch | hard | base | not judged | 2/12 | 4 | 0 | 4 | 1 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| stinkyscape-002 | Absolute Zero | easy | base | not judged | 3/5 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 20.4 |
| stinkyscape-002 | Absolute Zero | hard | base | not judged | 4/12 | 11 | 0 | 11 | 2 | 0 | 0 | 0 | 0 | 0 | 4.4 |
| stinkyscape-004 | Olivian Expanse | easy | base | not judged | 4/6 | 15 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | -2.2 |
| stinkyscape-004 | Olivian Expanse | hard | base | not judged | 4/13 | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-008 | Conjure Rosemary Triscuit | easy | base | not judged | 2/5 | 6 | 0 | 6 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-008 | Conjure Rosemary Triscuit | hard | base | not judged | 5/14 | 14 | 0 | 14 | 2 | 0 | 0 | 0 | 0 | 0 | 2.7 |
| stinkyscape-010 | Otherworldly Endurance | easy | base | not judged | 8/10 | 10 | 0 | 10 | 8 | 0 | 0 | 0 | 0 | 0 | 2.6 |
| stinkyscape-010 | Otherworldly Endurance | hard | base | not judged | 8/13 | 16 | 0 | 17 | 6 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| stinkyscape-011 | Otherworldly Magic | easy | base | not judged | 8/13 | 20 | 0 | 20 | 5 | 0 | 0 | 0 | 0 | 0 | 2.3 |
| stinkyscape-011 | Otherworldly Magic | hard | base | not judged | 5/13 | 12 | 0 | 12 | 4 | 0 | 0 | 0 | 0 | 0 | 2.3 |
| stinkyscape-017 | Imprisoned Ship Smith | easy | base | not judged | 6/21 | 8 | 0 | 8 | 6 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| stinkyscape-017 | Imprisoned Ship Smith | hard | base | not judged | 10/20 | 14 | 0 | 9 | 8 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| stinkyscape-019 | Imprisoned Cosmality | easy | base | not judged | 6/15 | 9 | 0 | 6 | 5 | 0 | 0 | 0 | 0 | 0 | 8.2 |
| stinkyscape-019 | Imprisoned Cosmality | hard | base | not judged | 10/22 | 14 | 0 | 9 | 7 | 0 | 0 | 0 | 0 | 0 | 8.8 |
| stinkyscape-024 | Warp Disruptor II | easy | base | not judged | 4/10 | 8 | 0 | 8 | 2 | 0 | 0 | 0 | 0 | 0 | 1.9 |
| stinkyscape-024 | Warp Disruptor II | hard | base | not judged | 7/15 | 19 | 0 | 19 | 2 | 0 | 0 | 0 | 0 | 0 | 0.6 |
| stinkyscape-032 | Drone Core VI | easy | base | not judged | 1/8 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 37.8 |
| stinkyscape-032 | Drone Core VI | hard | base | not judged | 5/15 | 5 | 0 | 5 | 4 | 0 | 0 | 0 | 0 | 0 | 30.6 |
| stinkyscape-036 | Drone Core X | easy | base | not judged | 0/1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-036 | Drone Core X | hard | base | not judged | 10/14 | 4 | 0 | 5 | 3 | 0 | 0 | 0 | 0 | 0 | 24.8 |
| stinkyscape-040 | Poison Capsule | easy | base | not judged | 6/17 | 10 | 0 | 8 | 1 | 0 | 0 | 0 | 0 | 0 | 3.5 |
| stinkyscape-040 | Poison Capsule | hard | base | not judged | 10/22 | 31 | 0 | 26 | 2 | 0 | 0 | 0 | 0 | 0 | 3.0 |
| stinkyscape-052 | Cannon mk3 | easy | base | not judged | 10/16 | 15 | 0 | 14 | 7 | 21 | 6 | 0 | 0 | 0 | 0.5 |
| stinkyscape-052 | Cannon mk3 | hard | base | not judged | 9/25 | 27 | 0 | 23 | 1 | 1 | 1 | 0 | 0 | 0 | 0.4 |
| stinkyscape-055 | Repeater mk4 | easy | base | not judged | 12/21 | 35 | 0 | 31 | 5 | 19 | 4 | 0 | 0 | 0 | 0.7 |
| stinkyscape-055 | Repeater mk4 | hard | base | not judged | 11/32 | 39 | 0 | 27 | 2 | 4 | 1 | 0 | 0 | 0 | 5.0 |
| stinkyscape-058 | Beam mk5 | easy | base | not judged | 5/12 | 9 | 0 | 6 | 5 | 7 | 5 | 0 | 0 | 0 | -0.4 |
| stinkyscape-058 | Beam mk5 | hard | base | not judged | 11/22 | 20 | 0 | 15 | 6 | 12 | 6 | 0 | 0 | 0 | 2.1 |
| stinkyscape-059 | Repeater mk5 | easy | base | not judged | 10/16 | 22 | 0 | 15 | 3 | 23 | 3 | 0 | 0 | 0 | 1.8 |
| stinkyscape-059 | Repeater mk5 | hard | base | not judged | 13/27 | 39 | 0 | 30 | 3 | 10 | 3 | 0 | 0 | 0 | 1.8 |
| stinkyscape-061 | Flak mk5 | easy | base | not judged | 6/19 | 10 | 0 | 6 | 2 | 3 | 2 | 0 | 0 | 0 | 1.8 |
| stinkyscape-061 | Flak mk5 | hard | base | not judged | 7/18 | 17 | 0 | 11 | 1 | 1 | 1 | 0 | 0 | 0 | 2.8 |
| stinkyscape-063 | Miner mk2 | easy | base | not judged | 7/18 | 15 | 0 | 14 | 4 | 10 | 4 | 0 | 0 | 0 | -0.4 |
| stinkyscape-063 | Miner mk2 | hard | base | not judged | 8/23 | 18 | 0 | 12 | 2 | 4 | 2 | 0 | 0 | 0 | 0.9 |
| stinkyscape-064 | Miner mk3 | easy | base | not judged | 7/17 | 25 | 0 | 21 | 3 | 10 | 3 | 0 | 0 | 0 | 0.9 |
| stinkyscape-064 | Miner mk3 | hard | base | not judged | 17/31 | 61 | 0 | 48 | 2 | 10 | 2 | 0 | 0 | 0 | 0.6 |
| stinkyscape-065 | Miner mk4 | easy | base | not judged | 15/21 | 61 | 0 | 37 | 4 | 25 | 4 | 0 | 0 | 0 | 1.1 |
| stinkyscape-065 | Miner mk4 | hard | base | not judged | 11/24 | 44 | 0 | 37 | 3 | 8 | 3 | 0 | 0 | 0 | 3.9 |
| stinkyscape-066 | Miner mk5 | easy | base | not judged | 4/11 | 10 | 0 | 8 | 1 | 2 | 1 | 0 | 0 | 0 | 2.0 |
| stinkyscape-066 | Miner mk5 | hard | base | not judged | 16/35 | 43 | 0 | 33 | 1 | 3 | 1 | 0 | 0 | 0 | 2.0 |
| stinkyscape-071 | A'Zoth | easy | base | not judged | 5/11 | 8 | 0 | 5 | 2 | 0 | 0 | 0 | 0 | 0 | 42.5 |
| stinkyscape-071 | A'Zoth | hard | base | not judged | 3/11 | 4 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 34.1 |
| stinkyscape-074 | Paragon-X | easy | base | not judged | 9/23 | 23 | 0 | 8 | 1 | 0 | 0 | 0 | 0 | 0 | 10.8 |
| stinkyscape-074 | Paragon-X | hard | base | not judged | 11/21 | 24 | 0 | 14 | 6 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| stinkyscape-076 | Honey Badger | easy | base | not judged | 5/13 | 10 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 13.4 |
| stinkyscape-076 | Honey Badger | hard | base | not judged | 10/22 | 24 | 0 | 23 | 6 | 0 | 0 | 0 | 0 | 0 | 7.4 |
| stinkyscape-080 | Galaxy | easy | base | not judged | 6/12 | 8 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-080 | Galaxy | hard | base | not judged | 7/16 | 20 | 0 | 13 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-082 | Phalanx | easy | base | not judged | 9/14 | 15 | 0 | 12 | 2 | 0 | 0 | 0 | 0 | 0 | 5.5 |
| stinkyscape-082 | Phalanx | hard | base | not judged | 10/22 | 23 | 0 | 16 | 3 | 0 | 0 | 0 | 0 | 0 | 5.7 |
| stinkyscape-083 | Halo | easy | base | not judged | 6/10 | 11 | 0 | 9 | 3 | 0 | 0 | 0 | 0 | 0 | 3.4 |
| stinkyscape-083 | Halo | hard | base | not judged | 15/26 | 35 | 0 | 27 | 3 | 0 | 0 | 0 | 0 | 0 | 2.8 |
| stinkyscape-084 | Power Cell | easy | base | not judged | 5/10 | 36 | 0 | 36 | 2 | 0 | 0 | 0 | 0 | 0 | -1.1 |
| stinkyscape-084 | Power Cell | hard | base | not judged | 5/12 | 12 | 0 | 12 | 1 | 0 | 0 | 0 | 0 | 0 | -2.5 |
| stinkyscape-085 | Prototype-X1 | easy | base | not judged | 8/14 | 12 | 0 | 9 | 2 | 0 | 0 | 0 | 0 | 0 | 3.5 |
| stinkyscape-085 | Prototype-X1 | hard | base | not judged | 11/25 | 28 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 2.3 |
| stinkyscape-086 | Prototype-X2 | easy | base | not judged | 7/14 | 16 | 0 | 8 | 4 | 0 | 0 | 0 | 0 | 0 | 1.2 |
| stinkyscape-086 | Prototype-X2 | hard | base | not judged | 14/25 | 37 | 0 | 35 | 6 | 0 | 0 | 0 | 0 | 0 | 8.5 |
| stinkyscape-087 | Siva 1 | easy | base | not judged | 9/20 | 37 | 0 | 33 | 7 | 0 | 0 | 0 | 0 | 0 | 5.7 |
| stinkyscape-087 | Siva 1 | hard | base | not judged | 10/19 | 26 | 0 | 23 | 4 | 0 | 0 | 0 | 0 | 0 | 3.5 |
| stinkyscape-088 | Siva 2 | easy | base | not judged | 5/13 | 7 | 0 | 7 | 3 | 0 | 0 | 0 | 0 | 0 | 12.1 |
| stinkyscape-088 | Siva 2 | hard | base | not judged | 12/31 | 18 | 0 | 17 | 8 | 0 | 0 | 0 | 0 | 0 | 18.2 |
| stinkyscape-095 | Faction: Vanguard Coalition | easy | base | not judged | 7/12 | 13 | 0 | 13 | 6 | 0 | 0 | 0 | 0 | 0 | 8.3 |
| stinkyscape-095 | Faction: Vanguard Coalition | hard | base | not judged | 6/11 | 15 | 0 | 15 | 3 | 0 | 0 | 0 | 0 | 0 | 7.2 |
| stinkyscape-096 | Ocean Tsunami | easy | base | not judged | 9/14 | 26 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-096 | Ocean Tsunami | hard | base | not judged | 7/22 | 18 | 0 | 16 | 4 | 0 | 0 | 0 | 0 | 0 | -4.4 |
| stinkyscape-104 | Reflective Plating | easy | base | not judged | 6/11 | 10 | 0 | 10 | 5 | 0 | 0 | 0 | 0 | 0 | 4.4 |
| stinkyscape-104 | Reflective Plating | hard | base | not judged | 8/18 | 23 | 0 | 17 | 1 | 0 | 0 | 0 | 0 | 0 | 4.4 |
| stinkyscape-109 | xxFreshJack | easy | base | not judged | 6/15 | 6 | 0 | 5 | 1 | 0 | 0 | 0 | 0 | 0 | 13.6 |
| stinkyscape-109 | xxFreshJack | hard | base | not judged | 11/22 | 18 | 0 | 13 | 4 | 0 | 0 | 0 | 0 | 0 | 20.6 |
| stinkyscape-114 | Arctic Citadel | easy | base | not judged | 3/8 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-114 | Arctic Citadel | hard | base | not judged | 13/26 | 31 | 0 | 24 | 4 | 0 | 0 | 0 | 0 | 0 | 17.1 |
| stinkyscape-115 | Scornboi | easy | base | not judged | 7/14 | 20 | 0 | 7 | 2 | 0 | 0 | 0 | 0 | 0 | 10.5 |
| stinkyscape-115 | Scornboi | hard | base | not judged | 20/36 | 38 | 0 | 28 | 8 | 0 | 0 | 0 | 0 | 0 | 52.1 |
| stinkyscape-117 | Core System | easy | base | not judged | 3/5 | 4 | 0 | 4 | 3 | 0 | 0 | 0 | 0 | 0 | 19.1 |
| stinkyscape-117 | Core System | hard | base | not judged | 4/14 | 9 | 0 | 9 | 2 | 0 | 0 | 0 | 0 | 0 | 27.9 |
| stinkyscape-118 | Secure System | easy | base | not judged | 2/8 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 15.4 |
| stinkyscape-118 | Secure System | hard | base | not judged | 5/16 | 14 | 0 | 14 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-119 | Unsecure System | easy | base | not judged | 7/11 | 21 | 0 | 21 | 4 | 0 | 0 | 0 | 0 | 0 | 8.9 |
| stinkyscape-119 | Unsecure System | hard | base | not judged | 7/11 | 12 | 0 | 12 | 6 | 0 | 0 | 0 | 0 | 0 | -8.3 |
| stinkyscape-120 | Wild System | easy | base | not judged | 6/10 | 11 | 0 | 11 | 6 | 0 | 0 | 0 | 0 | 0 | 12.8 |
| stinkyscape-120 | Wild System | hard | base | not judged | 12/17 | 38 | 0 | 38 | 1 | 0 | 0 | 0 | 0 | 0 | 20.2 |
| stinkyscape-121 | System Schematic | easy | base | not judged | 7/10 | 10 | 0 | 17 | 9 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| stinkyscape-121 | System Schematic | hard | base | not judged | 5/14 | 7 | 0 | 20 | 7 | 0 | 0 | 0 | 0 | 0 | 1.2 |
| stinkyscape-124 | Jlockeed's Shipbuilding Grant | easy | base | not judged | 2/5 | 4 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 2.9 |
| stinkyscape-124 | Jlockeed's Shipbuilding Grant | hard | base | not judged | 5/13 | 16 | 0 | 16 | 1 | 0 | 0 | 0 | 0 | 0 | 2.9 |
| stinkyscape-125 | Jlockeed's Spacerace Propaganda | easy | base | not judged | 8/12 | 17 | 0 | 17 | 6 | 27 | 6 | 0 | 0 | 0 | 1.5 |
| stinkyscape-125 | Jlockeed's Spacerace Propaganda | hard | base | not judged | 8/16 | 21 | 0 | 21 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-126 | Jlockeed's Permanent Procurement Lobbying | easy | base | not judged | 6/13 | 20 | 0 | 20 | 3 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| stinkyscape-126 | Jlockeed's Permanent Procurement Lobbying | hard | base | not judged | 7/13 | 34 | 0 | 34 | 2 | 0 | 0 | 0 | 0 | 0 | 5.2 |
| stinkyscape-128 | Jlockeed's Yamato Cannon | easy | base | not judged | 13/21 | 21 | 0 | 21 | 13 | 0 | 0 | 0 | 0 | 0 | 4.8 |
| stinkyscape-128 | Jlockeed's Yamato Cannon | hard | base | not judged | 9/24 | 15 | 0 | 12 | 7 | 0 | 0 | 0 | 0 | 0 | 6.3 |
| stinkyscape-130 | Jlockeed's Starship Retrofitting Program | easy | base | not judged | 6/11 | 16 | 0 | 16 | 4 | 0 | 0 | 0 | 0 | 0 | -0.1 |
| stinkyscape-130 | Jlockeed's Starship Retrofitting Program | hard | base | not judged | 5/10 | 8 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 0.8 |
| stinkyscape-132 | Defensive Crystal | easy | base | not judged | 4/12 | 4 | 0 | 4 | 4 | 0 | 0 | 0 | 0 | 0 | 9.3 |
| stinkyscape-132 | Defensive Crystal | hard | base | not judged | 8/18 | 10 | 0 | 9 | 7 | 0 | 0 | 0 | 0 | 0 | 8.9 |
| stinkyscape-134 | Felinor Containment Chamber | easy | base | not judged | 10/19 | 13 | 0 | 13 | 10 | 0 | 0 | 0 | 0 | 0 | 3.0 |
| stinkyscape-134 | Felinor Containment Chamber | hard | base | not judged | 15/32 | 20 | 0 | 18 | 13 | 0 | 0 | 0 | 0 | 0 | 3.2 |
| stinkyscape-141 | Fruit Launcher | easy | base | not judged | 10/18 | 18 | 0 | 15 | 5 | 14 | 5 | 0 | 0 | 0 | 0.9 |
| stinkyscape-141 | Fruit Launcher | hard | base | not judged | 14/27 | 37 | 0 | 32 | 6 | 13 | 6 | 0 | 0 | 0 | 0.6 |
| stinkyscape-144 | Prepare For Liftoff | easy | base | not judged | 5/9 | 12 | 0 | 12 | 5 | 0 | 0 | 0 | 0 | 0 | 0.8 |
| stinkyscape-144 | Prepare For Liftoff | hard | base | not judged | 2/10 | 2 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| stinkyscape-145 | Fortify Flesh | easy | base | not judged | 3/3 | 10 | 0 | 10 | 1 | 0 | 0 | 0 | 0 | 0 | 6.6 |
| stinkyscape-145 | Fortify Flesh | hard | base | not judged | 7/16 | 15 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | 2.6 |
| stinkyscape-149 | Wildar | easy | base | not judged | 5/11 | 17 | 0 | 17 | 1 | 0 | 0 | 0 | 0 | 0 | 2.7 |
| stinkyscape-149 | Wildar | hard | base | not judged | 4/12 | 10 | 0 | 10 | 2 | 0 | 0 | 0 | 0 | 0 | 1.1 |
| stinkyscape-150 | Call to Chaos (Stinky Edition) | easy | base | not judged | 6/9 | 16 | 0 | 16 | 1 | 0 | 0 | 0 | 0 | 0 | 20.7 |
| stinkyscape-150 | Call to Chaos (Stinky Edition) | hard | base | not judged | 10/16 | 21 | 0 | 21 | 3 | 0 | 0 | 0 | 0 | 0 | -1.5 |
| stinkyscape-155 | Comet Crash | easy | base | not judged | 2/6 | 10 | 0 | 10 | 1 | 0 | 0 | 0 | 0 | 0 | -0.1 |
| stinkyscape-155 | Comet Crash | hard | base | not judged | 3/11 | 6 | 0 | 6 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-156 | Catalyst Comet | easy | base | not judged | 1/6 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-156 | Catalyst Comet | hard | base | not judged | 3/7 | 9 | 0 | 9 | 6 | 0 | 0 | 0 | 0 | 0 | -0.1 |
| stinkyscape-158 | Stratos Swarm | easy | base | not judged | 4/9 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 44.6 |
| stinkyscape-158 | Stratos Swarm | hard | base | not judged | 11/22 | 12 | 0 | 12 | 9 | 0 | 0 | 0 | 0 | 0 | 39.8 |
| stinkyscape-159 | Faction: ETHICS | easy | base | not judged | 7/13 | 11 | 0 | 11 | 7 | 0 | 0 | 0 | 0 | 0 | 8.8 |
| stinkyscape-159 | Faction: ETHICS | hard | base | not judged | 12/19 | 38 | 0 | 38 | 6 | 0 | 0 | 0 | 0 | 0 | 5.0 |
| stinkyscape-161 | Faction: Pegasus | easy | base | not judged | 3/8 | 5 | 0 | 5 | 2 | 0 | 0 | 0 | 0 | 0 | 5.2 |
| stinkyscape-161 | Faction: Pegasus | hard | base | not judged | 2/10 | 7 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | 2.8 |
| stinkyscape-162 | Faction: Star-Jumper Core | easy | base | not judged | 1/3 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 7.6 |
| stinkyscape-162 | Faction: Star-Jumper Core | hard | base | not judged | 4/13 | 11 | 0 | 11 | 3 | 0 | 0 | 0 | 0 | 0 | 6.9 |
| stinkyscape-165 | The Trade Union | easy | base | not judged | 1/3 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 1.8 |
| stinkyscape-165 | The Trade Union | hard | base | not judged | 5/12 | 5 | 0 | 5 | 5 | 0 | 0 | 0 | 0 | 0 | -1.6 |
| stinkyscape-171 | Large Asteroid | easy | base | not judged | 9/16 | 26 | 0 | 25 | 4 | 2 | 0 | 0 | 0 | 0 | 6.2 |
| stinkyscape-171 | Large Asteroid | hard | base | not judged | 10/22 | 38 | 0 | 32 | 3 | 0 | 0 | 0 | 0 | 0 | 6.1 |
| stinkyscape-172 | Huge Asteroid | easy | base | not judged | 5/10 | 16 | 0 | 15 | 2 | 1 | 1 | 0 | 0 | 0 | 7.8 |
| stinkyscape-172 | Huge Asteroid | hard | base | not judged | 5/21 | 16 | 0 | 13 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-173 | Abandoned Spice Tower | easy | base | not judged | 12/26 | 33 | 0 | 29 | 8 | 5 | 2 | 0 | 0 | 0 | 7.3 |
| stinkyscape-173 | Abandoned Spice Tower | hard | base | not judged | 5/19 | 21 | 0 | 17 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscape-174 | Aerelret | easy | base | not judged | 5/6 | 8 | 0 | 8 | 4 | 0 | 0 | 0 | 0 | 0 | 1.9 |
| stinkyscape-174 | Aerelret | hard | base | not judged | 6/8 | 15 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| stinkyscape-175 | Frost Module | easy | base | not judged | 7/21 | 10 | 0 | 10 | 7 | 18 | 3 | 0 | 0 | 0 | 3.2 |
| stinkyscape-175 | Frost Module | hard | base | not judged | 7/16 | 13 | 0 | 11 | 6 | 15 | 4 | 0 | 0 | 0 | 3.1 |
| stinkyscapeplus-001 | Starfruit | easy | base | not judged | 7/12 | 10 | 0 | 10 | 5 | 0 | 0 | 0 | 0 | 0 | 4.0 |
| stinkyscapeplus-001 | Starfruit | hard | base | not judged | 4/8 | 7 | 0 | 7 | 3 | 0 | 0 | 0 | 0 | 0 | 3.6 |
| stinkyscapeplus-005 | Dingleberry Droat | easy | base | not judged | 10/25 | 16 | 0 | 15 | 6 | 0 | 0 | 0 | 0 | 0 | 4.6 |
| stinkyscapeplus-005 | Dingleberry Droat | hard | base | not judged | 10/20 | 32 | 0 | 28 | 4 | 0 | 0 | 0 | 0 | 0 | 3.6 |
| stinkyscapeplus-008 | Drone Assembler mk3 | easy | base | not judged | 13/23 | 36 | 0 | 17 | 9 | 16 | 7 | 0 | 0 | 0 | 0.4 |
| stinkyscapeplus-008 | Drone Assembler mk3 | hard | base | not judged | 5/21 | 15 | 0 | 10 | 1 | 1 | 1 | 0 | 0 | 0 | 0.4 |
| stinkyscapeplus-013 | Shield Repairer | easy | base | not judged | 10/21 | 18 | 0 | 18 | 7 | 0 | 0 | 0 | 0 | 0 | 3.9 |
| stinkyscapeplus-013 | Shield Repairer | hard | base | not judged | 11/21 | 24 | 0 | 20 | 5 | 0 | 0 | 0 | 0 | 0 | 6.3 |
| stinkyscapeplus-017 | Smoothie | easy | base | not judged | 5/10 | 8 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 14.1 |
| stinkyscapeplus-017 | Smoothie | hard | base | not judged | 3/7 | 3 | 0 | 3 | 2 | 0 | 0 | 0 | 0 | 0 | 8.6 |
| stinkyscapeplus-018 | Large Smoothie | easy | base | not judged | 5/10 | 6 | 0 | 6 | 3 | 0 | 0 | 0 | 0 | 0 | 16.6 |
| stinkyscapeplus-018 | Large Smoothie | hard | base | not judged | 6/10 | 9 | 0 | 9 | 6 | 0 | 0 | 0 | 0 | 0 | 15.8 |
| stinkyscapeplus-023 | GIGA-ify | easy | base | not judged | 5/10 | 9 | 0 | 9 | 4 | 0 | 0 | 0 | 0 | 0 | 2.1 |
| stinkyscapeplus-023 | GIGA-ify | hard | base | not judged | 5/8 | 8 | 0 | 8 | 4 | 0 | 0 | 0 | 0 | 0 | 3.8 |
| stinkyscapeplus-026 | Jlockeed’s Forever War | easy | base | not judged | 7/16 | 14 | 0 | 14 | 6 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| stinkyscapeplus-026 | Jlockeed’s Forever War | hard | base | not judged | 3/8 | 6 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | 1.7 |
| stinkyscapeplus-032 | Z-Patch | easy | base | not judged | 4/6 | 9 | 0 | 9 | 3 | 0 | 0 | 0 | 0 | 0 | -4.1 |
| stinkyscapeplus-032 | Z-Patch | hard | base | not judged | 3/10 | 6 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | 1.4 |
| stinkyscapeplus-033 | True Conservative | easy | base | not judged | 9/15 | 20 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-033 | True Conservative | hard | base | not judged | 7/20 | 17 | 0 | 14 | 2 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| stinkyscapeplus-038 | Arc | easy | base | not judged | 12/16 | 24 | 0 | 24 | 9 | 24 | 9 | 0 | 0 | 0 | 0.6 |
| stinkyscapeplus-038 | Arc | hard | base | not judged | 11/14 | 23 | 0 | 23 | 9 | 13 | 6 | 0 | 0 | 0 | 0.7 |
| stinkyscapeplus-041 | Mend Projector | easy | base | not judged | 5/11 | 10 | 0 | 10 | 4 | 0 | 0 | 0 | 0 | 0 | 3.9 |
| stinkyscapeplus-041 | Mend Projector | hard | base | not judged | 5/12 | 9 | 0 | 9 | 1 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| stinkyscapeplus-043 | Segment | easy | base | not judged | 2/7 | 12 | 0 | 12 | 1 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| stinkyscapeplus-043 | Segment | hard | base | not judged | 4/11 | 5 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 6.9 |
| stinkyscapeplus-049 | Metaglass | easy | base | not judged | 5/8 | 13 | 0 | 13 | 3 | 0 | 0 | 0 | 0 | 0 | 0.4 |
| stinkyscapeplus-049 | Metaglass | hard | base | not judged | 5/15 | 10 | 0 | 10 | 3 | 0 | 0 | 0 | 0 | 0 | 0.8 |
| stinkyscapeplus-050 | Graphite | easy | base | not judged | 4/13 | 11 | 0 | 11 | 3 | 0 | 0 | 0 | 0 | 0 | 2.2 |
| stinkyscapeplus-050 | Graphite | hard | base | not judged | 5/14 | 20 | 0 | 20 | 2 | 0 | 0 | 0 | 0 | 0 | 9.0 |
| stinkyscapeplus-052 | Airblast Drill | easy | base | not judged | 4/7 | 10 | 0 | 7 | 1 | 0 | 0 | 0 | 0 | 0 | -3.0 |
| stinkyscapeplus-052 | Airblast Drill | hard | base | not judged | 3/11 | 11 | 0 | 7 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-053 | Laser Drill | easy | base | not judged | 2/6 | 8 | 0 | 1 | 1 | 4 | 1 | 0 | 0 | 0 | 2.5 |
| stinkyscapeplus-053 | Laser Drill | hard | base | not judged | 6/9 | 22 | 0 | 10 | 1 | 1 | 1 | 0 | 0 | 0 | 2.5 |
| stinkyscapeplus-054 | Pneumatic Drill | easy | base | not judged | 10/13 | 37 | 0 | 35 | 6 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| stinkyscapeplus-054 | Pneumatic Drill | hard | base | not judged | 4/10 | 15 | 0 | 15 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-056 | Impact Reactor | easy | base | not judged | 5/10 | 21 | 0 | 7 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-056 | Impact Reactor | hard | base | not judged | 10/21 | 27 | 0 | 14 | 5 | 0 | 0 | 0 | 0 | 0 | 15.3 |
| stinkyscapeplus-057 | Phase Weaver | easy | base | not judged | 3/6 | 4 | 0 | 4 | 2 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| stinkyscapeplus-057 | Phase Weaver | hard | base | not judged | 3/12 | 9 | 0 | 9 | 2 | 0 | 0 | 0 | 0 | 0 | 1.7 |
| stinkyscapeplus-060 | Radi | easy | base | not judged | 11/20 | 23 | 0 | 19 | 5 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| stinkyscapeplus-060 | Radi | hard | base | not judged | 8/21 | 32 | 0 | 30 | 2 | 0 | 0 | 0 | 0 | 0 | 1.1 |
| stinkyscapeplus-063 | Overdrive Dome | easy | base | not judged | 7/11 | 26 | 0 | 25 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-063 | Overdrive Dome | hard | base | not judged | 4/14 | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-068 | Shadiris Visions | easy | base | not judged | 9/20 | 21 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | -1.4 |
| stinkyscapeplus-068 | Shadiris Visions | hard | base | not judged | 8/13 | 22 | 0 | 22 | 3 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| stinkyscapeplus-069 | Exotic Jelly Bean | easy | base | not judged | 5/11 | 16 | 0 | 16 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-069 | Exotic Jelly Bean | hard | base | not judged | 0/4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-072 | Foreshadow | easy | base | not judged | 5/13 | 11 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-072 | Foreshadow | hard | base | not judged | 15/30 | 30 | 0 | 15 | 3 | 0 | 0 | 0 | 0 | 0 | -4.0 |
| stinkyscapeplus-073 | Ripple | easy | base | not judged | 7/13 | 9 | 0 | 9 | 7 | 0 | 0 | 0 | 0 | 0 | 20.3 |
| stinkyscapeplus-073 | Ripple | hard | base | not judged | 8/21 | 11 | 0 | 11 | 8 | 0 | 0 | 0 | 0 | 0 | 21.0 |
| stinkyscapeplus-077 | Black Hole | easy | base | not judged | 6/10 | 8 | 0 | 8 | 2 | 0 | 0 | 0 | 0 | 0 | 9.9 |
| stinkyscapeplus-077 | Black Hole | hard | base | not judged | 7/16 | 20 | 0 | 20 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-079 | A Glimpse into the Endless Sea | easy | base | not judged | 17/22 | 41 | 0 | 41 | 5 | 0 | 0 | 0 | 0 | 0 | 131.4 |
| stinkyscapeplus-079 | A Glimpse into the Endless Sea | hard | base | not judged | 8/19 | 26 | 0 | 26 | 1 | 0 | 0 | 0 | 0 | 0 | 13.7 |
| stinkyscapeplus-081 | Doomsayer | easy | base | not judged | 12/16 | 54 | 0 | 53 | 3 | 0 | 0 | 0 | 0 | 0 | 5.2 |
| stinkyscapeplus-081 | Doomsayer | hard | base | not judged | 13/23 | 42 | 0 | 34 | 1 | 0 | 0 | 0 | 0 | 0 | 0.4 |
| stinkyscapeplus-085 | Body Snatch | easy | base | not judged | 4/10 | 13 | 0 | 13 | 2 | 0 | 0 | 0 | 0 | 0 | 98.8 |
| stinkyscapeplus-085 | Body Snatch | hard | base | not judged | 3/10 | 15 | 0 | 15 | 1 | 0 | 0 | 0 | 0 | 0 | 22.8 |
| stinkyscapeplus-089 | Animosity | easy | base | not judged | 11/11 | 13 | 0 | 13 | 1 | 0 | 0 | 0 | 0 | 0 | 5.5 |
| stinkyscapeplus-089 | Animosity | hard | base | not judged | 20/20 | 49 | 0 | 50 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-098 | Doomed Ship | easy | base | not judged | 3/9 | 10 | 0 | 10 | 2 | 0 | 0 | 0 | 0 | 0 | 2.2 |
| stinkyscapeplus-098 | Doomed Ship | hard | base | not judged | 4/12 | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-106 | Spectre | easy | base | not judged | 4/9 | 18 | 0 | 7 | 2 | 0 | 0 | 0 | 0 | 0 | 19.9 |
| stinkyscapeplus-106 | Spectre | hard | base | not judged | 13/22 | 23 | 0 | 12 | 5 | 0 | 0 | 0 | 0 | 0 | 23.1 |
| stinkyscapeplus-111 | Mace | easy | base | not judged | 10/18 | 21 | 0 | 18 | 8 | 0 | 0 | 0 | 0 | 0 | 4.4 |
| stinkyscapeplus-111 | Mace | hard | base | not judged | 8/19 | 15 | 0 | 13 | 4 | 0 | 0 | 0 | 0 | 0 | 4.1 |
| stinkyscapeplus-113 | Scepter | easy | base | not judged | 14/23 | 26 | 0 | 21 | 10 | 0 | 0 | 0 | 0 | 0 | 15.5 |
| stinkyscapeplus-113 | Scepter | hard | base | not judged | 12/28 | 29 | 0 | 29 | 8 | 0 | 0 | 0 | 0 | 0 | 17.5 |
| stinkyscapeplus-119 | Eclipse | easy | base | not judged | 4/10 | 4 | 0 | 2 | 1 | 0 | 0 | 0 | 0 | 0 | 19.1 |
| stinkyscapeplus-119 | Eclipse | hard | base | not judged | 10/21 | 18 | 0 | 17 | 3 | 0 | 0 | 0 | 0 | 0 | 16.5 |
| stinkyscapeplus-126 | Vela | easy | base | not judged | 10/14 | 15 | 0 | 15 | 8 | 12 | 6 | 0 | 0 | 0 | 6.1 |
| stinkyscapeplus-126 | Vela | hard | base | not judged | 14/33 | 39 | 0 | 38 | 6 | 8 | 3 | 0 | 0 | 0 | 5.8 |
| stinkyscapeplus-130 | Exponential Reconstructor | easy | base | not judged | 4/6 | 7 | 0 | 7 | 1 | 0 | 0 | 0 | 0 | 0 | 2.5 |
| stinkyscapeplus-130 | Exponential Reconstructor | hard | base | not judged | 5/12 | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-131 | Tetrative Reconstructor | easy | base | not judged | 3/4 | 8 | 0 | 8 | 1 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| stinkyscapeplus-131 | Tetrative Reconstructor | hard | base | not judged | 9/16 | 20 | 0 | 20 | 1 | 0 | 0 | 0 | 0 | 0 | 0.9 |
| stinkyscapeplus-133 | Great Paperclip Theory III | easy | base | not judged | 1/3 | 5 | 0 | 5 | 1 | 0 | 0 | 0 | 0 | 0 | -1.2 |
| stinkyscapeplus-133 | Great Paperclip Theory III | hard | base | not judged | 7/16 | 22 | 0 | 22 | 2 | 0 | 0 | 0 | 0 | 0 | -1.5 |
| stinkyscapeplus-136 | Crawler Assembly Line | easy | base | not judged | 8/14 | 12 | 0 | 11 | 6 | 15 | 5 | 0 | 0 | 0 | 1.7 |
| stinkyscapeplus-136 | Crawler Assembly Line | hard | base | not judged | 4/13 | 8 | 0 | 8 | 1 | 3 | 1 | 0 | 0 | 0 | 2.0 |
| stinkyscapeplus-138 | Delta Definition | easy | base | not judged | 4/5 | 18 | 0 | 18 | 2 | 0 | 0 | 0 | 0 | 0 | 4.1 |
| stinkyscapeplus-138 | Delta Definition | hard | base | not judged | 2/6 | 8 | 0 | 8 | 1 | 0 | 0 | 0 | 0 | 0 | 4.1 |
| stinkyscapeplus-140 | Automa Reintegration Plan | easy | base | not judged | 7/11 | 29 | 0 | 29 | 4 | 1 | 0 | 0 | 0 | 0 | -0.7 |
| stinkyscapeplus-140 | Automa Reintegration Plan | hard | base | not judged | 4/9 | 12 | 0 | 12 | 3 | 0 | 0 | 0 | 0 | 0 | -1.3 |
| stinkyscapeplus-143 | Fire Beam mk3 | easy | base | not judged | 13/21 | 27 | 0 | 27 | 8 | 18 | 8 | 0 | 0 | 0 | 0.2 |
| stinkyscapeplus-143 | Fire Beam mk3 | hard | base | not judged | 9/21 | 30 | 0 | 24 | 0 | 1 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-144 | Fire Beam mk4 | easy | base | not judged | 12/24 | 26 | 0 | 22 | 9 | 23 | 9 | 0 | 0 | 0 | 1.2 |
| stinkyscapeplus-144 | Fire Beam mk4 | hard | base | not judged | 10/24 | 18 | 0 | 12 | 3 | 7 | 3 | 0 | 0 | 0 | 1.1 |
| stinkyscapeplus-146 | Scourge Mortar mk3 | easy | base | not judged | 9/14 | 21 | 0 | 19 | 8 | 21 | 7 | 0 | 0 | 0 | 0.5 |
| stinkyscapeplus-146 | Scourge Mortar mk3 | hard | base | not judged | 8/21 | 28 | 0 | 23 | 3 | 4 | 2 | 0 | 0 | 0 | 0.4 |
| stinkyscapeplus-148 | Scourge Mortar mk5 | easy | base | not judged | 6/11 | 8 | 0 | 7 | 3 | 9 | 3 | 0 | 0 | 0 | 1.8 |
| stinkyscapeplus-148 | Scourge Mortar mk5 | hard | base | not judged | 10/25 | 24 | 0 | 15 | 1 | 3 | 1 | 0 | 0 | 0 | 1.8 |
| stinkyscapeplus-150 | Scorching Rounds | easy | base | not judged | 4/9 | 5 | 0 | 5 | 4 | 0 | 0 | 0 | 0 | 0 | 5.2 |
| stinkyscapeplus-150 | Scorching Rounds | hard | base | not judged | 11/23 | 16 | 0 | 11 | 7 | 0 | 0 | 0 | 0 | 0 | 6.1 |
| stinkyscapeplus-151 | Volcanic Rounds | easy | base | not judged | 9/16 | 23 | 0 | 17 | 6 | 0 | 0 | 0 | 0 | 0 | 7.6 |
| stinkyscapeplus-151 | Volcanic Rounds | hard | base | not judged | 15/23 | 49 | 0 | 42 | 5 | 0 | 0 | 0 | 0 | 0 | 7.8 |
| stinkyscapeplus-153 | Noxious Rounds | easy | base | not judged | 9/14 | 16 | 0 | 15 | 5 | 0 | 0 | 0 | 0 | 0 | 7.2 |
| stinkyscapeplus-153 | Noxious Rounds | hard | base | not judged | 10/28 | 20 | 0 | 17 | 6 | 0 | 0 | 0 | 0 | 0 | 5.9 |
| stinkyscapeplus-155 | The Far Vagabond | easy | base | not judged | 1/2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-155 | The Far Vagabond | hard | base | not judged | 4/9 | 10 | 0 | 10 | 2 | 0 | 0 | 0 | 0 | 0 | 3.2 |
| stinkyscapeplus-156 | Horizon Breaker | easy | base | not judged | 4/7 | 6 | 0 | 6 | 2 | 0 | 0 | 0 | 0 | 0 | 9.9 |
| stinkyscapeplus-156 | Horizon Breaker | hard | base | not judged | 12/22 | 29 | 0 | 21 | 5 | 0 | 0 | 0 | 0 | 0 | 10.8 |
| stinkyscapeplus-157 | Phantom Shipyard | easy | base | not judged | 5/11 | 4 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-157 | Phantom Shipyard | hard | base | not judged | 8/22 | 23 | 0 | 13 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplus-160 | Icarus | easy | base | not judged | 8/20 | 15 | 0 | 6 | 1 | 4 | 0 | 0 | 0 | 0 | 0.3 |
| stinkyscapeplus-160 | Icarus | hard | base | not judged | 16/25 | 39 | 0 | 25 | 3 | 0 | 0 | 0 | 0 | 0 | 6.4 |
| stinkyscapeplus-165 | Shadiris | easy | base | not judged | 6/14 | 11 | 0 | 11 | 4 | 0 | 0 | 0 | 0 | 0 | 11.8 |
| stinkyscapeplus-165 | Shadiris | hard | base | not judged | 9/18 | 20 | 0 | 18 | 3 | 0 | 0 | 0 | 0 | 0 | 11.9 |
| stinkyscapeplusplus-001 | Starpiece Assembler mk3 | easy | base | not judged | 11/16 | 27 | 0 | 17 | 6 | 9 | 5 | 0 | 0 | 0 | 0.2 |
| stinkyscapeplusplus-001 | Starpiece Assembler mk3 | hard | base | not judged | 3/10 | 8 | 0 | 8 | 2 | 3 | 2 | 0 | 0 | 0 | 4.1 |
| stinkyscapeplusplus-003 | Starpiece Assembler mk5 | easy | base | not judged | 13/18 | 22 | 0 | 20 | 7 | 12 | 6 | 0 | 0 | 0 | 1.2 |
| stinkyscapeplusplus-003 | Starpiece Assembler mk5 | hard | base | not judged | 8/16 | 15 | 0 | 14 | 5 | 11 | 5 | 0 | 0 | 0 | 1.7 |
| stinkyscapeplusplus-005 | Mineral Launcher | easy | base | not judged | 8/18 | 18 | 0 | 15 | 6 | 10 | 6 | 0 | 0 | 0 | 1.2 |
| stinkyscapeplusplus-005 | Mineral Launcher | hard | base | not judged | 15/24 | 40 | 0 | 36 | 6 | 7 | 5 | 0 | 0 | 0 | 0.3 |
| stinkyscapeplusplus-008 | Catalyst Conference | easy | base | not judged | 2/3 | 5 | 0 | 5 | 1 | 0 | 0 | 0 | 0 | 0 | 14.3 |
| stinkyscapeplusplus-008 | Catalyst Conference | hard | base | not judged | 6/10 | 8 | 0 | 8 | 3 | 0 | 0 | 0 | 0 | 0 | 17.3 |
| stinkyscapeplusplus-012 | Psy Op | easy | base | not judged | 2/5 | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-012 | Psy Op | hard | base | not judged | 7/14 | 20 | 0 | 20 | 1 | 0 | 0 | 0 | 0 | 0 | 3.0 |
| stinkyscapeplusplus-013 | Precision Miner mk4 | easy | base | not judged | 10/18 | 28 | 0 | 25 | 3 | 9 | 3 | 0 | 0 | 0 | 2.5 |
| stinkyscapeplusplus-013 | Precision Miner mk4 | hard | base | not judged | 12/27 | 36 | 0 | 25 | 4 | 8 | 4 | 0 | 0 | 0 | 1.9 |
| stinkyscapeplusplus-014 | Precision Miner mk5 | easy | base | not judged | 5/13 | 11 | 0 | 8 | 3 | 10 | 3 | 0 | 0 | 0 | 2.5 |
| stinkyscapeplusplus-014 | Precision Miner mk5 | hard | base | not judged | 17/34 | 40 | 0 | 31 | 6 | 10 | 5 | 0 | 0 | 0 | 2.1 |
| stinkyscapeplusplus-015 | Strip Miner mk4 | easy | base | not judged | 8/16 | 35 | 0 | 22 | 4 | 7 | 4 | 0 | 0 | 0 | 1.5 |
| stinkyscapeplusplus-015 | Strip Miner mk4 | hard | base | not judged | 7/29 | 20 | 0 | 17 | 3 | 3 | 3 | 0 | 0 | 0 | 0.9 |
| stinkyscapeplusplus-016 | Strip Miner mk5 | easy | base | not judged | 11/15 | 28 | 0 | 27 | 7 | 21 | 7 | 0 | 0 | 0 | 1.6 |
| stinkyscapeplusplus-016 | Strip Miner mk5 | hard | base | not judged | 12/27 | 36 | 0 | 30 | 4 | 9 | 4 | 0 | 0 | 0 | 1.1 |
| stinkyscapeplusplus-017 | Ice Miner mk4 | easy | base | not judged | 11/24 | 26 | 0 | 21 | 6 | 9 | 6 | 0 | 0 | 0 | 0.9 |
| stinkyscapeplusplus-017 | Ice Miner mk4 | hard | base | not judged | 15/32 | 47 | 0 | 38 | 1 | 2 | 1 | 0 | 0 | 0 | 1.1 |
| stinkyscapeplusplus-018 | Ice Miner mk5 | easy | base | not judged | 5/12 | 5 | 0 | 2 | 1 | 1 | 1 | 0 | 0 | 0 | 2.0 |
| stinkyscapeplusplus-018 | Ice Miner mk5 | hard | base | not judged | 6/20 | 17 | 0 | 12 | 1 | 1 | 1 | 0 | 0 | 0 | 2.0 |
| stinkyscapeplusplus-023 | Probe Swarm | easy | base | not judged | 4/9 | 3 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-023 | Probe Swarm | hard | base | not judged | 5/10 | 17 | 0 | 17 | 2 | 0 | 0 | 0 | 0 | 0 | -0.8 |
| stinkyscapeplusplus-025 | Jelly Bean Crumb | easy | base | not judged | 3/7 | 11 | 0 | 7 | 1 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| stinkyscapeplusplus-025 | Jelly Bean Crumb | hard | base | not judged | 4/15 | 13 | 0 | 10 | 1 | 0 | 0 | 0 | 0 | 0 | 1.3 |
| stinkyscapeplusplus-029 | Even More Padding | easy | base | not judged | 6/11 | 6 | 0 | 6 | 5 | 0 | 0 | 0 | 0 | 0 | 17.2 |
| stinkyscapeplusplus-029 | Even More Padding | hard | base | not judged | 9/21 | 11 | 0 | 8 | 6 | 0 | 0 | 0 | 0 | 0 | 14.9 |
| stinkyscapeplusplus-030 | Evenner More Padding | easy | base | not judged | 8/16 | 7 | 0 | 6 | 4 | 0 | 0 | 0 | 0 | 0 | 21.8 |
| stinkyscapeplusplus-030 | Evenner More Padding | hard | base | not judged | 13/24 | 14 | 0 | 11 | 7 | 0 | 0 | 0 | 0 | 0 | 22.4 |
| stinkyscapeplusplus-031 | Evennist More Padding | easy | base | not judged | 13/19 | 13 | 0 | 13 | 11 | 0 | 0 | 0 | 0 | 0 | 32.9 |
| stinkyscapeplusplus-031 | Evennist More Padding | hard | base | not judged | 10/22 | 15 | 0 | 13 | 8 | 0 | 0 | 0 | 0 | 0 | 34.5 |
| stinkyscapeplusplus-036 | Starport | easy | base | not judged | 6/11 | 13 | 0 | 8 | 4 | 5 | 3 | 0 | 0 | 0 | 3.2 |
| stinkyscapeplusplus-036 | Starport | hard | base | not judged | 6/15 | 14 | 0 | 10 | 1 | 2 | 1 | 0 | 0 | 0 | 5.5 |
| stinkyscapeplusplus-037 | Splicing Matrix | easy | base | not judged | 8/12 | 10 | 0 | 8 | 1 | 0 | 0 | 0 | 0 | 0 | -6.2 |
| stinkyscapeplusplus-037 | Splicing Matrix | hard | base | not judged | 8/22 | 30 | 0 | 21 | 1 | 0 | 0 | 0 | 0 | 0 | 18.7 |
| stinkyscapeplusplus-038 | Chancemaker | easy | base | not judged | 7/14 | 17 | 0 | 13 | 6 | 0 | 0 | 0 | 0 | 0 | 3.6 |
| stinkyscapeplusplus-038 | Chancemaker | hard | base | not judged | 17/28 | 33 | 0 | 30 | 8 | 0 | 0 | 0 | 0 | 0 | 3.8 |
| stinkyscapeplusplus-039 | Coda Aeterna | easy | base | not judged | 9/19 | 17 | 0 | 13 | 6 | 0 | 0 | 0 | 0 | 0 | 23.2 |
| stinkyscapeplusplus-039 | Coda Aeterna | hard | base | not judged | 20/35 | 39 | 0 | 25 | 8 | 0 | 0 | 0 | 0 | 0 | 23.6 |
| stinkyscapeplusplus-040 | Mencion Stronghold | easy | base | not judged | 4/4 | 5 | 0 | 5 | 1 | 0 | 0 | 0 | 0 | 0 | 4.5 |
| stinkyscapeplusplus-040 | Mencion Stronghold | hard | base | not judged | 5/9 | 10 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-041 | Coercive Compute Build Out | easy | base | not judged | 0/12 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-041 | Coercive Compute Build Out | hard | base | not judged | 1/8 | 4 | 3 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-042 | 5 Year Plan | easy | base | not judged | 2/7 | 6 | 0 | 6 | 1 | 0 | 0 | 0 | 0 | 0 | -3.4 |
| stinkyscapeplusplus-042 | 5 Year Plan | hard | base | not judged | 3/11 | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| traininggrounds-012 | Fortify | easy | base | not judged | 4/9 | 8 | 0 | 8 | 4 | 0 | 0 | 0 | 0 | 0 | 7.4 |
| traininggrounds-012 | Fortify | hard | base | not judged | 3/9 | 3 | 0 | 3 | 3 | 0 | 0 | 0 | 0 | 0 | 6.1 |
| traininggrounds-017 | Flaming Felinor | easy | base | not judged | 6/12 | 8 | 0 | 8 | 5 | 0 | 0 | 0 | 0 | 0 | 17.9 |
| traininggrounds-017 | Flaming Felinor | hard | base | not judged | 10/28 | 16 | 0 | 10 | 4 | 0 | 0 | 0 | 0 | 0 | 12.8 |
| traininggrounds-025 | Trigor | easy | base | not judged | 9/15 | 18 | 0 | 8 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |
| traininggrounds-025 | Trigor | hard | base | not judged | 9/29 | 22 | 0 | 12 | 1 | 0 | 0 | 0 | 0 | 0 | 0.0 |
| traininggrounds-031 | Level Up! | easy | base | not judged | 7/10 | 12 | 0 | 12 | 4 | 0 | 0 | 0 | 0 | 0 | 1.9 |
| traininggrounds-031 | Level Up! | hard | base | not judged | 6/12 | 22 | 0 | 22 | 2 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| traininggrounds-035 | Corpse Recycler | easy | base | not judged | 3/5 | 8 | 0 | 7 | 2 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| traininggrounds-035 | Corpse Recycler | hard | base | not judged | 5/16 | 11 | 0 | 11 | 3 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| traininggrounds-036 | Training Dummy | easy | base | not judged | 15/22 | 27 | 0 | 24 | 10 | 0 | 0 | 0 | 0 | 0 | 1.5 |
| traininggrounds-036 | Training Dummy | hard | base | not judged | 10/15 | 18 | 0 | 16 | 5 | 0 | 0 | 0 | 0 | 0 | 1.7 |
| traininggrounds-037 | Seance | easy | base | not judged | 6/10 | 13 | 0 | 13 | 4 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| traininggrounds-037 | Seance | hard | base | not judged | 3/7 | 7 | 0 | 7 | 2 | 0 | 0 | 0 | 0 | 0 | 0.2 |
| traininggrounds-038 | Tutorial Master | easy | base | not judged | 5/10 | 6 | 0 | 6 | 5 | 0 | 0 | 0 | 0 | 0 | 58.3 |
| traininggrounds-038 | Tutorial Master | hard | base | not judged | 15/25 | 26 | 0 | 20 | 9 | 0 | 0 | 0 | 0 | 0 | 58.8 |
| traininggrounds-046 | Legacy: Hit Job | easy | base | not judged | 5/11 | 11 | 0 | 11 | 3 | 0 | 0 | 0 | 0 | 0 | 9.8 |
| traininggrounds-046 | Legacy: Hit Job | hard | base | not judged | 11/14 | 24 | 0 | 24 | 9 | 0 | 0 | 0 | 0 | 0 | 11.0 |
| traininggrounds-049 | Legacy: Reoccurring Dream | easy | base | not judged | 2/8 | 12 | 0 | 12 | 2 | 0 | 0 | 0 | 0 | 0 | -0.9 |
| traininggrounds-049 | Legacy: Reoccurring Dream | hard | base | not judged | 4/8 | 17 | 0 | 17 | 7 | 0 | 0 | 0 | 0 | 0 | -0.0 |
| traininggrounds-050 | Legacy: Glowy Jelly Bean | easy | base | not judged | 4/6 | 13 | 0 | 13 | 2 | 0 | 0 | 0 | 0 | 0 | 10.8 |
| traininggrounds-050 | Legacy: Glowy Jelly Bean | hard | base | not judged | 6/15 | 9 | 0 | 9 | 5 | 0 | 0 | 0 | 0 | 0 | 8.3 |
| vainglorious-014 | Teleport Beans | easy | base | cleared | 13/24 | 29 | 0 | 29 | 9 | 0 | 0 | 0 | 0 | 34 | 26.8 |
| vainglorious-014 | Teleport Beans | easy | radiant | cleared | 13/24 | 24 | 0 | 24 | 12 | 0 | 0 | 0 | 0 | 96 | 12.7 |
| vainglorious-014 | Teleport Beans | hard | base | cleared | 11/24 | 38 | 0 | 38 | 8 | 0 | 0 | 0 | 0 | 15 | 12.4 |
| vainglorious-014 | Teleport Beans | hard | radiant | cleared | 15/24 | 23 | 0 | 23 | 14 | 0 | 0 | 0 | 0 | 20 | 16.5 |
| vainglorious-041 | Flare Gun | easy | base | cleared | 12/24 | 34 | 0 | 34 | 6 | 24 | 6 | 0 | 0 | 24 | 2.0 |
| vainglorious-041 | Flare Gun | easy | radiant | error | 16/24 | 41 | 0 | 41 | 11 | 31 | 11 | 2 | 0 | 1 | 1.5 |
| vainglorious-041 | Flare Gun | hard | base | neverPlayed | 11/24 | 34 | 0 | 32 | 0 | 0 | 0 | 0 | 0 | 1 | n/a |
| vainglorious-041 | Flare Gun | hard | radiant | cleared | 13/24 | 37 | 0 | 33 | 4 | 9 | 4 | 0 | 0 | 13 | 1.5 |
| vainglorious-042 | Storm Crown | easy | base | cleared | 13/24 | 20 | 0 | 20 | 4 | 0 | 0 | 0 | 0 | 1 | 2.5 |
| vainglorious-042 | Storm Crown | easy | radiant | cleared | 13/24 | 23 | 0 | 21 | 7 | 0 | 0 | 0 | 0 | 20 | 2.2 |
| vainglorious-042 | Storm Crown | hard | base | cleared | 10/24 | 25 | 0 | 27 | 5 | 0 | 0 | 0 | 0 | 27 | 2.2 |
| vainglorious-042 | Storm Crown | hard | radiant | cleared | 11/24 | 26 | 0 | 26 | 5 | 0 | 0 | 0 | 0 | 3 | 0.6 |
| vainglorious-043 | Shiversteel | easy | base | cleared | 12/24 | 53 | 0 | 53 | 3 | 0 | 0 | 0 | 0 | 9 | 2.0 |
| vainglorious-043 | Shiversteel | easy | radiant | cleared | 12/24 | 45 | 0 | 42 | 1 | 0 | 0 | 0 | 0 | 10 | 1.5 |
| vainglorious-043 | Shiversteel | hard | base | cleared | 10/24 | 31 | 0 | 30 | 2 | 0 | 0 | 0 | 0 | 0 | 2.0 |
| vainglorious-043 | Shiversteel | hard | radiant | cleared | 7/24 | 29 | 0 | 28 | 1 | 0 | 0 | 0 | 0 | 5 | 1.0 |
| vainglorious-056 | Healing Flask | easy | base | cleared | 10/24 | 19 | 0 | 19 | 8 | 13 | 7 | 0 | 0 | 126 | 1.4 |
| vainglorious-056 | Healing Flask | easy | radiant | cleared | 14/24 | 26 | 0 | 26 | 9 | 18 | 9 | 0 | 0 | 17 | 1.0 |
| vainglorious-056 | Healing Flask | hard | base | cleared | 8/24 | 16 | 0 | 15 | 6 | 10 | 6 | 0 | 0 | 2 | 1.0 |
| vainglorious-056 | Healing Flask | hard | radiant | cleared | 11/24 | 19 | 0 | 19 | 8 | 13 | 8 | 0 | 0 | 3 | 0.9 |
| vainglorious-089 | Eternal Forge | easy | base | cleared | 12/24 | 26 | 0 | 26 | 8 | 39 | 8 | 0 | 0 | 23 | 1.0 |
| vainglorious-089 | Eternal Forge | easy | radiant | cleared | 11/24 | 24 | 0 | 21 | 10 | 46 | 10 | 0 | 0 | 28 | 0.5 |
| vainglorious-089 | Eternal Forge | hard | base | cleared | 12/24 | 29 | 0 | 27 | 8 | 25 | 8 | 0 | 0 | 3 | 0.9 |
| vainglorious-089 | Eternal Forge | hard | radiant | cleared | 8/24 | 24 | 0 | 24 | 5 | 9 | 5 | 0 | 0 | 0 | 0.5 |

### Suspects (an error or timeout in a pass-2 game that also dealt this at-risk card as filler)

- suspect: classicplus-065 Two Grapes: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: felinorsvshumans-144 Plagiarized: Doomsday Clock: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: meditative-044 CN Jade Well: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscape-019 Imprisoned Cosmality: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscape-074 Paragon-X: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscape-095 Faction: Vanguard Coalition: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscape-109 xxFreshJack: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscape-158 Stratos Swarm: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscape-175 Frost Module: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscapeplus-001 Starfruit: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscapeplus-079 A Glimpse into the Endless Sea: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscapeplus-126 Vela: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it
- suspect: stinkyscapeplus-153 Noxious Rounds: 2 error(s), 0 timeout(s) in sweep2:easy:vainglorious-041:radiant:15 (forced vainglorious-041 Flare Gun), first error p1: search panic: unknown defId "ai:hidden": register the catalog first; banned only if its own games repeat it

### First failing games (the game and error behind each error or timeout flag: for replay, read by no flag or ban)

- error: vainglorious-041 Flare Gun at easy, radiant face, pass 2: first failing game sweep2:easy:vainglorious-041:radiant:15, first error p1: search panic: unknown defId "ai:hidden": register the catalog first

### Unswept (never affordable at any tier: no evidence either way)

None.

### For crates/ai/src/shadow_ban.rs

Header line:

// Sweep of record: 2026-12-20 (UTC), `cargo jackioh sweep`, pass 1 over 6 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 6 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.

SHADOW_BAN entries:

```rust
    ("vainglorious-041", "error, neverPlayed: easy (Radiant): 2 engine or search error(s) over 32 games; hard: affordable in hand on 34 turns and playable on 32 over 24 pass-2 games, never played"),
```

SHADOW_WATCH entries:

```rust
    ("vainglorious-014", "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 8 plays over 24 games"),
    ("vainglorious-042", "at risk: easy: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 2.5; pass 2 cleared: 4 plays over 24 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 5 plays over 24 games"),
    ("vainglorious-043", "at risk: easy (Radiant): pass 2 affordable on 45 turns and playable on 42 over 24 games, played 1 time(s), mean evaluate change 1.5; hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 2 plays over 24 games; hard (Radiant): pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 affordable on 29 turns and playable on 28 over 24 games, played 1 time(s), mean evaluate change 1.0"),
```

Cleared ids:

```rust
    "vainglorious-056",
    "vainglorious-089",
```

## #41 and #43 again, on `main` with R7985001

`main` at `d780c7a07` carries R7985001 (#8469), which skips a card with no definition in the Spell Damage
reading that VG #103 Crystal Hoarder's aura calls, so `redact` no longer panics on the `ai:hidden`
placeholder. On that tree with this branch's changes applied, built `--release`:

- `jackioh sweep --replay sweep2:easy:vainglorious-041:radiant:15 --from-report` this report played the
  record's failing game with `errors: 0`. On `2d72b1a` the same game gave 2.
- Each card was swept again, one per process in two lanes: pass 1 `jackioh sweep --json <id>`, pass 2
  `jackioh sweep --pass2 <its pass-1 file> <id>` (424 at-risk cards, the same list as above), then
  `jackioh sweep --report`. #41 ran from 10:11 to 10:34 UTC and #43 from 10:20 to 10:37 UTC.

| id | tier | face | verdict | drawn/games | playable turns | plays | uses | errors | timeouts |
|---|---|---|---|---|---|---|---|---|---|
| vainglorious-041 | easy | base | cleared | 12/24 | 30 | 6 | 26 | 0 | 0 |
| vainglorious-041 | easy | radiant | cleared | 16/24 | 36 | 11 | 32 | 0 | 0 |
| vainglorious-041 | hard | base | neverPlayed | 11/24 | 32 | 0 | 0 | 0 | 0 |
| vainglorious-041 | hard | radiant | cleared | 13/24 | 33 | 4 | 9 | 0 | 0 |
| vainglorious-043 | easy | base | cleared | 12/24 | 53 | 3 | 0 | 0 | 0 |
| vainglorious-043 | easy | radiant | cleared | 12/24 | 42 | 1 | 0 | 0 | 0 |
| vainglorious-043 | hard | base | cleared | 10/24 | 30 | 2 | 0 | 0 | 0 |
| vainglorious-043 | hard | radiant | cleared | 7/24 | 28 | 1 | 0 | 0 | 0 |

The two runs' tables for `shadow_ban.rs`:

- SHADOW_BAN: `("vainglorious-041", "neverPlayed: hard: affordable in hand on 34 turns and playable on 32 over
  24 pass-2 games, never played")`. The Radiant face's rate at Hard, 4 plays in 33 turns, puts the chance
  of 32 turns with no play near 0.016, under `AI_SWEEP.never_played_odds` (R8416000).
- SHADOW_WATCH: #43, at risk at Easy on its Radiant face (pass 2: 1 play in 42 playable turns) and at Hard
  in pass 1 (its Radiant face flagged `neverPlayed`, 0 plays in 7 turns), which pass 2 cleared.

The Hard base row of #41 matches the first run's: the same 24 games, and Hard kept the base Gun back in all
of them. R7985001 did not change that. R7982005 gives the reason.
