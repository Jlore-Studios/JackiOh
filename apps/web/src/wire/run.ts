// `@jackioh/run` for the web client: the dungeon run's types (`crates/run`, docs/dungeon-run.md DR14)
// the Infinite Assault's (`crates/run/src/assault`, docs/infinite-assault.md IA9) and Battlegrounds'
// (`crates/run/src/battlegrounds`, docs/battlegrounds.md), as ts-rs writes
// them from the Rust into `generated/`. The run's and the Assault's rules stay the Rust crate's, which
// the browser reaches through `../wasm` (DR14 part C); this module names their shapes and nothing else.
//
// Regenerate them with `cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts` (or
// `cargo test -p jackioh-run --features ts` alone) and commit the diff. CI's V20 step fails on any difference.

export type { AssaultAction } from "./generated/AssaultAction.ts";
export type { AssaultCard } from "./generated/AssaultCard.ts";
export type { AssaultCommander } from "./generated/AssaultCommander.ts";
export type { AssaultConstants } from "./generated/AssaultConstants.ts";
export type { AssaultContent } from "./generated/AssaultContent.ts";
export type { AssaultDay } from "./generated/AssaultDay.ts";
export type { AssaultDeckSource } from "./generated/AssaultDeckSource.ts";
export type { AssaultDoctrine } from "./generated/AssaultDoctrine.ts";
export type { AssaultEscalation } from "./generated/AssaultEscalation.ts";
export type { AssaultFightSetup } from "./generated/AssaultFightSetup.ts";
export type { AssaultFile } from "./generated/AssaultFile.ts";
export type { AssaultLevel } from "./generated/AssaultLevel.ts";
export type { AssaultPhase } from "./generated/AssaultPhase.ts";
export type { AssaultRecord } from "./generated/AssaultRecord.ts";
export type { AssaultSetup } from "./generated/AssaultSetup.ts";
export type { AssaultState } from "./generated/AssaultState.ts";
export type { AssaultUpgrade } from "./generated/AssaultUpgrade.ts";
export type { AssaultUpgradeKind } from "./generated/AssaultUpgradeKind.ts";
export type { BgAction } from "./generated/BgAction.ts";
export type { BgAnswer } from "./generated/BgAnswer.ts";
export type { BgAugment } from "./generated/BgAugment.ts";
export type { BgAugmentTier } from "./generated/BgAugmentTier.ts";
export type { BgBackrow } from "./generated/BgBackrow.ts";
export type { BgCall } from "./generated/BgCall.ts";
export type { BgCardView } from "./generated/BgCardView.ts";
export type { BgConstants } from "./generated/BgConstants.ts";
export type { BgContent } from "./generated/BgContent.ts";
export type { BgDamageParts } from "./generated/BgDamageParts.ts";
export type { BgEntry } from "./generated/BgEntry.ts";
export type { BgFightView } from "./generated/BgFightView.ts";
export type { BgFindView } from "./generated/BgFindView.ts";
export type { BgFinish } from "./generated/BgFinish.ts";
export type { BgFinishCard } from "./generated/BgFinishCard.ts";
export type { BgHero } from "./generated/BgHero.ts";
export type { BgOfferView } from "./generated/BgOfferView.ts";
export type { BgPace } from "./generated/BgPace.ts";
export type { BgPhase } from "./generated/BgPhase.ts";
export type { BgOwnView } from "./generated/BgOwnView.ts";
export type { BgPuzzle } from "./generated/BgPuzzle.ts";
export type { BgPuzzleTable } from "./generated/BgPuzzleTable.ts";
export type { BgPuzzleVerdict } from "./generated/BgPuzzleVerdict.ts";
export type { BgResult } from "./generated/BgResult.ts";
export type { BgRivalView } from "./generated/BgRivalView.ts";
export type { BgShopView } from "./generated/BgShopView.ts";
export type { BgSetup } from "./generated/BgSetup.ts";
export type { BgSpell } from "./generated/BgSpell.ts";
export type { BgState } from "./generated/BgState.ts";
export type { BgStep } from "./generated/BgStep.ts";
export type { BgTribe } from "./generated/BgTribe.ts";
export type { BgUnit } from "./generated/BgUnit.ts";
export type { BgView } from "./generated/BgView.ts";
export type { CombatInput } from "./generated/CombatInput.ts";
export type { CombatReplay } from "./generated/CombatReplay.ts";
export type { PerkFiring } from "./generated/PerkFiring.ts";
export type { RunAction } from "./generated/RunAction.ts";
export type { RunArtifact } from "./generated/RunArtifact.ts";
export type { RunCard } from "./generated/RunCard.ts";
export type { RunConstants } from "./generated/RunConstants.ts";
export type { RunContent } from "./generated/RunContent.ts";
export type { RunCurseDef } from "./generated/RunCurseDef.ts";
export type { RunEffect } from "./generated/RunEffect.ts";
export type { RunEnemy } from "./generated/RunEnemy.ts";
export type { RunEnemyDef } from "./generated/RunEnemyDef.ts";
export type { RunEventDef } from "./generated/RunEventDef.ts";
export type { RunEventOption } from "./generated/RunEventOption.ts";
export type { RunFightEffect } from "./generated/RunFightEffect.ts";
export type { RunFightSetup } from "./generated/RunFightSetup.ts";
export type { RunFile } from "./generated/RunFile.ts";
export type { RunNode } from "./generated/RunNode.ts";
export type { RunNodeKind } from "./generated/RunNodeKind.ts";
export type { RunPackKind } from "./generated/RunPackKind.ts";
export type { RunPassiveDef } from "./generated/RunPassiveDef.ts";
export type { RunPassiveKind } from "./generated/RunPassiveKind.ts";
export type { RunPhase } from "./generated/RunPhase.ts";
export type { RunPoolCard } from "./generated/RunPoolCard.ts";
export type { RunPresetDeck } from "./generated/RunPresetDeck.ts";
export type { RunSetup } from "./generated/RunSetup.ts";
export type { RunShopGood } from "./generated/RunShopGood.ts";
export type { RunShopItem } from "./generated/RunShopItem.ts";
export type { RunShopPrices } from "./generated/RunShopPrices.ts";
export type { RunState } from "./generated/RunState.ts";
export type { RunStats } from "./generated/RunStats.ts";
export type { RunTier } from "./generated/RunTier.ts";
export type { RunUnlocks } from "./generated/RunUnlocks.ts";
export type { WarbandPerk } from "./generated/WarbandPerk.ts";
