// `/battlegrounds/stats` (#9263, R9259003): how heroes, cards, augments and tribes do in ranked games, a patch at a time,
// and a signed-in player's own (YourStatistics.tsx). Rule 7: every figure is the server's; the page filters and sorts them.
// One read is one patch's, so the tabs, the filters and the sort ask for nothing more.

import { useEffect, useMemo, useState, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";

import { CardArt } from "../cards/art/CardArt.tsx";
import { useInspectTrigger, type InspectSubject } from "../cards/inspect/index.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getBattlegroundsStats, type BgStatsView } from "../net/battlegrounds.ts";
import { paths } from "../net/navigate.ts";
import { useRead, type Read } from "../puzzles/useRead.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { TableScroll } from "../stats/TableScroll.tsx";
import { Tabs } from "../tabs/index.ts";
import type { BgStatKind } from "../wire/generated/BgStatKind.ts";
import { augmentTierWord } from "./bgIcons.tsx";
import { AugmentIcon, HeroPowerIcon } from "./bgIcons.tsx";
import { powerPrice } from "./HeroPick.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import YourStatistics from "./YourStatistics.tsx";
import { augmentText } from "./augmentText.ts";
import { bgContent, bgEntry } from "./content.ts";
import { bgFace, tribeWord } from "./face.ts";
import {
  bestFirst,
  filtered,
  FIRST_SORT,
  linesOf,
  NO_FILTER,
  NO_TRIBE,
  sorted,
  STAT_COLUMNS,
  tiersIn,
  tribesIn,
  type StatColumn,
  type StatFilter,
  type StatLine,
  type StatSort,
  type StatTier,
} from "./statsRows.ts";
import { bgTestid } from "./testids.ts";
import { placeText, rateText } from "./words.ts";
import "../auth/tavern.css";
import "./battlegrounds.css";
import "./places.css";
import "./pages.css";

const TABLES = { heroes: "hero", units: "unit", backrow: "backrow", spells: "spell", augments: "augment", tribes: "tribe" } as const satisfies Record<string, BgStatKind>;
type TableTab = keyof typeof TABLES;
type Tab = TableTab | "yours";
const TABLE_TABS = Object.keys(TABLES) as readonly TableTab[];

const ID_PREFIX = "bg-stats";

function tabName(tab: Tab): string {
  switch (tab) {
    case "heroes":
      return t("Heroes");
    case "units":
      return t("Units");
    case "backrow":
      return t("Backrow");
    case "spells":
      return t("Tavern Spells");
    case "augments":
      return t("Augments");
    case "tribes":
      return t("Tribes");
    case "yours":
      return t("Yours");
  }
}

function columnName(column: StatColumn): string {
  switch (column) {
    case "name":
      return t("Name");
    case "averagePlace":
      return t("Average place");
    case "top4Rate":
      return t("Top 4 rate");
    case "firstRate":
      return t("1st place rate");
    case "pickRate":
      return t("Pick rate");
    case "games":
      return t("Games");
  }
}

function tierWord(tier: StatTier): string {
  return typeof tier === "number" ? t("Tier {tier}", { tier: formatNumber(tier) }) : augmentTierWord(tier);
}

/** What the page shows, kept in its address so a link and a reload open the same. */
type Asked = { tab: Tab; patch: string | null; filter: StatFilter; sort: StatSort };

function askedOf(search: string, signedIn: boolean): Asked {
  const query = new URLSearchParams(search);
  const column = STAT_COLUMNS.find((known) => known === query.get("sort"));
  const asked = query.get("tab");
  return {
    tab: asked === "yours" && signedIn ? asked : (TABLE_TABS.find((known) => known === asked) ?? "heroes"),
    patch: query.get("patch"),
    filter: { tier: query.get("tier") ?? "", tribe: query.get("tribe") ?? "" },
    sort: column === undefined ? FIRST_SORT : { column, down: query.get("dir") === "desc" },
  };
}

function addressOf({ tab, patch, filter, sort }: Asked): string {
  const query = new URLSearchParams();
  if (tab !== "heroes") query.set("tab", tab);
  if (patch !== null) query.set("patch", patch);
  if (filter.tier !== "") query.set("tier", filter.tier);
  if (filter.tribe !== "") query.set("tribe", filter.tribe);
  if (sort.column !== FIRST_SORT.column || sort.down !== FIRST_SORT.down) {
    query.set("sort", sort.column);
    query.set("dir", sort.down ? "desc" : "asc");
  }
  const search = query.toString();
  return search === "" ? paths.battlegroundsStats : `${paths.battlegroundsStats}?${search}`;
}

/** A hero's power, or what an augment does. */
function About({ line, onClose }: { line: StatLine; onClose: () => void }): ReactElement | null {
  const { heroes, augments } = bgContent();
  const id = line.shown?.id ?? "";
  const hero = heroes[id];
  const augment = augments[id];
  return (
    <Dialog role="dialog" title={line.name} onClose={onClose} actions={[]} testid={bgTestid.statsAbout}>
      {hero !== undefined && (
        <section className="bg-owned">
          <p className="bg-owned__note">{t("{armor} Armor", { armor: formatNumber(hero.armor) })}</p>
          <HeroPowerIcon hero={id} size="sm" />
          <h3>{t(hero.power.name)}</h3>
          <p className="bg-owned__note">{powerPrice(hero)}</p>
          <p>{t(hero.power.text)}</p>
        </section>
      )}
      {augment !== undefined && (
        <section className="bg-owned">
          <AugmentIcon id={id} size="sm" />
          <p className="bg-owned__note">{augmentTierWord(augment.tier)}</p>
          <p>{augmentText(augment)}</p>
        </section>
      )}
    </Dialog>
  );
}

function Picture({ line: { shown } }: { line: StatLine }): ReactElement | null {
  if (shown?.kind === "hero") return <HeroPortrait hero={shown.id} />;
  if (shown?.kind === "augment") return <AugmentIcon id={shown.id} size="sm" />;
  const def = shown?.kind === "card" ? CATALOG[bgEntry(shown.id)?.entry.def ?? ""] : undefined;
  if (def === undefined) return null;
  return (
    <span className="bg-portrait" aria-hidden="true">
      <CardArt defId={def.id} radiant={false} tags={def.tags} type={def.type} shape="oval" name={def.name} lazy />
    </span>
  );
}

/** A card's name, its whole face a hover, a hold or a press away. */
function CardName({ id, name }: { id: string; name: string }): ReactElement {
  const locale = useLocale();
  const subject = useMemo((): InspectSubject | null => {
    const entry = bgEntry(id);
    if (entry === null || CATALOG[entry.entry.def] === undefined) return null;
    let face: ReturnType<typeof bgFace> = null;
    return {
      key: `bg-stats-${id}`,
      // Worked out once it is looked at: a table of every Unit would work out over a hundred it never shows.
      get face() {
        face ??= bgFace({ id, radiant: false }, locale);
        if (face === null) throw new Error(`no face for ${id}`);
        return face;
      },
    };
  }, [id, locale]);
  const inspect = useInspectTrigger(subject, { touchSheet: true });
  return (
    <>
      <button
        type="button"
        className="link-button"
        aria-label={t("Inspect {name}", { name })}
        {...inspect.handlers}
        onClick={(event) => {
          inspect.openSheet(event.currentTarget);
        }}
      >
        {name}
      </button>
      {inspect.overlay}
    </>
  );
}

function LineName({ line, onAbout }: { line: StatLine; onAbout: (line: StatLine) => void }): ReactElement {
  const { name, shown, tier, tribes } = line;
  const more = [...(tier === null ? [] : [tierWord(tier)]), ...tribes.map(tribeWord)].join(" · ");
  return (
    <span className="bg-stats__who">
      <Picture line={line} />
      <span className="bg-stats__name">
        {shown === null ? (
          name
        ) : shown.kind === "card" ? (
          <CardName id={shown.id} name={name} />
        ) : (
          <button
            type="button"
            className="link-button"
            onClick={() => {
              onAbout(line);
            }}
          >
            {name}
          </button>
        )}
        {more !== "" && <span className="bg-stats__more">{more}</span>}
      </span>
    </span>
  );
}

function figureText(line: StatLine, column: Exclude<StatColumn, "name">): string {
  const value = line.row[column];
  if (value === null) return "—";
  if (column === "games") return formatNumber(value);
  return column === "averagePlace" ? placeText(value) : rateText(value);
}

function Table({ tab, lines, sort, onSort, onAbout }: { tab: TableTab; lines: readonly StatLine[]; sort: StatSort; onSort: (sort: StatSort) => void; onAbout: (line: StatLine) => void }): ReactElement {
  // Nobody is offered a tribe.
  const columns = STAT_COLUMNS.filter((column) => column !== "pickRate" || tab !== "tribes");
  const rates = columns.filter((column) => column !== "name" && column !== "games");
  return (
    <TableScroll labeledBy={`${ID_PREFIX}-tab-${tab}`}>
      <table className="bg-stats__table" data-testid={bgTestid.statsTable}>
        <thead>
          <tr>
            {columns.map((column) => {
              const mine = sort.column === column;
              return (
                <th key={column} scope="col" aria-sort={mine ? (sort.down ? "descending" : "ascending") : undefined}>
                  <button
                    type="button"
                    className="bg-stats__sort"
                    data-testid={bgTestid.statsSort(column)}
                    onClick={() => {
                      onSort(mine ? { column, down: !sort.down } : bestFirst(column));
                    }}
                  >
                    {columnName(column)}
                    <span className="bg-stats__way" aria-hidden="true">
                      {mine ? (sort.down ? "↓" : "↑") : ""}
                    </span>
                  </button>
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {lines.map((line) => (
            <tr key={line.row.id} data-testid={bgTestid.statsRow(line.row.id)}>
              <th scope="row">
                <LineName line={line} onAbout={onAbout} />
              </th>
              {line.rated ? (
                rates.map((column) => <td key={column}>{figureText(line, column)}</td>)
              ) : (
                <td colSpan={rates.length} className="bg-stats__few">
                  {t("Not enough games yet")}
                </td>
              )}
              <td>{figureText(line, "games")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </TableScroll>
  );
}

function Filters({ lines, filter, onFilter }: { lines: readonly StatLine[]; filter: StatFilter; onFilter: (filter: StatFilter) => void }): ReactElement {
  const tiers = tiersIn(lines);
  const tribes = tribesIn(lines);
  return (
    <>
      {tiers.length > 0 && (
        <select
          className="stats-select"
          data-testid={bgTestid.statsTier}
          aria-label={t("Filter by tier")}
          value={filter.tier}
          onChange={(event) => {
            onFilter({ ...filter, tier: event.currentTarget.value });
          }}
        >
          <option value="">{t("All tiers")}</option>
          {tiers.map((tier) => (
            <option key={tier} value={String(tier)}>
              {tierWord(tier)}
            </option>
          ))}
        </select>
      )}
      {tribes.length > 0 && (
        <select
          className="stats-select"
          data-testid={bgTestid.statsTribe}
          aria-label={t("Filter by tribe")}
          value={filter.tribe}
          onChange={(event) => {
            onFilter({ ...filter, tribe: event.currentTarget.value });
          }}
        >
          <option value="">{t("All tribes")}</option>
          {tribes.map((tribe) => (
            <option key={tribe} value={tribe}>
              {tribeWord(tribe)}
            </option>
          ))}
          <option value={NO_TRIBE}>{t("No tribe")}</option>
        </select>
      )}
    </>
  );
}

type Change = (change: Partial<Asked>) => void;

function Figures({ lines, asked, onChange }: { lines: readonly StatLine[]; asked: Asked & { tab: TableTab }; onChange: Change }): ReactElement {
  const { tab, filter, sort } = asked;
  const [about, setAbout] = useState<StatLine | null>(null);
  const shown = sorted(filtered(lines, filter), sort);
  return (
    <>
      {lines.length === 0 ? (
        <EmptyState text={t("Nothing here has enough games on this patch yet.")} testId={bgTestid.statsEmpty} />
      ) : shown.length === 0 ? (
        <EmptyState
          text={t("Nothing matches the filters.")}
          testId={bgTestid.statsEmpty}
          action={{
            label: t("Clear filters"),
            testId: bgTestid.statsClear,
            onPress: () => {
              onChange({ filter: NO_FILTER });
            },
          }}
        />
      ) : (
        <Table
          tab={tab}
          lines={shown}
          sort={sort}
          onSort={(next) => {
            onChange({ sort: next });
          }}
          onAbout={setAbout}
        />
      )}
      {about !== null && (
        <About
          line={about}
          onClose={() => {
            setAbout(null);
          }}
        />
      )}
    </>
  );
}

const BAD_REQUEST = 400;

type PatchRead = { read: Read<BgStatsView>; gone: boolean; patches: readonly string[] };

/** One patch's figures, held over every tab; `wanted` false, for the Yours tab opened first, reads nothing. */
function usePatch(patch: string | null, wanted: boolean, onGone: () => void): PatchRead {
  const read = useRead(wanted ? (patch ?? "") : null, () => getBattlegroundsStats(patch));
  // The menu stays while another patch loads.
  const [patches, setPatches] = useState<readonly string[]>([]);
  if (read.kind === "ready" && read.value.patches !== patches) setPatches(read.value.patches);
  // An old link's patch, which the server no longer answers, opens the newest.
  const gone = patch !== null && read.kind === "failed" && read.failure.status === BAD_REQUEST;
  useEffect(() => {
    if (gone) onGone();
  }, [gone, onGone]);
  return { read, gone, patches };
}

function PatchFigures({ asked, held: { read, gone, patches }, onChange }: { asked: Asked & { tab: TableTab }; held: PatchRead; onChange: Change }): ReactElement {
  useLocale();
  const lines = read.kind === "ready" ? linesOf(read.value.rows, TABLES[asked.tab], read.value.minGames) : [];
  return (
    <>
      <p className="bg-stats__note" data-testid={bgTestid.statsNote}>
        {t("From players' ranked games on this patch. We update the numbers from time to time, not after every game. Something new shows here once enough games have it.")}
      </p>
      <div className="bg-stats__filters">
        {patches.length > 0 && (
          <label className="bg-stats__patch">
            <span>{t("Patch")}</span>
            <select
              className="stats-select"
              data-testid={bgTestid.statsPatch}
              value={asked.patch ?? (read.kind === "ready" ? read.value.patch : "")}
              onChange={(event) => {
                onChange({ patch: event.currentTarget.value });
              }}
            >
              {patches.map((each) => (
                <option key={each} value={each}>
                  {each}
                </option>
              ))}
            </select>
          </label>
        )}
        <Filters
          lines={lines}
          filter={asked.filter}
          onFilter={(filter) => {
            onChange({ filter });
          }}
        />
      </div>
      {read.kind === "loading" || gone ? (
        <Skeleton variant="table" label={t("Loading statistics…")} testId={bgTestid.statsLoading} />
      ) : read.kind === "failed" ? (
        <LoadFailed what={t("The statistics didn't load.")} failure={read.failure} onRetry={read.retry} testId={bgTestid.statsFailed} />
      ) : (
        <Figures lines={lines} asked={asked} onChange={onChange} />
      )}
    </>
  );
}

/** `signedIn` false is a visitor, who has every tab but their own. */
export default function Statistics({ signedIn }: { signedIn: boolean }): ReactElement {
  useLocale();
  const [asked, setAsked] = useState<Asked>(() => askedOf(window.location.search, signedIn));
  const address = addressOf(asked);
  useEffect(() => {
    if (window.location.pathname !== paths.battlegroundsStats) return;
    window.history.replaceState(window.history.state, "", address);
  }, [address]);
  const [change] = useState(() => (next: Partial<Asked>): void => {
    setAsked((before) => ({ ...before, ...next }));
  });
  const [toNewest] = useState(() => (): void => {
    change({ patch: null });
  });
  const [tables, setTables] = useState(asked.tab !== "yours");
  const held = usePatch(asked.patch, tables, toNewest);
  const tabs: readonly Tab[] = signedIn ? [...TABLE_TABS, "yours"] : TABLE_TABS;
  return (
    <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.stats}>
      <BackLink to={paths.battlegrounds} title={t("Battlegrounds statistics")} />
      <Tabs
        label={t("Statistics views")}
        idPrefix={ID_PREFIX}
        value={asked.tab}
        onChange={(tab) => {
          change({ tab, filter: NO_FILTER });
          if (tab !== "yours") setTables(true);
        }}
        className="one-screen__frame"
        tablistClassName="bg-stats__tabs"
        items={tabs.map((tab) => ({
          id: tab,
          label: tabName(tab),
          testId: bgTestid.statsTab(tab),
          panelClassName: "bg-stats__panel one-screen__body",
          panel: tab === "yours" ? <YourStatistics /> : <PatchFigures asked={{ ...asked, tab }} held={held} onChange={change} />,
        }))}
      />
    </div>
  );
}
