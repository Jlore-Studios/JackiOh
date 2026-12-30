// #6812: a player-visible clock or count in a parenthesised title goes through `formatNumber`,
// `formatSeconds` (i18n/i18n.ts) or `minuteSecondText` (game/countWords.ts, which formats through
// `formatNumber`), so a reader whose language writes other digits sees their own. The scan
// reads `t(…)` calls: the `seconds` parameter, any parameter the English puts before " s", " min", " second"
// or " minute", and a `{count}` in brackets, must be filled by one of the two. A tab title built as `(${count}) ${base}`
// must be too. Generic `{count}` and `{n}` copy is #6698's and is not scanned.
//
// #6844 adds the shapes its patch fixed, each scoped to the file that held it (other screens still hold look-alikes
// the patch left alone, and a scan that fails on them would block every branch): a hand-built `m:ss` clock
// (`String(…).padStart`), the named `t()` parameters filled by `String()` or left bare, and a count interpolated
// raw into the JSX of the leaderboard's tier header, the inbox badge and the purchases pity cell.
//
// #6958 adds the three hand-built colon clocks that filled a `{time}` parameter or rendered with no `t()` call: the
// `H:MM:SS` of `auth/cooldown.ts` (the Assault and quest countdowns), the `m:ss` of `inbox/order.ts` and the elapsed
// time of `dungeon/elapsed.ts`. Each is scoped to its file, where any `String(…)` interpolation or `.padStart(` is raw.
//
// #7065 adds the hero strips: the portrait's health and armor badges and the Duos strips' health, pool, mana and hand.
// #7058 adds the showcase's multicast badge and the step readouts of the 1v1 and co-op replay viewers.
// #7061 adds the stats drill-down's per-turn label and a friend's in-game turn.
// #7124 adds the last small readouts: the watcher line, the win-streak flame, the daily badge, the Collection's filter count,
// a deck's changed-cards badge, the hero inspect sheet, the sandbox's lane names, the practice curve, one pity cell, the patch
// notes' section counts and the coach's step label.
// #7181 and #7189 add the rest: the daily lines, the pack and shop counts, the deck filter, the run bar, the map labels, the
// patch notes' counts, the token and tutorial lines, the friend badges and the stats panels, and every singular branch:
// a `=== 1` test that picks a `t()` English holding a Latin digit (`SINGULAR`) is raw in any source.
//
// #7804 holds the four ticking seconds readouts (the question-sequence countdown, the match clock, the series picker's
// clock and the board's turn-mechanism clock) to one writing: a `t()` English there takes `{seconds}` with no unit of
// its own after it, and the `seconds` parameter is `formatSeconds(…)` or `minuteSecondText(…)` (the m:ss helper, which
// formats its digits through `formatNumber`), so a second reads the same on every clock. It is
// scoped to those four files: the one-shot waits (a resend, a retry) elsewhere keep their `{seconds} s`.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The client's own sources: no tests, fixtures, generated wire types or the WebAssembly package. */
function sources(dir: string = SRC): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return ["test", "pkg", "wasm", "generated"].includes(name) ? [] : sources(path);
    return /\.tsx?$/u.test(name) && !/\.test\.tsx?$/u.test(name) ? [path] : [];
  });
}

/** The text with block comments and whole-line `//` comments blanked, so a comment's example is not code. */
function code(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//gu, "").replace(/^[ \t]*\/\/.*$/gmu, "");
}

const FORMATTED = /^(?:formatNumber|formatSeconds|minuteSecondText)\(/u;

/** A `t(` call whose parameters are an object literal: its English (when quoted) and its parameters. */
const T_CALL = /\bt\(\s*("(?:[^"\\]|\\.)*"|[\w.[\]]+)\s*,\s*\{([^{}]*)\}/gu;

/** A tab title with a count put before it unformatted: `(${String(count)}) ${base}`. */
const RAW_TITLE = /`\(\$\{(?!formatNumber\()[^}]*\}\) \$\{/gu;

/** The parameter entries of an object literal, split on top-level commas: [key, value]. */
function entries(params: string): Array<[string, string]> {
  const parts: string[] = [];
  let depth = 0;
  let current = "";
  for (const char of params) {
    if (char === "(") depth += 1;
    if (char === ")") depth -= 1;
    if (char === "," && depth === 0) {
      parts.push(current);
      current = "";
    } else current += char;
  }
  parts.push(current);
  return parts
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
    .map((part) => {
      const colon = part.indexOf(":");
      return colon < 0 ? [part, part] : [part.slice(0, colon).trim(), part.slice(colon + 1).trim()];
    });
}

/** Whether the English puts `{key}` where a reader reads a clock or a bracketed count. */
function guarded(key: string, english: string | null): boolean {
  if (key === "seconds") return true;
  if (english === null) return false;
  const token = `{${key}}`;
  if ((key === "count" && english.includes(`(${token})`)) || english.includes(`${token} second`) || english.includes(`${token} minute`)) return true;
  return [`${token} s`, `${token} min`].some((shape) => {
    const at = english.indexOf(shape);
    return at >= 0 && !/[a-z]/iu.test(english.charAt(at + shape.length));
  });
}

/** Every raw clock or bracketed count in `text`, as the matched snippet. */
function rawNumbers(text: string): string[] {
  const body = code(text);
  const found: string[] = [];
  for (const [call, first, params] of body.matchAll(T_CALL)) {
    const english = first?.startsWith('"') === true ? first : null;
    for (const [key, value] of entries(params ?? "")) {
      if (guarded(key, english) && !FORMATTED.test(value)) found.push(call.replace(/\s+/gu, " "));
    }
  }
  for (const [title] of body.matchAll(RAW_TITLE)) found.push(title);
  return found;
}

/** A file's `t()` English whose named parameters must be filled by a formatter (#6844). */
const FIXED_PARAMS: ReadonlyArray<{ file: string; english: string; keys: readonly string[] }> = [
  { file: "stats/LoadProgress.tsx", english: "Step {step} of {steps}: {doing}", keys: ["step", "steps"] },
  { file: "rank/rank.ts", english: "Jlorious #{position}", keys: ["position"] },
  { file: "rank/rank.ts", english: "{tier} {division} · {pips}/{total} pips", keys: ["pips", "total"] },
  { file: "routes/QueuePanel.tsx", english: "{count}/{size} cards", keys: ["count", "size"] },
  { file: "routes/replays.tsx", english: "Level {level}", keys: ["level"] },
  { file: "routes/replays.tsx", english: "{turns} turns", keys: ["turns"] },
  { file: "game/TheirHand.tsx", english: "· {count} cards", keys: ["count"] },
  { file: "routes/series.tsx", english: "Deck {number}", keys: ["number"] },
  { file: "routes/leaderboard.tsx", english: "{n} pip", keys: ["n"] },
  { file: "routes/leaderboard.tsx", english: "{n} pips", keys: ["n"] },
  { file: "routes/leaderboard.tsx", english: "{n} player is still playing placements.", keys: ["n"] },
  { file: "inbox/InboxBell.tsx", english: "Inbox, {count} waiting for you", keys: ["count"] },
  { file: "duos/LifeStrip.tsx", english: "{who}: {health} Health", keys: ["health"] },
  { file: "duos/LifeStrip.tsx", english: "Pool: {pool} of {cap}", keys: ["pool", "cap"] },
  { file: "duos/LifeStrip.tsx", english: "{health} Health", keys: ["health"] },
  { file: "duos/LifeStrip.tsx", english: "{current}/{max} mana", keys: ["current", "max"] },
  { file: "duos/LifeStrip.tsx", english: "{count} card in hand", keys: ["count"] },
  { file: "duos/LifeStrip.tsx", english: "{count} cards in hand", keys: ["count"] },
  { file: "replay/ReplayPlayer.tsx", english: "Step {step} of {steps} · Turn {turn}", keys: ["step", "steps", "turn"] },
  { file: "replay/ReplayPlayer.tsx", english: "Step {n} of {total}", keys: ["n", "total"] },
  { file: "duos/DuosReplay.tsx", english: "Step {step} of {steps} · Round {round}", keys: ["step", "steps", "round"] },
  { file: "routes/stats.tsx", english: "Turn {turn}:", keys: ["turn"] },
  { file: "together/friendGroups.ts", english: "In a game · turn {turn}", keys: ["turn"] },
  // #7060: the lesson, step and draw-turn lines of the tutorial and its lesson screens.
  { file: "tutorial/TutorialHud.tsx", english: "Lesson {number}: {title}", keys: ["number"] },
  { file: "tutorial/TutorialHud.tsx", english: "Step {n} of {total}", keys: ["n", "total"] },
  { file: "routes/practice.tsx", english: "Lesson {number}: {title}", keys: ["number"] },
  { file: "tutorial/TutorialPath.tsx", english: "Continue: Lesson {number}", keys: ["number"] },
  { file: "tutorial/TutorialPath.tsx", english: "Lesson {number}", keys: ["number"] },
  { file: "tutorial/TutorialPath.tsx", english: "Finish lesson {n} first", keys: ["n"] },
  { file: "tutorial/TutorialResult.tsx", english: "Lesson {number}: {title} is unlocked.", keys: ["number"] },
  { file: "tutorial/TutorialResult.tsx", english: "Next up: Lesson {number}: {title}.", keys: ["number"] },
  { file: "tutorial/TutorialResult.tsx", english: "Tutorial · Lesson {number}: {title}", keys: ["number"] },
  {
    file: "tutorial/TutorialResult.tsx",
    english: "A game still going at the end of turn {turn} is a draw. Online, you can also offer a draw on your turn.",
    keys: ["turn"],
  },
  { file: "tutorial/FieldGuide.tsx", english: "Waiting in lesson {number}: {title}", keys: ["number"] },
  // #7059: the Assault and dungeon level, tier and turn lines read in the reader's digits.
  { file: "assault/fight/FightScreen.tsx", english: "Level {level}", keys: ["level"] },
  { file: "assault/day/ResultScreens.tsx", english: "Level {level} beaten", keys: ["level"] },
  { file: "assault/day/ResultScreens.tsx", english: "The next enemy is waiting at level {level}.", keys: ["level"] },
  { file: "assault/day/ResultScreens.tsx", english: "You cleared this week's Infinite Assault in {turns} turns.", keys: ["turns"] },
  // #8350: the tower's floors and its height readout.
  { file: "assault/day/Tower.tsx", english: "Level {level}: {enemy}", keys: ["level"] },
  { file: "assault/day/Tower.tsx", english: "Floor {floor} of {total}", keys: ["floor", "total"] },
  { file: "dungeon/map/RunScreen.tsx", english: "Level {level}", keys: ["level"] },
  { file: "dungeon/fight/ArtifactTray.tsx", english: "Level {level}", keys: ["level"] },
  { file: "dungeon/map/MapGraph.tsx", english: "Tier {tier}", keys: ["tier"] },
  { file: "dungeon/fight/FightScreen.tsx", english: "Tier {tier}", keys: ["tier"] },
  { file: "dungeon/fight/FightScreen.tsx", english: "Elite, tier {tier}", keys: ["tier"] },
  // #7124: the watcher line (one sentence in connectionWords.ts, which the 1v1 and Duos screens call) and the small readouts.
  { file: "game/connectionWords.ts", english: "{count} friends are watching", keys: ["count"] },
  { file: "routes/match.tsx", english: "{count} friends are watching", keys: ["count"] },
  { file: "duos/DuosRoute.tsx", english: "{count} friends are watching", keys: ["count"] },
  { file: "rank/StreakFlame.tsx", english: "{count} ranked wins in a row", keys: ["count"] },
  { file: "daily/DailyBadge.tsx", english: "{count} waiting on you", keys: ["count"] },
  { file: "collection/BrowsePanel.tsx", english: "Filters · {count}", keys: ["count"] },
  { file: "game/deckbuilder/DeckPatchBadge.tsx", english: "{count} card changed in {version}", keys: ["count"] },
  { file: "game/deckbuilder/DeckPatchBadge.tsx", english: "{count} cards changed in {version}", keys: ["count"] },
  { file: "practice/SandboxPanel.tsx", english: "Unit row, lane {lane}", keys: ["lane"] },
  { file: "practice/SandboxPanel.tsx", english: "Backrow, lane {lane}", keys: ["lane"] },
  { file: "practice/DeckPreview.tsx", english: "{count} at {cost}", keys: ["count"] },
  { file: "routes/purchases.tsx", english: "{count} packs", keys: ["count"] },
  { file: "tutorial/Coach.tsx", english: "Step {n} of {total}", keys: ["n", "total"] },
  // #7181, #7189: the sweep's named parameters, singular branches included.
  { file: "daily/order.ts", english: "{hours} h left", keys: ["hours"] },
  { file: "daily/order.ts", english: "{days} d {hours} h left", keys: ["days", "hours"] },
  { file: "daily/order.ts", english: "Under {hours} h left", keys: ["hours"] },
  { file: "daily/order.ts", english: "{count} day", keys: ["count"] },
  { file: "daily/order.ts", english: "{count} days", keys: ["count"] },
  { file: "daily/order.ts", english: "{count} day per move", keys: ["count"] },
  { file: "daily/order.ts", english: "{count} days per move", keys: ["count"] },
  { file: "daily/DailyBoard.tsx", english: "Turn {n}", keys: ["n"] },
  { file: "daily/DailyBoard.tsx", english: "You {me} – {them} Opponent", keys: ["me", "them"] },
  { file: "daily/DailyRoute.tsx", english: "Turn {n}", keys: ["n"] },
  { file: "daily/DailyRoute.tsx", english: "You {me} – {them} Opponent", keys: ["me", "them"] },
  { file: "packs/PackOpening.tsx", english: "Hold to reveal {rarity} card {n}", keys: ["n"] },
  { file: "packs/PackOpening.tsx", english: "Reveal {rarity} card {n}", keys: ["n"] },
  { file: "packs/PackOpening.tsx", english: "New cards: {count}", keys: ["count"] },
  { file: "packs/PackOpening.tsx", english: "New cosmetics: {count}", keys: ["count"] },
  { file: "packs/PackOpening.tsx", english: "Next pack ({left} left)", keys: ["left"] },
  { file: "packs/HeldPacksTray.tsx", english: "Unopened packs: {total}", keys: ["total"] },
  { file: "packs/HeldPacksTray.tsx", english: "{pack}: {count} unopened", keys: ["count"] },
  { file: "packs/HeldPacksTray.tsx", english: "Open all {count}", keys: ["count"] },
  { file: "packs/PackAltar.tsx", english: "{pack}: {count} unopened", keys: ["count"] },
  { file: "packs/packs.ts", english: "Duplicate: +{card} card token bar, +{cosmetic} cosmetic token bar", keys: ["card", "cosmetic"] },
  { file: "packs/packs.ts", english: "{set}: {before} → {after} / {total}", keys: ["before", "after", "total"] },
  { file: "game/deckbuilder/FilterBar.tsx", english: "Filters · {count}", keys: ["count"] },
  { file: "dungeon/map/MapGraph.tsx", english: "{node} {col}", keys: ["col"] },
  { file: "dungeon/map/MapGraph.tsx", english: "{node} {col}: {enemy}", keys: ["col"] },
  { file: "patches/PatchLegend.tsx", english: "{n} snapshot", keys: ["n"] },
  { file: "patches/PatchLegend.tsx", english: "{n} snapshots", keys: ["n"] },
  { file: "patches/PatchNotes.tsx", english: "{n} patch", keys: ["n"] },
  { file: "patches/PatchNotes.tsx", english: "{n} patches", keys: ["n"] },
  { file: "patches/PatchNotes.tsx", english: "{n} snapshot", keys: ["n"] },
  { file: "patches/PatchNotes.tsx", english: "{n} snapshots", keys: ["n"] },
  { file: "patches/history.ts", english: "{n} card", keys: ["n"] },
  { file: "patches/history.ts", english: "{n} cards", keys: ["n"] },
  { file: "collection/LooksScreen.tsx", english: "{n} Rare token ({count} held)", keys: ["n"] },
  { file: "collection/LooksScreen.tsx", english: "{n} Epic token ({count} held)", keys: ["n"] },
  { file: "collection/LooksScreen.tsx", english: "{n} Legendary token ({count} held)", keys: ["n"] },
  { file: "tutorial/TutorialPath.tsx", english: "{label}: lesson {number}, {title}", keys: ["number"] },
  { file: "tutorial/TutorialPath.tsx", english: "{done} of {total} lessons complete", keys: ["done", "total"] },
  { file: "stats/showcase.ts", english: "{n} game", keys: ["n"] },
  { file: "stats/HallPanel.tsx", english: "{n} change", keys: ["n"] },
  { file: "stats/HallPanel.tsx", english: "{n} changes", keys: ["n"] },
  { file: "stats/RunningPanel.tsx", english: "across {n} patch", keys: ["n"] },
  { file: "stats/RunningPanel.tsx", english: "across {n} patches", keys: ["n"] },
  { file: "stats/GamesPanel.tsx", english: "Median {turns} turn", keys: ["turns"] },
  { file: "stats/GamesPanel.tsx", english: "Median {turns} turns", keys: ["turns"] },
  { file: "stats/CardStatsBlock.tsx", english: "AI competence: how well the AI can be expected to use this card, 100% for a plain Unit. Script: {level}, −{levelPoints}. AI sweep: {sweep}, −{sweepPoints}.", keys: ["levelPoints", "sweepPoints"] },
  { file: "routes/stats.tsx", english: "{count} output hidden: not enough games", keys: ["count"] },
  { file: "routes/stats.tsx", english: "{count} outputs hidden: not enough games", keys: ["count"] },
  { file: "routes/stats.tsx", english: "{count} outcome from another edition hidden", keys: ["count"] },
  { file: "routes/stats.tsx", english: "{count} outcomes from other editions hidden", keys: ["count"] },
  { file: "routes/replays.tsx", english: "{turns} turn", keys: ["turns"] },
  { file: "routes/play.tsx", english: "{count} game played in the last hour", keys: ["count"] },
  { file: "routes/play.tsx", english: "{count} games played in the last hour", keys: ["count"] },
  { file: "routes/playModes.ts", english: "Your move in {count} game", keys: ["count"] },
  { file: "routes/playModes.ts", english: "Your move in {count} games", keys: ["count"] },
  { file: "routes/account.tsx", english: "This season (ranked): {wins}–{losses}–{draws}", keys: ["wins", "losses", "draws"] },
  { file: "auth/codeInput.ts", english: "{count} try left this hour", keys: ["count"] },
  { file: "auth/codeInput.ts", english: "{count} tries left this hour", keys: ["count"] },
  { file: "assault/day/ResultScreens.tsx", english: "You cleared this week's Infinite Assault in {turns} turn.", keys: ["turns"] },
  { file: "assault/day/ResultScreens.tsx", english: "Best: level {best} · Attempts: {attempts}", keys: ["best", "attempts"] },
  { file: "shop/StorefrontTopBar.tsx", english: "{total} unopened packs", keys: ["total"] },
  { file: "shop/CosmeticPacks.tsx", english: "{pack}: {count} unopened", keys: ["count"] },
  { file: "shop/TokenPicker.tsx", english: "Card tokens held: {count}", keys: ["count"] },
  { file: "shop/TokenPicker.tsx", english: "Rare tokens held: {count}", keys: ["count"] },
  { file: "shop/TokenPicker.tsx", english: "Epic tokens held: {count}", keys: ["count"] },
  { file: "shop/TokenPicker.tsx", english: "Legendary tokens held: {count}", keys: ["count"] },
  { file: "shop/Shop.tsx", english: "{count} owned", keys: ["count"] },
  { file: "shop/PackDetail.tsx", english: "{slots} cards, at least one {floor} or better", keys: ["slots"] },
  { file: "shop/PackDetail.tsx", english: "Buy {count} × {pack} for {total} Jlore?", keys: ["count", "total"] },
  { file: "shop/PackDetail.tsx", english: "{count} × {pack} added to your unopened packs.", keys: ["count"] },
  { file: "together/FriendMenu.tsx", english: "{count} unread", keys: ["count"] },
  { file: "together/FriendsButton.tsx", english: "Friends, {count} waiting for you", keys: ["count"] },
];

/** Raw shapes (not `t()` parameters) in the one file that held each (#6844). */
const FIXED_SHAPES: ReadonlyArray<{ file: string; shape: RegExp }> = [
  // A hand-built `m:ss`: the seconds field padded with a Latin zero after a colon.
  { file: "shell/QueueBanner.tsx", shape: /\}:\$\{String\([^`]*\)\.padStart\(/gu },
  { file: "stats/LoadProgress.tsx", shape: /\}:\$\{String\([^`]*\)\.padStart\(/gu },
  // #6958: the colon clocks built from `String()` or `padStart` in the three files that hold them.
  ...["auth/cooldown.ts", "inbox/order.ts", "dungeon/elapsed.ts"].flatMap((file) => [
    { file, shape: /\.padStart\(/gu },
    { file, shape: /\$\{String\(/gu },
  ]),
  // The tier header's count in brackets, the bell's badge, and the pity cell's `progress / threshold`.
  { file: "routes/leaderboard.tsx", shape: /\(\{tier\.count\}\)/gu },
  { file: "inbox/InboxBell.tsx", shape: />\s*\{count\}\s*</gu },
  { file: "routes/purchases.tsx", shape: /`\$\{String\(pity\[/gu },
  // #7065: the portrait's badges and the strips' values, drawn as bare JSX (a `data-*={…}` attribute stays raw).
  { file: "emotes/Portrait.tsx", shape: /(?<!=)\{(?:Math\.max\(0, health\)|armor)\}/gu },
  { file: "duos/LifeStrip.tsx", shape: /(?<!=)\{(?:life\.own|team\.pool|team\.poolCap)\}/gu },
  { file: "duos/LifeStrip.tsx", shape: /t\("1 card in hand"\)/gu },
  // #7058: the multicast badge's number after its `#`.
  { file: "game/showcase/CardShowcase.tsx", shape: /\$\{String\(ordinal\)\}/gu },
  // #7060: the coach's visible `step / total` counter and the lesson HUD's short `step/total`.
  { file: "tutorial/Coach.tsx", shape: /\$\{String\(display\.step/gu },
  { file: "tutorial/TutorialHud.tsx", shape: /\{stepNumber\}\/\{stepCount\}/gu },
  // #7124: bare-JSX readouts (a `data-*={…}` attribute, a test id, a style and an input's value stay raw).
  { file: "rank/StreakFlame.tsx", shape: />\s*\{count\}\s*</gu },
  { file: "daily/DailyBadge.tsx", shape: />\s*\{count\}\s*</gu },
  { file: "patches/PatchNotes.tsx", shape: /\(\{count\}\)/gu },
  { file: "emotes/HeroInspect.tsx", shape: /<dd>\s*\{(?!formatNumber\()/gu },
  // The curve's bar count and cost label, a row's cost and the cost parameters (`costWords` and `columnWords` are the formatters).
  { file: "practice/DeckPreview.tsx", shape: />\s*\{(?:count|column|card\.cost)\}\s*</gu },
  { file: "practice/DeckPreview.tsx", shape: /\bcost: (?:column\b|String\(card\.cost\))/gu },
  // #7181, #7189: bare-JSX counts, the fixed-one copy that became a parameter, and the showcase sentences' ordinals.
  { file: "dungeon/map/RunScreen.tsx", shape: /\{t\("(?:Health|Coins|Tickets|Deck)"\)\}: \{(?!formatNumber\()/gu },
  { file: "packs/PackOpening.tsx", shape: /\{t\(rarity\)\} \{(?!formatNumber\()/gu },
  { file: "daily/order.ts", shape: /t\("Under 1 h left"\)/gu },
  { file: "collection/LooksScreen.tsx", shape: /t\("1 (?:Rare|Epic|Legendary) token/gu },
  { file: "game/showcase/CardShowcase.tsx", shape: /String\(play\.(?:trapReveal|castBy)\?\.ordinal/gu },
  { file: "shop/StorefrontTopBar.tsx", shape: />\s*\{total\}\s*</gu },
  { file: "shop/PackDetail.tsx", shape: /\{qty\}<\/output>/gu },
  { file: "together/FriendMenu.tsx", shape: />\s*\{unread\}\s*</gu },
  { file: "together/FriendsButton.tsx", shape: />\s*\{count\}\s*</gu },
  { file: "stats/CardStatsBlock.tsx", shape: /\$\{(?:competence\.percent|Math\.round\(rates\.playRate)|&lt; \{minSample\}/gu },
];

/** Every raw count or clock of the shapes #6844 fixed in `text`, which is the source of the file at `path`. */
function rawFixed(path: string, text: string): string[] {
  const body = code(text);
  const found: string[] = [];
  const posix = path.replace(/\\/gu, "/");
  for (const { file, english, keys } of FIXED_PARAMS) {
    if (!posix.endsWith(`/${file}`)) continue;
    for (const [call, first, params] of body.matchAll(T_CALL)) {
      if (first !== JSON.stringify(english)) continue;
      for (const [key, value] of entries(params ?? "")) {
        if (keys.includes(key) && !FORMATTED.test(value)) found.push(call.replace(/\s+/gu, " "));
      }
    }
  }
  for (const { file, shape } of FIXED_SHAPES) {
    if (!posix.endsWith(`/${file}`)) continue;
    for (const [hit] of body.matchAll(shape)) found.push(hit.replace(/\s+/gu, " "));
  }
  return found;
}

/** #7181: a `=== 1` test that picks a `t()` English holding a Latin digit: the singular reads "1" in every language. */
const SINGULAR = /===\s*1\b[\s)]*(?:\?|return)\s*t\(\s*"[^"\d]*\d/gu;

/** Every raw singular in `text`, as the matched snippet. */
function rawSingulars(text: string): string[] {
  return [...code(text).matchAll(SINGULAR)].map(([hit]) => hit.replace(/\s+/gu, " "));
}

/** The files that print a ticking whole-seconds readout (#7804). */
const TICKING_SECONDS_FILES = ["game/Prompt.tsx", "game/Clock.tsx", "routes/SeriesPicker.tsx", "game/Board.tsx"] as const;

/** A `t()` English that writes its own unit after `{seconds}`: " s", "s", " sec", " seconds" or "秒". */
const SECONDS_SUFFIX = /\bt\(\s*"(?:[^"\\]|\\.)*\{seconds\}\s*(?:s|sec|secs|seconds?|秒)(?![\p{L}\d])/gu;

/** Every hand-rolled seconds readout in `text`, the source of the file at `path`, when that file is a ticking one. */
function handRolledSeconds(path: string, text: string): string[] {
  const posix = path.replace(/\\/gu, "/");
  if (!TICKING_SECONDS_FILES.some((file) => posix.endsWith(`/${file}`))) return [];
  const body = code(text);
  const found = [...body.matchAll(SECONDS_SUFFIX)].map(([hit]) => hit.replace(/\s+/gu, " "));
  for (const [call, , params] of body.matchAll(T_CALL)) {
    for (const [key, value] of entries(params ?? "")) {
      if (key === "seconds" && !/^(?:formatSeconds\(|minuteSecondText\()/u.test(value)) found.push(call.replace(/\s+/gu, " "));
    }
  }
  return found;
}

/** Raw numbers the scan excuses, each with its reason. Empty: a new one is fixed, not listed. */
const EXCEPTIONS: ReadonlyArray<{ file: string; reason: string }> = [];

describe("#6812 player-visible clocks and bracketed counts read in the reader's digits", () => {
  it("#6812 no player-visible clock or tab-title count bypasses the formatters", () => {
    const offenders = sources()
      .filter((path) => !EXCEPTIONS.some(({ file }) => path.endsWith(file)))
      .flatMap((path) => rawNumbers(readFileSync(path, "utf8")).map((hit) => `${relative(SRC, path)}: ${hit}`));
    expect(offenders, "fill each through formatNumber, formatSeconds (i18n/i18n.ts) or minuteSecondText (game/countWords.ts)").toEqual([]);
  });

  it("#6812 the scan catches the patterns it guards and passes the formatted ones", () => {
    expect(rawNumbers('t("{seconds} s", { seconds: String(left) })')).toHaveLength(1);
    expect(rawNumbers('t("Try again in {seconds} s", { seconds: wait })')).toHaveLength(1);
    expect(rawNumbers("t(words.body, { seconds: String(GRACE) })")).toHaveLength(1);
    expect(rawNumbers('t("Usually under {n} min", { n: String(minutes) })')).toHaveLength(1);
    expect(rawNumbers('t("Your move ({count})", { count })')).toHaveLength(1);
    expect(rawNumbers("return count > 0 ? `(${String(count)}) ${base}` : base;")).toHaveLength(1);
    expect(rawNumbers('t("{seconds} s", { seconds: formatNumber(left) })')).toEqual([]);
    expect(rawNumbers('t("Your move ({count})", { count: formatNumber(count) })')).toEqual([]);
    expect(rawNumbers('t("Time left: {seconds}", { seconds: minuteSecondText(left) })')).toEqual([]);
    expect(rawNumbers("return count > 0 ? `(${formatNumber(count)}) ${base}` : base;")).toEqual([]);
    expect(rawNumbers('t("{n} cards", { n: count })')).toEqual([]);
    expect(rawNumbers("return `(${String(cost)}) Cost`;")).toEqual([]);
    expect(rawNumbers('// t("{seconds} s", { seconds: String(left) })')).toEqual([]);
  });

  it("#6844 no fixed count or clock goes back to a raw digit", () => {
    const offenders = sources().flatMap((path) => rawFixed(path, readFileSync(path, "utf8")).map((hit) => `${relative(SRC, path)}: ${hit}`));
    expect(offenders, "fill each through formatNumber (i18n/i18n.ts); a clock's seconds take minimumIntegerDigits: 2").toEqual([]);
  });

  it("#6844 the fixed-shape scan flags the raw forms and passes the formatted ones", () => {
    const clock = "shell/QueueBanner.tsx";
    expect(rawFixed(`/x/${clock}`, 'return `${String(minutes)}:${String(seconds).padStart(2, "0")}`;')).toHaveLength(1);
    expect(rawFixed(`/x/${clock}`, 'return `${formatNumber(minutes)}:${formatNumber(seconds, { minimumIntegerDigits: 2 })}`;')).toEqual([]);
    expect(rawFixed("/x/dungeon/other.ts", 'return `${String(m)}:${String(s).padStart(2, "0")}`;')).toEqual([]);
    const load = "stats/LoadProgress.tsx";
    expect(rawFixed(`/x/${load}`, 't("Step {step} of {steps}: {doing}", { step: String(a), steps: formatNumber(b), doing })')).toHaveLength(1);
    expect(rawFixed(`/x/${load}`, 't("Step {step} of {steps}: {doing}", { step: formatNumber(a), steps: formatNumber(b), doing })')).toEqual([]);
    expect(rawFixed("/x/routes/leaderboard.tsx", 't("{n} pips", { n: row.pips })')).toHaveLength(1);
    expect(rawFixed("/x/routes/leaderboard.tsx", 't("{n} pips", { n: formatNumber(row.pips) })')).toEqual([]);
    expect(rawFixed("/x/routes/leaderboard.tsx", "<h2>{name} ({tier.count})</h2>")).toHaveLength(1);
    expect(rawFixed("/x/routes/leaderboard.tsx", "<h2>{name} ({formatNumber(tier.count)})</h2>")).toEqual([]);
    expect(rawFixed("/x/inbox/InboxBell.tsx", "<span>\n  {count}\n</span>")).toHaveLength(1);
    expect(rawFixed("/x/inbox/InboxBell.tsx", "<span>\n  {formatNumber(count)}\n</span>")).toEqual([]);
    expect(rawFixed("/x/routes/purchases.tsx", "`${String(pity[key])} / ${String(thresholds[key])}`")).toHaveLength(1);
    expect(rawFixed("/x/routes/purchases.tsx", "`${formatNumber(pity[key])} / ${formatNumber(thresholds[key])}`")).toEqual([]);
    expect(rawFixed("/x/routes/replays.tsx", 't("Level {level}", { level: String(row.level) })')).toHaveLength(1);
    expect(rawFixed("/x/assault/day/Briefing.tsx", 't("Level {level}", { level: String(level.level) })')).toEqual([]);
    expect(rawFixed("/x/assault/fight/FightScreen.tsx", 't("Level {level}", { level: String(setup.level.level) })')).toHaveLength(1);
    expect(rawFixed("/x/assault/fight/FightScreen.tsx", 't("Level {level}", { level: formatNumber(setup.level.level) })')).toEqual([]);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("Level {level} beaten", { level: String(beaten) })')).toHaveLength(1);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("Level {level} beaten", { level: formatNumber(beaten) })')).toEqual([]);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("The next enemy is waiting at level {level}.", { level: String(next) })')).toHaveLength(1);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("The next enemy is waiting at level {level}.", { level: formatNumber(next) })')).toEqual([]);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("You cleared this week\'s Infinite Assault in {turns} turns.", { turns: String(turns) })')).toHaveLength(1);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("You cleared this week\'s Infinite Assault in {turns} turns.", { turns: formatNumber(turns) })')).toEqual([]);
    expect(rawFixed("/x/dungeon/map/RunScreen.tsx", 't("Level {level}", { level: String(artifact.level) })')).toHaveLength(1);
    expect(rawFixed("/x/dungeon/map/RunScreen.tsx", 't("Level {level}", { level: formatNumber(artifact.level) })')).toEqual([]);
    expect(rawFixed("/x/dungeon/fight/ArtifactTray.tsx", 't("Level {level}", { level: String(item.level) })')).toHaveLength(1);
    expect(rawFixed("/x/dungeon/fight/ArtifactTray.tsx", 't("Level {level}", { level: formatNumber(item.level) })')).toEqual([]);
    expect(rawFixed("/x/dungeon/map/MapGraph.tsx", 't("Tier {tier}", { tier: String(node.enemy.tier) })')).toHaveLength(1);
    expect(rawFixed("/x/dungeon/map/MapGraph.tsx", 't("Tier {tier}", { tier: formatNumber(node.enemy.tier) })')).toEqual([]);
    expect(rawFixed("/x/dungeon/fight/FightScreen.tsx", 't("Tier {tier}", { tier })')).toHaveLength(1);
    expect(rawFixed("/x/dungeon/fight/FightScreen.tsx", 't("Tier {tier}", { tier: formatNumber(setup.enemy.tier) })')).toEqual([]);
    expect(rawFixed("/x/dungeon/fight/FightScreen.tsx", 't("Elite, tier {tier}", { tier })')).toHaveLength(1);
    expect(rawFixed("/x/dungeon/fight/FightScreen.tsx", 't("Elite, tier {tier}", { tier: formatNumber(setup.enemy.tier) })')).toEqual([]);
  });

  it("#7065 the hero strips flag raw counts and pass the formatted ones", () => {
    expect(rawFixed("/x/emotes/Portrait.tsx", "<span>{Math.max(0, health)}</span><span>{armor}</span>")).toHaveLength(2);
    expect(rawFixed("/x/emotes/Portrait.tsx", "<span>{formatNumber(Math.max(0, health))}</span><span>{formatNumber(armor)}</span>")).toEqual([]);
    const strip = "duos/LifeStrip.tsx";
    expect(rawFixed(`/x/${strip}`, "<span>{life.own}</span><span>{team.pool}/{team.poolCap}</span>")).toHaveLength(3);
    expect(rawFixed(`/x/${strip}`, "<span>{formatNumber(life.own)}</span><span>{formatNumber(team.pool)}/{formatNumber(team.poolCap)}</span>")).toEqual([]);
    expect(rawFixed(`/x/${strip}`, 't("{current}/{max} mana", { current: side.mana.current, max: formatNumber(side.mana.max) })')).toHaveLength(1);
    expect(rawFixed(`/x/${strip}`, 't("Pool: {pool} of {cap}", { pool: formatNumber(team.pool), cap: formatNumber(team.poolCap) })')).toEqual([]);
    expect(rawFixed(`/x/${strip}`, 'hand === 1 ? t("1 card in hand") : t("{count} cards in hand", { count: hand })')).toHaveLength(2);
    expect(rawFixed(`/x/${strip}`, "<span data-value={team.pool} data-cap={team.poolCap}>")).toEqual([]);
    expect(rawFixed("/x/game/Board.tsx", "<span>{armor}</span>")).toEqual([]);
  });

  it("#7058 the showcase badge and both replay readouts flag raw digits and pass the formatted ones", () => {
    const badge = "/x/game/showcase/CardShowcase.tsx";
    expect(rawFixed(badge, "{`${MULTICAST_TEXT.ordinal}${String(ordinal)}`}")).toHaveLength(1);
    expect(rawFixed(badge, "{`${MULTICAST_TEXT.ordinal}${formatNumber(ordinal)}`}")).toEqual([]);
    const turn = 't("Step {step} of {steps} · Turn {turn}", ';
    expect(rawFixed("/x/replay/ReplayPlayer.tsx", `${turn}{ step: current + 1, steps: formatNumber(total), turn: at.step.turn })`)).toHaveLength(2);
    expect(rawFixed("/x/replay/ReplayPlayer.tsx", `${turn}{\n step: formatNumber(a),\n steps: formatNumber(b),\n turn: formatNumber(c),\n})`)).toEqual([]);
    expect(rawFixed("/x/replay/ReplayPlayer.tsx", 't("Step {n} of {total}", { n: previewStep + 1, total })')).toHaveLength(2);
    const round = 't("Step {step} of {steps} · Round {round}", ';
    expect(rawFixed("/x/duos/DuosReplay.tsx", `${round}{ step: shown.at + 1, steps: steps.length, round: view.round })`)).toHaveLength(3);
    expect(rawFixed("/x/duos/DuosReplay.tsx", `${round}{ step: formatNumber(a), steps: formatNumber(b), round: formatNumber(c) })`)).toEqual([]);
  });

  it("#7061 the stats turn label and the friend status turn flag raw digits and pass the formatted ones", () => {
    expect(rawFixed("/x/routes/stats.tsx", 't("Turn {turn}:", { turn: row.turn })')).toHaveLength(1);
    expect(rawFixed("/x/routes/stats.tsx", 't("Turn {turn}:", { turn: formatNumber(row.turn) })')).toEqual([]);
    expect(rawFixed("/x/together/friendGroups.ts", 't("In a game · turn {turn}", { turn: friend.turn })')).toHaveLength(1);
    expect(rawFixed("/x/together/friendGroups.ts", 't("In a game · turn {turn}", { turn: formatNumber(friend.turn) })')).toEqual([]);
  });

  it("#7060 the lesson, step and draw-turn readouts flag raw values and pass the formatted ones", () => {
    const hud = "/x/tutorial/TutorialHud.tsx";
    expect(rawFixed(hud, 't("Lesson {number}: {title}", { number: lesson.number, title })')).toHaveLength(1);
    expect(rawFixed(hud, 't("Lesson {number}: {title}", { number: formatNumber(lesson.number), title })')).toEqual([]);
    expect(rawFixed(hud, 't("Step {n} of {total}", { n: stepNumber, total: stepCount })')).toHaveLength(2);
    expect(rawFixed(hud, 't("Step {n} of {total}", { n: formatNumber(stepNumber), total: formatNumber(stepCount) })')).toEqual([]);
    expect(rawFixed(hud, "<span>{stepNumber}/{stepCount}</span>")).toHaveLength(1);
    expect(rawFixed(hud, "<span>{formatNumber(stepNumber)}/{formatNumber(stepCount)}</span>")).toEqual([]);
    const practice = "/x/routes/practice.tsx";
    expect(rawFixed(practice, 't("Lesson {number}: {title}", { number: String(playing.number), title })')).toHaveLength(1);
    expect(rawFixed(practice, 't("Lesson {number}: {title}", { number: formatNumber(playing.number), title })')).toEqual([]);
    const path = "/x/tutorial/TutorialPath.tsx";
    expect(rawFixed(path, 't("Continue: Lesson {number}", { number: next.number })')).toHaveLength(1);
    expect(rawFixed(path, 't("Continue: Lesson {number}", { number: formatNumber(next.number) })')).toEqual([]);
    expect(rawFixed(path, 't("Finish lesson {n} first", { n: lesson.number - 1 })')).toHaveLength(1);
    const result = "/x/tutorial/TutorialResult.tsx";
    const draw = "A game still going at the end of turn {turn} is a draw. Online, you can also offer a draw on your turn.";
    expect(rawFixed(result, `t("${draw}", { turn: TURN_CAP_PLAYER_TURNS })`)).toHaveLength(1);
    expect(rawFixed(result, `t("${draw}", { turn: formatNumber(TURN_CAP_PLAYER_TURNS) })`)).toEqual([]);
    expect(rawFixed(result, 't("Next up: Lesson {number}: {title}.", { number: next.number, title })')).toHaveLength(1);
    expect(rawFixed(result, 't("Tutorial · Lesson {number}: {title}", { number: lesson.number, title })')).toHaveLength(1);
    expect(rawFixed(result, 't("Lesson {number}: {title} is unlocked.", { number: next.number, title })')).toHaveLength(1);
    const coach = "/x/tutorial/Coach.tsx";
    expect(rawFixed(coach, "const count = `${String(display.stepNumber)} / ${String(display.stepCount)}`;")).toHaveLength(2);
    expect(rawFixed(coach, "const count = `${formatNumber(display.stepNumber)} / ${formatNumber(display.stepCount)}`;")).toEqual([]);
    // The coach's aria-label reads in the reader's digits too (#7124).
    expect(rawFixed(coach, 't("Step {n} of {total}", { n: display.stepNumber, total: display.stepCount })')).toHaveLength(2);
    expect(rawFixed(coach, 't("Step {n} of {total}", { n: formatNumber(display.stepNumber), total: formatNumber(display.stepCount) })')).toEqual([]);
  });

  it("#7124 the watcher line, flame, badges, inspect sheet, sandbox, curve, pity cell and patch counts flag raw digits and pass the formatted ones", () => {
    const watch = 't("{count} friends are watching", ';
    for (const file of ["game/connectionWords.ts", "routes/match.tsx", "duos/DuosRoute.tsx"]) {
      expect(rawFixed(`/x/${file}`, `${watch}{ count: match.watchers })`)).toHaveLength(1);
      expect(rawFixed(`/x/${file}`, `${watch}{ count: formatNumber(match.watchers) })`)).toEqual([]);
    }
    const flame = "/x/rank/StreakFlame.tsx";
    expect(rawFixed(flame, 't("{count} ranked wins in a row", { count })')).toHaveLength(1);
    expect(rawFixed(flame, 't("{count} ranked wins in a row", { count: formatNumber(count) })')).toEqual([]);
    expect(rawFixed(flame, '<span className="streak-flame__count">\n  {count}\n</span>')).toHaveLength(1);
    expect(rawFixed(flame, '<span className="streak-flame__count">\n  {formatNumber(count)}\n</span>')).toEqual([]);
    const daily = "/x/daily/DailyBadge.tsx";
    expect(rawFixed(daily, 't("{count} waiting on you", { count })')).toHaveLength(1);
    expect(rawFixed(daily, 't("{count} waiting on you", { count: formatNumber(count) })')).toEqual([]);
    expect(rawFixed(daily, "<span>\n  {count}\n</span>")).toHaveLength(1);
    expect(rawFixed(daily, "<span>\n  {formatNumber(count)}\n</span>")).toEqual([]);
    const filters = "/x/collection/BrowsePanel.tsx";
    expect(rawFixed(filters, 't("Filters · {count}", { count: active })')).toHaveLength(1);
    expect(rawFixed(filters, 't("Filters · {count}", { count: formatNumber(active) })')).toEqual([]);
    const badge = "/x/game/deckbuilder/DeckPatchBadge.tsx";
    expect(rawFixed(badge, 't("{count} cards changed in {version}", { count, version })')).toHaveLength(1);
    expect(rawFixed(badge, 't("{count} card changed in {version}", { count, version })')).toHaveLength(1);
    expect(rawFixed(badge, 't("{count} cards changed in {version}", { count: formatNumber(count), version })')).toEqual([]);
    const sheet = "/x/emotes/HeroInspect.tsx";
    expect(rawFixed(sheet, "<dd>{Math.max(0, health)}</dd><dd>{armor}</dd>")).toHaveLength(2);
    expect(rawFixed(sheet, "<dd>{formatNumber(Math.max(0, health))}</dd><dd>{formatNumber(armor)}</dd>")).toEqual([]);
    expect(rawFixed(sheet, "<div data-health={health} data-armor={armor}>")).toEqual([]);
    const lanes = "/x/practice/SandboxPanel.tsx";
    expect(rawFixed(lanes, 't("Unit row, lane {lane}", { lane: String(lane) })')).toHaveLength(1);
    expect(rawFixed(lanes, 't("Backrow, lane {lane}", { lane: String(lane) })')).toHaveLength(1);
    expect(rawFixed(lanes, 't("Unit row, lane {lane}", { lane: formatNumber(lane) })')).toEqual([]);
    expect(rawFixed(lanes, 't("Backrow, lane {lane}", { lane: formatNumber(lane) })')).toEqual([]);
    const curve = "/x/practice/DeckPreview.tsx";
    expect(rawFixed(curve, "<span>{count}</span><span>{column}</span>")).toHaveLength(2);
    expect(rawFixed(curve, "<span>{formatNumber(count)}</span><span>{columnWords(column)}</span>")).toEqual([]);
    expect(rawFixed(curve, "<span>\n  {card.cost}\n</span>")).toHaveLength(1);
    expect(rawFixed(curve, "<span>\n  {costWords(card.cost)}\n</span>")).toEqual([]);
    expect(rawFixed(curve, 't("{count} at {cost}", { count: counts.get(column), cost: columnWords(column) })')).toHaveLength(1);
    expect(rawFixed(curve, 't("{count} at {cost}", { count: formatNumber(n), cost: column })')).toHaveLength(1);
    expect(rawFixed(curve, 't("({cost}) Cost", { cost: String(card.cost) })')).toHaveLength(1);
    expect(rawFixed(curve, 't("{count} at {cost}", { count: formatNumber(n), cost: columnWords(column) })')).toEqual([]);
    expect(rawFixed(curve, 't("({cost}) Cost", { cost: costWords(card.cost) })')).toEqual([]);
    expect(rawFixed(curve, '<span data-cost={column} data-count={count} style={{ height: `${String(pct)}%` }}>')).toEqual([]);
    const pity = "/x/routes/purchases.tsx";
    expect(rawFixed(pity, 't("{count} packs", { count: thresholds[key] })')).toHaveLength(1);
    expect(rawFixed(pity, 't("{count} packs", { count: formatNumber(thresholds[key]) })')).toEqual([]);
    const notes = "/x/patches/PatchNotes.tsx";
    expect(rawFixed(notes, '<span className="patch-count">({count})</span>')).toHaveLength(1);
    expect(rawFixed(notes, '<span className="patch-count">({formatNumber(count)})</span>')).toEqual([]);
  });

  it("#6958 the colon clocks flag raw digits and pass the formatted ones", () => {
    const raw = 'return `${String(h)}:${two(m)}`; const two = (v) => String(v).padStart(2, "0");';
    const formatted = "return `${lead(h)}:${two(m)}`; const two = (v) => formatNumber(v, { minimumIntegerDigits: 2, useGrouping: false });";
    for (const file of ["auth/cooldown.ts", "inbox/order.ts", "dungeon/elapsed.ts"]) {
      expect(rawFixed(`/x/${file}`, raw)).toHaveLength(2);
      expect(rawFixed(`/x/${file}`, formatted)).toEqual([]);
      expect(rawFixed(`/x/${file}`, `// ${raw}`)).toEqual([]);
    }
    expect(rawFixed("/x/dungeon/elapsed.ts", 'return `${String(m)}:${String(s).padStart(2, "0")}`;')).toHaveLength(3);
    expect(rawFixed("/x/routes/practice.tsx", raw)).toEqual([]);
  });

  it("#7181 a singular branch writes its 1 through formatNumber", () => {
    const offenders = sources().flatMap((path) => rawSingulars(readFileSync(path, "utf8")).map((hit) => `${relative(SRC, path)}: ${hit}`));
    expect(offenders, 'write `t("{n} …", { n: formatNumber(1) })`, the plural branch\'s parameter name').toEqual([]);
    expect(rawSingulars('return days === 1 ? t("1 day") : t("{count} days", { count: formatNumber(days) });')).toHaveLength(1);
    expect(rawSingulars('if (remaining === 1) return t("1 try left this hour");')).toHaveLength(1);
    expect(rawSingulars('{entry.changesBetween === 1\n  ? t("1 change")\n  : t("{n} changes", { n })}')).toHaveLength(1);
    expect(rawSingulars('{shown.turnQuartiles[1] === 1 ? t("Median 1 turn") : x}')).toHaveLength(1);
    expect(rawSingulars('return days === 1 ? t("{count} day", { count: formatNumber(1) }) : x;')).toEqual([]);
    expect(rawSingulars('return n === 10 ? t("1 day") : x;')).toEqual([]);
    expect(rawSingulars('return n === 1 ? t("Best of 3") : x;'), "a digit after the singular test still reads raw").toHaveLength(1);
    expect(rawSingulars('// return days === 1 ? t("1 day") : x;')).toEqual([]);
  });

  it("#7181 the sweep's sites flag raw digits and pass the formatted ones", () => {
    const order = "/x/daily/order.ts";
    expect(rawFixed(order, 't("{days} d {hours} h left", { days, hours })')).toHaveLength(2);
    expect(rawFixed(order, 't("{days} d {hours} h left", { days: formatNumber(days), hours: formatNumber(hours) })')).toEqual([]);
    expect(rawFixed(order, 'if (ms < hour) return t("Under 1 h left");')).toHaveLength(1);
    expect(rawFixed(order, 't("Under {hours} h left", { hours: formatNumber(1) })')).toEqual([]);
    expect(rawFixed(order, 't("{count} days per move", { count: days })')).toHaveLength(1);
    for (const file of ["daily/DailyBoard.tsx", "daily/DailyRoute.tsx"]) {
      expect(rawFixed(`/x/${file}`, 't("Turn {n}", { n: game.turn })')).toHaveLength(1);
      expect(rawFixed(`/x/${file}`, 't("You {me} – {them} Opponent", { me: game.life.me, them: game.life.them })')).toHaveLength(2);
      expect(rawFixed(`/x/${file}`, 't("Turn {n}", { n: formatNumber(game.turn) })')).toEqual([]);
    }
    const opening = "/x/packs/PackOpening.tsx";
    expect(rawFixed(opening, 't("Reveal {rarity} card {n}", { rarity: t(slot.rarity), n: index + 1 })')).toHaveLength(1);
    expect(rawFixed(opening, 't("Reveal {rarity} card {n}", { rarity: t(slot.rarity), n: formatNumber(index + 1) })')).toEqual([]);
    expect(rawFixed(opening, "<span>{t(rarity)} {tally.rarities[rarity]}</span>")).toHaveLength(1);
    expect(rawFixed(opening, "<span>{t(rarity)} {formatNumber(tally.rarities[rarity])}</span>")).toEqual([]);
    expect(rawFixed(opening, 't("Next pack ({left} left)", { left })')).toHaveLength(1);
    const packs = "/x/packs/packs.ts";
    expect(rawFixed(packs, 't("{set}: {before} → {after} / {total}", { set, before: a, after: b, total: c })')).toHaveLength(3);
    expect(rawFixed(packs, 't("{set}: {before} → {after} / {total}", { set, before: formatNumber(a), after: formatNumber(b), total: formatNumber(c) })')).toEqual([]);
    expect(rawFixed("/x/packs/HeldPacksTray.tsx", 't("Unopened packs: {total}", { total })')).toHaveLength(1);
    expect(rawFixed("/x/dungeon/map/RunScreen.tsx", '<span>{t("Health")}: {max}</span><span>{t("Deck")}: {run.deck.length}</span>')).toHaveLength(2);
    expect(rawFixed("/x/dungeon/map/RunScreen.tsx", '<span>{t("Health")}: {formatNumber(max)}</span>')).toEqual([]);
    expect(rawFixed("/x/dungeon/map/MapGraph.tsx", 't("{node} {col}", { node: name, col: String(col + 1) })')).toHaveLength(1);
    expect(rawFixed("/x/collection/LooksScreen.tsx", 't("1 Rare token ({count} held)", { count: count(way) })')).toHaveLength(1);
    expect(rawFixed("/x/collection/LooksScreen.tsx", 't("{n} Rare token ({count} held)", { n: formatNumber(1), count: count(way) })')).toEqual([]);
    const showcase = "/x/game/showcase/CardShowcase.tsx";
    expect(rawFixed(showcase, "const ordinal = String(play.trapReveal?.ordinal ?? 1);")).toHaveLength(1);
    expect(rawFixed(showcase, "multicastSaid(byName, name, String(play.castBy?.ordinal ?? 1))")).toHaveLength(1);
    expect(rawFixed(showcase, "const ordinal = formatNumber(play.trapReveal?.ordinal ?? 1);")).toEqual([]);
    expect(rawFixed("/x/stats/showcase.ts", 't("{n} game", { n: stats.games })')).toHaveLength(1);
    expect(rawFixed("/x/routes/account.tsx", 't("This season (ranked): {wins}–{losses}–{draws}", { wins: a, losses: b, draws: c })')).toHaveLength(3);
    expect(rawFixed("/x/assault/day/ResultScreens.tsx", 't("Best: level {best} · Attempts: {attempts}", { best: String(a), attempts: String(b) })')).toHaveLength(2);
    const stats = "/x/stats/CardStatsBlock.tsx";
    expect(rawFixed(stats, "{`${competence.percent}%`}<span> (&lt; {minSample})</span>{`${Math.round(rates.playRate * 100)}%`}")).toHaveLength(3);
    expect(rawFixed(stats, "{`${formatNumber(competence.percent)}%`}<span> (&lt; {formatNumber(minSample)})</span>")).toEqual([]);
    expect(rawFixed("/x/shop/StorefrontTopBar.tsx", 'aria-label={t("{total} unopened packs", { total })}>\n  {total}\n</a>')).toHaveLength(2);
    expect(rawFixed("/x/shop/PackDetail.tsx", "<output data-testid={id}>{qty}</output>")).toHaveLength(1);
    expect(rawFixed("/x/shop/PackDetail.tsx", "<output data-testid={id}>{formatNumber(qty)}</output>")).toEqual([]);
    expect(rawFixed("/x/shop/TokenPicker.tsx", 't("Rare tokens held: {count}", { count: bars.tokens.cosmeticRare })')).toHaveLength(1);
    expect(rawFixed("/x/together/FriendMenu.tsx", 'aria-label={t("{count} unread", { count: unread })}>\n  {unread}\n</span>')).toHaveLength(2);
    expect(rawFixed("/x/together/FriendsButton.tsx", '<span aria-hidden="true">\n  {count}\n</span>')).toHaveLength(1);
    expect(rawFixed("/x/together/FriendsButton.tsx", '<span aria-hidden="true">\n  {formatNumber(count)}\n</span>')).toEqual([]);
  });

  it("#7804 no ticking seconds readout writes its own unit or fills {seconds} outside the shared formatters", () => {
    const offenders = sources().flatMap((path) => handRolledSeconds(path, readFileSync(path, "utf8")).map((hit) => `${relative(SRC, path)}: ${hit}`));
    expect(offenders, "print the seconds through formatSeconds (i18n/i18n.ts) or minuteSecondText (game/countWords.ts)").toEqual([]);
  });

  it("#7804 the ticking-seconds scan flags a hand-rolled unit and passes the shared formatter", () => {
    const prompt = "/x/game/Prompt.tsx";
    expect(handRolledSeconds(prompt, 't("Time left: {seconds} s", { seconds: formatNumber(left) })')).toHaveLength(2);
    expect(handRolledSeconds(prompt, 't("Time left: {seconds}s", { seconds: formatSeconds(left) })')).toHaveLength(1);
    expect(handRolledSeconds(prompt, 't("Time left: {seconds}", { seconds: String(left) })')).toHaveLength(1);
    expect(handRolledSeconds(prompt, 't("Time left: {seconds}", { seconds: formatSeconds(left) })')).toEqual([]);
    expect(handRolledSeconds(prompt, 't("Time left: {seconds}", { seconds: minuteSecondText(left) })')).toEqual([]);
    expect(handRolledSeconds("/x/game/Board.tsx", 't("{seconds} s", { seconds: formatNumber(n) })')).toHaveLength(2);
    expect(handRolledSeconds("/x/routes/login.tsx", 't("Try again in {seconds} s", { seconds: formatNumber(n) })')).toEqual([]);
  });

  it("#6812 the exceptions list stays empty", () => {
    expect(EXCEPTIONS).toEqual([]);
  });
});
