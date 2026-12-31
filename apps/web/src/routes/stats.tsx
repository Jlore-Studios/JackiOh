// `/stats`: public card and player statistics, signed out and in (SPEC §9.11, R654), on four tabs drawn as
// navigation, each its name alone (R4279001, R4335000, R4678000, R7324002, R8229000): Cards (the filters, not columns, cover cost, rarity
// and keyword, R2446000), Sets (R1966000), Players (public aggregates, fun stats from #125) and
// Experimental (R4678000: figures that span patches; its Running view, R4678001, is each card's live play version
// over every patch since it last changed, under the Cards tab's filters, sort, view and ranges, with no patch bar
// or Face, a line naming what it shows in their place, and a drill-down on All and the newest patch; R4680000:
// its Segmented's Versions view is every play version of those cards as its own row, Past versions only one button, and
// R4680001 a version's row opens its own drill-down, `?card=<id>&version=<first>`, drawn from its own catalog;
// R5040000: Running is now Historical, the second view, and the first, Major patch running, is the same over the
// newest major's line alone, which the server cuts, `GET /api/stats/versions?scope=major`). No
// provisional banner and no reading notes (R2325000): the page never names a data source or the gate (R661).
// Below the per-row floor a row reads "not enough games". The Adjusted win rate leads (R2777000), so the table
// shows no When drawn, Drawn vs not drawn, Radiant or Normal (R3184000); with the ranges shown, a tier says how
// much of the card's range is in it (R3184001). The patch bar (R1973002): a patch is the window the cards share
// (R1973001), so a micro is never a step of its own; each offered patch is a tab, and the newest, short of games,
// says its data is still being collected (R3324000). The header names the current patch (R3324001) and how long ago
// the figures loaded (R5481000, R7324003), and the patch they were collected on while it is another (R3447000).
// R7324000: a dev account also gets the Experimental tab, Decisiveness, Win rate and an Advanced disclosure for the
// rest (R1994000's games panel among them). R7324001: every card shows its AI competence,
// R8228000: and so does every Experimental row. The
// Cards tab's Advanced Tokens group (R8229000) hides, adds or lists alone the cards made during a game; R8230000: so does
// Experimental's on Major patch running, Historical and Versions, its tokens' rows the server's marked ones. The page's one-of choices are
// Segmented groups (R3324003) and its on/off controls switches (R7324002). The card drill-down shows the faces (a full-art card's still Epic while
// the Full-art cards setting is on, R3011000), patch history, turn curve and co-played synergy. R3838000: its
// "Show card text" button, the Almanac's, prints every face's words, no full art (cardText.tsx). R3887000: the
// Cards tab's "Plain text" button prints each card it lists, and the drill-down's text and its
// Reference cards, as readable text, no face (PlainText.tsx). R4673000, R4673001: their Face control (All, Normal
// or Radiant, kept in the address) reads every figure they and the Sets tab show on one face, against that face's
// own field and band, and the drill-down on the page's face and patch, with each face's rate and the Radiant gap.
// R4676000, R4676001: the drill-down's Extended statistics toggle swaps its details for one panel, kept in the address as
// `extended`: a Segmented of the sections the card has, Choices (each choice's share, tier and Adjusted) and Radiant
// vs normal (each face's figures and the gap). R4679000, R4679001: and between them Outputs, each card the card made
// or offered with its share, tier and Adjusted against its siblings and a pick's offers and pick rate, a row opening
// that card's drill-down; while the panel is open, "Tokens this card makes" gives way as the details do. R5692000: and
// after Outputs, Outcomes, what the card rolled (Rolled effects, Coin flips, Dice, Crits, Chances), each outcome against its siblings.

import { memo, useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactElement, type ReactNode } from "react";
import { KEYWORD_KINDS, SHIPPED_SETS, fillParams, type CardDef, type CardDefs, type KeywordKind } from "@jackioh/shared";
import Username from "../auth/Username.tsx";
import { CardDefsProvider } from "../cards/index.ts";
import { readerName, readerNameOf, readerTerms } from "../cards/chinese.ts";
import { CardFace } from "../cards/CardFace.tsx";
import { FullArtShown, OwnCopy, fullArtSource } from "../cards/fullArt.ts";
import { RefsInteractive } from "../cards/refContext.tsx";
import { useCardSettings } from "../cards/settings.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { currentCatalog } from "../game/currentCatalog.ts";
import { almanacCardPath, referencesOf } from "../game/deckbuilder/shelf.ts";
import { faceModelIn, useFaceModel } from "../game/faces.ts";
import { modeText } from "../game/modeText.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { outcomesHiddenWord, outputsHiddenWord, parenGamesWord, rareCoinsHiddenWord } from "../game/countWords.ts";
import { foldForSearch } from "../i18n/searchFold.ts";
import { USERNAME_MIN_LENGTH } from "../wire/serverConfig.ts";
import { Icon } from "../icons/Icon.tsx";
import {
  ApiRequestError,
  cardStatsPath,
  getCardDrillDown,
  getCardStats,
  getHallOfFame,
  getPublicPlayers,
  getStatsVersions,
  type CardDrillDownResponse,
  type CardFaces,
  type PublicOutputRow,
  type ChaosGroup,
  type PublicRolledGroup,
  type PublicRolledRow,
  type PublicVariantGroup,
  type PublicVariantRow,
  type CardStatsOptions,
  type PublicFaceFigures,
  type PublicCardStat,
  type PublicHallOfFameResponse,
  type PublicPlayVersion,
  type PublicPlayerSummary,
  type PublicStatsCardsResponse,
  type PublicStatsVersionsResponse,
} from "../net/api.ts";
import { readFailureOf, useAccount, type ReadFailure } from "../net/gate.ts";
import { navigate, paths } from "../net/navigate.ts";
import { cachedRead } from "../net/readCache.ts";
import { readSession } from "../net/session.ts";
import { PatchFace } from "../patches/PatchFace.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import {
  ADJUSTED_RANGE_DIGITS,
  CARD_STATS_MIN_SAMPLE,
  PLAYER_SEARCH_DEBOUNCE_MS,
  ROLLED_SHARE_DIGITS,
  SET_STATS_DIGITS,
  WIN_RATE_RANGE_DIGITS,
} from "../stats/config.ts";
import { competenceText, competenceTitle } from "../stats/CardStatsBlock.tsx";
import { competenceOf, competencePercent } from "../stats/competence.ts";
import { type CreatedSort } from "../stats/CreatedPanel.tsx";
import { FromBefore, isFromBefore } from "../stats/FromBefore.tsx";
import { GamesPanel } from "../stats/GamesPanel.tsx";
import { HallPanel } from "../stats/HallPanel.tsx";
import { FetchLive } from "../stats/FetchLive.tsx";
import { LastUpdated } from "../stats/LastUpdated.tsx";
import { askAgain, type LoadCarry, StatsLoadProgress } from "../stats/LoadProgress.tsx";
import { FindPatchIcon, PatchSearch, olderPatchesLine, patchGamesLabel } from "../stats/PatchSearch.tsx";
import {
  currentVersion,
  isCollecting,
  neighbours,
  offeredPatches,
  patchIndex,
  patchName,
  patchTarget,
  type PatchWindow,
} from "../stats/patches.ts";
import { PlainCard, PlainTextButton, readPlainText, usePlainText } from "../stats/PlainText.tsx";
import { RangeText, TierFitText } from "../stats/RangeText.tsx";
import { RUNNING_SORT_COLUMNS, RunningPanel, runningRows, runningSortOf, versionRows } from "../stats/RunningPanel.tsx";
import { changes, leaders, setRows, type RatedCard } from "../stats/sets.ts";
import { StatsSwitch } from "../stats/StatsSwitch.tsx";
import { TableScroll } from "../stats/TableScroll.tsx";
import { statsTestid } from "../stats/testids.ts";
import { TierChip, adjustedText, decisivenessText, tierRank } from "../stats/TierChip.tsx";
import { cardTierFit } from "../stats/tierFit.ts";
import { COST_X, TRAITS, TRAIT_LABELS, costBadge, matchesTraits, traitsOf } from "../stats/traits.ts";
import { useVersionSnapshots } from "../stats/versionDefs.ts";
import { VirtualGrid } from "../stats/VirtualGrid.tsx";
import { VersionDrillDown, type VersionRead } from "../stats/VersionDrillDown.tsx";
import type { CardTrait } from "../wire/generated/CardTrait.ts";
import type { StatsFace } from "../wire/generated/StatsFace.ts";
import { CardTextButton, CardTextFaces, cardTextTestid, useCardText, type CardText } from "./cardText.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import { Segmented, Tabs } from "../tabs/index.ts";

import "../auth/tavern.css";
import "./stats.css";

/** Unit conversion, not configuration: a rate as a percentage has two more decimal places than as a fraction. */
const PERCENT_PLACES = 2;

/**
 * #7840: what the Cards table's Tier, Adjusted and Decisiveness headers mean, one sentence each. A header's tap
 * sorts, so the sentence is the header's `title` for the pointer and the legend under the table for a finger (R654,
 * R7324001, R4552003); both read it from here, so they cannot disagree. Functions, not constants: `t` reads the locale.
 */
function tierMeaning(): string {
  return t("S needs a nerf and F a buff: S is above the band and sure of it, F below it and sure of it, and A to D are the band's quarters");
}

function adjustedMeaning(): string {
  return t("50% plus how far drawing the card moves its deck's win rate beyond the average card's, counted only as far as its games bear out");
}

function decisivenessMeaning(typical: string): string {
  return t(
    "Decisiveness: how far playing a card typically moves your chance of winning, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}.",
    { typical },
  );
}

/**
 * R10172000: what the Major patch running and Historical views pool, one sentence each. The view's
 * Segmented option shows it as its `title` for the pointer and the line under the switch prints it for
 * a finger; both read it from here, so they cannot disagree. Versions and Hall of fame have no explanation.
 */
function majorRunningExplanation(): string {
  return t(
    "Each card's current version, over the patches since the newest major or since it last changed, whichever is later. Every row starts again at each major, so it has too few games for a tier until games accrue.",
  );
}

function historicalExplanation(): string {
  return t("Each card's current version, over every patch since it last changed, across majors.");
}

/**
 * #4180: the module's catalog (`game/currentCatalog.ts`), read in a call, never at import: the page
 * sits behind `EngineGate` (`main.tsx`), so the module is in before any of these run.
 */
function catalog(): CardDefs {
  return currentCatalog().cards;
}

/** A drill-down row's game count, singular at 1. */
function gamesParen(games: number): string {
  return parenGamesWord(games);
}

/** R711000: the players pager's label, the page grouped as every other amount the client prints. */
export function playersPageLabel(page: number): string {
  return t("Page {page}", { page: formatNumber(page) });
}

const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/** R1436, R6080000: whether a players search term reaches the username floor the server refuses below,
 * read as the admin search reads a base: trimmed, NFKC, counted in grapheme clusters. */
function playerSearchLongEnough(term: string): boolean {
  return [...graphemes.segment(term.trim().normalize("NFKC"))].length >= USERNAME_MIN_LENGTH;
}

/** A card's name as the reader reads it: the catalog's Chinese for a reader of Chinese, else the server's own. */
function shownName(id: string, name: string): string {
  return readerNameOf(id, name, catalog()[id]);
}

/** Whether a card answers the search box: the server's name, the name as the reader reads it, or the id holds the text. */
function matchesSearch(card: { id: string; name: string }, search: string): boolean {
  const q = foldForSearch(search).trim();
  return (
    foldForSearch(card.name).includes(q) ||
    foldForSearch(shownName(card.id, card.name)).includes(q) ||
    foldForSearch(card.id).includes(q)
  );
}

function keywordKinds(id: string): KeywordKind[] {
  const def = catalog()[id];
  if (!def) return [];
  const kinds = new Set<KeywordKind>();
  for (const kw of def.base?.keywords ?? []) {
    kinds.add(kw.kind as KeywordKind);
  }
  for (const kw of def.radiant?.keywords ?? []) {
    kinds.add(kw.kind as KeywordKind);
  }
  return KEYWORD_KINDS.filter((kind) => kinds.has(kind));
}

function keywordName(kind: KeywordKind): string {
  return readerTerms()?.keywords[kind] ?? kind;
}

/** The tokens a card's text names (R279), the card itself left out: what the drill-down shows it makes. */
function tokensOf(def: CardDef): CardDef[] {
  return referencesOf(catalog(), def).filter((named) => named.token);
}

/** R3887000: the catalog's definition of `id`, which its plain text prints, or null for an id it holds none of. */
function catalogDefOf(id: string): CardDef | null {
  return catalog()[id] ?? null;
}

/** R3887000: a card as plain text, or null for an id the catalog holds no card of. */
function plainCardOf(id: string): ReactElement | null {
  const def = catalog()[id];
  return def === undefined ? null : <PlainCard def={def} />;
}

/**
 * #4511: one grid card's face, built once per card (the deck builder's `PoolCard`, #2266): the memo
 * holds it across the search box's keystrokes, and the hook rebuilds it on a language switch
 * (R711000). Null for an id the catalog holds no card of.
 */
const StatsGridFace = memo(function StatsGridFace({ defId }: { defId: string }): ReactElement | null {
  const def = catalog()[defId];
  if (def === undefined) return null;
  return <StatsGridFaceInner defId={defId} def={def} />;
});

function StatsGridFaceInner({ defId, def }: { defId: string; def: CardDef }): ReactElement {
  const face = useFaceModel({ defId, def, radiant: false });
  return (
    <div className="stats-grid-face">
      <CardFace face={face} layout="full" lazyArt />
    </div>
  );
}

/** R4680000: an old play version's face in the Grid, as its own catalog printed it, built once per definition; R279: an old printing's references are not interactive. */
const StatsVersionGridFace = memo(function StatsVersionGridFace({ def }: { def: CardDef }): ReactElement {
  return (
    <RefsInteractive enabled={false}>
      <StatsGridFaceInner defId={def.id} def={def} />
    </RefsInteractive>
  );
});

/** #4511: a drill-down token's face, built once per token, as the grid card's face is. */
const StatsDrillDownTokenFace = memo(function StatsDrillDownTokenFace({ def }: { def: CardDef }): ReactElement {
  const face = useFaceModel({ defId: def.id, def, radiant: false });
  return (
    <span className="stats-drilldown-token-face">
      <CardFace face={face} layout="full" lazyArt />
    </span>
  );
});

/**
 * #8886: one row of the Cards table, redrawn only when its card, its figures or what the table shows changes, never
 * for a keystroke that keeps it listed or for a card opened. It subscribes to the language itself (R711000).
 */
const CardTableRow = memo(function CardTableRow({
  card,
  columns,
  showRanges,
  tiers,
  plain,
  onOpen,
}: {
  card: CardRow;
  columns: StatsColumns;
  showRanges: boolean;
  tiers: PublicStatsCardsResponse["tiers"];
  plain: boolean;
  onOpen: (id: string, opener: HTMLElement) => void;
}): ReactElement {
  useLocale();
  const plainCard = plain ? plainCardOf(card.id) : null;
  return (
    <tr
      className="stats-tr"
      data-card-id={card.id}
      onClick={(e) => onOpen(card.id, e.currentTarget)}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpen(card.id, e.currentTarget);
        }
      }}
    >
      {columns.thumbnail && (
        <td className="stats-td stats-td--thumb">
          <span className="stats-card-thumb-badge" data-rarity={card.rarity}>
            {costBadge(card)}
          </span>
        </td>
      )}
      <td className="stats-td stats-td--name">
        {plainCard ?? <span className="stats-card-name-link">{shownName(card.id, card.name)}</span>}
        {isFromBefore(card.window) && <FromBefore />}
      </td>
      {columns.games && <td className="stats-td">{formatNumber(card.games)}</td>}
      <td className="stats-td">
        <TierChip tier={card.hasEnoughGames ? card.tier : null} testid={statsTestid.tierCell} />
        {showRanges && <TierFitText fit={cardTierFit(card, tiers)} />}
      </td>
      {/* R4084000: the bar lives in the Adjusted cell, sized by the adjusted rate on the same 0–100% scale the Win rate bar used. */}
      <td className="stats-td" data-testid={statsTestid.adjustedCell}>
        {card.hasEnoughGames && typeof card.adjustedWinRate === "number" ? (
          <div className="stats-winrate-cell">
            <span className="stats-winrate-text">{adjustedText(card.adjustedWinRate)}</span>
            <div className="stats-confidence-bar">
              <div className="stats-confidence-fill" style={{ width: `${Math.round(card.adjustedWinRate * 100)}%` }} />
            </div>
            {showRanges && (
              <RangeText low={card.adjustedLow} high={card.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
            )}
          </div>
        ) : (
          "—"
        )}
      </td>
      {columns.decisiveness && (
        <td className="stats-td" data-testid={statsTestid.decisivenessCell}>
          {card.hasEnoughGames ? (
            decisivenessText(card.decisiveness)
          ) : (
            <span className="stats-not-enough">{t("not enough games")}</span>
          )}
        </td>
      )}
      {columns.winRate && (
        <td className="stats-td stats-td--winrate">
          {card.created === true ? (
            "—"
          ) : card.hasEnoughGames && card.winRate !== null ? (
            <>
              <span className="stats-winrate-text">{Math.round(card.winRate * 100)}%</span>
              {showRanges && (
                <RangeText low={card.winRateLow} high={card.winRateHigh} digits={WIN_RATE_RANGE_DIGITS} testid={statsTestid.winRateRange} />
              )}
            </>
          ) : (
            <span className="stats-not-enough">{t("not enough games")}</span>
          )}
        </td>
      )}
      <td className="stats-td" data-testid={statsTestid.aiCompetenceCell} title={competenceTitle(competenceOf(card.id))}>
        {competenceText(competenceOf(card.id))}
      </td>
      {columns.playRate && <td className="stats-td">{card.playRate === null ? "—" : `${Math.round(card.playRate * 100)}%`}</td>}
    </tr>
  );
});

/** R4083000: a Created card's face in the Grid, as the deck grid draws a deck card's; null for an id the catalog holds no card of. */
function gridFaceOf(id: string): ReactElement | null {
  return <StatsGridFace defId={id} />;
}

/**
 * R1973002: the patch before the one a response shows, as its name and the version to ask its figures
 * at, from the response's patch list; a server without one names the version before.
 */
function previousPatchOf(res: PublicStatsCardsResponse): { name: string; target: string } | null {
  const list = res.patches ?? [];
  if (list.length > 0) {
    const before = neighbours(list, patchIndex(list, res.patch)).previous;
    return before ? { name: patchName(before), target: patchTarget(before) } : null;
  }
  return res.previousPatch ? { name: res.previousPatch, target: res.previousPatch } : null;
}

/** R4677000: the code the server refuses a patch past the caller's with, an older patch for dev accounts alone. */
const PATCH_DEV_ONLY = "patch_dev_only";

/** R4677000: the signed-in token the statistics reads carry, so the server can tell a dev account; none signed out. */
function statsToken(): string | null {
  return readSession()?.accessToken ?? null;
}

type StatsRead = "cards" | "players" | "sets" | "versions" | "major" | "hall" | "details";

/** R7364000. */
function FilteredEmpty({ filtered, onClear }: { filtered: boolean; onClear: () => void }): ReactElement {
  return filtered ? (
    <EmptyState
      text={t("No cards match the selected filters.")}
      action={{ label: t("Clear filters"), onPress: onClear, testId: statsTestid.clearFilters }}
    />
  ) : (
    <EmptyState text={t("No card has games on this patch yet.")} />
  );
}

function withFailure(read: StatsRead, cause: unknown): (before: Partial<Record<StatsRead, ReadFailure>>) => Partial<Record<StatsRead, ReadFailure>> {
  return (before) => ({ ...before, [read]: readFailureOf(cause) });
}

/** R1966000: a set's win rate, or its change, to `SET_STATS_DIGITS` places: sets differ by tenths of a point. */
function setPercent(rate: number, signed = false): string {
  return formatNumber(rate, {
    style: "percent",
    minimumFractionDigits: SET_STATS_DIGITS,
    maximumFractionDigits: SET_STATS_DIGITS,
    signDisplay: signed ? "exceptZero" : "auto",
  });
}

type TabKey = "cards" | "sets" | "players" | "experimental";
const TAB_KEYS: readonly TabKey[] = ["cards", "sets", "players", "experimental"];
/** R8229000: the Tokens group: Hide (default), Show (with the deck cards) or Only. `?tokens=show|only`. */
type TokensMode = "hide" | "show" | "only";
const TOKENS_MODES: readonly TokensMode[] = ["hide", "show", "only"];
const TOKENS_LABELS: Record<TokensMode, string> = { hide: "Hide", show: "Show", only: "Only" };
const TOKENS_TESTIDS: Record<TokensMode, string> = {
  hide: statsTestid.tokensHide,
  show: statsTestid.tokensShow,
  only: statsTestid.tokensOnly,
};

/** R8229000: an old `?tab=tokens` is Only, none or an unknown value is Hide. */
function tokensModeOf(params: URLSearchParams): TokensMode {
  if (params.get("tab") === "tokens") return "only";
  const asked = params.get("tokens");
  return asked === "show" || asked === "only" ? asked : "hide";
}
type ViewKey = "table" | "grid";
/**
 * R4678000, R4680000, R4681001, R5040000: the Experimental tab's views, in the Segmented's order; `?experimental=`
 * names any but the first. `running` is Major patch running, so an old link to Running opens it; `historical` is
 * R4678001's view, every patch since a card last changed.
 */
type ExperimentalView = "running" | "historical" | "versions" | "hall";
const EXPERIMENTAL_VIEWS: readonly ExperimentalView[] = ["running", "historical", "versions", "hall"];
type SortColumn =
  | "name"
  | "games"
  | "tier"
  | "adjustedWinRate"
  | "decisiveness"
  | "winRate"
  | "aiCompetence"
  | "playRate"
  | "date"
  | "iteration";
type SortDirection = "asc" | "desc";

/** R7324001: the Cards tab's sorts, in its columns' order. */
const SORT_COLUMNS: readonly SortColumn[] = [
  "name",
  "games",
  "tier",
  "adjustedWinRate",
  "decisiveness",
  "winRate",
  "aiCompetence",
  "playRate",
] as const;

/** R7324000: dev-only sorts, which anyone else reads as Adjusted (as R5479000's Date and Iteration). */
const DEV_SORT_COLUMNS: readonly SortColumn[] = ["decisiveness", "winRate"];

/** R7324000: which table columns show; the card's own cell always does. */
type StatsColumns = { thumbnail: boolean; games: boolean; decisiveness: boolean; winRate: boolean; playRate: boolean };

/** R7324000: a dev account's, each hidden by its Columns switch. */
const DEV_COLUMNS: StatsColumns = { thumbnail: true, games: true, decisiveness: true, winRate: true, playRate: true };

/** R7324000: anyone else's, with no Columns control. */
const PLAYER_COLUMNS: StatsColumns = { ...DEV_COLUMNS, decisiveness: false, winRate: false };

const NO_TRAITS: readonly CardTrait[] = [];

/** R8229000: a Created card may share a deck card's id. */
function rowKey(card: CardRow): string {
  return `${card.created === true ? "created" : "deck"}:${card.id}`;
}

/** R8229000: a deck card's row, or a token's, which has no win rate or play rate. */
type CardRow = Omit<PublicCardStat, "winRate" | "playRate"> & {
  winRate: number | null;
  playRate: number | null;
  /** True for a Created card's row. */
  created?: true;
};

/**
 * R5033000, R5479000: the columns an address may sort by: the Cards tab's, Date and Iteration, the latter two only
 * offered by Running and Versions. Cards reads either as Adjusted, so the address survives a tab switch.
 */
const ADDRESS_SORT_COLUMNS: readonly SortColumn[] = [...SORT_COLUMNS, "date", "iteration"];

const SORT_LABELS: Record<SortColumn, string> = {
  name: "Name",
  games: "Games",
  tier: "Tier",
  adjustedWinRate: "Adjusted",
  decisiveness: "Decisiveness",
  winRate: "Win rate",
  aiCompetence: "AI competence",
  playRate: "Play rate",
  date: "Date",
  iteration: "Iteration",
};

function defaultDirection(col: SortColumn): SortDirection {
  return col === "name" || col === "iteration" ? "asc" : "desc";
}

/** R2777000: the table's default order, the adjusted win rate descending. */
const DEFAULT_SORT = "adjustedWinRate" satisfies SortColumn;

/**
 * R2446000: the sort an address asks for. One the table no longer offers (an old address's `cost`, `rarity` or
 * `keyword`, or R3184000's `drawnWinRate`, `drawnDelta`, `radiantWinRate` or `normalWinRate`) is the default,
 * the adjusted win rate descending (R2777000), its direction too.
 */
function sortOf(params: URLSearchParams): { col: SortColumn; dir: SortDirection } {
  const asked = params.get("sort");
  const col = asked === null ? DEFAULT_SORT : ADDRESS_SORT_COLUMNS.find((known) => known === asked);
  if (col === undefined) return { col: DEFAULT_SORT, dir: "desc" };
  return { col, dir: params.get("dir") === "asc" ? "asc" : "desc" };
}

/**
 * R2777004: the match types the page reads. Every mode together comes first and is what the page opens on, then
 * Constructed (Best of 1 and Conquest together, R2777001), All random, and each constructed mode alone.
 */
const MODES = ["all", "constructed", "random", "bo1", "bo3"] as const;
type StatsMode = (typeof MODES)[number];
const DEFAULT_MODE: StatsMode = "all";
const MODE_LABELS: Record<StatsMode, string> = {
  all: "All modes",
  constructed: "Constructed",
  random: "All random",
  bo1: "Best of 1",
  bo3: "Conquest",
};

/** R2777004: the mode an address asks for; none, or one the page does not offer, is every mode. */
function modeOf(params: URLSearchParams): StatsMode {
  const asked = params.get("mode");
  return MODES.find((known) => known === asked) ?? DEFAULT_MODE;
}

/** The cost dropdown's offered values after All costs: 0 to 6 (6 shows as 6+), then R5694000's X. */
const COST_FILTERS: readonly string[] = ["0", "1", "2", "3", "4", "5", "6", COST_X];

/** The cost an address asks for; none, or one the dropdown does not offer, is All costs (""), as modeOf reads an unknown mode. */
function costOf(params: URLSearchParams): string {
  const asked = params.get("cost");
  return COST_FILTERS.find((known) => known === asked) ?? "";
}

/** R4673001: the faces the Cards tab reads. All, every seat as before, comes first and is what the page opens on. */
const FACES: readonly StatsFace[] = ["all", "normal", "radiant"];
const DEFAULT_FACE: StatsFace = "all";

/** R4673001: the face an address asks for; none, or one the page does not offer, is All. */
function faceOf(params: URLSearchParams): StatsFace {
  const asked = params.get("face");
  return FACES.find((known) => known === asked) ?? DEFAULT_FACE;
}

/** R4673001: the face a read asks for: none on All, so All's requests and their kept answers stay as they were. */
function askedFace(face: StatsFace): StatsFace | undefined {
  return face === DEFAULT_FACE ? undefined : face;
}

/** The Cards tab's read for these filters; an empty filter asks for nothing, as the Cards tab always did. */
function cardStatsOptionsOf(
  patch: string,
  set: string,
  rarity: string,
  cost: string,
  mode: string,
  face: StatsFace,
): CardStatsOptions {
  return {
    patch: patch ? patch : undefined,
    set: set ? set : undefined,
    rarity: rarity ? rarity : undefined,
    cost: cost === COST_X ? COST_X : cost ? Number(cost) : undefined,
    mode: mode ? mode : undefined,
    face: askedFace(face),
  };
}

/** R4673001: a face's adjusted rate on the drill-down's face line, as Adjusted reads; not enough games below its floor. */
function faceRateText(figures: PublicFaceFigures): string {
  return figures.hasEnoughGames && typeof figures.adjustedWinRate === "number"
    ? adjustedText(figures.adjustedWinRate)
    : t("not enough games");
}

/** R4673000: one end of the Radiant gap, signed, to a tenth of a point as Adjusted reads. */
function gapPercent(share: number): string {
  return formatNumber(share, {
    style: "percent",
    minimumFractionDigits: ADJUSTED_RANGE_DIGITS,
    maximumFractionDigits: ADJUSTED_RANGE_DIGITS,
    signDisplay: "exceptZero",
  });
}

/** R4676001, R4679001, R5692000: the Extended statistics panel's sections, in its Segmented's order. */
type ExtendedSection = "choices" | "outputs" | "outcomes" | "faces";
const EXTENDED_SECTIONS: readonly ExtendedSection[] = ["choices", "outputs", "outcomes", "faces"];
/** R5697000: the rows an Extended statistics table shows, Relevant only or All; one choice for its tabs, kept as `show=all`. */
type ExtendedRows = "relevant" | "all";

/** R4676001, R4679001: a section's segment, its name and its test id. */
function sectionOption(section: ExtendedSection): { label: string; testId: string } {
  switch (section) {
    case "choices":
      return { label: t("Choices"), testId: statsTestid.extendedChoicesTab };
    case "outputs":
      return { label: t("Outputs"), testId: statsTestid.extendedOutputsTab };
    case "outcomes":
      return { label: t("Outcomes"), testId: statsTestid.extendedOutcomesTab };
    case "faces":
      return { label: t("Radiant vs normal"), testId: statsTestid.extendedFacesTab };
  }
}

/** R4676001: the panel an address opens beside `card`; none, or a section the page does not know, is closed. */
function extendedOf(params: URLSearchParams): ExtendedSection | null {
  const asked = params.get("extended");
  return EXTENDED_SECTIONS.find((known) => known === asked) ?? null;
}

/** R4676000: a choice's share of the card's plays, a whole percent. */
function shareText(share: number): string {
  return formatNumber(share, { style: "percent", maximumFractionDigits: 0 });
}

/** R4676000: the heading of a kind of choice's table. */
function kindTitle(kind: PublicVariantGroup["kind"]): string {
  switch (kind) {
    case "mode":
      return t("Options chosen");
    case "x":
      return t("X paid");
    case "embiggen":
      return t("Embiggened");
    case "side":
      return t("Side played on");
    case "activate":
      return t("Activated");
  }
}

/** R9123002: an Activate's uses in each game that used it, to a tenth; "—" for the seats that never did. */
function usesText(uses: number | undefined): string {
  return uses === undefined ? "—" : formatNumber(uses, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}

/**
 * R4676000: a choice's words: a Choose One row's options each as the card names it in play (`modeText`), its
 * numbers filled from the face the page reads, a "choose two"'s pair joined; the server's label otherwise.
 * R9123002: an Activate's options and its own words read the same way.
 */
function choiceLabel(kind: PublicVariantGroup["kind"], row: PublicVariantRow, def: CardDef | undefined, radiant: boolean): string {
  const face = radiant ? "radiant" : "base";
  const filled = (label: string): string =>
    def === undefined ? label : fillParams({ params: def.params, base: { ...def.base, text: label }, radiant: { ...def.radiant, text: label } }, face);
  if (row.options === undefined || row.options.length === 0) {
    switch (row.key) {
      case "yourSide":
        return t("Your side");
      case "otherSide":
        return t("Enemy side");
      case "never":
        return t("Never activated");
      default:
        return t(kind === "activate" ? filled(row.label) : row.label);
    }
  }
  return row.options.map((option) => filled(modeText(def?.id, option, radiant).label)).join(" + ");
}

/** R4676000: one kind of choice's table. R9123002: the Activated table, a column wider, scrolls as Outcomes' do. */
function ChoicesTable({
  group,
  def,
  radiant,
  showRanges,
}: {
  group: PublicVariantGroup;
  def: CardDef | undefined;
  radiant: boolean;
  showRanges: boolean;
}): ReactElement {
  const titleId = useId();
  const table = (
    <table className="stats-table stats-extended-table" data-kind={group.kind} data-testid={statsTestid.extendedKind}>
      <caption id={titleId}>{kindTitle(group.kind)}</caption>
      <thead>
        <tr>
          <th scope="col">{t("Choice")}</th>
          <th scope="col">{t("Share")}</th>
          {group.kind === "activate" && <th scope="col">{t("Uses a game")}</th>}
          <th scope="col">{t("Tier")}</th>
          <th scope="col">{t("Adjusted")}</th>
          <th scope="col">{t("Games")}</th>
        </tr>
      </thead>
      <tbody>
        {group.rows.map((row) => (
          <tr key={row.key} data-key={row.key} data-testid={statsTestid.extendedRow}>
            <th scope="row">{choiceLabel(group.kind, row, def, radiant)}</th>
            <td>{shareText(row.share)}</td>
            {group.kind === "activate" && <td data-testid={statsTestid.extendedUses}>{usesText(row.uses)}</td>}
            <td>
              <TierChip tier={row.hasEnoughGames ? row.tier : null} testid={statsTestid.extendedTier} />
            </td>
            <td>
              {row.hasEnoughGames ? adjustedText(row.adjustedWinRate) : t("not enough games")}
              {showRanges && row.hasEnoughGames && (
                <RangeText low={row.adjustedLow} high={row.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
              )}
            </td>
            <td>{formatNumber(row.games)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
  return group.kind === "activate" ? <TableScroll labeledBy={titleId}>{table}</TableScroll> : table;
}

/**
 * R4676000: the panel's Choices: one table per kind of choice the card has, its rows by share as the server sends
 * them, each with the deck table's tier chip, Adjusted and, with the ranges shown, its 95% range. R5695000: a line
 * above them says what a choice is read against, its siblings, since the card's own tier is read otherwise. R9123002:
 * the Activated table has a Uses a game column.
 */
function ChoicesTables({
  variants,
  def,
  radiant,
  showRanges,
}: {
  variants: PublicVariantGroup[];
  def: CardDef | undefined;
  radiant: boolean;
  showRanges: boolean;
}): ReactElement {
  return (
    <section className="stats-drilldown-section" data-testid={statsTestid.extendedChoices}>
      <p className="stats-extended-gap" data-testid={statsTestid.extendedChoicesNote}>
        {t("Each choice is read against the card's other choices of its kind: 50% is even with them. The card's own tier says how strong it is.")}
      </p>
      {variants.map((group) => (
        <ChoicesTable key={group.kind} group={group} def={def} radiant={radiant} showRanges={showRanges} />
      ))}
    </section>
  );
}

/** R5697000: Relevant only or All, above an Extended statistics tab's table. */
function ExtendedRowsSwitch({ value, onChange }: { value: ExtendedRows; onChange: (rows: ExtendedRows) => void }): ReactElement {
  return (
    <Segmented
      label={t("Rows shown")}
      value={value}
      onChange={onChange}
      options={[
        { value: "relevant", label: t("Relevant only"), testId: statsTestid.extendedRelevantOnly, className: "stats-view-btn" },
        { value: "all", label: t("All"), testId: statsTestid.extendedAllRows, className: "stats-view-btn" },
      ]}
    />
  );
}

/** R5697000: under a table on Relevant only, how many rows it hid, with a link that selects All; nothing when it hid none. */
function HiddenRowsNote({ text, onShowAll }: { text: string; onShowAll: () => void }): ReactElement {
  return (
    <p className="stats-extended-gap" data-testid={statsTestid.extendedHiddenRows}>
      {text}{" "}
      <button type="button" className="link-button" data-testid={statsTestid.extendedShowAll} onClick={onShowAll}>
        {t("Show all")}
      </button>
    </p>
  );
}

/**
 * R4679001, R5697000: the panel's Outputs: one row per card the card made or offered, in the server's order, best
 * adjusted first, each with the deck table's Card cell, its name, share, games, tier chip and Adjusted (its 95% range
 * with the ranges shown), and a Discover-like card's Offered and Pick rate. A row opens that card's own drill-down.
 * Relevant only shows the rows the server calls `relevant` (an older server's rows, which carry no flag, all are).
 */
function OutputsTable({
  outputs,
  rows,
  onRows,
  showRanges,
  onOpen,
}: {
  outputs: PublicOutputRow[];
  rows: ExtendedRows;
  onRows: (rows: ExtendedRows) => void;
  showRanges: boolean;
  onOpen: (id: string) => void;
}): ReactElement {
  const titleId = useId();
  const shown = rows === "all" ? outputs : outputs.filter((row) => row.relevant !== false);
  const hidden = outputs.length - shown.length;
  const picks = shown.some((row) => row.offered !== undefined);
  return (
    <section className="stats-drilldown-section" data-testid={statsTestid.extendedOutputs}>
      {outputs.length > 0 && <ExtendedRowsSwitch value={rows} onChange={onRows} />}
      {outputs.length === 0 ? (
        <p className="stats-empty-sub">{t("No outputs recorded yet.")}</p>
      ) : shown.length === 0 ? (
        <p className="stats-empty-sub" data-testid={statsTestid.extendedNoneRelevant}>
          {t("No output has enough games yet.")}
        </p>
      ) : (
        <TableScroll labeledBy={titleId}>
          <table className="stats-table stats-extended-table">
            <caption id={titleId}>{t("Outputs")}</caption>
            <thead>
              <tr>
                <th className="stats-th stats-th--thumb" scope="col">
                  {t("Card")}
                </th>
                <th scope="col">{t("Name")}</th>
                <th scope="col">{t("Share")}</th>
                <th scope="col">{t("Games")}</th>
                <th scope="col">{t("Tier")}</th>
                <th scope="col">{t("Adjusted")}</th>
                {picks && <th scope="col">{t("Offered")}</th>}
                {picks && <th scope="col">{t("Pick rate")}</th>}
              </tr>
            </thead>
            <tbody>
              {shown.map((row) => (
                <tr
                  key={row.key}
                  className="stats-tr"
                  data-key={row.key}
                  data-testid={statsTestid.extendedOutputRow}
                  onClick={() => onOpen(row.key)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onOpen(row.key);
                    }
                  }}
                >
                  <td className="stats-td stats-td--thumb">
                    <span className="stats-card-thumb-badge" data-rarity={row.rarity}>
                      {row.cost}
                    </span>
                  </td>
                  <th scope="row">
                    <span className="stats-card-name-link">{shownName(row.key, row.label)}</span>
                  </th>
                  <td>{shareText(row.share)}</td>
                  <td>{formatNumber(row.games)}</td>
                  <td>
                    <TierChip tier={row.hasEnoughGames ? row.tier : null} testid={statsTestid.extendedTier} />
                  </td>
                  <td>
                    {row.hasEnoughGames ? adjustedText(row.adjustedWinRate) : t("not enough games")}
                    {showRanges && row.hasEnoughGames && (
                      <RangeText low={row.adjustedLow} high={row.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
                    )}
                  </td>
                  {picks && <td>{row.offered === undefined ? "—" : formatNumber(row.offered)}</td>}
                  {picks && <td>{row.pickRate === undefined ? "—" : shareText(row.pickRate)}</td>}
                </tr>
              ))}
            </tbody>
          </table>
        </TableScroll>
      )}
      {hidden > 0 && (
        <HiddenRowsNote
          text={outputsHiddenWord(hidden)}
          onShowAll={() => onRows("all")}
        />
      )}
    </section>
  );
}

/** R4707002: the heading of a kind of rolled outcome's table. */
function rolledHeading(kind: PublicRolledGroup["kind"]): string {
  switch (kind) {
    case "effect":
      return t("Rolled effects");
    case "coin":
      return t("Coin flips");
    case "die":
      return t("Dice");
    case "crit":
      return t("Crits");
    case "chance":
      return t("Chances");
  }
}

/** R4707002: a rolled outcome's Expected or Share, a percent to a tenth of a point. */
function rolledShareText(share: number): string {
  return formatNumber(share, {
    style: "percent",
    minimumFractionDigits: ROLLED_SHARE_DIGITS,
    maximumFractionDigits: ROLLED_SHARE_DIGITS,
  });
}

/**
 * R4707002, R5692000: one kind of the card's rolled outcomes on its Outcomes segment, in the server's order, best adjusted first: each
 * outcome in the server's words, its expected share beside the share it was rolled, its games, the deck table's tier
 * chip and Adjusted (its 95% range with the ranges shown). A row opens nothing.
 */
function RolledTable({
  group,
  rows,
  named,
  showRanges,
}: {
  group: PublicRolledGroup;
  rows: PublicRolledRow[];
  named: boolean;
  showRanges: boolean;
}): ReactElement {
  const titleId = useId();
  return (
    <section className="stats-drilldown-section" data-kind={group.kind} data-testid={statsTestid.extendedRolled}>
      <TableScroll labeledBy={titleId}>
        <table className="stats-table stats-extended-table">
          <caption id={titleId}>{rolledHeading(group.kind)}</caption>
          <thead>
            <tr>
              <th scope="col">{t("Outcome")}</th>
              <th scope="col">{t("Expected")}</th>
              <th scope="col">{t("Share")}</th>
              <th scope="col">{t("Games")}</th>
              <th scope="col">{t("Tier")}</th>
              <th scope="col">{t("Adjusted")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.key} data-key={row.key} data-testid={statsTestid.extendedRolledRow}>
                <th scope="row">{named ? chaosEntryName(row) : t(row.label)}</th>
                <td>{rolledShareText(row.expected)}</td>
                <td>{rolledShareText(row.share)}</td>
                <td>{formatNumber(row.games)}</td>
                <td>
                  <TierChip tier={row.hasEnoughGames ? row.tier : null} testid={statsTestid.extendedTier} />
                </td>
                <td>
                  {row.hasEnoughGames ? adjustedText(row.adjustedWinRate) : t("not enough games")}
                  {showRanges && row.hasEnoughGames && (
                    <RangeText low={row.adjustedLow} high={row.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </TableScroll>
    </section>
  );
}

/** R5698000: the order Relevant only lists a Call to Chaos's own entries in, so every edition lines up row for row. */
const CHAOS_GROUP_ORDER: readonly ChaosGroup[] = ["golem", "more", "other", "unique"];

/**
 * R5698000, R6215000: a Call to Chaos entry's name under Relevant only: its group and its words, a Unique one's with its
 * number ("Other Call to Chaos — Cast a random Call to Chaos", "Unique 2 — Heal your hero 30").
 */
function chaosEntryName(row: PublicRolledRow): string {
  switch (row.group) {
    case "golem":
      return t("{group} — {words}", { group: t("Golem"), words: t(row.label) });
    case "more":
      return t("{group} — {words}", { group: t("More Call to Chaos"), words: t(row.label) });
    case "other":
      return t("{group} — {words}", { group: t("Other Call to Chaos"), words: t(row.label) });
    case "unique":
      return t("Unique {n} — {words}", { n: formatNumber(row.unique ?? 0), words: t(row.label) });
    case undefined:
      return t(row.label);
  }
}

/** R5698000: a kind's rows under Relevant only: the card's own, a Call to Chaos's by group and number, the rest as sent. */
function relevantRolledRows(rows: PublicRolledRow[]): PublicRolledRow[] {
  const rank = (row: PublicRolledRow): number =>
    row.group === undefined ? CHAOS_GROUP_ORDER.length : CHAOS_GROUP_ORDER.indexOf(row.group);
  return rows.filter((row) => row.relevant !== false).sort((a, b) => rank(a) - rank(b) || (a.unique ?? 0) - (b.unique ?? 0));
}

/**
 * R5692000, R5698000: the panel's Outcomes: Relevant only or All above its tables, a table for each kind the card
 * rolled, and under them how many rows Relevant only hid: the outcomes of the editions a Call to Chaos's recast cast,
 * and (R8850001) of a number of coins the card rarely flips. R8850003: a line above them says when none has enough
 * games, and stands alone when none came up.
 */
function OutcomesTables({
  groups,
  rows,
  onRows,
  showRanges,
}: {
  groups: PublicRolledGroup[];
  rows: ExtendedRows;
  onRows: (rows: ExtendedRows) => void;
  showRanges: boolean;
}): ReactElement {
  const named = rows === "relevant";
  const tables = groups
    .map((group) => ({ group, kept: named ? relevantRolledRows(group.rows) : group.rows }))
    .filter(({ kept }) => kept.length > 0);
  const hiddenOf = (coins: boolean): number =>
    named ? groups.reduce((sum, group) => sum + ((group.kind === "coin") === coins ? group.rows.filter((row) => row.relevant === false).length : 0), 0) : 0;
  const hiddenCoins = hiddenOf(true);
  const hiddenEditions = hiddenOf(false);
  if (groups.length === 0) {
    return (
      <p className="stats-empty-sub" data-testid={statsTestid.extendedOutcomesFew}>
        {t("No outcomes recorded yet.")}
      </p>
    );
  }
  return (
    <>
      <ExtendedRowsSwitch value={rows} onChange={onRows} />
      {!tables.some(({ kept }) => kept.some((row) => row.hasEnoughGames)) && (
        <p className="stats-empty-sub" data-testid={statsTestid.extendedOutcomesFew}>
          {t("No outcome has enough games yet.")}
        </p>
      )}
      {tables.map(({ group, kept }) => (
        <RolledTable key={group.kind} group={group} rows={kept} named={named} showRanges={showRanges} />
      ))}
      {hiddenEditions > 0 && <HiddenRowsNote text={outcomesHiddenWord(hiddenEditions)} onShowAll={() => onRows("all")} />}
      {hiddenCoins > 0 && <HiddenRowsNote text={rareCoinsHiddenWord(hiddenCoins)} onShowAll={() => onRows("all")} />}
    </>
  );
}

/**
 * R4673001, R4676001: the panel's Radiant vs normal: the card's Normal and Radiant figures, each read against its own
 * face's field, as two rows of the deck table's cells, and Radiant's adjusted rate minus Normal's with its 95% range.
 */
function FacesTable({ faces, showRanges }: { faces: CardFaces; showRanges: boolean }): ReactElement {
  const { gap } = faces;
  const row = (label: string, figures: PublicFaceFigures, testid: string): ReactElement => (
    <tr data-testid={testid}>
      <th scope="row">{label}</th>
      <td>
        <TierChip tier={figures.hasEnoughGames ? figures.tier : null} testid={statsTestid.extendedTier} />
      </td>
      <td>
        {faceRateText(figures)}
        {showRanges && figures.hasEnoughGames && (
          <RangeText low={figures.adjustedLow} high={figures.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
        )}
      </td>
      <td>{formatNumber(figures.games)}</td>
    </tr>
  );
  return (
    <section className="stats-drilldown-section" data-testid={statsTestid.drillDownFaceLine}>
      <table className="stats-table stats-extended-table">
        <thead>
          <tr>
            <th scope="col">{t("Face")}</th>
            <th scope="col">{t("Tier")}</th>
            <th scope="col">{t("Adjusted")}</th>
            <th scope="col">{t("Games")}</th>
          </tr>
        </thead>
        <tbody>
          {row(t("Normal"), faces.normal, statsTestid.drillDownFaceNormal)}
          {row(t("Radiant"), faces.radiant, statsTestid.drillDownFaceRadiant)}
        </tbody>
      </table>
      <p className="stats-extended-gap" data-testid={statsTestid.drillDownFaceGap}>
        {t("Radiant gap {gap}", {
          gap:
            gap === null
              ? t("not enough games")
              : t("{gap} ({low} to {high})", {
                  gap: gapPercent(gap.gap),
                  low: gapPercent(gap.low),
                  high: gapPercent(gap.high),
                }),
        })}
      </p>
    </section>
  );
}

/**
 * R3324000: the Cards or Sets tab of a patch still collecting its data: the words in place of its figures, and the
 * way to the patch before. No count and no progress (R661).
 */
function CollectingNote({
  patch,
  previous,
  onPrevious,
}: {
  patch: string;
  previous: PatchWindow | null;
  onPrevious: (window: PatchWindow) => void;
}): ReactElement {
  return (
    <EmptyState
      text={t("Data for patch {patch} is still being collected at this time.", { patch })}
      testId={statsTestid.patchCollecting}
      action={
        previous === null
          ? undefined
          : {
              label: t("See patch {patch}", { patch: patchName(previous) }),
              testId: statsTestid.patchCollectingBack,
              onPress: () => onPrevious(previous),
            }
      }
    />
  );
}

/** R3838000: the page below its Show card text, which the Almanac shares: every face prints its words while it is pressed. */
export default function StatsRoute({ games }: { games?: ReactNode }): ReactElement {
  const cardText = useCardText();
  return (
    <CardTextFaces shown={cardText.shown}>
      <StatsPage cardText={cardText} games={games} />
    </CardTextFaces>
  );
}

/** R6823000, R7324001: the drill-down's AI competence, from the module, so it never waits on the server. */
function DrillDownCompetence({ cardId }: { cardId: string }): ReactElement {
  const competence = competenceOf(cardId);
  return (
    <section className="stats-drilldown-section stats-drilldown-competence" data-testid={statsTestid.drillDownCompetence}>
      <h3>
        {t("AI competence")} <span className="stats-drilldown-competence-value">{competenceText(competence)}</span>
      </h3>
      <p className="stats-sample-hint">{competenceTitle(competence)}</p>
    </section>
  );
}

function StatsPage({ cardText, games }: { cardText: CardText; games: ReactNode }): ReactElement {
  const locale = useLocale();
  const initialParams = useMemo(() => new URLSearchParams(window.location.search), []);
  // R7324000: the server's `isDev` (rule 7); until it is known the address keeps a dev's settings.
  const account = useAccount();
  const dev = account.kind === "ready" && account.me.isDev === true;
  const keepDevParams = dev || account.kind === "loading";

  const [tabAsked, setTab] = useState<TabKey>(() => TAB_KEYS.find((known) => known === initialParams.get("tab")) ?? "cards");
  const tab: TabKey = tabAsked === "experimental" && !dev ? "cards" : tabAsked;
  // R4678000: the Experimental tab reads no patch and no face: their controls are hidden on it.
  const experimental = tab === "experimental";
  const [patch, setPatch] = useState<string>(initialParams.get("patch") ?? "");
  const [search, setSearch] = useState<string>(initialParams.get("search") ?? "");
  const [sortAsked, setSortCol] = useState<SortColumn>(() => sortOf(initialParams).col);
  const sortCol: SortColumn = !dev && DEV_SORT_COLUMNS.includes(sortAsked) ? DEFAULT_SORT : sortAsked;
  const [sortDir, setSortDir] = useState<SortDirection>(() => sortOf(initialParams).dir);
  const [setFilter, setSetFilter] = useState<string>(initialParams.get("set") ?? "");
  const [rarityFilter, setRarityFilter] = useState<string>(initialParams.get("rarity") ?? "");
  const [costFilter, setCostFilter] = useState<string>(() => costOf(initialParams));
  const [keywordAsked, setKeywordFilter] = useState<string>(initialParams.get("keyword") ?? "");
  const keywordFilter = dev ? keywordAsked : "";
  const [traitsAsked, setTraitFilter] = useState<readonly CardTrait[]>(() => traitsOf(initialParams));
  const traitFilter = dev ? traitsAsked : NO_TRAITS;
  // R8229000: Advanced's Tokens group, a dev account's.
  const [tokensAsked, setTokens] = useState<TokensMode>(() => tokensModeOf(initialParams));
  const tokensMode: TokensMode = dev ? tokensAsked : "hide";
  const [view, setView] = useState<ViewKey>(initialParams.get("view") === "grid" ? "grid" : "table");
  const [cardDrillDownId, setCardDrillDownId] = useState<string | null>(initialParams.get("card"));
  // R4680001: with a card, the play version its drill-down opens on, by the version it began at.
  const [drillDownVersion, setDrillDownVersion] = useState<string | null>(() => (initialParams.get("card") ? initialParams.get("version") : null));
  // R4680000: the Experimental tab's view, and Versions' Past versions only.
  const [experimentalView, setExperimentalView] = useState<ExperimentalView>(
    () => EXPERIMENTAL_VIEWS.find((known) => known === initialParams.get("experimental")) ?? "running",
  );
  const [pastOnly, setPastOnly] = useState(initialParams.get("past") === "1");
  // R4676001: the drill-down's Extended statistics panel and its section, kept in the address beside `card`.
  const [extended, setExtended] = useState<ExtendedSection | null>(() => (initialParams.get("card") ? extendedOf(initialParams) : null));
  // R2895000: the 95% ranges under Win rate and Adjusted, off by default.
  const [rangesAsked, setShowRanges] = useState(initialParams.get("ranges") === "1");
  const showRanges = dev && rangesAsked;
  // R5697000: the Extended statistics tables' Relevant only or All, kept as `show=all` the way the ranges are.
  const [extendedRows, setExtendedRows] = useState<ExtendedRows>(initialParams.get("show") === "all" ? "all" : "relevant");
  const [modeAsked, setMode] = useState<StatsMode>(() => modeOf(initialParams));
  const mode = dev ? modeAsked : DEFAULT_MODE;
  // R4673001: the face the Cards tab reads, as the view and the ranges are.
  const [faceAsked, setFace] = useState<StatsFace>(() => faceOf(initialParams));
  const face = dev ? faceAsked : DEFAULT_FACE;

  const [colsAsked, setVisibleCols] = useState<StatsColumns>(DEV_COLUMNS);
  const visibleCols = dev ? colsAsked : PLAYER_COLUMNS;

  // R2125000: a revisit starts on the table these filters last read and reads it again behind it, kept under the
  // account that read it (R4677000).
  // Bumped by Retry: the effect asks again, so its cleanup cancels a retry like any other request.
  const [cardStatsAttempt, setCardStatsAttempt] = useState(0);
  // R7364000: why each read last failed.
  const [failures, setFailures] = useState<Partial<Record<StatsRead, ReadFailure>>>({});
  const cardStatsOptions = useMemo(
    () => cardStatsOptionsOf(patch, setFilter, rarityFilter, costFilter, mode, face),
    [patch, setFilter, rarityFilter, costFilter, mode, face],
  );
  const cardStatsKey = `${cardStatsPath(cardStatsOptions)}:${String(cardStatsAttempt)}`;
  // R2125000: a table kept for these filters draws at once; only a first visit to them waits behind a skeleton.
  const cardStatsKept = useMemo(
    () => cachedRead<PublicStatsCardsResponse>(statsToken(), cardStatsPath(cardStatsOptions)),
    [cardStatsOptions],
  );
  // The last table read, and the request whose read settled (failed or not): until then a request with no kept
  // table is loading, and one with a kept table shows it while the read goes on behind it.
  const [cardStatsRead, setCardStatsRead] = useState<PublicStatsCardsResponse | null>(cardStatsKept ?? null);
  const [cardStatsSettled, setCardStatsSettled] = useState<{ key: string; failed: boolean } | null>(null);
  const cardStatsAnswered = cardStatsSettled?.key === cardStatsKey;
  const cardStatsLoading = !cardStatsAnswered && cardStatsKept === undefined;
  const cardStatsError = cardStatsAnswered && cardStatsSettled.failed;
  const cardStatsData = cardStatsAnswered ? cardStatsRead : (cardStatsKept ?? cardStatsRead);
  // R5219000: the read's wait as the progress bar drew it, kept while the bar is mounted again (the Cards tab
  // left and opened again) and cleared once the read stops waiting.
  const cardLoadCarry = useRef<LoadCarry | null>(null);
  // R4677001: the patch search's dialog; R4677000: the address named a patch the server keeps for dev accounts.
  const [patchSearchOpen, setPatchSearchOpen] = useState(false);
  const [patchRefused, setPatchRefused] = useState(false);

  const [playerSearch, setPlayerSearch] = useState("");
  // The search last asked for (the box's text, a pause after its last change) and its page.
  const [playerQuery, setPlayerQuery] = useState("");
  // R6388000: the cursors that reached the page shown, one for each page after the first (the previous page's
  // `nextBefore`), so a stats write between two reads skips or repeats no row; "" is a page whose server
  // answered no cursor, asked for by its number instead.
  const [playerCursors, setPlayerCursors] = useState<string[]>([]);
  const playerPage = playerCursors.length + 1;
  const playerBefore = playerCursors.at(-1);
  // The players' answer, kept with the request it answers (the search, the page and Retry's attempt), as the
  // Hall of Fame's is, so a new request reads as loading until its own answer lands.
  const [playersAttempt, setPlayersAttempt] = useState(0);
  const [players, setPlayers] = useState<{
    key: string;
    list: PublicPlayerSummary[];
    hasMore: boolean;
    nextBefore: string | null;
    error: boolean;
  } | null>(null);
  const playersKey = `${playerQuery}:${String(playerPage)}:${playerBefore ?? ""}:${String(playersAttempt)}`;
  const playersLoading = players?.key !== playersKey;
  const playersError = !playersLoading && players.error;
  const playersList = playersLoading ? [] : players.list;
  const playersHasMore = !playersLoading && players.hasMore;
  const playersNextBefore = playersLoading ? null : players.nextBefore;

  // The details' answer, kept with the request it answers, as the Hall of Fame's is (`drillDownKey`).
  const [drillDown, setDrillDown] = useState<{ key: string; data: CardDrillDownResponse | null; error: boolean } | null>(
    null,
  );
  // Bumped by the details' Retry, as `cardStatsAttempt` is by the table's.
  const [drillDownAttempt, setDrillDownAttempt] = useState(0);
  // The drill-down's "Show Radiant": the Radiant face beside the normal one, kept from card to card.
  const [drillDownRadiant, setDrillDownRadiant] = useState(false);
  const { fullArt: fullArtSetting } = useCardSettings();
  // R3887000: the Plain text switch, kept on the device.
  const plainAsked = usePlainText();
  const plain = { shown: dev && plainAsked.shown, toggle: plainAsked.toggle };

  // The Advanced settings off their defaults, which the closed button counts.
  const advancedCount = [
    keywordAsked !== "",
    modeAsked !== DEFAULT_MODE,
    traitsAsked.length > 0,
    tokensAsked !== "hide",
    faceAsked !== DEFAULT_FACE,
    rangesAsked,
    plainAsked.shown,
    Object.values(colsAsked).some((shown) => !shown),
  ].filter(Boolean).length;
  // Advanced opens itself only if the page opened with one set, so no figure lacks its control; read once.
  const [advancedOpensSet] = useState(
    () =>
      initialParams.has("keyword") ||
      initialParams.has("traits") ||
      tokensModeOf(initialParams) !== "hide" ||
      modeOf(initialParams) !== DEFAULT_MODE ||
      faceOf(initialParams) !== DEFAULT_FACE ||
      initialParams.get("ranges") === "1" ||
      readPlainText(),
  );
  const [advancedChosen, setAdvancedOpen] = useState<boolean | null>(null);
  const advancedOpen = dev && (advancedChosen ?? advancedOpensSet);
  const advancedId = useId();
  const filtered =
    search.trim() !== "" || setFilter !== "" || rarityFilter !== "" || costFilter !== "" || keywordAsked !== "" || traitsAsked.length > 0;
  const clearFilters = (): void => {
    setSearch("");
    setSetFilter("");
    setRarityFilter("");
    setCostFilter("");
    setKeywordFilter("");
    setTraitFilter(NO_TRAITS);
  };
  // R8229000, R8230000: an empty list's words, the Cards tab's and Experimental's alike: the shared filters', or under
  // Only the tokens' own.
  const tokensEmpty: ReactNode =
    tokensMode !== "only" ? (
      <FilteredEmpty filtered={filtered} onClear={clearFilters} />
    ) : filtered ? (
      <EmptyState
        text={t("No tokens or created cards match the selected filters.")}
        action={{ label: t("Clear filters"), onPress: clearFilters, testId: statsTestid.clearFilters }}
      />
    ) : (
      <EmptyState text={t("No token or created card has games on this patch yet.")} />
    );
  const resetAdvanced = (): void => {
    setKeywordFilter("");
    setMode(DEFAULT_MODE);
    setTraitFilter(NO_TRAITS);
    setTokens("hide");
    setFace(DEFAULT_FACE);
    setShowRanges(false);
    if (plainAsked.shown) plainAsked.toggle();
    setVisibleCols(DEV_COLUMNS);
  };

  // R1966000: every set's cards, unfiltered, and the previous patch's for the change.
  const [setsData, setSetsData] = useState<PublicStatsCardsResponse | null>(null);
  const [setsPrevious, setSetsPrevious] = useState<PublicStatsCardsResponse | null>(null);
  /** The request (patch, match type, face and Retry's attempt) whose read failed, so a new one reads afresh. */
  const [setsFailed, setSetsFailed] = useState<string | null>(null);
  // Bumped by the Sets tab's Retry, as `cardStatsAttempt` is by the table's.
  const [setsAttempt, setSetsAttempt] = useState(0);
  const setsKey = `${patch}:${mode}:${face}:${String(setsAttempt)}`;
  const setsError = setsFailed === setsKey;

  // R4678001: every play version's figures on the match type, which Running reads; Retry bumps the attempt.
  // Kept with the request it answers (the match type and the retry), as the Hall of Fame's is.
  const [versions, setVersions] = useState<{ key: string; data: PublicStatsVersionsResponse | null; error: boolean } | null>(
    null,
  );
  const [versionsAttempt, setVersionsAttempt] = useState(0);
  const versionsKey = `${mode}:${String(versionsAttempt)}`;
  const versionsData = versions?.key === versionsKey ? versions.data : null;
  const versionsError = versions?.key === versionsKey && versions.error;
  // R4681001: the Hall of Fame's four lists on the match type, which the Hall of Fame view reads; Retry bumps the attempt.
  // R4681001: the Hall of Fame's answer, kept with the request it answers (the match type and the retry),
  // so a new request reads as loading until its own answer lands, with no reset inside the effect.
  const [hall, setHall] = useState<{ key: string; data: PublicHallOfFameResponse | null; error: boolean } | null>(null);
  const [hallAttempt, setHallAttempt] = useState(0);
  const hallKey = `${mode}:${String(hallAttempt)}`;
  const hallData = hall?.key === hallKey ? hall.data : null;
  const hallError = hall?.key === hallKey && hall.error;
  // R5040000: Major patch running's table, the live play versions cut to the newest major's line, kept with the
  // request it answers (the match type and the retry) as the Hall of Fame's is; Retry bumps `versionsAttempt`.
  const [major, setMajor] = useState<{ key: string; data: PublicStatsVersionsResponse | null; error: boolean } | null>(null);
  const majorKey = `${mode}:${String(versionsAttempt)}`;
  const majorData = major?.key === majorKey ? major.data : null;
  const majorError = major?.key === majorKey && major.error;

  // R7324000: anyone else's address drops a dev account's settings.
  const updateUrl = useCallback(() => {
    const params = new URLSearchParams();
    const shownTab = keepDevParams ? tabAsked : tab;
    if (shownTab !== "cards") params.set("tab", shownTab);
    if (patch) params.set("patch", patch);
    if (search) params.set("search", search);
    const shownSort = keepDevParams ? sortAsked : sortCol;
    if (shownSort !== DEFAULT_SORT) params.set("sort", shownSort);
    if (sortDir !== "desc") params.set("dir", sortDir);
    if (setFilter) params.set("set", setFilter);
    if (rarityFilter) params.set("rarity", rarityFilter);
    if (costFilter) params.set("cost", costFilter);
    if (keepDevParams && keywordAsked) params.set("keyword", keywordAsked);
    if (keepDevParams && traitsAsked.length > 0) params.set("traits", traitsAsked.join(","));
    if (keepDevParams && tokensAsked !== "hide") params.set("tokens", tokensAsked);
    if (view !== "table") params.set("view", view);
    if (cardDrillDownId) params.set("card", cardDrillDownId);
    if (cardDrillDownId && drillDownVersion) params.set("version", drillDownVersion);
    if (keepDevParams && experimentalView !== "running") params.set("experimental", experimentalView);
    if (keepDevParams && pastOnly) params.set("past", "1");
    if (cardDrillDownId && drillDownVersion === null && extended) params.set("extended", extended);
    if (keepDevParams && modeAsked !== DEFAULT_MODE) params.set("mode", modeAsked);
    if (keepDevParams && faceAsked !== DEFAULT_FACE) params.set("face", faceAsked);
    if (keepDevParams && rangesAsked) params.set("ranges", "1");
    if (extendedRows === "all") params.set("show", "all");

    const query = params.toString();
    const target = query ? `${paths.stats}?${query}` : paths.stats;
    navigate(target, { replace: true });
  }, [
    keepDevParams,
    tabAsked,
    tab,
    patch,
    search,
    sortAsked,
    sortCol,
    sortDir,
    setFilter,
    rarityFilter,
    costFilter,
    keywordAsked,
    traitsAsked,
    tokensAsked,
    view,
    cardDrillDownId,
    drillDownVersion,
    extended,
    experimentalView,
    pastOnly,
    modeAsked,
    faceAsked,
    rangesAsked,
    extendedRows,
  ]);

  // Before anybody can press another game's tab: a later effect would write this page's address over that one's.
  useLayoutEffect(() => {
    updateUrl();
  }, [updateUrl]);

  useEffect(
    () => {
      const key = cardStatsKey;
      const kept = cardStatsKept;
      const token = statsToken();
      if (kept !== undefined) cardLoadCarry.current = null;
      const controller = new AbortController();

      getCardStats({ ...cardStatsOptions, token, signal: controller.signal })
        .then((res) => {
          if (controller.signal.aborted) return;
          setCardStatsRead(res);
          setCardStatsSettled({ key, failed: false });
          cardLoadCarry.current = null;
        })
        .catch((cause: unknown) => {
          if (controller.signal.aborted) return;
          // R4677000: a patch the server keeps for dev accounts opens the current patch, with a line saying so.
          if (cause instanceof ApiRequestError && cause.code === PATCH_DEV_ONLY) {
            setPatchRefused(true);
            setPatch("");
            return;
          }
          // A read that fails behind a kept table leaves it and says nothing.
          if (kept !== undefined) return;
          // R5186000: a read that found no answer in time while the server still loads the statistics asks
          // again, behind the progress bar, rather than saying they didn't load.
          void askAgain(cause).then((again) => {
            if (controller.signal.aborted) return;
            if (again) {
              setCardStatsAttempt((n) => n + 1);
              return;
            }
            setCardStatsSettled({ key, failed: true });
            setFailures(withFailure("cards", cause));
            cardLoadCarry.current = null;
          });
        });

      return () => controller.abort();
    },
    [cardStatsOptions, cardStatsKey, cardStatsKept],
  );


  // One request per pause in the typing, not one per keystroke, and none for a term under the username
  // floor (R1436, R6080000): the server refuses it with a 400, so the box holds it and the table keeps its
  // last answer. An empty box still promotes: it is the unfiltered list.
  useEffect(() => {
    if (playerSearch === playerQuery) return;
    if (playerSearch.trim() !== "" && !playerSearchLongEnough(playerSearch)) return;
    const timer = window.setTimeout(() => {
      setPlayerQuery(playerSearch);
      setPlayerCursors([]);
    }, PLAYER_SEARCH_DEBOUNCE_MS);
    return () => window.clearTimeout(timer);
  }, [playerSearch, playerQuery]);

  // The response carries no total: a full page of the server's `limit` rows answers `nextBefore`, the cursor of
  // the page after it (R6388000); a server that answers none is read by the old test, a full page.
  useEffect(() => {
    if (tab !== "players") return;
    const key = playersKey;
    const controller = new AbortController();
    getPublicPlayers({
      search: playerQuery,
      before: playerBefore || undefined,
      page: playerPage > 1 && !playerBefore ? playerPage : undefined,
      signal: controller.signal,
    })
      .then((res) => {
        if (controller.signal.aborted) return;
        const nextBefore = res.nextBefore ?? null;
        const hasMore = res.nextBefore === undefined ? res.players.length >= res.limit : nextBefore !== null;
        setPlayers({ key, list: res.players, hasMore, nextBefore, error: false });
      })
      .catch((cause: unknown) => {
        if (controller.signal.aborted) return;
        setPlayers({ key, list: [], hasMore: false, nextBefore: null, error: true });
        setFailures(withFailure("players", cause));
      });
    return () => controller.abort();
  }, [tab, playerQuery, playerPage, playerBefore, playersKey]);

  // R1973002: the newest patch is asked for with no `?patch=`, so the address stays the plain one.
  const patchList = cardStatsData?.patches ?? [];
  const shownPatch = cardStatsData ? patchIndex(patchList, cardStatsData.patch) : -1;
  const pickable = offeredPatches(patchList, shownPatch);
  const { previous: previousWindow, next: nextWindow } = neighbours(patchList, shownPatch);
  const choosePatch = (window: PatchWindow): void => {
    setPatchRefused(false);
    setPatch(patchList.indexOf(window) === 0 ? "" : patchTarget(window));
  };
  // R3324000: the newest patch, short of games, shows no figures: its Cards and Sets tabs say it is collecting.
  const collecting = isCollecting(patchList, shownPatch);
  const shownPatchName = shownPatch >= 0 ? patchName(patchList[shownPatch]!) : (cardStatsData?.patch ?? "");
  // R5974000: the patch tabs scroll on a phone, so the tab of the patch shown is brought into the row's view.
  const patchBar = useRef<HTMLElement | null>(null);
  useEffect(() => {
    patchBar.current?.querySelector('[aria-pressed="true"]')?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [shownPatch]);
  // R3447000: the patch the figures were collected on: while they are the previous window's (R1367000), the patch
  // before (the version before, from a server without the list); else the patch shown.
  const collectedPatchName =
    cardStatsData?.source === "previous"
      ? previousWindow
        ? patchName(previousWindow)
        : (cardStatsData.previousPatch ?? shownPatchName)
      : shownPatchName;

  // R1966000: the Sets tab reads the patch's every card, whatever the Cards tab filters, then the previous
  // patch's for each set's change; a previous patch that ultimately fails to load only leaves the change out.
  // R4673001: both on the page's face.
  useEffect(() => {
    // R3324000: a patch still collecting its data has no sets to read.
    if (tab !== "sets" || collecting) return;
    const key = setsKey;
    const controller = new AbortController();
    const token = statsToken();
    getCardStats({
      patch: patch ? patch : undefined,
      mode: mode ? mode : undefined,
      face: askedFace(face),
      token,
      signal: controller.signal,
    })
      .then((res) => {
        if (controller.signal.aborted) return;
        setSetsData(res);
        setSetsFailed(null);
        setSetsPrevious(null);
        // R1973002: the patch before, not the version before, which may be a micro of the same patch.
        const before = previousPatchOf(res);
        if (!before) return;
        const readPrevious = (): void => {
          getCardStats({ patch: before.target, mode: mode ? mode : undefined, face: askedFace(face), token, signal: controller.signal })
            .then((previous) => {
              if (!controller.signal.aborted) setSetsPrevious(previous);
            })
            .catch((cause: unknown) => {
              if (controller.signal.aborted) return;
              // R5449000: the optional previous-patch read also asks again while the kept snapshot loads. A
              // terminal failure still leaves its delta out, as R5348000 specifies.
              void askAgain(cause).then((again) => {
                if (!controller.signal.aborted && again) readPrevious();
              });
            });
        };
        readPrevious();
      })
      .catch((cause: unknown) => {
        if (controller.signal.aborted) return;
        // R5348000: as the Cards tab's read (R5186000), one that found no answer in time while the server still
        // loads the statistics asks again rather than saying they didn't load.
        void askAgain(cause).then((again) => {
          if (controller.signal.aborted) return;
          if (again) {
            setSetsAttempt((n) => n + 1);
            return;
          }
          setSetsFailed(key);
          setFailures(withFailure("sets", cause));
        });
      });
    return () => controller.abort();
  }, [tab, patch, mode, face, setsKey, collecting]);

  // R4678001: Running reads every play version's figures on the page's match type once the Experimental tab is
  // open; a pooled view is no patch query, so it is open to everyone (R4677000) and sends no token. R4680001: so does
  // a play version's drill-down, from any tab. R5040000: every view but Major patch running, which reads its own.
  const versionOpen = cardDrillDownId !== null && drillDownVersion !== null;
  const majorRunning = experimental && experimentalView === "running";
  const wantVersions = (experimental && !majorRunning) || versionOpen;
  useEffect(() => {
    if (!wantVersions) return;
    const key = versionsKey;
    const controller = new AbortController();
    getStatsVersions({ mode, signal: controller.signal })
      .then((res) => {
        if (!controller.signal.aborted) setVersions({ key, data: res, error: false });
      })
      .catch((cause: unknown) => {
        if (controller.signal.aborted) return;
        // R5449000: every read of the kept snapshot follows R5186000 while the server loads it.
        void askAgain(cause).then((again) => {
          if (controller.signal.aborted) return;
          if (again) {
            setVersionsAttempt((n) => n + 1);
            return;
          }
          setVersions({ key, data: null, error: true });
          setFailures(withFailure("versions", cause));
        });
      });
    return () => controller.abort();
  }, [wantVersions, mode, versionsKey]);

  // R5040000: Major patch running asks the route for the newest major's line on the page's match type; the server
  // cuts each span, so the client reads no version.
  useEffect(() => {
    if (!majorRunning) return;
    const key = `${mode}:${String(versionsAttempt)}`;
    const controller = new AbortController();
    getStatsVersions({ mode, scope: "major", signal: controller.signal })
      .then((res) => {
        if (!controller.signal.aborted) setMajor({ key, data: res, error: false });
      })
      .catch((cause: unknown) => {
        if (controller.signal.aborted) return;
        // R5449000: every read of the kept snapshot follows R5186000 while the server loads it.
        void askAgain(cause).then((again) => {
          if (controller.signal.aborted) return;
          if (again) {
            setVersionsAttempt((n) => n + 1);
            return;
          }
          setMajor({ key, data: null, error: true });
          setFailures(withFailure("major", cause));
        });
      });
    return () => controller.abort();
  }, [majorRunning, mode, versionsAttempt]);

  // R4681001: the Hall of Fame's lists on the page's match type once its view is open; a pooled view is
  // no patch query, so it is open to everyone (R4677000) and sends no token.
  const wantHall = experimental && experimentalView === "hall";
  useEffect(() => {
    if (!wantHall) return;
    const key = `${mode}:${String(hallAttempt)}`;
    const controller = new AbortController();
    getHallOfFame({ mode, signal: controller.signal })
      .then((res) => {
        if (!controller.signal.aborted) setHall({ key, data: res, error: false });
      })
      .catch((cause: unknown) => {
        if (controller.signal.aborted) return;
        // R5449000: every read of the kept snapshot follows R5186000 while the server loads it.
        void askAgain(cause).then((again) => {
          if (controller.signal.aborted) return;
          if (again) {
            setHallAttempt((n) => n + 1);
            return;
          }
          setHall({ key, data: null, error: true });
          setFailures(withFailure("hall", cause));
        });
      });
    return () => controller.abort();
  }, [wantHall, mode, hallAttempt]);

  // R4673001: a card's details on the page's match type, face and patch (none asked for the newest patch).
  // R4678001: from the Experimental tab, which shows neither, on All and the newest patch.
  const detailsFace = experimental ? DEFAULT_FACE : face;
  const detailsPatch = experimental ? "" : patch;
  // R4680001: a play version's drill-down reads no patch's details.
  const detailsWanted = Boolean(cardDrillDownId) && drillDownVersion === null;
  const drillDownKey = `${cardDrillDownId ?? ""}:${mode}:${detailsFace}:${detailsPatch}:${String(drillDownAttempt)}`;
  const drillDownLoading = detailsWanted && drillDown?.key !== drillDownKey;
  const drillDownData = detailsWanted && drillDown?.key === drillDownKey ? drillDown.data : null;
  const drillDownError = detailsWanted && drillDown?.key === drillDownKey && drillDown.error;
  useEffect(() => {
    if (!cardDrillDownId || drillDownVersion !== null) return;
    const key = drillDownKey;
    const controller = new AbortController();
    getCardDrillDown(cardDrillDownId, {
      mode: mode ? mode : undefined,
      face: askedFace(detailsFace),
      patch: detailsPatch ? detailsPatch : undefined,
      token: statsToken(),
      signal: controller.signal,
    })
      .then((data) => {
        if (controller.signal.aborted) return;
        setDrillDown({ key, data, error: false });
      })
      .catch((cause: unknown) => {
        if (controller.signal.aborted) return;
        // R5449000: every read of the kept snapshot follows R5186000 while the server loads it.
        void askAgain(cause).then((again) => {
          if (controller.signal.aborted) return;
          if (again) {
            setDrillDownAttempt((n) => n + 1);
            return;
          }
          setDrillDown({ key, data: null, error: true });
          setFailures(withFailure("details", cause));
        });
      });

    return () => controller.abort();
  }, [cardDrillDownId, drillDownVersion, mode, detailsFace, detailsPatch, drillDownKey]);

  // The drill-down is a modal like the client's others (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, B25), drawn through
  // Dialog.tsx (R3221000), whose keys close it and keep Tab inside, and Back too (R2127000). The control
  // that opened it is kept when it is pressed, not read off the focus, which a click on a button does
  // not move in every browser, and has the focus back once it closes.
  const drillDownOpener = useRef<HTMLElement | null>(null);
  const drillDownOpen = Boolean(cardDrillDownId);

  // #8886: one function for the life of the page, so a memoized table row is not redrawn for a new one.
  const openDrillDown = useCallback((id: string, opener: HTMLElement): void => {
    drillDownOpener.current = opener;
    setCardDrillDownId(id);
    setDrillDownVersion(null);
    setExtended(null);
  }, []);
  // R4679001: an output row opens its card in the same dialog, its details shown. The row is gone with the panel, so
  // the focus moves to the Extended statistics toggle, which the new card keeps, and still comes back to whatever opened
  // the dialog once it closes.
  const extendedToggle = useRef<HTMLButtonElement | null>(null);
  const openOutput = (id: string): void => {
    extendedToggle.current?.focus({ preventScroll: true });
    setCardDrillDownId(id);
    setDrillDownVersion(null);
    setExtended(null);
  };
  const closeDrillDown = (): void => {
    setCardDrillDownId(null);
    setDrillDownVersion(null);
    setExtended(null);
  };

  useEffect(() => {
    if (drillDownOpen) return;
    const opener = drillDownOpener.current;
    if (opener !== null && opener.isConnected) opener.focus({ preventScroll: true });
  }, [drillDownOpen]);

  // R3022000: the field and band the tiers are read against; absent from a server deployed before them.
  const tiers = cardStatsData?.tiers;

  const setsSince = setsData ? previousPatchOf(setsData)?.name : undefined;
  const setsMinSample = setsData?.minSample ?? CARD_STATS_MIN_SAMPLE;
  const sets = useMemo(() => (setsData ? setRows(setsData.cards, setsMinSample) : []), [setsData, setsMinSample]);
  const setLeaders = useMemo(() => leaders(sets), [sets]);
  const setChanges = useMemo(
    () => changes(sets, setsPrevious ? setRows(setsPrevious.cards, setsPrevious.minSample) : []),
    [sets, setsPrevious],
  );

  const keywordOptions = useMemo(() => {
    const present = new Set<KeywordKind>();
    for (const [id, def] of Object.entries(catalog())) {
      if (def.token) continue;
      for (const kind of keywordKinds(id)) {
        present.add(kind);
      }
    }
    return KEYWORD_KINDS.filter((kind) => present.has(kind));
  }, []);

  // R5033000, R5479000: Cards offers neither Date nor Iteration, so it reads either as Adjusted in the retained
  // direction, as Tokens does; the state keeps the unavailable key for the address and Experimental.
  const cardsCol: Exclude<SortColumn, "date" | "iteration"> = sortCol === "date" || sortCol === "iteration" ? DEFAULT_SORT : sortCol;
  const handleSort = (col: SortColumn) => {
    if (cardsCol === col) {
      setSortDir((prev) => (prev === "asc" ? "desc" : "asc"));
    } else {
      setSortCol(col);
      setSortDir(defaultDirection(col));
    }
  };

  // R4678001: Running sorts by it too; R5036000 adds Decisiveness, R5033000 Date and R5479000 Iteration.
  const runningSort = runningSortOf(sortCol, sortDir);
  const sortCreatedBy = (next: CreatedSort): void => {
    setSortCol(next.col);
    setSortDir(next.dir);
  };

  // The cards the shared filters keep, before any sort.
  const unsortedCards = useMemo(() => {
    if (!cardStatsData) return [];
    let list = [...cardStatsData.cards];

    if (search.trim()) {
      list = list.filter((c) => matchesSearch(c, search));
    }

    if (keywordFilter) {
      list = list.filter((c) => keywordKinds(c.id).includes(keywordFilter as KeywordKind));
    }
    // R5694002: the traits that are on, any one of them, ANDed with the filters above.
    return list.filter((c) => matchesTraits(c, traitFilter));
  }, [cardStatsData, search, keywordFilter, traitFilter]);

  const sortCards = useCallback(
    (cards: readonly CardRow[], cardsCol: Exclude<SortColumn, "date" | "iteration">, sortDir: SortDirection) => {
      const list = [...cards];
      const flip = sortDir === "desc" ? -1 : 1;
      const language = locale === "en" ? undefined : locale;
      const compareNames = (a: { id: string; name: string }, b: { id: string; name: string }): number =>
        shownName(a.id, a.name).localeCompare(shownName(b.id, b.name), language);
      list.sort((a, b) => {
        if (cardsCol === "tier") {
          // R3022000: by tier, S first descending; a card without one after those with one, then by its adjusted rate.
          if (a.hasEnoughGames && !b.hasEnoughGames) return -1;
          if (!a.hasEnoughGames && b.hasEnoughGames) return 1;
          const aRank = tierRank(a.tier);
          const bRank = tierRank(b.tier);
          if (aRank >= 0 && bRank < 0) return -1;
          if (aRank < 0 && bRank >= 0) return 1;
          if (aRank !== bRank) return (aRank - bRank) * flip;
          // R3184001: within a tier, by how much of the card's range is in it, a card with no range after; then by its adjusted rate.
          const aFit = cardTierFit(a, tiers);
          const bFit = cardTierFit(b, tiers);
          if (aFit !== null && bFit === null) return -1;
          if (aFit === null && bFit !== null) return 1;
          if (aFit !== null && bFit !== null && aFit !== bFit) return (aFit - bFit) * flip;
          const aRate = a.adjustedWinRate ?? null;
          const bRate = b.adjustedWinRate ?? null;
          if (aRate !== null && bRate !== null && aRate !== bRate) return (aRate - bRate) * flip;
        } else if (cardsCol === "adjustedWinRate" || cardsCol === "decisiveness") {
          // R2777000: a card with no adjusted rate (nothing seen, or never unseen) sorts after those with one;
          // R4552001: Decisiveness sorts the same way.
          if (a.hasEnoughGames && !b.hasEnoughGames) return -1;
          if (!a.hasEnoughGames && b.hasEnoughGames) return 1;
          const aRate = (cardsCol === "decisiveness" ? a.decisiveness : a.adjustedWinRate) ?? null;
          const bRate = (cardsCol === "decisiveness" ? b.decisiveness : b.adjustedWinRate) ?? null;
          if (aRate !== null && bRate === null) return -1;
          if (aRate === null && bRate !== null) return 1;
          if (aRate !== null && bRate !== null && aRate !== bRate) {
            return (aRate - bRate) * flip;
          }
        } else if (cardsCol === "winRate") {
          if (a.hasEnoughGames && !b.hasEnoughGames) return -1;
          if (!a.hasEnoughGames && b.hasEnoughGames) return 1;
          // R8229000: a token has none: last either way.
          if (a.winRate !== null && b.winRate === null) return -1;
          if (a.winRate === null && b.winRate !== null) return 1;
          if (a.winRate !== null && b.winRate !== null && a.winRate !== b.winRate) {
            return (a.winRate - b.winRate) * flip;
          }
        } else if (cardsCol === "aiCompetence") {
          // R7324001: a card with no AI competence (fused or crafted) sorts last either way.
          const aRate = competencePercent(a.id);
          const bRate = competencePercent(b.id);
          if (aRate !== null && bRate === null) return -1;
          if (aRate === null && bRate !== null) return 1;
          if (aRate !== null && bRate !== null && aRate !== bRate) return (aRate - bRate) * flip;
        } else if (cardsCol === "games") {
          if (a.games !== b.games) return (a.games - b.games) * flip;
        } else if (cardsCol === "playRate") {
          if (a.playRate !== null && b.playRate === null) return -1;
          if (a.playRate === null && b.playRate !== null) return 1;
          if (a.playRate !== null && b.playRate !== null && a.playRate !== b.playRate) return (a.playRate - b.playRate) * flip;
        } else if (cardsCol === "name") {
          const diff = compareNames(a, b);
          if (diff !== 0) return diff * flip;
        }
        return a.games - b.games || compareNames(a, b);
      });

      return list;
    },
    [locale, tiers],
  );
  const filteredCards = useMemo(() => sortCards(unsortedCards, cardsCol, sortDir), [sortCards, unsortedCards, cardsCol, sortDir]);
  // R5033000: Date ties take Adjusted's default order whatever Date's direction. R5479000: Iteration ties keep the
  // server's order, so that sort takes the filtered cards before any Cards-tab sort.
  const rowsInput = useMemo(
    () =>
      sortCol === "iteration"
        ? unsortedCards
        : sortCol === "date"
          ? sortCards(unsortedCards, DEFAULT_SORT, defaultDirection(DEFAULT_SORT))
          : filteredCards,
    [sortCol, sortCards, unsortedCards, filteredCards],
  );

  // R2089000, R4083000, R8229000: the Created cards as rows, `filteredCards` staying what Experimental reads.
  // #8886: built before they are filtered, so a keystroke keeps each row's object and redraws none that stays.
  const createdRows = useMemo<CardRow[]>(
    () => (cardStatsData?.created ?? []).map((card) => ({ ...card, winRate: null, playRate: null, created: true })),
    [cardStatsData],
  );
  const tokenRows = useMemo(
    () =>
      createdRows.filter(
        (card) =>
          matchesSearch(card, search) &&
          (!keywordFilter || keywordKinds(card.id).includes(keywordFilter as KeywordKind)) &&
          matchesTraits(card, traitFilter),
      ),
    [createdRows, search, keywordFilter, traitFilter],
  );
  const listedCards = useMemo(
    () =>
      tokensMode === "hide"
        ? filteredCards
        : sortCards(tokensMode === "only" ? tokenRows : [...unsortedCards, ...tokenRows], cardsCol, sortDir),
    [tokensMode, filteredCards, sortCards, tokenRows, unsortedCards, cardsCol, sortDir],
  );
  // R4552001: the header's typical Decisiveness, the Created field's while only tokens are listed.
  const typicalDecisiveness = decisivenessText(tokensMode === "only" ? tiers?.created?.decisiveness : tiers?.decisiveness);

  // R4678001: the cards the Cards tab lists under the shared filters, each on its live play version. R5040000: Major
  // patch running reads the cut table, Historical and the other views the whole one.
  const experimentalData = majorRunning ? majorData : versionsData;
  const experimentalError = majorRunning ? majorError : versionsError;
  // R8230000: under the Tokens group, the deck cards' rows, the tokens' (each a Created card the Cards tab's Show lists,
  // on the server's marked play versions, so a deck card's Created copy adds none) or both; an older server's
  // unmarked rows are deck cards'.
  const tokensJoined = useCallback(
    <Row,>(join: (cards: readonly CardRow[], versions: readonly PublicPlayVersion[]) => Row[], versions: readonly PublicPlayVersion[]): Row[] => {
      const deck = tokensMode === "only" ? [] : join(rowsInput, versions.filter((version) => version.token !== true));
      const made = tokensMode === "hide" ? [] : join(tokenRows, versions.filter((version) => version.token === true));
      return [...deck, ...made];
    },
    [tokensMode, rowsInput, tokenRows],
  );
  const running = useMemo(
    () => (experimentalData ? tokensJoined(runningRows, experimentalData.versions) : []),
    [tokensJoined, experimentalData],
  );
  // R8230000: the header's typical Decisiveness, the token rows' field's while only tokens are listed.
  const experimentalTypical = tokensMode === "only" ? experimentalData?.createdDecisiveness : experimentalData?.decisiveness;

  // R4680000: each old version's definition, from its catalog once a row on screen or its drill-down asks for it; a
  // live one's is the catalog's own.
  const { snapshots: versionSnapshots, need: needSnapshot } = useVersionSnapshots();
  const readVersion = useCallback(
    (version: PublicPlayVersion): VersionRead | undefined => {
      const snapshot = version.live ? catalog() : versionSnapshots.get(version.last);
      if (snapshot === undefined) return undefined;
      const def = snapshot?.[version.card];
      return snapshot === null || def === undefined ? null : { def, names: snapshot };
    },
    [versionSnapshots],
  );
  const needVersion = useCallback(
    (version: PublicPlayVersion): void => {
      if (!version.live) needSnapshot(version.last);
    },
    [needSnapshot],
  );
  const versionById = useMemo(() => new Map((versionsData?.versions ?? []).map((version) => [version.id, version])), [versionsData]);
  // R4680000: every play version of the cards the Cards tab lists, or the closed ones alone.
  const versionsShown = useMemo(
    () =>
      versionsData
        ? tokensJoined(
            (cards, versions) =>
              versionRows(cards, versions, pastOnly, (version) => {
                const read = readVersion(version);
                return read === undefined ? undefined : (read?.def ?? null);
              }),
            versionsData.versions,
          )
        : [],
    [tokensJoined, versionsData, pastOnly, readVersion],
  );
  // R4681001: whether the Hall of Fame's four lists are all empty.
  const hallEmpty =
    hallData !== null &&
    (["broken", "nerfed", "buffed", "changed"] as const).every((key) => hallData[key].length === 0);
  const versionFaceOf = (id: string): ReactNode => {
    const version = versionById.get(id);
    if (version === undefined) return null;
    if (version.live) return gridFaceOf(version.card);
    const read = readVersion(version);
    return read ? <StatsVersionGridFace def={read.def} /> : null;
  };
  const versionDefOf = (id: string): CardDef | null => {
    const version = versionById.get(id);
    const read = version === undefined ? null : readVersion(version);
    return read?.def ?? null;
  };
  const openVersion = useCallback(
    (id: string, opener: HTMLElement): void => {
      const version = versionById.get(id);
      if (version === undefined) return;
      drillDownOpener.current = opener;
      setCardDrillDownId(version.card);
      setDrillDownVersion(version.first);
      setExtended(null);
    },
    [versionById],
  );
  // R4681001: a Hall of Fame entry side's face from its own catalog, as the drill-down draws it; the
  // version's name stands in for it until that catalog loads.
  const hallFaceOf = (version: PublicPlayVersion): ReactNode => {
    const read = readVersion(version);
    return read ? (
      <span className="hall-face-card">
        <PatchFace def={read.def} face="base" />
      </span>
    ) : (
      <span className="hall-face-card hall-face-card--empty">{version.name}</span>
    );
  };
  const hallNeedOf = (version: PublicPlayVersion): string | undefined =>
    version.live || readVersion(version) ? undefined : version.last;
  // R4680001: the open play version, and its card's versions either side of it.
  const versionsOfOpen = cardDrillDownId && versionsData ? versionsData.versions.filter((version) => version.card === cardDrillDownId) : [];
  const openAt = versionsOfOpen.findIndex((version) => version.first === drillDownVersion);
  const openPlayVersion = versionOpen && openAt >= 0 ? versionsOfOpen[openAt] : undefined;


  const drillDownDef = cardDrillDownId ? catalog()[cardDrillDownId] : undefined;
  // #4511: built once per card, so a keystroke elsewhere on the page never rebuilds the open drill-down's faces.
  const drillDownFace = useMemo(
    () => (drillDownDef ? faceModelIn({ defId: drillDownDef.id, def: drillDownDef, radiant: false }, locale) : null),
    [drillDownDef, locale],
  );
  const drillDownRadiantFace = useMemo(
    () =>
      drillDownDef && drillDownRadiant ? faceModelIn({ defId: drillDownDef.id, def: drillDownDef, radiant: true }, locale) : null,
    [drillDownDef, drillDownRadiant, locale],
  );
  // R4673001: the open card's face line, never the card before's while its details load or after they fail;
  // none from a server deployed before it.
  const drillDownFaces = drillDownLoading || drillDownError ? undefined : drillDownData?.faces;
  const drillDownTokens = drillDownDef ? tokensOf(drillDownDef) : [];
  // R4676001: the panel's sections the open card has, Choices only when it offers a choice, R4679001 Outputs only when
  // it made or offered a card or its text names a token, R5692000 Outcomes only when it rolled an outcome; the one
  // shown is the one asked for, or the first the card has.
  const drillDownVariants = drillDownLoading || drillDownError ? [] : (drillDownData?.variants ?? []);
  const drillDownOutputs = drillDownLoading || drillDownError ? [] : (drillDownData?.outputs ?? []);
  const drillDownRolled = drillDownLoading || drillDownError ? [] : (drillDownData?.rolled ?? []);
  const extendedSections = EXTENDED_SECTIONS.filter((section) => {
    switch (section) {
      case "choices":
        return drillDownVariants.length > 0;
      // R5692000: Outputs for what the card made or offered, or a token its text names; Outcomes for what it rolled
      // or (R8850003) its definition says it rolls.
      case "outputs":
        return drillDownOutputs.length > 0 || drillDownTokens.length > 0;
      case "outcomes":
        return drillDownRolled.length > 0 || (!drillDownLoading && !drillDownError && drillDownData?.rollsOutcomes === true);
      case "faces":
        return drillDownFaces !== undefined;
    }
  });
  const extendedShown = extended !== null && extendedSections.includes(extended) ? extended : extendedSections[0];
  // R3887000: every card its text names, for the breakdown's Reference cards while Plain text is on.
  const drillDownRefs = drillDownDef ? referencesOf(catalog(), drillDownDef) : [];

  // R4279001: the Cards tab's filters: the search, the set, rarity and cost the read asks for, the match type,
  // and the keyword, which the token rows read too (R4083000, R8229000).
  const cardFilters = (): ReactElement => (
    <div className="stats-filter-row">
      <input
        type="search"
        className="stats-search-input"
        data-testid={statsTestid.searchInput}
        placeholder={t("Search card by name or id…")}
        aria-label={t("Search card by name or id…")}
        value={search}
        onChange={(e) => setSearch(e.target.value)}
      />

      <select
        className="stats-select"
        value={setFilter}
        onChange={(e) => setSetFilter(e.target.value)}
        aria-label={t("Filter by set")}
      >
        <option value="">{t("All sets")}</option>
        {/* R1420: every set that ships, and only those. The server compares the value with each card's set, case folded. */}
        {SHIPPED_SETS.map((set) => (
          <option key={set} value={set.toLowerCase()}>
            {t(set)}
          </option>
        ))}
      </select>

      <select
        className="stats-select"
        value={rarityFilter}
        onChange={(e) => setRarityFilter(e.target.value)}
        aria-label={t("Filter by rarity")}
      >
        <option value="">{t("All rarities")}</option>
        <option value="Common">{t("Common")}</option>
        <option value="Rare">{t("Rare")}</option>
        <option value="Epic">{t("Epic")}</option>
        <option value="Legendary">{t("Legendary")}</option>
        <option value="Mythic">{t("Mythic")}</option>
      </select>

      <select
        className="stats-select"
        value={costFilter}
        onChange={(e) => setCostFilter(e.target.value)}
        aria-label={t("Filter by cost")}
      >
        <option value="">{t("All costs")}</option>
        {COST_FILTERS.map((cost) => (
          // R5694000: the X-cost cards, which 0 no longer lists
          <option key={cost} value={cost}>
            {cost === COST_X ? "X" : cost === "6" ? "6+" : cost}
          </option>
        ))}
      </select>
    </div>
  );

  // R3324003: how the cards show, one row of labelled groups; R4083000, R4678001, R4680000: the Tokens, Running and
  // Versions tabs too, with their own sorts. R4681001: the Hall of Fame keeps only Advanced.
  const cardOptions = (shown: "cards" | "running" | "versions" | "hall"): ReactElement => {
    const offered: readonly SortColumn[] = shown === "cards" ? SORT_COLUMNS : RUNNING_SORT_COLUMNS;
    const columns = dev ? offered : offered.filter((col) => !DEV_SORT_COLUMNS.includes(col));
    const sortShown = shown === "cards" ? cardsCol : runningSort.col;
    return (
      <div className="stats-options">
        {shown !== "hall" && (
          <div className="stats-sort">
            <span className="stats-sort-label" id="stats-sort-label">
              {t("Sort")}
            </span>
            <select
              className="stats-select"
              aria-labelledby="stats-sort-label"
              data-testid={statsTestid.sortSelect}
              value={sortShown}
              onChange={(e) => {
                const next = e.target.value as SortColumn;
                setSortCol(next);
                setSortDir(defaultDirection(next));
              }}
            >
              {columns.map((col) => (
                <option key={col} value={col}>
                  {t(SORT_LABELS[col])}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="stats-sort-dir"
              data-testid={statsTestid.sortDir}
              aria-label={sortDir === "asc" ? t("Ascending; switch to descending") : t("Descending; switch to ascending")}
              title={sortDir === "asc" ? t("Ascending") : t("Descending")}
              onClick={() => setSortDir((d) => (d === "asc" ? "desc" : "asc"))}
            >
              {sortDir === "asc" ? "↑" : "↓"}
            </button>
          </div>
        )}

        {shown !== "hall" && (
          <div className="stats-view-toggle">
            <span className="stats-sort-label" aria-hidden="true">
              {t("View")}
            </span>
            {/* R7324002: a one-of choice */}
            <Segmented
              label={t("View")}
              className="stats-segmented"
              value={view}
              onChange={setView}
              options={[
                { value: "table", label: t("Table"), testId: statsTestid.viewTable, className: "stats-view-btn" },
                { value: "grid", label: t("Grid"), testId: statsTestid.viewGrid, className: "stats-view-btn" },
              ]}
            />
          </div>
        )}

        {/* R4680000: the closed versions alone, an on/off switch (R7324002) */}
        {shown === "versions" && (
          <StatsSwitch
            on={pastOnly}
            onToggle={() => setPastOnly((only) => !only)}
            label={t("Past versions only")}
            testId={statsTestid.versionsPastOnly}
          />
        )}

        {/* R7324000: a dev account's other controls */}
        {dev && (
          <button
            type="button"
            className="stats-advanced-toggle"
            data-testid={statsTestid.advancedToggle}
            aria-expanded={advancedOpen}
            aria-controls={advancedId}
            aria-label={
              !advancedOpen && advancedCount > 0
                ? t("Advanced, {count} changed", { count: formatNumber(advancedCount) })
                : undefined
            }
            onClick={() => setAdvancedOpen(!advancedOpen)}
          >
            {t("Advanced")}
            {!advancedOpen && advancedCount > 0 && (
              <span className="stats-advanced-count" data-testid={statsTestid.advancedCount} aria-hidden="true">
                {formatNumber(advancedCount)}
              </span>
            )}
            <span className="stats-advanced-chevron" aria-hidden="true" />
          </button>
        )}
      </div>
    );
  };

  // R7324000: a dev account's Advanced panel, grouped by purpose. R5694002: Traits, a card matching any on, as chips
  // that wrap (R7324002); R4673001: the Face, kept in the address; R2895000, R3887000: ranges and Plain text.
  const advancedPanel = (shown: "cards" | "running" | "versions" | "hall"): ReactElement | null => {
    if (!advancedOpen) return null;
    return (
      <section id={advancedId} className="stats-advanced" data-testid={statsTestid.advancedPanel} aria-label={t("Advanced")}>
        <div className="stats-advanced-group" role="group" aria-labelledby={`${advancedId}-filters`}>
          <span className="stats-sort-label" id={`${advancedId}-filters`}>
            {t("Filters")}
          </span>
          <div className="stats-advanced-controls">
            <select
              className="stats-select"
              value={keywordAsked}
              onChange={(e) => setKeywordFilter(e.target.value)}
              aria-label={t("Filter by keyword")}
            >
              <option value="">{t("All keywords")}</option>
              {keywordOptions.map((kind) => (
                <option key={kind} value={kind}>
                  {keywordName(kind)}
                </option>
              ))}
            </select>
            <select
              className="stats-select"
              data-testid={statsTestid.modeSelect}
              value={modeAsked}
              onChange={(e) => setMode(modeOf(new URLSearchParams({ mode: e.target.value })))}
              aria-label={t("Filter by match type")}
            >
              {MODES.map((known) => (
                <option key={known} value={known}>
                  {t(MODE_LABELS[known])}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="stats-advanced-group" role="group" aria-labelledby={`${advancedId}-traits`} data-testid={statsTestid.traitsRow}>
          <span className="stats-sort-label" id={`${advancedId}-traits`}>
            {t("Traits")}
          </span>
          <div className="stats-advanced-controls stats-chips">
            {TRAITS.map((trait) => {
              const on = traitsAsked.includes(trait);
              return (
                <button
                  key={trait}
                  type="button"
                  className="stats-chip"
                  data-testid={statsTestid.traitToggle}
                  data-trait={trait}
                  aria-pressed={on}
                  onClick={() =>
                    setTraitFilter((was) => TRAITS.filter((known) => (known === trait ? !was.includes(known) : was.includes(known))))
                  }
                >
                  {t(TRAIT_LABELS[trait])}
                </button>
              );
            })}
          </div>
        </div>

        {shown !== "hall" && (
          <div className="stats-advanced-group">
            <span className="stats-sort-label" aria-hidden="true">
              {t("Tokens")}
            </span>
            <div className="stats-advanced-controls">
              {/* R8229000: the cards made during a game, hidden, with the deck cards or alone; R8230000: Experimental's too */}
              <Segmented
                label={t("Tokens")}
                className="stats-segmented"
                value={tokensAsked}
                onChange={setTokens}
                options={TOKENS_MODES.map((known) => ({
                  value: known,
                  label: t(TOKENS_LABELS[known]),
                  testId: TOKENS_TESTIDS[known],
                  className: "stats-view-btn",
                }))}
              />
            </div>
          </div>
        )}

        {shown === "cards" && (
          <div className="stats-advanced-group">
            <span className="stats-sort-label" aria-hidden="true">
              {t("Face")}
            </span>
            <div className="stats-advanced-controls">
              {/* its segments carry their words alone (R3184000) */}
              <Segmented
                label={t("Face")}
                className="stats-segmented"
                value={faceAsked}
                onChange={setFace}
                options={[
                  { value: "all", label: t("All"), testId: statsTestid.faceAll, className: "stats-view-btn" },
                  { value: "normal", label: t("Normal"), testId: statsTestid.faceNormal, className: "stats-view-btn" },
                  { value: "radiant", label: t("Radiant"), testId: statsTestid.faceRadiant, className: "stats-view-btn" },
                ]}
              />
            </div>
          </div>
        )}

        <div className="stats-advanced-group" role="group" aria-labelledby={`${advancedId}-show`}>
          <span className="stats-sort-label" id={`${advancedId}-show`}>
            {t("Show")}
          </span>
          <div className="stats-advanced-controls">
            <StatsSwitch
              on={rangesAsked}
              onToggle={() => setShowRanges((on) => !on)}
              label={t("Show 95% ranges")}
              testId={statsTestid.rangesToggle}
            />
            {/* R3887000: every card as plain text, no face; the device keeps it, apart from Show card text */}
            {shown !== "hall" && <PlainTextButton shown={plainAsked.shown} onToggle={plainAsked.toggle} />}
          </div>
        </div>

        {/* The table's columns, each on or off on its own */}
        {view === "table" && shown !== "hall" && (
          <div className="stats-advanced-group" role="group" aria-labelledby={`${advancedId}-columns`}>
            <span className="stats-sort-label" id={`${advancedId}-columns`}>
              {t("Columns")}
            </span>
            <div className="stats-advanced-controls">
              <StatsSwitch
                on={colsAsked.games}
                onToggle={() => setVisibleCols((c) => ({ ...c, games: !c.games }))}
                label={t("Games")}
                testId={statsTestid.columnGames}
              />
              {shown === "cards" && (
                <StatsSwitch
                  on={colsAsked.decisiveness}
                  onToggle={() => setVisibleCols((c) => ({ ...c, decisiveness: !c.decisiveness }))}
                  label={t("Decisiveness")}
                  testId={statsTestid.columnDecisiveness}
                />
              )}
              {shown === "cards" && (
                <StatsSwitch
                  on={colsAsked.winRate}
                  onToggle={() => setVisibleCols((c) => ({ ...c, winRate: !c.winRate }))}
                  label={t("Win rate")}
                  testId={statsTestid.columnWinRate}
                />
              )}
              <StatsSwitch
                on={colsAsked.playRate}
                onToggle={() => setVisibleCols((c) => ({ ...c, playRate: !c.playRate }))}
                label={t("Play rate")}
                testId={statsTestid.columnPlayRate}
              />
            </div>
          </div>
        )}

        {/* R1994000: how the patch's games went, in the scrolling panel, not the fixed top (R1646000) */}
        {shown === "cards" && <GamesPanel patch={patch} mode={mode} />}

        <div className="stats-advanced-foot">
          {/* R5274000: a dev account's Fetch live */}
          <FetchLive dev={dev} />
          {advancedCount > 0 && (
            <button type="button" className="link-button" data-testid={statsTestid.advancedReset} onClick={resetAdvanced}>
              {t("Reset all")}
            </button>
          )}
        </div>
      </section>
    );
  };

  return (
    <CardDefsProvider defs={catalog()}>
      <div className="app-shell app-shell--wide tavern stats-page one-screen" data-testid={statsTestid.screen}>
        <header>
          <BackLink title={t("Statistics")}>
            {/* R3324001: the patch the game is on now, whichever patch the page shows */}
            <span className="stats-current-patch" data-testid={statsTestid.currentPatch}>
              {t("Current patch {patch}", { patch: currentVersion(patchList) })}
            </span>
            {/* R5481000: how long ago the server loaded the figures */}
            <LastUpdated />
            <CardTextButton shown={cardText.shown} onToggle={cardText.toggle} />
          </BackLink>
        </header>
        {games}

        {/* R4678000: the Experimental tab reads no patch: one line names what it shows in the patch bar's place */}
        {experimental && (
          <p className="stats-experimental-line" data-testid={statsTestid.experimentalLine}>
            {experimentalView === "versions"
              ? t("Every version of every card, each over the patches it was played on")
              : experimentalView === "hall"
                ? t("The most broken, nerfed, buffed and changed versions of all time")
                : experimentalView === "historical"
                  ? t("Every card's current version, over every patch since it last changed")
                  : t("Every card's current version, over this major's patches since it last changed")}
          </p>
        )}

        {/* R1973002, R3324000, R4674000: a tab for each offered patch; the arrows follow the tabs: left steps newer, right steps older */}
        {patchList.length > 0 && !experimental && (
          <nav ref={patchBar} className="stats-patch-bar" data-testid={statsTestid.patchBar} aria-label={t("Patches")}>
            <button
              type="button"
              className="stats-patch-step"
              data-testid={statsTestid.patchNext}
              disabled={nextWindow === null}
              aria-label={nextWindow ? t("Newer patch ({patch})", { patch: patchName(nextWindow) }) : t("Newer patch")}
              title={nextWindow ? t("Newer patch ({patch})", { patch: patchName(nextWindow) }) : t("Newer patch")}
              onClick={() => nextWindow && choosePatch(nextWindow)}
            >
              ←
            </button>
            <Segmented
              label={t("Patch")}
              className="stats-patch-tabs stats-segmented"
              value={shownPatch >= 0 ? patchTarget(patchList[shownPatch]!) : ""}
              onChange={(target) => {
                const chosen = patchList.find((window) => patchTarget(window) === target);
                if (chosen) choosePatch(chosen);
              }}
              options={pickable.map((window) => ({
                value: patchTarget(window),
                testId: statsTestid.patchTab,
                className: "stats-patch-tab",
                label: (
                  <>
                    <span className="stats-patch-tab-name">{patchName(window)}</span>
                    <span className="stats-patch-tab-games">
                      {patchGamesLabel(window.games, isCollecting(patchList, patchList.indexOf(window)))}
                    </span>
                  </>
                ),
              }))}
            />
            <button
              type="button"
              className="stats-patch-step"
              data-testid={statsTestid.patchPrevious}
              disabled={previousWindow === null}
              aria-label={previousWindow ? t("Older patch ({patch})", { patch: patchName(previousWindow) }) : t("Older patch")}
              title={previousWindow ? t("Older patch ({patch})", { patch: patchName(previousWindow) }) : t("Older patch")}
              onClick={() => previousWindow && choosePatch(previousWindow)}
            >
              →
            </button>
            {/* R4677001: one button at the bar's end opens the search through every patch the caller may read */}
            <button
              type="button"
              className="stats-patch-step stats-patch-search"
              data-testid={statsTestid.patchSearch}
              aria-label={t("Find a patch")}
              title={t("Find a patch")}
              aria-haspopup="dialog"
              onClick={() => setPatchSearchOpen(true)}
            >
              <FindPatchIcon />
            </button>
          </nav>
        )}
        {/* R4677000: the address named a patch the server keeps for dev accounts; the page shows the current one */}
        {patchRefused && !experimental && (
          <p className="stats-patch-refused" role="status" data-testid={statsTestid.patchRefused}>
            {olderPatchesLine()}
          </p>
        )}
        {patchSearchOpen && (
          <PatchSearch
            patches={patchList}
            shown={shownPatch}
            olderPatchesForDevs={cardStatsData?.olderPatchesForDevs === true}
            onPick={(window) => {
              setPatchSearchOpen(false);
              choosePatch(window);
            }}
            onClose={() => setPatchSearchOpen(false)}
          />
        )}

        {/* R7324000: no games tile (R661); one line names another collecting patch (R1367000, R3447000) */}
        {cardStatsData && !collecting && !experimental && collectedPatchName !== shownPatchName && (
          <p className="stats-collected-on" data-testid={statsTestid.collectedOn}>
            {t("Collected on patch {patch}", { patch: collectedPatchName })}
          </p>
        )}

        {/* R7324002: the page's places, as navigation tabs, not buttons */}
        <Tabs
          label={t("Statistics views")}
          idPrefix="stats"
          value={tab}
          onChange={setTab}
          className="one-screen__frame"
          tablistClassName="stats-tabs"
          tabClassName="stats-tab"
          panelAs="section"
          items={[
            {
              id: "cards",
              label: t("Cards"),
              testId: statsTestid.tabCards,
              panelClassName: "stats-panel one-screen__body",
              // R3324000: a patch still collecting its data shows no figures.
              panel: collecting ? (
                <CollectingNote patch={shownPatchName} previous={previousWindow} onPrevious={choosePatch} />
              ) : (
                <>
            {/* Filter controls */}
            <div className="stats-filter-bar">
              {cardFilters()}
              {cardOptions("cards")}
              {advancedPanel("cards")}
            </div>

            {/* Table or Grid */}
            {cardStatsLoading ? (
              <>
                <StatsLoadProgress carryRef={cardLoadCarry} />
                <Skeleton variant={view === "grid" ? "grid" : "table"} label={t("Loading card statistics…")} />
              </>
            ) : cardStatsError ? (
              <LoadFailed
                what={t("The card statistics didn't load.")}
                failure={failures.cards}
                testId={statsTestid.cardsFailed}
                onRetry={() => setCardStatsAttempt((n) => n + 1)}
              />
            ) : listedCards.length === 0 ? (
              tokensEmpty
            ) : view === "grid" ? (
              <VirtualGrid
                keys={listedCards.map(rowKey)}
                testid={statsTestid.cardsGrid}
                plain={plain.shown}
                ranges={showRanges}
                holdOpen={drillDownOpen}
                figures={`${locale}|${String(showRanges)}|${String(visibleCols.decisiveness)}|${String(visibleCols.winRate)}`}
                dataOf={(at) => ({ "data-card-id": listedCards[at]?.id })}
                render={(at) => {
                  const card = listedCards[at];
                  if (card === undefined) return null;
                  const plainCard = plain.shown ? plainCardOf(card.id) : null;

                  return (
                    <>
                      <button
                        type="button"
                        className={`stats-grid-card${plainCard === null ? "" : " stats-grid-card--plain"}`}
                        onClick={(e) => openDrillDown(card.id, e.currentTarget)}
                        aria-label={shownName(card.id, card.name)}
                      >
                        {plainCard ?? <StatsGridFace defId={card.id} />}
                        {isFromBefore(card.window) && <FromBefore />}
                      </button>
                      <dl className="stats-grid-figures">
                        <dt>{t("Tier")}</dt>
                        <dd data-figure="tier">
                          <TierChip tier={card.hasEnoughGames ? card.tier : null} testid={statsTestid.tierCell} />
                          {showRanges && <TierFitText fit={cardTierFit(card, tiers)} />}
                        </dd>
                        <dt>{t("Adjusted")}</dt>
                        <dd data-figure="adjusted">
                          {card.hasEnoughGames ? adjustedText(card.adjustedWinRate) : "—"}
                          {showRanges && card.hasEnoughGames && (
                            <RangeText low={card.adjustedLow} high={card.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
                          )}
                        </dd>
                        {visibleCols.decisiveness && (
                          <>
                            <dt>{t("Decisiveness")}</dt>
                            <dd data-figure="decisiveness">{card.hasEnoughGames ? decisivenessText(card.decisiveness) : t("not enough games")}</dd>
                          </>
                        )}
                        {visibleCols.winRate && (
                          <>
                            <dt>{t("Win rate")}</dt>
                            <dd data-figure="winrate">
                              {card.created === true
                                ? "—"
                                : card.hasEnoughGames && card.winRate !== null
                                  ? `${Math.round(card.winRate * 100)}%`
                                  : t("not enough games")}
                              {showRanges && card.hasEnoughGames && card.winRate !== null && (
                                <RangeText low={card.winRateLow} high={card.winRateHigh} digits={WIN_RATE_RANGE_DIGITS} testid={statsTestid.winRateRange} />
                              )}
                            </dd>
                          </>
                        )}
                        {/* R7324001 */}
                        <dt>{t("AI competence")}</dt>
                        <dd data-testid={statsTestid.aiCompetenceCell} title={competenceTitle(competenceOf(card.id))}>
                          {competenceText(competenceOf(card.id))}
                        </dd>
                        <dt>{t("Games")}</dt>
                        <dd>{formatNumber(card.games)}</dd>
                      </dl>
                    </>
                  );
                }}
              />
            ) : (
              <TableScroll labeledBy="stats-tab-cards">
                <table className="stats-table" data-testid={statsTestid.cardsTable}>
                  <thead>
                    <tr>
                      {visibleCols.thumbnail && <th className="stats-th stats-th--thumb" scope="col">{t("Card")}</th>}
                      <th
                        scope="col"
                        className="stats-th stats-th--sortable"
                        aria-sort={cardsCol === "name" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                        onClick={() => handleSort("name")}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            handleSort("name");
                          }
                        }}
                        tabIndex={0}
                      >
                        {t("Name")} {cardsCol === "name" && (sortDir === "asc" ? "↑" : "↓")}
                      </th>
                      {visibleCols.games && (
                        <th
                          scope="col"
                          className="stats-th stats-th--sortable"
                          aria-sort={cardsCol === "games" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                          onClick={() => handleSort("games")}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              handleSort("games");
                            }
                          }}
                          tabIndex={0}
                        >
                          {t("Games")} {cardsCol === "games" && (sortDir === "asc" ? "↑" : "↓")}
                        </th>
                      )}
                      <th
                        scope="col"
                        className="stats-th stats-th--sortable"
                        title={tierMeaning()}
                        aria-sort={cardsCol === "tier" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                        onClick={() => handleSort("tier")}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            handleSort("tier");
                          }
                        }}
                        tabIndex={0}
                      >
                        {t("Tier")} {cardsCol === "tier" && (sortDir === "asc" ? "↑" : "↓")}
                      </th>
                      <th
                        scope="col"
                        className="stats-th stats-th--sortable"
                        title={adjustedMeaning()}
                        aria-sort={cardsCol === "adjustedWinRate" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                        onClick={() => handleSort("adjustedWinRate")}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            handleSort("adjustedWinRate");
                          }
                        }}
                        tabIndex={0}
                      >
                        {t("Adjusted")} {cardsCol === "adjustedWinRate" && (sortDir === "asc" ? "↑" : "↓")}
                      </th>
                      {visibleCols.decisiveness && (
                        <th
                          scope="col"
                          className="stats-th stats-th--sortable"
                          title={decisivenessMeaning(typicalDecisiveness)}
                          aria-sort={cardsCol === "decisiveness" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                          onClick={() => handleSort("decisiveness")}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              handleSort("decisiveness");
                            }
                          }}
                          tabIndex={0}
                        >
                          {t("Decisiveness")} {cardsCol === "decisiveness" && (sortDir === "asc" ? "↑" : "↓")}
                        </th>
                      )}
                      {visibleCols.winRate && (
                        <th
                          scope="col"
                          className="stats-th stats-th--sortable"
                          aria-sort={cardsCol === "winRate" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                          onClick={() => handleSort("winRate")}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              handleSort("winRate");
                            }
                          }}
                          tabIndex={0}
                        >
                          {t("Win rate")} {cardsCol === "winRate" && (sortDir === "asc" ? "↑" : "↓")}
                        </th>
                      )}
                      {/* R7324001: the module's figure, sortable */}
                      <th
                        scope="col"
                        className="stats-th stats-th--sortable"
                        data-testid={statsTestid.aiCompetenceHeader}
                        title={competenceTitle(null)}
                        aria-sort={cardsCol === "aiCompetence" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                        onClick={() => handleSort("aiCompetence")}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            handleSort("aiCompetence");
                          }
                        }}
                        tabIndex={0}
                      >
                        {t("AI competence")} {cardsCol === "aiCompetence" && (sortDir === "asc" ? "↑" : "↓")}
                      </th>
                      {visibleCols.playRate && (
                        <th
                          scope="col"
                          className="stats-th stats-th--sortable"
                          aria-sort={cardsCol === "playRate" ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
                          onClick={() => handleSort("playRate")}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              handleSort("playRate");
                            }
                          }}
                          tabIndex={0}
                        >
                          {t("Play rate")} {cardsCol === "playRate" && (sortDir === "asc" ? "↑" : "↓")}
                        </th>
                      )}
                    </tr>
                  </thead>
                  <tbody>
                    {listedCards.map((card) => (
                      <CardTableRow
                        key={rowKey(card)}
                        card={card}
                        columns={visibleCols}
                        showRanges={showRanges}
                        tiers={tiers}
                        plain={plain.shown}
                        onOpen={openDrillDown}
                      />
                    ))}
                  </tbody>
                </table>
              </TableScroll>
            )}
            {!cardStatsLoading && !cardStatsError && listedCards.length > 0 && view === "table" && (
              <ul className="stats-sample-hint stats-cards-legend" data-testid={statsTestid.cardsLegend}>
                <li data-testid={statsTestid.cardsLegendTier}>
                  <strong>{t("Tier")}:</strong> {tierMeaning()}
                </li>
                <li data-testid={statsTestid.cardsLegendAdjusted}>
                  <strong>{t("Adjusted")}:</strong> {adjustedMeaning()}
                </li>
                {visibleCols.decisiveness && (
                  <li data-testid={statsTestid.cardsLegendDecisiveness}>{decisivenessMeaning(typicalDecisiveness)}</li>
                )}
              </ul>
            )}
          </>
        ),
      },
      {
        id: "sets",
        label: t("Sets"),
        testId: statsTestid.tabSets,
        panelClassName: "stats-panel one-screen__body",
        // R3324000: a patch still collecting its data has no sets to show.
        panel: collecting ? (
          <CollectingNote patch={shownPatchName} previous={previousWindow} onPrevious={choosePatch} />
        ) : (
          <>
            {setsError ? (
              <LoadFailed
                what={t("The set statistics didn't load.")}
                failure={failures.sets}
                testId={statsTestid.setsFailed}
                retryTestId={statsTestid.setsRetry}
                onRetry={() => setSetsAttempt((attempt) => attempt + 1)}
              />
            ) : setsData === null ? (
              <Skeleton variant="table" label={t("Loading set statistics…")} />
            ) : sets.length === 0 ? (
              <EmptyState text={t("No games on patch {patch} yet.", { patch: setsData.patch })} />
            ) : (
              <>
                <section className="stats-summary-tiles stats-sets-leaders" data-testid={statsTestid.setsLeaders} aria-label={t("Best sets")}>
                  <div className="stats-summary-tile">
                    <span className="stats-summary-label">{t("Highest win rate")}</span>
                    <span className="stats-summary-value">{setLeaders.pooled ? t(setLeaders.pooled) : "—"}</span>
                  </div>
                  <div className="stats-summary-tile">
                    <span className="stats-summary-label">{t("Highest mean card")}</span>
                    <span className="stats-summary-value">{setLeaders.mean ? t(setLeaders.mean) : "—"}</span>
                  </div>
                  <div className="stats-summary-tile">
                    <span className="stats-summary-label">{t("Highest median card")}</span>
                    <span className="stats-summary-value">{setLeaders.median ? t(setLeaders.median) : "—"}</span>
                  </div>
                </section>
                <TableScroll labeledBy="stats-tab-sets">
                  <table className="stats-table" data-testid={statsTestid.setsTable}>
                    <thead>
                      <tr>
                        <th scope="col" className="stats-th">{t("Set")}</th>
                        <th scope="col" className="stats-th">{t("Cards")}</th>
                        <th scope="col" className="stats-th">{t("Card-games")}</th>
                        <th scope="col" className="stats-th">{t("Win rate")}</th>
                        <th scope="col" className="stats-th">{t("Mean")}</th>
                        <th scope="col" className="stats-th">{t("Median")}</th>
                        <th scope="col" className="stats-th">
                          {setsSince ? t("Since {patch}", { patch: setsSince }) : t("Change")}
                        </th>
                        <th scope="col" className="stats-th">{t("Best card")}</th>
                        <th scope="col" className="stats-th">{t("Worst card")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {sets.map((row) => {
                        // Rounded first, so a change too small to show reads 0.0% and takes no color.
                        const changed = setChanges.get(row.set);
                        const change = changed === undefined ? undefined : Number(changed.toFixed(SET_STATS_DIGITS + PERCENT_PLACES));
                        const cardCell = (card: RatedCard | null): ReactNode =>
                          card === null ? (
                            <span className="stats-not-enough">{t("not enough games")}</span>
                          ) : (
                            <button
                              type="button"
                              className="link-button stats-card-name-link"
                              onClick={(e) => openDrillDown(card.id, e.currentTarget)}
                            >
                              {shownName(card.id, card.name)} <span className="stats-sample-hint">{setPercent(card.winRate)}</span>
                            </button>
                          );
                        return (
                          <tr key={row.set} className="stats-tr" data-set={row.set}>
                            <th scope="row" className="stats-td stats-td--name">
                              {t(row.set)}
                              {row.set === setLeaders.pooled && (
                                <span className="stats-sets-leader" aria-hidden="true">
                                  {" "}<Icon name="star" />
                                </span>
                              )}
                            </th>
                            <td className="stats-td">
                              {formatNumber(row.rated)}
                              {row.rated !== row.cards && (
                                <span className="stats-sample-hint"> {t("of {cards}", { cards: formatNumber(row.cards) })}</span>
                              )}
                            </td>
                            <td className="stats-td">{formatNumber(row.games)}</td>
                            <td className="stats-td stats-td--winrate">
                              {row.pooled === null ? (
                                "—"
                              ) : (
                                <>
                                  <span className="stats-winrate-text">{setPercent(row.pooled)}</span>
                                  {row.error !== null && (
                                    <span className="stats-sample-hint"> ±{setPercent(row.error)}</span>
                                  )}
                                </>
                              )}
                            </td>
                            <td className="stats-td">{row.mean === null ? "—" : setPercent(row.mean)}</td>
                            <td className="stats-td">{row.median === null ? "—" : setPercent(row.median)}</td>
                            <td className="stats-td">
                              {change === undefined ? (
                                "—"
                              ) : (
                                <span className={`stats-sets-change stats-sets-change--${change > 0 ? "up" : change < 0 ? "down" : "flat"}`}>
                                  {setPercent(change, true)}
                                </span>
                              )}
                            </td>
                            <td className="stats-td">{cardCell(row.best)}</td>
                            <td className="stats-td">{cardCell(row.worst)}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </TableScroll>
              </>
            )}
          </>
        ),
      },
      {
        id: "players",
        label: t("Players"),
        testId: statsTestid.tabPlayers,
        panelClassName: "stats-panel one-screen__body",
        panel: (
          <>
            <div className="stats-player-head">
              <input
                type="search"
                className="stats-search-input"
                placeholder={t("Search player by username…")}
                value={playerSearch}
                onChange={(e) => setPlayerSearch(e.target.value)}
              />
            </div>

            {playersLoading ? (
              <Skeleton variant="table" label={t("Loading players…")} />
            ) : playersError ? (
              <LoadFailed
                what={t("The player statistics didn't load.")}
                failure={failures.players}
                testId={statsTestid.playersFailed}
                onRetry={() => setPlayersAttempt((n) => n + 1)}
              />
            ) : playersList.length === 0 ? (
              // R7364000
              playerSearch.trim() === "" ? (
                <EmptyState text={t("No player has games yet.")} />
              ) : (
                <EmptyState
                  text={t("No player matches that username.")}
                  action={{ label: t("Clear search"), onPress: () => setPlayerSearch(""), testId: statsTestid.clearPlayerSearch }}
                />
              )
            ) : (
              <TableScroll labeledBy="stats-tab-players">
                <table className="stats-table" data-testid={statsTestid.playersTable}>
                  <thead>
                    <tr>
                      <th scope="col" className="stats-th">{t("Player")}</th>
                      <th scope="col" className="stats-th">{t("Games")}</th>
                      <th scope="col" className="stats-th">{t("Win rate")}</th>
                      <th scope="col" className="stats-th">{t("Favorite card")}</th>
                      <th scope="col" className="stats-th">{t("Cards destroyed")}</th>
                      <th scope="col" className="stats-th">{t("Cards defeated")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {playersList.map((p) => {
                      const rate = p.winRate !== null ? `${Math.round(p.winRate * 100)}%` : "—";
                      const topCard = p.favouriteCards?.[0];
                      const favCardDef = topCard ? catalog()[topCard.id] : undefined;
                      const favCardName = topCard ? (favCardDef ? readerName(favCardDef) : topCard.id) : "—";
                      return (
                        <tr key={p.profileId} className="stats-tr">
                          {/* R1436: the username, never the profile id the row is keyed by. */}
                          <td className="stats-td stats-td--player-name">
                            <Username name={p.username} />
                          </td>
                          <td className="stats-td">{formatNumber(p.games)}</td>
                          <td className="stats-td">{rate}</td>
                          <td className="stats-td">{favCardName}</td>
                          <td className="stats-td">{formatNumber(p.funStats?.totalDestroyed ?? 0)}</td>
                          <td className="stats-td">{formatNumber(p.funStats?.totalDefeated ?? 0)}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </TableScroll>
            )}

            {!playersLoading && !playersError && (playerPage > 1 || playersHasMore) && (
              <div className="stats-pager" data-testid={statsTestid.playersPager}>
                <button
                  type="button"
                  className="stats-pager-btn"
                  data-testid={statsTestid.playersPrev}
                  disabled={playerPage <= 1}
                  onClick={() => setPlayerCursors((cursors) => cursors.slice(0, -1))}
                >
                  {t("Previous page")}
                </button>
                <span className="stats-pager-page">{playersPageLabel(playerPage)}</span>
                <button
                  type="button"
                  className="stats-pager-btn"
                  data-testid={statsTestid.playersNext}
                  disabled={!playersHasMore}
                  onClick={() => setPlayerCursors((cursors) => [...cursors, playersNextBefore ?? ""])}
                >
                  {t("Next page")}
                </button>
              </div>
            )}
          </>
        ),
      },
      // R7324000: a dev account's alone.
      ...(dev
        ? [
          {
            id: "experimental" as const,
            label: t("Experimental"),
            testId: statsTestid.tabExperimental,
            panelClassName: "stats-panel one-screen__body",
            // R4678000: figures that span patches, in a Segmented of its views, now four (R4680000, R4681001, R5040000).
            // R5040000: Major patch running and Historical (R4678001's Running), each card the Cards tab's filters list, on
            // its live play version, over the newest major's line or every patch; R4680000: Versions, every play version
            // of those cards; R4681001: Hall of Fame, the four all-time lists, which read no filter.
            panel: (
              <>
                <Segmented
                  label={t("Experimental views")}
                  className="stats-experimental-views stats-segmented"
                  value={experimentalView}
                  onChange={setExperimentalView}
                  options={[
                    {
                      value: "running",
                      label: t("Major patch running"),
                      title: majorRunningExplanation(),
                      testId: statsTestid.experimentalRunning,
                      className: "stats-view-btn",
                    },
                    {
                      value: "historical",
                      label: t("Historical"),
                      title: historicalExplanation(),
                      testId: statsTestid.experimentalHistorical,
                      className: "stats-view-btn",
                    },
                    { value: "versions", label: t("Versions"), testId: statsTestid.experimentalVersions, className: "stats-view-btn" },
                    { value: "hall", label: t("Hall of fame"), testId: statsTestid.experimentalHall, className: "stats-view-btn" },
                  ]}
                />
                {/* R10172000: the picked view's explanation, printed under the switch in every state; Versions
                    and Hall of fame have no explanation, so nothing is printed for them. */}
                {(experimentalView === "running" || experimentalView === "historical") && (
                  <p className="stats-experimental-view-explanation" data-testid={statsTestid.experimentalViewExplanation}>
                    {experimentalView === "historical" ? historicalExplanation() : majorRunningExplanation()}
                  </p>
                )}
                <div className="stats-filter-bar">
                  {cardFilters()}
                  {cardOptions(experimentalView === "historical" ? "running" : experimentalView)}
                  {advancedPanel(experimentalView === "historical" ? "running" : experimentalView)}
                </div>

                {/* R4681001: the Hall of Fame's four lists, which read no filter and open the before version. */}
                {experimentalView === "hall" ? (
                  hallError || versionsError || cardStatsError ? (
                    <LoadFailed
                      what={t("The card statistics didn't load.")}
                      failure={hallError ? failures.hall : versionsError ? failures.versions : failures.cards}
                      testId={statsTestid.experimentalFailed}
                      onRetry={() => {
                        if (hallError) setHallAttempt((n) => n + 1);
                        if (versionsError) setVersionsAttempt((n) => n + 1);
                        if (cardStatsError) setCardStatsAttempt((n) => n + 1);
                      }}
                    />
                  ) : hallData === null || versionsData === null || cardStatsLoading ? (
                    <>
                      <StatsLoadProgress />
                      <Skeleton variant="table" label={t("Loading card statistics…")} />
                    </>
                  ) : hallEmpty ? (
                    <EmptyState text={t("No cards match the selected filters.")} />
                  ) : (
                    <HallPanel
                      hall={hallData}
                      showRanges={showRanges}
                      band={hallData}
                      faceOf={hallFaceOf}
                      needOf={hallNeedOf}
                      onNeed={needSnapshot}
                      onOpen={openVersion}
                    />
                  )
                ) : experimentalError || cardStatsError ? (
                  <LoadFailed
                    what={t("The card statistics didn't load.")}
                    failure={experimentalError ? (majorRunning ? failures.major : failures.versions) : failures.cards}
                    testId={statsTestid.experimentalFailed}
                    onRetry={() => {
                      if (experimentalError) setVersionsAttempt((n) => n + 1);
                      if (cardStatsError) setCardStatsAttempt((n) => n + 1);
                    }}
                  />
                ) : experimentalData === null || cardStatsLoading ? (
                  <>
                    <StatsLoadProgress />
                    <Skeleton variant={view === "grid" ? "grid" : "table"} label={t("Loading card statistics…")} />
                  </>
                ) : (experimentalView === "versions" ? versionsShown : running).length === 0 ? (
                  tokensEmpty
                ) : experimentalView === "versions" ? (
                  <RunningPanel
                    kind="versions"
                    rows={versionsShown}
                    sort={runningSort}
                    onSort={sortCreatedBy}
                    view={view}
                    showRanges={showRanges}
                    band={experimentalData}
                    typical={experimentalTypical}
                    labeledBy="stats-tab-experimental"
                    nameOf={shownName}
                    faceOf={versionFaceOf}
                    plainDefOf={plain.shown ? versionDefOf : undefined}
                    visibleThumbnail={visibleCols.thumbnail}
                    visibleGames={visibleCols.games}
                    visiblePlayRate={visibleCols.playRate}
                    onOpen={openVersion}
                    onNeed={needSnapshot}
                    holdOpen={drillDownOpen}
                  />
                ) : (
                  <RunningPanel
                    rows={running}
                    sort={runningSort}
                    onSort={sortCreatedBy}
                    view={view}
                    showRanges={showRanges}
                    band={experimentalData}
                    typical={experimentalTypical}
                    labeledBy="stats-tab-experimental"
                    nameOf={shownName}
                    faceOf={gridFaceOf}
                    plainDefOf={plain.shown ? catalogDefOf : undefined}
                    visibleThumbnail={visibleCols.thumbnail}
                    visibleGames={visibleCols.games}
                    visiblePlayRate={visibleCols.playRate}
                    onOpen={openDrillDown}
                    holdOpen={drillDownOpen}
                  />
                )}
              </>
            ),
          },
          ]
        : []),
    ]}
  />

        {/* R4680001: a play version's drill-down, once the versions have loaded */}
        {versionOpen && openPlayVersion !== undefined && versionsData && (
          <VersionDrillDown
            version={openPlayVersion}
            before={versionsOfOpen[openAt - 1]}
            after={versionsOfOpen[openAt + 1]}
            band={versionsData}
            title={shownName(openPlayVersion.card, openPlayVersion.name)}
            read={readVersion}
            need={needVersion}
            onOpen={(version) => setDrillDownVersion(version.first)}
            onClose={closeDrillDown}
          />
        )}
        {versionOpen && openPlayVersion === undefined && (
          <Dialog
            role="dialog"
            testid={statsTestid.drillDownModal}
            className="stats-drilldown-modal"
            closeTestid={statsTestid.drillDownClose}
            closeLabel={t("Close card details")}
            title={drillDownDef ? readerName(drillDownDef) : cardDrillDownId}
            onClose={closeDrillDown}
            actions={[]}
          >
            <div className="stats-drilldown-body">
              {cardDrillDownId && <DrillDownCompetence cardId={cardDrillDownId} />}
              {versionsData === null && !versionsError ? (
                <Skeleton variant="rows" label={t("Loading this card's details…")} />
              ) : (
                <LoadFailed
                  compact
                  alert
                  what={t("This card's details didn't load.")}
                  failure={failures.versions}
                  onRetry={() => setVersionsAttempt((n) => n + 1)}
                />
              )}
            </div>
          </Dialog>
        )}

        {/* Card Drill-Down Modal */}
        {cardDrillDownId && !versionOpen && (
            <Dialog
              role="dialog"
              testid={statsTestid.drillDownModal}
              className="stats-drilldown-modal"
              data={drillDownRadiantFace ? { "data-radiant": "true" } : undefined}
              closeTestid={statsTestid.drillDownClose}
              closeLabel={t("Close card details")}
              title={drillDownDef ? readerName(drillDownDef) : cardDrillDownId}
              onClose={closeDrillDown}
              actions={[]}
            >
              <div className="stats-drilldown-body">
                {drillDownDef && drillDownFace && (
                  <div className="stats-drilldown-cards">
                    {/* R3011000: the faces print the setting's still Epic while the Full-art cards setting is on, the
                        normal face while it is off. FullArtShown decides only an own copy's face (R1834000), so they
                        are drawn as one; nothing else here reads OwnCopy (no inspect overlay, and CardFace's cosmetics follow
                        `worn`, left false). The page has no FullArtOwned above it, so every tier counts as owned, as in the Almanac
                        (R1313000). Passing the setting down as the pick, rather than leaving the pick out, keeps the
                        device's stored pick out of this public preview. No pick is written. */}
                    <OwnCopy own>
                      <FullArtShown defId={fullArtSource(drillDownDef.id)} pick={fullArtSetting}>
                        <div className="stats-drilldown-faces">
                          <figure className="stats-drilldown-face">
                            <div className="stats-drilldown-card-preview">
                              <CardFace face={drillDownFace} layout="full" />
                            </div>
                            {drillDownRadiantFace && <figcaption className="stats-drilldown-caption">{t("Normal")}</figcaption>}
                          </figure>
                          {drillDownRadiantFace && (
                            <figure className="stats-drilldown-face" data-testid={statsTestid.drillDownRadiantFace}>
                              <div className="stats-drilldown-card-preview">
                                <CardFace face={drillDownRadiantFace} layout="full" />
                              </div>
                              <figcaption className="stats-drilldown-caption">{t("Radiant")}</figcaption>
                            </figure>
                          )}
                        </div>
                      </FullArtShown>
                    </OwnCopy>
                    <div className="stats-drilldown-actions">
                      <button
                        type="button"
                        className="stats-drilldown-action"
                        data-testid={statsTestid.drillDownRadiantToggle}
                        aria-pressed={drillDownRadiant}
                        onClick={() => setDrillDownRadiant((shown) => !shown)}
                      >
                        {t("Show Radiant")}
                      </button>
                      {/* R4676001: the details column gives way to the Extended statistics panel while pressed */}
                      <button
                        type="button"
                        className="stats-drilldown-action"
                        data-testid={statsTestid.extendedToggle}
                        ref={extendedToggle}
                        aria-pressed={extended !== null}
                        onClick={() => setExtended((open) => (open === null ? (extendedSections[0] ?? "choices") : null))}
                      >
                        {t("Extended statistics")}
                      </button>
                      <a
                        className="stats-drilldown-action button-secondary"
                        data-testid={statsTestid.drillDownAlmanac}
                        href={almanacCardPath(drillDownDef)}
                        onClick={followInApp(almanacCardPath(drillDownDef))}
                      >
                        {t("View in the Almanac")}
                      </a>
                      {/* R3939000: the dialog covers the header's Show card text, so it holds one of its own below View in the Almanac, the same choice */}
                      <CardTextButton
                        shown={cardText.shown}
                        onToggle={cardText.toggle}
                        testid={cardTextTestid.dialog}
                        className="stats-drilldown-action"
                      />
                    </div>
                    {/* R4679001: it gives way while the Extended statistics panel is open, as the details do */}
                    {!plain.shown && extended === null && drillDownTokens.length > 0 && (
                      <section className="stats-drilldown-section stats-drilldown-tokens" data-testid={statsTestid.drillDownTokens}>
                        <h3>{t("Tokens this card makes")}</h3>
                        <ul className="stats-drilldown-token-list">
                          {drillDownTokens.map((token) => (
                            <li key={token.id} className="stats-drilldown-token">
                              <a
                                className="stats-drilldown-token-link"
                                href={almanacCardPath(token)}
                                onClick={followInApp(almanacCardPath(token))}
                                aria-label={t("View {name} in the Almanac", { name: readerName(token) })}
                              >
                                <StatsDrillDownTokenFace def={token} />
                                <span className="stats-drilldown-token-name">{readerName(token)}</span>
                              </a>
                            </li>
                          ))}
                        </ul>
                      </section>
                    )}
                  </div>
                )}

                <div className="stats-drilldown-details">
                  {/* R7324001: first, so it shows while the server's figures load or fail (R6823000) */}
                  <DrillDownCompetence cardId={cardDrillDownId} />
                  {/* R4673001: on Normal or Radiant, the details read that face's games alone */}
                  {detailsFace !== DEFAULT_FACE && (
                    <p className="stats-sample-hint" data-testid={statsTestid.drillDownFaceShown}>
                      {detailsFace === "normal" ? t("Normal faces only") : t("Radiant faces only")}
                    </p>
                  )}
                  {/* R3887000: with Plain text on, the card's base and Radiant text, then every card it names */}
                  {plain.shown && drillDownDef && (
                    <>
                      <section className="stats-drilldown-section" data-testid={statsTestid.drillDownPlain}>
                        <PlainCard def={drillDownDef} />
                      </section>
                      {drillDownRefs.length > 0 && (
                        <section className="stats-drilldown-section" data-testid={statsTestid.drillDownRefs}>
                          <h3>{t("Reference cards")}</h3>
                          <ul className="plain-refs">
                            {drillDownRefs.map((named) => (
                              <li
                                key={named.id}
                                className="plain-refs__item"
                                data-card-id={named.id}
                                data-testid={statsTestid.drillDownRef}
                              >
                                <PlainCard def={named} />
                                <a
                                  className="stats-drilldown-action button-secondary"
                                  href={almanacCardPath(named)}
                                  onClick={followInApp(almanacCardPath(named))}
                                  aria-label={t("View {name} in the Almanac", { name: readerName(named) })}
                                >
                                  {t("View in the Almanac")}
                                </a>
                              </li>
                            ))}
                          </ul>
                        </section>
                      )}
                    </>
                  )}
                  {drillDownLoading ? (
                    <Skeleton variant="rows" label={t("Loading this card's details…")} />
                  ) : drillDownError ? (
                    <LoadFailed
                      compact
                      alert
                      what={t("This card's details didn't load.")}
                      failure={failures.details}
                      onRetry={() => setDrillDownAttempt((n) => n + 1)}
                    />
                  ) : drillDownData && extended !== null ? (
                    <div className="stats-extended" data-testid={statsTestid.extendedPanel}>
                      <h3 className="stats-extended-title">{t("Extended statistics")}</h3>
                      {extendedSections.length > 1 && extendedShown !== undefined && (
                        <Segmented
                          label={t("Extended statistics")}
                          value={extendedShown}
                          onChange={setExtended}
                          options={extendedSections.map((section) => ({
                            value: section,
                            ...sectionOption(section),
                            className: "stats-view-btn",
                          }))}
                        />
                      )}
                      {extendedShown === "choices" && (
                        <ChoicesTables
                          variants={drillDownVariants}
                          def={drillDownDef}
                          radiant={detailsFace === "radiant"}
                          showRanges={showRanges}
                        />
                      )}
                      {extendedShown === "outputs" && (
                        <OutputsTable
                          outputs={drillDownOutputs}
                          rows={extendedRows}
                          onRows={setExtendedRows}
                          showRanges={showRanges}
                          onOpen={openOutput}
                        />
                      )}
                      {/* R5692000: what the card rolled has a segment of its own, after Outputs. */}
                      {extendedShown === "outcomes" && (
                        <OutcomesTables groups={drillDownRolled} rows={extendedRows} onRows={setExtendedRows} showRanges={showRanges} />
                      )}
                      {extendedShown === "faces" && drillDownFaces && <FacesTable faces={drillDownFaces} showRanges={showRanges} />}
                      {extendedShown === undefined && <p className="stats-empty-sub">{t("Details unavailable.")}</p>}
                    </div>
                  ) : drillDownData ? (
                    <>
                      {/* Patches historical win rate */}
                      <section className="stats-drilldown-section">
                        <h3>{t("Win rate by patch")}</h3>
                        {drillDownData.patches.length === 0 ? (
                          <p className="stats-empty-sub">{t("No earlier patches to show yet.")}</p>
                        ) : (
                          <ul className="stats-drilldown-list">
                            {drillDownData.patches.map((p) => (
                              <li key={p.patch} className="stats-drilldown-item">
                                <span className="stats-drilldown-label">{t("Patch {patch}:", { patch: p.patch })}</span>{" "}
                                <span>
                                  {p.winRate !== null ? `${Math.round(p.winRate * 100)}%` : t("not enough games")}{" "}
                                  {gamesParen(p.games)}
                                </span>
                              </li>
                            ))}
                          </ul>
                        )}
                      </section>

                      {/* Turn played distribution */}
                      <section className="stats-drilldown-section">
                        <h3>{t("Win rate by turn played")}</h3>
                        {drillDownData.byTurn.length === 0 ? (
                          <p className="stats-empty-sub">{t("No games recorded with this card played.")}</p>
                        ) : (
                          <ul className="stats-drilldown-list">
                            {drillDownData.byTurn.map((row) => (
                              <li key={row.turn} className="stats-drilldown-item">
                                <span className="stats-drilldown-label">{t("Turn {turn}:", { turn: formatNumber(row.turn) })}</span>{" "}
                                <span>
                                  {row.winRate !== null ? `${Math.round(row.winRate * 100)}%` : "—"}{" "}
                                  {gamesParen(row.games)}
                                </span>
                              </li>
                            ))}
                          </ul>
                        )}
                      </section>

                      {/* Co-played synergy cards */}
                      <section className="stats-drilldown-section">
                        <h3>{t("Co-played cards (synergy)")}</h3>
                        {drillDownData.coPlayed.length === 0 ? (
                          <p className="stats-empty-sub">{t("No co-played cards recorded.")}</p>
                        ) : (
                          <ul className="stats-drilldown-list">
                            {drillDownData.coPlayed.map((c) => (
                              <li key={c.id} className="stats-drilldown-item">
                                <span className="stats-drilldown-label">
                                  {shownName(c.id, c.name)}
                                  {t(":")}
                                </span>{" "}
                                <span>
                                  {c.winRate !== null ? `${Math.round(c.winRate * 100)}%` : "—"}{" "}
                                  {gamesParen(c.games)}
                                </span>
                              </li>
                            ))}
                          </ul>
                        )}
                      </section>
                    </>
                  ) : (
                    <p className="stats-empty-sub">{t("Details unavailable.")}</p>
                  )}
                </div>
              </div>
            </Dialog>
        )}
      </div>
    </CardDefsProvider>
  );
}
