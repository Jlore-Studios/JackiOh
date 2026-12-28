# Screen record, #9816: the turns Hard declines Airblast Drill

The first run of `cargo jackioh declined`, which commits the method `screen-9771-giga-drills.md` ran from a
scratch crate. It proposes no change to the AI, and `main` and its games have moved since that record, so the
positions and tallies are not its positions and tallies.

- **Card**: Stinkyscape+ #52 Airblast Drill, `stinkyscapeplus-052`.
- **Tree**: `bot/issue-9816` on `main` at `68eca0a`, which changes no decision of the AI.
- **Command**: `cargo jackioh declined stinkyscapeplus-052` (Hard, games 1 to 24 on each face), about 35
  seconds on 4 cores from a release build.
- **Check**: `sweep_at_risk` over the same 48 games counted the same playable turns, game by game (4 base, 7
  Radiant), with no play of the drill and no error.

**What it shows.** The drill's line was worse in every world at 8 of the 11 positions and level at 2, both won
either way. At the last, base game 20, turn 12, it was better in 13 worlds and worse in 11, while Hard's line won
the game in 8: no refusal to look into. Every position had a hand of 8 to 10, where the drill's fill finds
little room.

Below is what the command printed, its headings one level down.

## stinkyscapeplus-052 Airblast Drill: declined turns at hard, games 1 to 24, dealt from training/history/sweep-2026-12-26.md

### 052 base

24 game(s): playable at 4 turn start(s), declined at 4, played in 0 game(s).

| face | n, turn | hand | Hard's line | best card line | card better / worse |
|---|---|---:|---:|---:|---:|
| 052 base | 11, 7 | 9 | 21.1 | -20.4 | 0 / 24 |
| 052 base | 12, 8 | 9 | won | won | 0 / 0 |
| 052 base | 20, 8 | 9 | 41.9 | 23.3 | 0 / 24 |
| 052 base | 20, 12 | 9 | won in 8 of 24 | 93.9 | 13 / 11 |

`sweep2:hard:stinkyscapeplus-052:11`, turn 7

- hand: Evolutionary Loop, Firewall Rules, Airblast Drill, Recurring Felinor, Salvage Tug, H1B Printer, Back from the GY, Crawler Assembly Line, Midrange Menace
- Hard's line: play Midrange Menace | attack Felinor Converter -> hero-p2 | play Evolutionary Loop | switch Evolutionary Loop | switch Distributed Mind | {"type":"endTurn"}
- best card line: play Airblast Drill | {"type":"endTurn"}

`sweep2:hard:stinkyscapeplus-052:12`, turn 8

- hand: Corpse Plantation, Escalated Privileges, Firewall Rules, Airblast Drill, Starport, Prototype-X1, Loopback, Who Returns, Splicing Matrix, The True Sheep
- Hard's line: attack Fortress -> hero-p1
- best card line: play Airblast Drill | attack Fortress -> hero-p1

`sweep2:hard:stinkyscapeplus-052:20`, turn 8

- hand: Plagiarized: Replica Hatchery, Endless Expedition, Zubron, Jamazon Jrime, Airblast Drill, Noxious Rounds, Load Balancer, Plagiarized: Glitch Specter, Catalyst Conference
- Hard's line: attack Voidwalker -> Overclocked Core | play Catalyst Conference | {"type":"answer","choiceId":"q74","selection":[{"pick":"craft","recipe":{"cost":1,"type":"Spell","adjective":"Lazy","noun":"Struct","attack":0,"health":1,"keywords":[],"echo":0,"hats":[{"hat":"whenCast","effects":[{"verb":"damageEnemyHero","n":4}]}],"frame":"potion"}}]} | play c75 | attack Bread Token -> hero-p1 | attack Bread Token -> hero-p1 | play c72 | {"type":"answer","choiceId":"q76","selection":[{"pick":"instance","instanceId":"c15"}]}
- best card line: play Airblast Drill | {"type":"endTurn"}

`sweep2:hard:stinkyscapeplus-052:20`, turn 12

- hand: Plagiarized: Replica Hatchery, Endless Expedition, Jamazon Jrime, Airblast Drill, Plagiarized: Glitch Specter, Catalyst Conference, Legacy: Big Felinor, Plagiarized: Spark Plug, Healing Flask
- Hard's line: {"type":"activate","instanceId":"c67","ability":"launch"} | play Legacy: Big Felinor
- best card line: play Airblast Drill | {"type":"endTurn"}

### 052 radiant

24 game(s): playable at 7 turn start(s), declined at 7, played in 0 game(s).

| face | n, turn | hand | Hard's line | best card line | card better / worse |
|---|---|---:|---:|---:|---:|
| 052 radiant | 1, 13 | 9 | won | won | 0 / 0 |
| 052 radiant | 2, 8 | 10 | 45.6 | -1.3 | 0 / 24 |
| 052 radiant | 2, 10 | 10 | 122.4 | 73.8 | 0 / 24 |
| 052 radiant | 13, 7 | 8 | 58.1 | 18.1 | 0 / 24 |
| 052 radiant | 13, 11 | 9 | 25.8 | 1.9 | 0 / 24 |
| 052 radiant | 17, 7 | 9 | 54.5 | 19.8 | 0 / 24 |
| 052 radiant | 20, 10 | 10 | 107.4 | 44.2 | 0 / 24 |

`sweep2:hard:stinkyscapeplus-052:radiant:1`, turn 13

- hand: Airblast Drill, Core System, Catalyst Conference, Combo-Index, Redline Overlord, Potion Pouch, "Miss" Mrow, Jlockeed Shredder-10, Emergent Behavior
- Hard's line: attack Scornboi -> hero-p2
- best card line: play Airblast Drill | attack Scornboi -> hero-p2

`sweep2:hard:stinkyscapeplus-052:radiant:2`, turn 8

- hand: Otherworldly Endurance, Potion Pouch, Big Book, Airblast Drill, GIGA-ify, Post Human Aesthetist, Plagiarized: Compute Shard, Big D-fender, Phantom Shipyard, Fuse Box
- Hard's line: {"type":"activate","instanceId":"c68","ability":"launch"} | play Plagiarized: Compute Shard | {"type":"activate","instanceId":"c68","ability":"cannon","targets":[{"pick":"instance","instanceId":"c18"}]} | play Fuse Box | attack Spider Bot -> hero-p1 | switch Plagiarized: Compute Shard | {"type":"endTurn"}
- best card line: attack Spider Bot -> hero-p1 | play Airblast Drill

`sweep2:hard:stinkyscapeplus-052:radiant:2`, turn 10

- hand: Otherworldly Endurance, Potion Pouch, Big Book, Airblast Drill, GIGA-ify, Post Human Aesthetist, Plagiarized: Compute Shard, Phantom Shipyard, Fuse Box, Archivist
- Hard's line: {"type":"activate","instanceId":"c68","ability":"cannon","targets":[{"pick":"instance","instanceId":"c12"}]} | attack Dormant Starship -> hero-p1 | play Post Human Aesthetist [{"pick":"instance","instanceId":"c51"}] | play Archivist | attack Spider Bot -> hero-p1 | switch Post Human Aesthetist | switch Archivist | {"type":"endTurn"}
- best card line: {"type":"activate","instanceId":"c68","ability":"cannon","targets":[{"pick":"instance","instanceId":"c12"}]} | attack Dormant Starship -> hero-p1 | play Airblast Drill | play Fuse Box | {"type":"endTurn"}

`sweep2:hard:stinkyscapeplus-052:radiant:13`, turn 7

- hand: Blackfeather, Prestige, Phalanx, Airblast Drill, High Rolling Initiate, Olivian Expanse, Pound Packer, Arg Arg Defender
- Hard's line: play Pound Packer | {"type":"activate","instanceId":"c34","ability":"burn","targets":[{"pick":"instance","instanceId":"c36"}]} | play Arg Arg Defender | attack Illinois Jones -> Heavy Lifter mk2 | attack Plagiarized: Thought Accelerator -> Heavy Lifter mk2 | attack Fire Beam mk5 -> hero-p2 | {"type":"endTurn"}
- best card line: {"type":"activate","instanceId":"c34","ability":"burn","targets":[{"pick":"instance","instanceId":"c36"}]} | play Airblast Drill | {"type":"endTurn"}

`sweep2:hard:stinkyscapeplus-052:radiant:13`, turn 11

- hand: Blackfeather, Phalanx, Airblast Drill, High Rolling Initiate, Commander of the Guard, Jlockeed Shredder-14, Last Word, Reflective Plating, Volcanic Rounds
- Hard's line: play Commander of the Guard | play c73 | switch | {"type":"endTurn"}
- best card line: play Airblast Drill | {"type":"endTurn"}

`sweep2:hard:stinkyscapeplus-052:radiant:17`, turn 7

- hand: Plagiarized: Emergent Mind, Precision Miner mk5, Mend Projector, Shadiris, Airblast Drill, Ice Miner mk5, Professor Curvature, Otherworldly Magic, Cosmic Bard
- Hard's line: play Mend Projector | play Cosmic Bard | attack Power Law -> hero-p2 | switch Ultra Capacitor | {"type":"endTurn"}
- best card line: play Airblast Drill | {"type":"endTurn"}

`sweep2:hard:stinkyscapeplus-052:radiant:20`, turn 10

- hand: Plagiarized: Phantom Army, Assault Mainframe, Grand Counterspell, The Coin, Occidentless Mandate, Hive Ganger, Twin Tyrant, Patcher Nanobots, Airblast Drill, Vela
- Hard's line: play Assault Mainframe | attack Drone Corvette -> Drone Corvette | {"type":"activate","instanceId":"c29","ability":"minion"} | play Hive Ganger | attack Shooty Minion -> hero-p1 | {"type":"endTurn"}
- best card line: attack Drone Corvette -> Drone Corvette | play Airblast Drill | {"type":"endTurn"}
