// /stats' Experimental tab's Running view (§9.11, R4678000, R4678001): every card the Cards tab lists, on its live
// play version (R4675000), with that version's figures pooled over every patch since it began (R4675001). Columns
// as the Created tables (R4083000), R5037000's Win rate, then Play rate and Games behind the Columns toggle
// (R3185000, R3950000), then Since; R5033000's Date sorts by when the version began. Every figure is the server's (rule 7);
// the tier fit only measures its range against its band (R3184001). R4680000: the Versions view, one row per play
// version, its Card as that version printed it; a row near the screen asks for its catalog. R5035000: Iteration
// ("v1", "v1b", "v2"), sorted by the server's key (R5479000). R5036000: Decisiveness. R8228000: AI competence, the
// card's own figure from the module (R7324001) on every row, a version's included, never the server's. #8886: the
// Grid is virtual (VirtualGrid.tsx) and the table's rows are memoized.

import { memo, useCallback, useEffect, useState, type ReactElement, type ReactNode } from "react";
import type { CardCost, CardDef } from "@jackioh/shared";
import { formatNumber, joined, t, useLocale } from "../i18n/i18n.ts";
import { acrossPatchesWord } from "../game/countWords.ts";
import type { PublicCardStat, PublicPlayVersion, PublicStatsVersionsResponse } from "../net/api.ts";
import { competenceText, competenceTitle } from "./CardStatsBlock.tsx";
import { competenceOf } from "./competence.ts";
import { ADJUSTED_RANGE_DIGITS } from "./config.ts";
import { SortHeader, pressedSort, sortCreated, type CreatedColumn, type CreatedSort, type SortedRow } from "./CreatedPanel.tsx";
import { PlainCard } from "./PlainText.tsx";
import { RangeText, TierFitText } from "./RangeText.tsx";
import { TableScroll } from "./TableScroll.tsx";
import { costBadge } from "./traits.ts";
import { statsTestid } from "./testids.ts";
import { watchNeeds } from "./watchNeeds.ts";
import { TierChip, adjustedText, decisivenessText } from "./TierChip.tsx";
import { cardTierFit } from "./tierFit.ts";
import { VirtualGrid } from "./VirtualGrid.tsx";

const PERCENT = 100;

/** R4678001: the columns of Running's sort select, in the deck table's order (R5036000, R5037000, R5033000, R5479000). */
export const RUNNING_SORT_COLUMNS: readonly CreatedColumn[] = [
  "name",
  "games",
  "tier",
  "adjustedWinRate",
  "decisiveness",
  "winRate",
  "aiCompetence",
  "playRate",
  "date",
  "iteration",
];

/** R4678001: the page's one sort as Running reads it; an unavailable column reads as Adjusted, keeping its direction. */
export function runningSortOf(col: string, dir: "asc" | "desc"): CreatedSort {
  return { col: RUNNING_SORT_COLUMNS.find((known) => known === col) ?? "adjustedWinRate", dir };
}

/** R4678001: one card's row: its live play version's figures, cost and rarity from the Cards tab's row. R4680000: on Versions, one play version's. */
export type RunningRow = SortedRow & {
  card: string;
  /** R4680000: as the row's version printed them; none while an old version's catalog loads. */
  cost: number | "X" | undefined;
  rarity: string | undefined;
  since: string;
  /** R4680000: on Versions, the version it ended at, or null for the card's live version. */
  until?: string | null;
  patches: number | undefined;
  /** R5037000: null for none, undefined from an older server. */
  winRate: number | null | undefined;
  playRate: number | null | undefined;
  /** R5035000: none from an older server. */
  iteration: string | undefined;
  /** R5479000: the server-built iteration sort key; none from an older server. */
  iterationSort: PublicPlayVersion["iterationSort"];
  /** R4680000: the shipped version whose catalog holds an old version's definition, until that catalog has loaded. */
  needs?: string;
};

/** R4678001: each card the Cards tab lists, in that order, on its live play version; a card with none is left out. The filters are the server's. */
export function runningRows(
  cards: readonly Pick<PublicCardStat, "id" | "cost" | "rarity" | "traits">[],
  versions: readonly PublicPlayVersion[],
): RunningRow[] {
  const live = new Map(versions.filter((version) => version.live).map((version) => [version.card, version]));
  return cards.flatMap((card) => {
    const version = live.get(card.id);
    if (version === undefined) return [];
    return [
      {
        id: card.id,
        card: card.id,
        name: version.name,
        cost: costBadge(card),
        rarity: card.rarity,
        games: version.games,
        adjustedWinRate: version.adjustedWinRate,
        adjustedLow: version.adjustedLow,
        adjustedHigh: version.adjustedHigh,
        decisiveness: version.decisiveness,
        tier: version.tier,
        hasEnoughGames: version.hasEnoughGames,
        since: version.first,
        patches: version.patches,
        winRate: version.winRate,
        playRate: version.playRate,
        iteration: version.iteration,
        iterationSort: version.iterationSort,
        firstShipped: version.firstShipped,
      },
    ];
  });
}

function badgeCost(cost: CardCost): number | "X" {
  return typeof cost === "object" ? cost.base : cost;
}

/**
 * R4680000: every play version of each listed card, oldest first (only the closed ones under Past versions only).
 * A live version's cost and rarity are the Cards tab's row's; an old one's its definition's (`defOf`: undefined
 * until its catalog loads, null where none could be read), and until then the row names the catalog it needs.
 */
export function versionRows(
  cards: readonly Pick<PublicCardStat, "id" | "cost" | "rarity" | "traits">[],
  versions: readonly PublicPlayVersion[],
  pastOnly: boolean,
  defOf: (version: PublicPlayVersion) => CardDef | null | undefined,
): RunningRow[] {
  const byCard = new Map<string, PublicPlayVersion[]>();
  for (const version of versions) {
    if (pastOnly && version.live) continue;
    byCard.set(version.card, [...(byCard.get(version.card) ?? []), version]);
  }
  return cards.flatMap((card) =>
    (byCard.get(card.id) ?? []).map((version): RunningRow => {
      const def = version.live ? null : defOf(version);
      return {
        id: version.id,
        card: card.id,
        name: version.name,
        cost: version.live ? costBadge(card) : def ? badgeCost(def.cost) : undefined,
        rarity: version.live ? card.rarity : def?.rarity,
        games: version.games,
        adjustedWinRate: version.adjustedWinRate,
        adjustedLow: version.adjustedLow,
        adjustedHigh: version.adjustedHigh,
        decisiveness: version.decisiveness,
        tier: version.tier,
        hasEnoughGames: version.hasEnoughGames,
        since: version.first,
        until: version.live ? null : version.last,
        patches: version.patches,
        winRate: version.winRate,
        playRate: version.playRate,
        iteration: version.iteration,
        iterationSort: version.iterationSort,
        firstShipped: version.firstShipped,
        needs: version.live || def ? undefined : version.last,
      };
    }),
  );
}

/** R4680000: a play version's span, "v0.5.8 – v0.6.9", one version alone, or "v0.6.10 – live" for its live one. */
export function spanText(since: string, until: string | null): string {
  if (until === null) return joined([since, t("live")], " – ");
  return until === since ? since : `${since} – ${until}`;
}

function wholePercent(rate: number): string {
  return `${Math.round(rate * PERCENT)}%`;
}

/** R5037000: as the Cards tab: "not enough games" below R654's floor or with no games, "—" from an older server. */
function WinRateText({ row }: { row: RunningRow }): ReactElement | string {
  if (row.winRate === undefined) return "—";
  if (!row.hasEnoughGames || row.winRate === null) return <span className="stats-not-enough">{t("not enough games")}</span>;
  return <span className="stats-winrate-text">{wholePercent(row.winRate)}</span>;
}

export function patchesText(patches: number): string {
  return acrossPatchesWord(patches);
}

/** R4678001: Since: the version, then the patches it reaches. R4680000: on Versions, its span, its live one marked. */
function Since({ row, testid }: { row: RunningRow; testid: string }): ReactElement {
  return (
    <span data-testid={testid}>
      {row.until === undefined ? (
        row.since
      ) : row.until === null ? (
        <>
          {row.since} – <span className="stats-version-live">{t("live")}</span>
        </>
      ) : (
        spanText(row.since, row.until)
      )}
      {row.patches !== undefined && row.patches > 0 && <span className="stats-sample-hint"> {patchesText(row.patches)}</span>}
    </span>
  );
}

/** R5036000: "—" from an older server, "not enough games" below the floor or with no turns recorded, else ±X%. */
function decisivenessCell(row: RunningRow): ReactNode {
  if (row.decisiveness === undefined) return "—";
  if (!row.hasEnoughGames || row.decisiveness === null) return <span className="stats-not-enough">{t("not enough games")}</span>;
  return decisivenessText(row.decisiveness);
}

/** R5035000: Iteration's tooltip: what a number and a letter mean. */
function iterationTitle(): string {
  return t(
    "v1 is the card's first version. A new number (v2, v3) means what the card shows changed: its name, cost, text, keywords or stats. A new letter (v1b, v1c) means only how it plays changed.",
  );
}

/**
 * R10172000: Decisiveness' tooltip, the Cards tab's sentence plus the versions' caveat. A header's tap
 * sorts, so the sentence is the header's `title` for the pointer and the legend under the table and grid
 * for a finger; both read it from here, so they cannot disagree.
 */
function runningDecisivenessMeaning(typical: number | undefined): string {
  return t(
    "Decisiveness: how far playing a card typically moves your chance of winning, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}. Versions played before games recorded their turns have none.",
    { typical: decisivenessText(typical) },
  );
}

/** A row's card, and on Versions its play version, whether it is live, and the catalog it still needs (R4680000). */
function rowData(row: RunningRow): Record<string, string | undefined> {
  if (row.until === undefined) return { "data-card-id": row.card };
  return {
    "data-card-id": row.card,
    "data-version-id": row.id,
    "data-live": row.until === null ? "true" : undefined,
    "data-needs": row.needs,
  };
}

/** R4678001, R4680000: what each view's table, grid, Since and Iteration (R5035000) are tested by. */
const PANEL_TESTIDS = {
  running: {
    table: statsTestid.runningTable,
    grid: statsTestid.runningGrid,
    since: statsTestid.runningSince,
    iteration: statsTestid.runningIteration,
  },
  versions: {
    table: statsTestid.versionsTable,
    grid: statsTestid.versionsGrid,
    since: statsTestid.versionsSpan,
    iteration: statsTestid.versionsIteration,
  },
} as const;

/** R4680000: a row's figure for the Adjusted column, null below the floor. */
function adjustedOf(row: RunningRow): number | null {
  return row.hasEnoughGames ? (row.adjustedWinRate ?? null) : null;
}

/** A row's name, and on Versions its span, as a screen reader hears it. */
function labelOf(row: RunningRow, nameOf: (id: string, name: string) => string): string {
  return row.until === undefined ? nameOf(row.card, row.name) : `${nameOf(row.card, row.name)}, ${spanText(row.since, row.until)}`;
}

type TableRowProps = {
  row: RunningRow;
  kind: keyof typeof PANEL_TESTIDS;
  showRanges: boolean;
  band: Pick<PublicStatsVersionsResponse, "bandLow" | "bandHigh">;
  nameOf: (id: string, name: string) => string;
  /** R3887000: the definition the row prints as plain text, or null while plain text is off or it has none. */
  plainDef: CardDef | null;
  visibleThumbnail: boolean;
  visibleGames: boolean;
  visiblePlayRate: boolean;
  onOpen: (id: string, opener: HTMLElement) => void;
};

function sameFields(before: object, after: object): boolean {
  const was = Object.entries(before);
  return was.length === Object.keys(after).length && was.every(([key, value]) => Object.is(value, (after as Record<string, unknown>)[key]));
}

/** #8886: the rows are built anew for every keystroke, so a row is compared by its fields, and the rest as `memo` would. */
function sameTableRow(before: TableRowProps, after: TableRowProps): boolean {
  const { row: was, ...rest } = before;
  const { row, ...others } = after;
  return sameFields(was, row) && sameFields(rest, others);
}

/** #8886: one row of a view's table, redrawn only when what it shows changes. It subscribes to the language itself (R711000). */
const RunningTableRow = memo(function RunningTableRow({
  row,
  kind,
  showRanges,
  band,
  nameOf,
  plainDef,
  visibleThumbnail,
  visibleGames,
  visiblePlayRate,
  onOpen,
}: TableRowProps): ReactElement {
  useLocale();
  const adjusted = adjustedOf(row);
  return (
    <tr
      className="stats-tr"
      {...rowData(row)}
      aria-label={row.until === undefined ? undefined : labelOf(row, nameOf)}
      onClick={(e) => onOpen(row.id, e.currentTarget)}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpen(row.id, e.currentTarget);
        }
      }}
    >
      {visibleThumbnail && (
        <td className="stats-td stats-td--thumb">
          <span className="stats-card-thumb-badge" data-rarity={row.rarity}>
            {row.cost}
          </span>
        </td>
      )}
      <td className="stats-td stats-td--name">
        {plainDef === null ? <span className="stats-card-name-link">{nameOf(row.card, row.name)}</span> : <PlainCard def={plainDef} />}
      </td>
      {visibleGames && <td className="stats-td">{formatNumber(row.games)}</td>}
      <td className="stats-td">
        <TierChip tier={row.hasEnoughGames ? row.tier : null} testid={statsTestid.tierCell} />
        {showRanges && <TierFitText fit={cardTierFit(row, band)} />}
      </td>
      <td className="stats-td" data-testid={statsTestid.adjustedCell}>
        {adjusted === null ? (
          "—"
        ) : (
          <div className="stats-winrate-cell">
            <span className="stats-winrate-text">{adjustedText(adjusted)}</span>
            <div className="stats-confidence-bar">
              <div className="stats-confidence-fill" style={{ width: `${Math.round(adjusted * PERCENT)}%` }} />
            </div>
            {showRanges && (
              <RangeText low={row.adjustedLow} high={row.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
            )}
          </div>
        )}
      </td>
      <td className="stats-td" data-testid={statsTestid.decisivenessCell}>
        {decisivenessCell(row)}
      </td>
      <td className="stats-td stats-td--winrate" data-testid={statsTestid.winRateCell}>
        <WinRateText row={row} />
      </td>
      <td className="stats-td" data-testid={statsTestid.aiCompetenceCell} title={competenceTitle(competenceOf(row.card))}>
        {competenceText(competenceOf(row.card))}
      </td>
      {visiblePlayRate && (
        <td className="stats-td" data-testid={statsTestid.playRateCell}>
          {row.playRate == null ? "—" : wholePercent(row.playRate)}
        </td>
      )}
      <td className="stats-td">
        <Since row={row} testid={PANEL_TESTIDS[kind].since} />
      </td>
      <td className="stats-td" data-testid={PANEL_TESTIDS[kind].iteration}>
        {row.iteration ?? "—"}
      </td>
    </tr>
  );
}, sameTableRow);

export function RunningPanel({
  kind = "running",
  rows,
  sort,
  onSort,
  view,
  showRanges,
  band,
  typical,
  labeledBy,
  nameOf,
  faceOf,
  plainDefOf,
  visibleThumbnail,
  visibleGames,
  visiblePlayRate,
  onOpen,
  onNeed,
  holdOpen,
}: {
  /** R4680000: Running, or Versions, which draws a row per play version. */
  kind?: keyof typeof PANEL_TESTIDS;
  rows: readonly RunningRow[];
  sort: CreatedSort;
  onSort: (next: CreatedSort) => void;
  view: "table" | "grid";
  showRanges: boolean;
  /** R3184001: the band a tier fit reads: the play versions' own (R4675001). */
  band: Pick<PublicStatsVersionsResponse, "bandLow" | "bandHigh">;
  /** R5036000: the typical play version's Decisiveness, which its header names; none from an older server. */
  typical?: number;
  labeledBy: string;
  nameOf: (id: string, name: string) => string;
  faceOf: (id: string) => ReactNode;
  /** R3887000: while plain text is on, the definition a row prints by its id, or null for one with none; the name stands in for it. */
  plainDefOf?: (id: string) => CardDef | null;
  visibleThumbnail: boolean;
  visibleGames: boolean;
  /** R5037000: the Columns toggle's Play rate; the Grid never shows it, as the Cards tab's grid has none. */
  visiblePlayRate: boolean;
  onOpen: (id: string, opener: HTMLElement) => void;
  /** R4680000: a row near the screen whose version's catalog has not loaded asks for it. */
  onNeed?: (version: string) => void;
  /** #8886: whether a drill-down is open over the grid. */
  holdOpen: boolean;
}): ReactElement {
  const locale = useLocale();
  const testids = PANEL_TESTIDS[kind];
  const cardOf = new Map(rows.map((row) => [row.id, row.card]));
  const sorted = sortCreated(rows, sort, band, (id, name) => nameOf(cardOf.get(id) ?? id, name), locale === "en" ? undefined : locale);
  const header = { sort, onSort: (col: CreatedColumn) => onSort(pressedSort(sort, col)) };
  // R10172000: the key under the table and the grid, in the footnote type the page already has (#7840's
  // classes). After the scroll box and the grid, never inside either; neither column can be hidden, so
  // both lines always show.
  const legend = (
    <ul className="stats-sample-hint stats-cards-legend" data-testid={statsTestid.runningLegend}>
      <li data-testid={statsTestid.runningLegendIteration}>
        <strong>{t("Iteration")}:</strong> {iterationTitle()}
      </li>
      <li data-testid={statsTestid.runningLegendDecisiveness}>{runningDecisivenessMeaning(typical)}</li>
    </ul>
  );
  // R4680000: a row asks for its version's catalog once it nears the screen, so only the rows on screen load theirs.
  // #8886: the Grid mounts only the rows near the view, and watches the ones it has each time they change.
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const order = sorted.map((row) => row.id).join("\n");
  useEffect(() => {
    if (onNeed === undefined || root === null) return undefined;
    return watchNeeds(root, onNeed);
  }, [root, order, onNeed]);
  const watchGrid = useCallback((list: HTMLElement) => (onNeed === undefined ? undefined : watchNeeds(list, onNeed)), [onNeed]);

  if (view === "grid") {
    return (
      <>
        <VirtualGrid
          keys={sorted.map((row) => row.id)}
          testid={testids.grid}
          labeledBy={labeledBy}
          plain={plainDefOf !== undefined}
          ranges={showRanges}
          holdOpen={holdOpen}
          figures={`${kind}|${String(showRanges)}|${locale}`}
          onDrawn={watchGrid}
          dataOf={(at) => {
            const row = sorted[at];
            return row === undefined ? {} : rowData(row);
          }}
          render={(at) => {
            const row = sorted[at];
            if (row === undefined) return null;
            const plainDef = plainDefOf?.(row.id) ?? null;
            const adjusted = adjustedOf(row);
            return (
              <>
                <button
                  type="button"
                  className={`stats-grid-card${plainDef === null ? "" : " stats-grid-card--plain"}`}
                  onClick={(e) => onOpen(row.id, e.currentTarget)}
                  aria-label={labelOf(row, nameOf)}
                >
                  {plainDef === null ? faceOf(row.id) : <PlainCard def={plainDef} />}
                </button>
                <dl className="stats-grid-figures">
                  <dt>{t("Tier")}</dt>
                  <dd data-figure="tier">
                    <TierChip tier={row.hasEnoughGames ? row.tier : null} testid={statsTestid.tierCell} />
                    {showRanges && <TierFitText fit={cardTierFit(row, band)} />}
                  </dd>
                  <dt>{t("Adjusted")}</dt>
                  <dd data-figure="adjusted" data-testid={statsTestid.adjustedCell}>
                    {adjustedText(adjusted)}
                    {showRanges && adjusted !== null && (
                      <RangeText low={row.adjustedLow} high={row.adjustedHigh} digits={ADJUSTED_RANGE_DIGITS} testid={statsTestid.adjustedRange} />
                    )}
                  </dd>
                  <dt>{t("Decisiveness")}</dt>
                  <dd data-figure="decisiveness" data-testid={statsTestid.decisivenessCell}>{decisivenessCell(row)}</dd>
                  <dt>{t("Win rate")}</dt>
                  <dd data-figure="winrate">
                    <WinRateText row={row} />
                  </dd>
                  <dt>{t("AI competence")}</dt>
                  <dd data-testid={statsTestid.aiCompetenceCell} title={competenceTitle(competenceOf(row.card))}>
                    {competenceText(competenceOf(row.card))}
                  </dd>
                  <dt>{t("Games")}</dt>
                  <dd>{formatNumber(row.games)}</dd>
                  <dt>{t("Since")}</dt>
                  <dd data-figure="since">
                    <Since row={row} testid={testids.since} />
                  </dd>
                  <dt title={iterationTitle()}>{t("Iteration")}</dt>
                  <dd data-testid={testids.iteration}>{row.iteration ?? "—"}</dd>
                </dl>
              </>
            );
          }}
        />
        {legend}
      </>
    );
  }

  return (
    <>
      <TableScroll labeledBy={labeledBy}>
        <table ref={setRoot} className="stats-table" data-testid={testids.table}>
          <thead>
            <tr>
              {visibleThumbnail && (
                <th className="stats-th stats-th--thumb" scope="col">
                  {t("Card")}
                </th>
              )}
              <SortHeader col="name" label={t("Name")} {...header} />
              {visibleGames && <SortHeader col="games" label={t("Games")} {...header} />}
              <SortHeader col="tier" label={t("Tier")} {...header} />
              <SortHeader col="adjustedWinRate" label={t("Adjusted")} {...header} />
              <SortHeader col="decisiveness" label={t("Decisiveness")} title={runningDecisivenessMeaning(typical)} {...header} />
              <SortHeader col="winRate" label={t("Win rate")} {...header} />
              <SortHeader col="aiCompetence" label={t("AI competence")} title={competenceTitle(null)} {...header} />
              {visiblePlayRate && <SortHeader col="playRate" label={t("Play rate")} {...header} />}
              <SortHeader col="date" label={t("Since")} {...header} />
              <SortHeader col="iteration" label={t("Iteration")} title={iterationTitle()} {...header} />
            </tr>
          </thead>
          <tbody>
            {sorted.map((row) => (
              <RunningTableRow
                key={row.id}
                row={row}
                kind={kind}
                showRanges={showRanges}
                band={band}
                nameOf={nameOf}
                plainDef={plainDefOf?.(row.id) ?? null}
                visibleThumbnail={visibleThumbnail}
                visibleGames={visibleGames}
                visiblePlayRate={visiblePlayRate}
                onOpen={onOpen}
              />
            ))}
          </tbody>
        </table>
      </TableScroll>
    {legend}
    </>
  );
}
