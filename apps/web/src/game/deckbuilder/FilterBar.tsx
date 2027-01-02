// The deck builder's filter bar. The Card Almanac (R630) renders the same bar with no "owned only"
// control and its own tag chips; without those two props the bar is the deck builder's.
//
// Controlled and dumb: the filter and the sort live in `Deckbuilder`, and what they mean lives in
// filters.ts. Chips are real toggle buttons (`aria-pressed`, `mixed` while excluding, R5528000),
// so a keyboard and a screen reader get the same control a pointer does.
//
// The cost chips are always on show. The set, class, type, tag and rarity rows fold behind a "Filters"
// toggle wherever they would crowd the pool: a phone, and any screen under about 860 px tall
// (deckbuilder.css). The fold is the one piece of state this component owns: it is layout, not a
// filter, and the chips stay mounted either way.

import { useId, useState, type ReactElement, type ReactNode } from "react";

import type { CardType, KeywordKind, Rarity, SetName, Tag } from "@jackioh/shared";

import { CARD_CLASSES, type CardClass } from "../../cards/cardClass.ts";
import { ClassGlyph } from "../../cards/ClassMark.tsx";
import { readerTerms } from "../../cards/chinese.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { cardsWord } from "../countWords.ts";
import {
  COST_BUCKETS,
  DECK_CHIP_TAGS,
  DEFAULT_FILTER,
  FILTER_RARITIES,
  FILTER_SETS,
  FILTER_TYPES,
  OWNERSHIPS,
  SORT_KEYS,
  chipStateOf,
  cycledChip,
  type ChipState,
  type CostBucket,
  type Ownership,
  type PoolFilter,
  type PoolSort,
  type SortKey,
} from "./filters.ts";
import {
  DB_FILTERS,
  DB_FILTER_CLEAR,
  DB_FILTER_TOGGLE,
  DB_FILTER_OWNED,
  DB_FILTER_OWNED_REASON,
  DB_RESULT_COUNT,
  DB_SEARCH,
  DB_SORT,
  DB_SORT_DIR,
  filterClassId,
  filterCostId,
  filterKeywordId,
  filterOwnershipId,
  filterRarityId,
  filterSetId,
  filterTagId,
  filterTypeId,
} from "./testids.ts";

type FilterBarProps = {
  filter: PoolFilter;
  onFilter: (next: PoolFilter) => void;
  sort: PoolSort;
  onSort: (next: PoolSort) => void;
  /** How many pool cards the current filter shows. */
  count: number;
  /** True when the collection could not be read: ownership is unknown, so the toggle is inert. */
  ownedUnavailable?: boolean;
  /** False leaves the "owned only" control out altogether (the almanac has no collection). */
  ownedControl?: boolean;
  /** The tag chips, in order; the deck builder's `DECK_CHIP_TAGS` (R1381) when absent. */
  tags?: readonly Tag[];
  /** The set chips, in order; the deck builder's `FILTER_SETS` (R1380) when absent, the almanac's are its tab's; one set alone draws none (R10561001). */
  sets?: readonly SetName[];
  /** R10929000: the class chips, in order; every class and Neutral when absent. None are drawn for an empty list (the almanac's tabs of cards with no class). */
  classes?: readonly CardClass[];
  /** Issue #3734: the sorts the select offers, in order; every `SORT_KEYS` entry when absent (the Collection has no win rates to sort by). */
  sorts?: readonly SortKey[];
  /** Issue #3734: the keyword chips, in order. None are drawn when absent (the deck builder's bar has none). */
  keywords?: readonly KeywordKind[];
  /** Issue #3734: the Collection's view of what is owned. When given, three chips (All, Owned, Missing) stand in
   *  for the "Owned only" box, and `filter.ownedOnly` is not read. */
  ownership?: Ownership;
  onOwnership?: (next: Ownership) => void;
  /**
   * Issue #3734: the Collection draws the bar in two places: "toolbar" is the search, the sort, the count and Clear, always
   * on show above the grid; "chips" is every chip row, open and stacked with no fold, in a sidebar or a sheet. Absent, the
   * bar is whole, as the deck builder draws it.
   */
  part?: "toolbar" | "chips";
};

const SORT_LABELS: Readonly<Record<SortKey, string>> = {
  cost: "Cost",
  name: "Name",
  rarity: "Rarity",
  attack: "Attack",
  health: "Health",
  type: "Type",
  // Not "Win rate": the select is as wide as its widest label, and at 390 px a wider one pushes the
  // pool's first row below the first screen (B39).
  winRate: "Win rate",
  set: "Set",
  newest: "Newest",
};

const OWNERSHIP_LABELS: Readonly<Record<Ownership, string>> = { all: "All", owned: "Owned", missing: "Missing" };

type ChipProps = {
  testId: string;
  /** R5528000: off, include or exclude; excluded chips read as excluded without relying on colour alone. */
  state: ChipState;
  label: string;
  title?: string;
  className: string;
  onToggle: () => void;
  /** Rarity chips carry their rarity, so the CSS can reuse the `--rarity-*` tokens. */
  rarity?: Rarity;
  /** R10929000: a class chip's glyph, before its name. */
  glyph?: ReactNode;
};

function Chip({ testId, state, label, title, className, onToggle, rarity, glyph }: ChipProps): ReactElement {
  const excluded = state === "exclude";
  const excluding = t("Excluding {name}", { name: label });
  return (
    <button
      type="button"
      className={`db-chip button-secondary ${className}${excluded ? " db-chip--exclude" : ""}`}
      data-testid={testId}
      aria-pressed={state === "include" ? "true" : state === "exclude" ? "mixed" : "false"}
      aria-label={excluded ? excluding : undefined}
      title={excluded ? excluding : title}
      onClick={onToggle}
      data-rarity={rarity}
    >
      {glyph}
      {excluded ? (
        <>
          <span aria-hidden="true">− </span>
          <s>{label}</s>
        </>
      ) : (
        label
      )}
    </button>
  );
}

export default function FilterBar(props: FilterBarProps): ReactElement {
  const {
    filter,
    onFilter,
    sort,
    onSort,
    count,
    ownedUnavailable = false,
    ownedControl = true,
    tags = DECK_CHIP_TAGS,
    sets = FILTER_SETS,
    classes = CARD_CLASSES,
    sorts = SORT_KEYS,
    keywords,
    ownership,
    onOwnership,
    part,
  } = props;
  // The type, tag and rarity chips print the card frame's own words in the reader's language
  // (cards/chinese.ts, R1303); a language with no card table reads the catalog's English.
  const terms = readerTerms();

  const setSets = (set: SetName) => {
    const next = cycledChip(filter.sets, filter.excludedSets, set);
    onFilter({ ...filter, sets: next.include, excludedSets: next.exclude });
  };
  const setClasses = (cardClass: CardClass) => {
    const next = cycledChip(filter.classes, filter.excludedClasses, cardClass);
    onFilter({ ...filter, classes: next.include, excludedClasses: next.exclude });
  };
  const setCosts = (bucket: CostBucket) => {
    const next = cycledChip(filter.costs, filter.excludedCosts, bucket);
    onFilter({ ...filter, costs: next.include, excludedCosts: next.exclude });
  };
  const setTypes = (type: CardType) => {
    const next = cycledChip(filter.types, filter.excludedTypes, type);
    onFilter({ ...filter, types: next.include, excludedTypes: next.exclude });
  };
  const setTags = (tag: Tag) => {
    const next = cycledChip(filter.tags, filter.excludedTags, tag);
    onFilter({ ...filter, tags: next.include, excludedTags: next.exclude });
  };
  const setRarities = (rarity: Rarity) => {
    const next = cycledChip(filter.rarities, filter.excludedRarities, rarity);
    onFilter({ ...filter, rarities: next.include, excludedRarities: next.exclude });
  };
  const setKeywords = (kind: KeywordKind) => {
    const next = cycledChip(filter.keywords, filter.excludedKeywords, kind);
    onFilter({ ...filter, keywords: next.include, excludedKeywords: next.exclude });
  };

  const nextDir = sort.dir === "asc" ? "desc" : "asc";
  const [expanded, setExpanded] = useState(false);
  const chipsId = useId();
  // Issue #7211: the collection could not be read, so the Owned only box is off. The label
  // carries the reason as its title (a disabled checkbox fires hover unreliably) and the note
  // beside it is the touch path, as the capped deck actions' `ws-cap-note` does it.
  const ownedReasonId = useId();
  const ownedReason = t("Your collection didn't load, so the Owned only filter is off.");
  // The toggle counts what it hides: the cost chips are never folded away.
  const withToolbar = part !== "chips";
  const withChips = part !== "toolbar";
  const ownershipGroup =
    ownership === undefined ? null : (
      <div className="db-chip-group" role="group" aria-label={t("Owned")}>
        {OWNERSHIPS.map((view) => (
          <Chip
            key={view}
            testId={filterOwnershipId(view)}
            className="db-chip--ownership"
            state={ownership === view ? "include" : "off"}
            label={t(OWNERSHIP_LABELS[view])}
            onToggle={() => {
              onOwnership?.(view);
            }}
          />
        ))}
      </div>
    );
  const active =
    filter.sets.size +
    filter.classes.size +
    filter.types.size +
    filter.tags.size +
    filter.keywords.size +
    filter.rarities.size +
    filter.excludedSets.size +
    filter.excludedClasses.size +
    filter.excludedTypes.size +
    filter.excludedTags.size +
    filter.excludedKeywords.size +
    filter.excludedRarities.size;

  return (
    <div
      className={part === undefined ? "db-filters" : `db-filters db-filters--${part}`}
      // The Collection draws the bar in two places at once (a sheet's chips and the toolbar), so only the whole bar and the toolbar carry the id.
      data-testid={part === "chips" ? undefined : DB_FILTERS}
      data-expanded={expanded || part === "chips" ? "true" : "false"}
      role={part === "chips" ? "group" : "search"}
      aria-label={part === "chips" ? t("Filters") : t("Filter the card pool")}
    >
      {withToolbar ? (
        <div className="db-filter-row db-filter-row--top">
          <input
            type="search"
            className="db-search"
            data-testid={DB_SEARCH}
            placeholder={t("Search name, text, keyword, tag…")}
            aria-label={t("Search cards")}
            value={filter.search}
            onChange={(event) => {
              onFilter({ ...filter, search: event.target.value });
            }}
          />
          {ownership !== undefined ? (
            part === undefined ? (
              ownershipGroup
            ) : null
          ) : ownedControl ? (
            <>
              <label className="db-owned" title={ownedUnavailable ? ownedReason : undefined}>
                <input
                  type="checkbox"
                  data-testid={DB_FILTER_OWNED}
                  checked={filter.ownedOnly}
                  disabled={ownedUnavailable}
                  aria-describedby={ownedUnavailable ? ownedReasonId : undefined}
                  onChange={(event) => {
                    onFilter({ ...filter, ownedOnly: event.target.checked });
                  }}
                />
                <span>{t("Owned only")}</span>
              </label>
              {ownedUnavailable ? (
                <p className="ws-cap-note" id={ownedReasonId} data-testid={DB_FILTER_OWNED_REASON}>
                  {ownedReason}
                </p>
              ) : null}
            </>
          ) : null}
          {/* The sort and its direction wrap as one, so the arrow never ends up alone on a row. */}
          <span className="db-sort-group">
            <label className="db-sort">
              <span className="db-group-label">{t("Sort")}</span>
              <select
                className="db-sort-select"
                data-testid={DB_SORT}
                value={sort.key}
                onChange={(event) => {
                  const key = sorts.find((candidate) => candidate === event.target.value);
                  if (key !== undefined) onSort({ ...sort, key });
                }}
              >
                {sorts.map((key) => (
                  <option key={key} value={key}>
                    {t(SORT_LABELS[key])}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              className="db-sort-dir"
              data-testid={DB_SORT_DIR}
              data-dir={sort.dir}
              aria-label={sort.dir === "asc" ? t("Ascending; switch to descending") : t("Descending; switch to ascending")}
              title={sort.dir === "asc" ? t("Ascending") : t("Descending")}
              onClick={() => {
                onSort({ ...sort, dir: nextDir });
              }}
            >
              <span aria-hidden="true">{sort.dir === "asc" ? "↑" : "↓"}</span>
            </button>
          </span>
          {part !== undefined ? null : (
            <button
              type="button"
              className="db-filter-toggle"
              data-testid={DB_FILTER_TOGGLE}
              data-active={active > 0 ? "true" : "false"}
              aria-expanded={expanded}
              aria-controls={chipsId}
              onClick={() => {
                setExpanded(!expanded);
              }}
            >
              {active > 0 ? t("Filters · {count}", { count: formatNumber(active) }) : t("Filters")}
            </button>
          )}
          {/* The count and Clear close the top row rather than taking a row of their own, so a
              1280x720 screen shows a full row of cards under the filters. */}
          <span className="db-status">
            <span
              className="db-result-count"
              data-testid={DB_RESULT_COUNT}
              data-count={String(count)}
              role="status"
              aria-live="polite"
            >
              {cardsWord(count)}
            </span>
            <button
              type="button"
              className="db-filter-clear"
              data-testid={DB_FILTER_CLEAR}
              onClick={() => {
                onFilter(DEFAULT_FILTER);
                onOwnership?.("all");
              }}
            >
              {t("Clear filters")}
            </button>
          </span>
        </div>
      ) : null}

      {withChips ? (
        <>
        {part === "chips" && ownershipGroup !== null ? <div className="db-filter-row">{ownershipGroup}</div> : null}
        <div className="db-filter-row db-filter-row--cost">
          <div className="db-chip-group" role="group" aria-label={t("Cost")}>
            <span className="db-group-label" aria-hidden="true">
              {t("Cost")}
            </span>
            {COST_BUCKETS.map((bucket) => (
              <Chip
                key={bucket}
                testId={filterCostId(bucket)}
                className="db-chip--cost"
                state={chipStateOf(filter.costs, filter.excludedCosts, bucket)}
                label={bucket}
                title={t("({cost}) Cost", { cost: bucket })}
                onToggle={() => {
                  setCosts(bucket);
                }}
              />
            ))}
          </div>
        </div>

        <div className="db-filter-chips" id={chipsId}>
          {classes.length === 0 ? null : (
            <div className="db-filter-row">
              <div className="db-chip-group" role="group" aria-label={t("Class")}>
                <span className="db-group-label" aria-hidden="true">
                  {t("Class")}
                </span>
                {classes.map((cardClass) => (
                  <Chip
                    key={cardClass}
                    testId={filterClassId(cardClass)}
                    className="db-chip--class"
                    state={chipStateOf(filter.classes, filter.excludedClasses, cardClass)}
                    label={t(cardClass)}
                    glyph={<ClassGlyph cardClass={cardClass} />}
                    onToggle={() => {
                      setClasses(cardClass);
                    }}
                  />
                ))}
              </div>
            </div>
          )}
          <div className="db-filter-row">
            {sets.length < 2 ? null : (
              <div className="db-chip-group" role="group" aria-label={t("Set")}>
                <span className="db-group-label" aria-hidden="true">
                  {t("Set")}
                </span>
                {sets.map((set) => (
                  <Chip
                    key={set}
                    testId={filterSetId(set)}
                    className="db-chip--set"
                    state={chipStateOf(filter.sets, filter.excludedSets, set)}
                    label={t(set)}
                    onToggle={() => {
                      setSets(set);
                    }}
                  />
                ))}
              </div>
            )}
            <div className="db-chip-group" role="group" aria-label={t("Type")}>
              <span className="db-group-label" aria-hidden="true">
                {t("Type")}
              </span>
              {FILTER_TYPES.map((type) => (
                <Chip
                  key={type}
                  testId={filterTypeId(type)}
                  className="db-chip--type"
                  state={chipStateOf(filter.types, filter.excludedTypes, type)}
                  label={terms?.types[type] ?? type}
                  onToggle={() => {
                    setTypes(type);
                  }}
                />
              ))}
            </div>
          </div>

          <div className="db-filter-row">
            <div className="db-chip-group" role="group" aria-label={t("Tag")}>
              <span className="db-group-label" aria-hidden="true">
                {t("Tag")}
              </span>
              {tags.map((tag) => (
                <Chip
                  key={tag}
                  testId={filterTagId(tag)}
                  className="db-chip--tag"
                  state={chipStateOf(filter.tags, filter.excludedTags, tag)}
                  label={terms?.tags[tag] ?? tag}
                  onToggle={() => {
                    setTags(tag);
                  }}
                />
              ))}
            </div>
            <div className="db-chip-group" role="group" aria-label={t("Rarity")}>
              <span className="db-group-label" aria-hidden="true">
                {t("Rarity")}
              </span>
              {FILTER_RARITIES.map((rarity) => (
                <Chip
                  key={rarity}
                  testId={filterRarityId(rarity)}
                  className="db-chip--rarity"
                  state={chipStateOf(filter.rarities, filter.excludedRarities, rarity)}
                  label={terms?.rarities[rarity] ?? rarity}
                  onToggle={() => {
                    setRarities(rarity);
                  }}
                  rarity={rarity}
                />
              ))}
            </div>
          </div>

          {keywords === undefined ? null : (
            <div className="db-filter-row">
              <div className="db-chip-group" role="group" aria-label={t("Keyword")}>
                <span className="db-group-label" aria-hidden="true">
                  {t("Keyword")}
                </span>
                {keywords.map((kind) => (
                  <Chip
                    key={kind}
                    testId={filterKeywordId(kind)}
                    className="db-chip--keyword"
                    state={chipStateOf(filter.keywords, filter.excludedKeywords, kind)}
                    label={terms?.keywords[kind] ?? kind}
                    onToggle={() => {
                      setKeywords(kind);
                    }}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
        </>
      ) : null}
    </div>
  );
}
