// How `web (unit k/K)` (.github/workflows/ci.yml's `web-unit`, #3666) deals the unit-test files over its
// shards: longest first, each to the least-loaded shard, by WEIGHTS, as e2e/scripts/shard-specs.mjs does.
// shardSequencer.ts plugs `dealShards` into Vitest, whose own `--shard=k/K` cuts files, hashed by path,
// into slices of equal count whatever each takes. The count is at its cap of 8 (.github/ci/matrix.py's
// MAX_SHARDS), so a cluster of heavy files in one slice could be cured only by dealing them by time.
//
// A file not listed counts DEFAULT_WEIGHT_S and still runs. Refresh the table when a shard drifts, not the
// count: run each shard of a clean checkout with
//   pnpm exec vitest run --project web --project edge --project admin --shard=k/8 --reporter=json
//     --outputFile=before-k.json   (and ci.yml's `--exclude`s)
// and list every file whose `endTime - startTime` is 3 s or more, in whole seconds. Only the ratios
// matter, so the machine need not be CI's.
//
// No imports and only syntax Node can strip, so the sequencer, the test and the root config load it as is.

export const DEFAULT_WEIGHT_S = 1;

/**
 * Seconds per test file of 3 s or more, by its path from the repository root: each file's median in the CI
 * runs of 2026-12-15 and 12-16 on box-ci-1, two Vitest workers on two cores (JackiOh-Official runs 49427522259
 * to 49799148829), where shard 4/6 of the table before (#3736) was the only one to pass ten minutes. A file
 * that sweeps (src/test/daily.ts) counts its short run, the one a pull request makes. The four lesson files with a
 * pool hold (backrow, basics, casting, keywords) are those medians times what #8411 saved (their reckless game played
 * once, not twice: 0.92, 0.89, 0.90 and 0.88 of the time, one file at a time on one machine). cards/lookSweep1 and 2,
 * fullArtTiers, versionLooks and versionLooks3 are #8902's timed run on another machine, each time scaled by 546/470 (the five
 * files it timed first sum to 546 s here and took 470 s there), so that they compare with the rest; versionLooks4 and 5
 * came in under 3 s and are not listed. cards/faceSweep1 and 2, CardFace, placeholders and patches/placeholders are
 * #8959's timed run on another machine, one file at a time, each time scaled by 367/164 (the five files it timed
 * before its change sum to 367 s here and took 164 s there); references and radiantDiff came in under 3 s. routes/almanac
 * and routes/cardText are #8960's timed run on another machine, one file at a time, each time scaled by 233/131 (the two
 * files sum to 233 s here before its change and took 131 s there).
 */
export const WEIGHTS: Readonly<Record<string, number>> = {
  "apps/admin/src/Dashboard.test.tsx": 5,
  "apps/web/src/assault/fight/FightScreen.test.tsx": 6,
  "apps/web/src/auth/UsernamePrompt.test.tsx": 6,
  "apps/web/src/cards/CardFace.test.tsx": 13,
  "apps/web/src/cards/CardMarks.test.tsx": 3,
  "apps/web/src/cards/art/art.test.ts": 47,
  "apps/web/src/cards/art/artRichness.test.ts": 4,
  "apps/web/src/cards/art/classicAltScenes.test.tsx": 14,
  "apps/web/src/cards/art/classicPlusAltScenes.test.tsx": 13,
  "apps/web/src/cards/art/classicPlusScenes.test.ts": 3,
  "apps/web/src/cards/art/classicScenes.test.ts": 3,
  "apps/web/src/cards/art/coreAltScenes.test.tsx": 16,
  "apps/web/src/cards/art/coreScenes.test.ts": 6,
  "apps/web/src/cards/art/dioramas/dioramas.test.ts": 4,
  "apps/web/src/cards/art/meditativeAltScenes.test.tsx": 16,
  "apps/web/src/cards/art/meditativeScenes.test.ts": 3,
  "apps/web/src/cards/art/motifs.test.ts": 6,
  "apps/web/src/cards/art/pictures.test.ts": 6,
  "apps/web/src/cards/art/scene.test.ts": 9,
  "apps/web/src/cards/art/setAltScenes.test.tsx": 10,
  "apps/web/src/cards/art/stinkyscape91AltScenes.test.tsx": 16,
  "apps/web/src/cards/art/stinkyscapeAltScenes.test.tsx": 14,
  "apps/web/src/cards/art/stinkyscapeScenes.test.ts": 14,
  "apps/web/src/cards/art/stinkyscapeplus.test.tsx": 3,
  "apps/web/src/cards/artLive.test.tsx": 3,
  "apps/web/src/cards/cardState.test.tsx": 6,
  "apps/web/src/cards/defaultLooks.test.tsx": 19,
  "apps/web/src/cards/depth.test.tsx": 4,
  "apps/web/src/cards/diorama.test.tsx": 20,
  "apps/web/src/cards/faceSweep1.test.tsx": 26,
  "apps/web/src/cards/faceSweep2.test.tsx": 29,
  "apps/web/src/cards/fullArt.test.tsx": 3,
  "apps/web/src/cards/fullArtOwnership.test.tsx": 3,
  "apps/web/src/cards/fullArtTiers.test.tsx": 10,
  "apps/web/src/cards/inspect/CardDetail.test.tsx": 54,
  "apps/web/src/cards/inspect/inspect.test.tsx": 5,
  "apps/web/src/cards/lookSweep1.test.tsx": 117,
  "apps/web/src/cards/lookSweep2.test.tsx": 126,
  "apps/web/src/cards/model.test.ts": 3,
  "apps/web/src/cards/placeholders.test.tsx": 11,
  "apps/web/src/cards/quest.test.tsx": 3,
  "apps/web/src/cards/starship.test.tsx": 5,
  "apps/web/src/cards/variantLevels.test.tsx": 4,
  "apps/web/src/cards/versionLooks.test.tsx": 3,
  "apps/web/src/cards/versionLooks3.test.tsx": 3,
  "apps/web/src/cards/versionLooks6.test.tsx": 14,
  "apps/web/src/collection/ItemPreview.test.tsx": 4,
  "apps/web/src/collection/LooksScreen.test.tsx": 4,
  "apps/web/src/collection/TokenOffer.test.tsx": 10,
  "apps/web/src/collection/collection.test.tsx": 37,
  "apps/web/src/daily/DailyBoard.test.tsx": 6,
  "apps/web/src/dungeon/fight/FightScreen.test.tsx": 7,
  "apps/web/src/dungeon/map/RunScreen.test.tsx": 4,
  "apps/web/src/dungeon/start/StartScreen.test.tsx": 12,
  "apps/web/src/duos/DuosBoard.test.tsx": 26,
  "apps/web/src/duos/DuosReplay.test.tsx": 6,
  "apps/web/src/duos/DuosRoute.test.tsx": 7,
  "apps/web/src/emotes/PortraitPicker.test.tsx": 3,
  "apps/web/src/game/ActivateControl.test.tsx": 9,
  "apps/web/src/game/Board.test.tsx": 14,
  "apps/web/src/game/Card.test.tsx": 14,
  "apps/web/src/game/ConfirmConcede.test.tsx": 3,
  "apps/web/src/game/Game.test.tsx": 11,
  "apps/web/src/game/Log.test.tsx": 5,
  "apps/web/src/game/Marketplace.test.tsx": 4,
  "apps/web/src/game/PileBrowser.test.tsx": 5,
  "apps/web/src/game/PromptBoardZone.test.tsx": 3,
  "apps/web/src/game/PromptLane.test.tsx": 3,
  "apps/web/src/game/SandSurface.test.tsx": 3,
  "apps/web/src/game/TakeoverStill.test.tsx": 5,
  "apps/web/src/game/TerminusBoard.test.tsx": 22,
  "apps/web/src/game/WipeBoard.test.tsx": 4,
  "apps/web/src/game/animations.window.test.ts": 48,
  "apps/web/src/game/attackOutcome.test.tsx": 3,
  "apps/web/src/game/cosmetics.test.tsx": 5,
  "apps/web/src/game/craft/CraftEditor.test.tsx": 4,
  "apps/web/src/game/deckbuilder/DeckPatchBadge.test.tsx": 5,
  "apps/web/src/game/deckbuilder/DeckWorkshop.test.tsx": 67,
  "apps/web/src/game/deckbuilder/PoolGrid.render.test.tsx": 3,
  "apps/web/src/game/deckbuilder/PoolGrid.virtual.test.tsx": 6,
  "apps/web/src/game/deckbuilder/browse.test.tsx": 17,
  "apps/web/src/game/deckbuilder/filters.test.ts": 3,
  "apps/web/src/game/embiggen-real.test.tsx": 38,
  "apps/web/src/game/emotes.test.tsx": 18,
  "apps/web/src/game/overflow.test.tsx": 5,
  "apps/web/src/game/rail-top.test.tsx": 3,
  "apps/web/src/i18n/i18n.test.ts": 7,
  "apps/web/src/lobby/LobbyScreen.test.tsx": 8,
  "apps/web/src/net/ci-scope.test.ts": 36,
  "apps/web/src/net/comments-diff.test.ts": 4,
  "apps/web/src/net/deploy-rollback.test.ts": 4,
  "apps/web/src/net/e2e-smoke-selection.test.ts": 5,
  "apps/web/src/net/first-load.test.ts": 3,
  "apps/web/src/net/gate-session-changes.test.tsx": 5,
  "apps/web/src/net/patches-ship.test.ts": 6,
  "apps/web/src/net/server-image.test.ts": 5,
  "apps/web/src/packs/PackOpening.test.tsx": 23,
  "apps/web/src/patches/CardHistory.test.tsx": 3,
  "apps/web/src/patches/PatchNotes.test.tsx": 19,
  "apps/web/src/patches/placeholders.test.tsx": 19,
  "apps/web/src/patches/releaseArt.test.ts": 5,
  "apps/web/src/practice/claim.test.ts": 10,
  "apps/web/src/practice/driver-run.test.ts": 11,
  "apps/web/src/practice/driver.test.ts": 159,
  "apps/web/src/practice/replays.test.ts": 19,
  "apps/web/src/practice/todaysDeal.test.ts": 8,
  "apps/web/src/replay/ReplayPlayer.test.tsx": 13,
  "apps/web/src/replay/ShareGif.test.tsx": 6,
  "apps/web/src/replay/opening.test.tsx": 3,
  "apps/web/src/routes/account.test.tsx": 3,
  "apps/web/src/routes/almanac-sets.test.tsx": 12,
  "apps/web/src/routes/almanac.test.tsx": 28,
  "apps/web/src/routes/almanac.virtual.test.tsx": 7,
  "apps/web/src/routes/cardText.test.tsx": 6,
  "apps/web/src/routes/collection.test.tsx": 9,
  "apps/web/src/routes/command-menu.test.tsx": 26,
  "apps/web/src/routes/decks.test.tsx": 18,
  "apps/web/src/routes/dev/fx.test.tsx": 15,
  "apps/web/src/routes/dev/hotseat.test.tsx": 3,
  "apps/web/src/routes/engine-gate.test.tsx": 5,
  "apps/web/src/routes/gate.test.tsx": 7,
  "apps/web/src/routes/invite-feedback.test.tsx": 6,
  "apps/web/src/routes/landing-news.test.tsx": 3,
  "apps/web/src/routes/landing.test.tsx": 14,
  "apps/web/src/routes/landingFan.test.ts": 8,
  "apps/web/src/routes/login-flows.test.tsx": 5,
  "apps/web/src/routes/match.test.tsx": 12,
  "apps/web/src/routes/navigation-reads.test.tsx": 3,
  "apps/web/src/routes/play.test.tsx": 17,
  "apps/web/src/routes/practice-tutorial.test.tsx": 5,
  "apps/web/src/routes/practice.test.tsx": 36,
  "apps/web/src/routes/replays.test.tsx": 8,
  "apps/web/src/routes/shell-gate.test.tsx": 4,
  "apps/web/src/routes/shop.test.tsx": 9,
  "apps/web/src/routes/sign-in-landing.test.tsx": 3,
  "apps/web/src/routes/stats.test.tsx": 54,
  "apps/web/src/settings/wiring.test.tsx": 3,
  "apps/web/src/shell/MenuShell.test.tsx": 3,
  "apps/web/src/shop/Shop.test.tsx": 6,
  "apps/web/src/static-pages.test.ts": 5,
  "apps/web/src/stats/versions.test.tsx": 4,
  "apps/web/src/test/ux/attack-pickup.test.tsx": 5,
  "apps/web/src/test/ux/board-ux.test.tsx": 5,
  "apps/web/src/test/ux/drag-continue.test.tsx": 4,
  "apps/web/src/test/ux/drag-layer.test.tsx": 12,
  "apps/web/src/test/ux/settings.test.tsx": 4,
  "apps/web/src/together/FriendsButton.test.tsx": 33,
  "apps/web/src/together/TogetherRoute.test.tsx": 6,
  "apps/web/src/together/WatchRoute.test.tsx": 4,
  "apps/web/src/tutorial/discovery-play.test.ts": 18,
  "apps/web/src/tutorial/lessons.test.ts": 47,
  "apps/web/src/tutorial/scripts/backrow.test.ts": 118,
  "apps/web/src/tutorial/scripts/basics.test.ts": 22,
  "apps/web/src/tutorial/scripts/casting.test.ts": 24,
  "apps/web/src/tutorial/scripts/finale.test.ts": 98,
  "apps/web/src/tutorial/scripts/keywords.test.ts": 43,
  "apps/web/src/wording.test.ts": 4,
  "apps/web/src/writing.test.ts": 7,
};

/**
 * `paths` are repository-root-relative and `/`-separated; ties go to the lowest index. The paths are put
 * in a fixed order first, so every shard's job deals the same set the same way whatever order it arrives in.
 */
export function dealShards(
  paths: readonly string[],
  count: number,
  weights: Readonly<Record<string, number>> = WEIGHTS,
): string[][] {
  const weightOf = (path: string): number => weights[path] ?? DEFAULT_WEIGHT_S;
  const shards: string[][] = Array.from({ length: count }, () => []);
  const loads: number[] = Array.from({ length: count }, () => 0);
  const ordered = [...paths].sort((a, b) => weightOf(b) - weightOf(a) || (a < b ? -1 : a > b ? 1 : 0));
  for (const path of ordered) {
    let lightest = 0;
    for (let i = 1; i < count; i++) {
      if ((loads[i] ?? 0) < (loads[lightest] ?? 0)) lightest = i;
    }
    shards[lightest]?.push(path);
    loads[lightest] = (loads[lightest] ?? 0) + weightOf(path);
  }
  return shards;
}
