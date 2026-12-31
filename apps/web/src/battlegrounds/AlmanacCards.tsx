// The Almanac's Battlegrounds tab (R10561002): the mode's Units, tavern spells, backrow, heroes and augments, read from
// the content the engine's module holds, each card with the mode's own face. It asks the server for nothing.

import { useMemo, useState, type ReactElement } from "react";

import { CardFace, TermTips, type FaceModel } from "../cards/index.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import { NearFace } from "../cards/NearFace.tsx";
import { EmptyState } from "../empty/EmptyState.tsx";
import { formatNumber, t, useLocale, type Locale } from "../i18n/i18n.ts";
import { foldForSearch } from "../i18n/searchFold.ts";
import { GAME_PARAM, navigate, paths, useSearch } from "../net/navigate.ts";
import { Segmented } from "../tabs/index.ts";
import { faceWords } from "./BgCard.tsx";
import { AugmentIcon, HeroPowerIcon } from "./bgIcons.tsx";
import { augmentText } from "./augmentText.ts";
import { bgContent } from "./content.ts";
import { bgFace, tribeWord } from "./face.ts";
import { powerPrice } from "./HeroPick.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { NO_FILTER, TABLES, filtered, said, tableName, tiersIn, type SaidLine, type StatFilter, type TableTab } from "./statsRows.ts";
import { Filters, tierWord } from "./TierTribeFilters.tsx";
import { bgTestid } from "./testids.ts";
import "./battlegrounds.css";
import "./almanacCards.css";

type Kind = Exclude<TableTab, "tribes">;
const KINDS: readonly Kind[] = ["units", "spells", "backrow", "heroes", "augments"];
const [FIRST_KIND = "units"] = KINDS;

function kindPath(kind: Kind): string {
  const query = new URLSearchParams({ [GAME_PARAM]: "battlegrounds" });
  if (kind !== FIRST_KIND) query.set("tab", kind);
  return `${paths.almanac}?${query.toString()}`;
}

/** `words` are what the search reads. */
type Entry = SaidLine & { id: string; token: boolean; words: string } & (
    | { what: "card"; face: FaceModel }
    | { what: "hero" | "augment" }
  );

function entriesOf(kind: Kind, locale: Locale): Entry[] {
  const content = bgContent();
  return Object.keys(content[kind]).flatMap((id): Entry[] => {
    const line = said(TABLES[kind], id);
    const words = (...more: readonly string[]): string => [line.name, ...line.tribes.map(tribeWord), ...more].join(" ");
    if (kind === "heroes") {
      const power = content.heroes[id]?.power;
      return [{ ...line, id, token: false, what: "hero", words: words(t(power?.name ?? ""), t(power?.text ?? "")) }];
    }
    if (kind === "augments") {
      const augment = content.augments[id];
      return [{ ...line, id, token: false, what: "augment", words: words(augment === undefined ? "" : augmentText(augment)) }];
    }
    const face = bgFace({ id, radiant: false }, locale);
    return face === null ? [] : [{ ...line, id, token: (kind === "backrow" ? undefined : content[kind][id]?.token) === true, what: "card", face, words: words(face.text.full) }];
  });
}

/** By tier, then by name; a Token, which no shop sells, after the rest. */
function inOrder(entries: readonly Entry[], locale: Locale): Entry[] {
  const tiers = tiersIn(entries);
  const place = ({ tier }: Entry): number => (tier === null ? 0 : tiers.indexOf(tier));
  return entries.toSorted((a, b) => Number(a.token) - Number(b.token) || place(a) - place(b) || a.name.localeCompare(b.name, locale));
}

function Card({ id, face, token, tribes }: Pick<Entry, "id" | "token" | "tribes"> & { face: FaceModel }): ReactElement {
  const inspect = useInspectTrigger({ key: `bg-almanac-${id}`, face }, { touchSheet: true });
  return (
    <li className="db-item">
      <button
        type="button"
        className="db-card"
        data-testid={bgTestid.almanacEntry(id)}
        aria-label={[faceWords(face), ...tribes.map(tribeWord), ...(token ? [t("Token")] : [])].join(" · ")}
        {...inspect.handlers}
        onClick={(event) => {
          inspect.openSheet(event.currentTarget);
        }}
      >
        <NearFace className="db-card-face" aria-hidden="true">
          <TermTips>
            <CardFace face={face} layout="full" lazyArt />
          </TermTips>
        </NearFace>
      </button>
      {inspect.overlay}
    </li>
  );
}

function Hero({ id, name }: { id: string; name: string }): ReactElement | null {
  const hero = bgContent().heroes[id];
  if (hero === undefined) return null;
  return (
    <li className="bg-almanac__entry" data-testid={bgTestid.almanacEntry(id)}>
      <HeroPortrait hero={id} />
      <div>
        <h2>{name}</h2>
        <p className="bg-almanac__more">{t("{armor} Armor", { armor: formatNumber(hero.armor) })}</p>
        <p className="bg-almanac__power">
          <HeroPowerIcon hero={id} size="sm" />
          <strong>{t(hero.power.name)}</strong>
          <span className="bg-almanac__more">{powerPrice(hero)}</span>
        </p>
        <p>{t(hero.power.text)}</p>
      </div>
    </li>
  );
}

function Augment({ id, name }: { id: string; name: string }): ReactElement | null {
  const augment = bgContent().augments[id];
  if (augment === undefined) return null;
  return (
    <li className="bg-almanac__entry" data-testid={bgTestid.almanacEntry(id)}>
      <AugmentIcon id={id} size="lg" />
      <div>
        <h2>{name}</h2>
        <p className="bg-almanac__more">{[tierWord(augment.tier), ...(augment.tribe === undefined ? [] : [tribeWord(augment.tribe)])].join(" · ")}</p>
        <p>{augmentText(augment)}</p>
      </div>
    </li>
  );
}

export default function AlmanacCards(): ReactElement {
  const locale = useLocale();
  const asked = new URLSearchParams(useSearch()).get("tab");
  const kind = KINDS.find((known) => known === asked) ?? FIRST_KIND;
  const [narrowed, setNarrowed] = useState<{ kind: Kind; filter: StatFilter }>({ kind, filter: NO_FILTER });
  // Another kind has other tiers and tribes; what is searched for stays.
  const filter = narrowed.kind === kind ? narrowed.filter : NO_FILTER;
  const [search, setSearch] = useState("");
  const entries = useMemo(() => inOrder(entriesOf(kind, locale), locale), [kind, locale]);
  const wanted = foldForSearch(search).split(/\s+/u).filter((word) => word !== "");
  const shown = filtered(entries, filter).filter(({ words }) => {
    const folded = foldForSearch(words);
    return wanted.every((word) => folded.includes(word));
  });
  return (
    <section className="db-browse bg-almanac" aria-label={t("Browse cards")} data-testid={bgTestid.almanac}>
      <div className="db-filters" role="search" aria-label={t("Filter the card pool")}>
        <Segmented
          label={t("Type")}
          className="bg-almanac__kinds"
          value={kind}
          onChange={(next) => {
            navigate(kindPath(next), { replace: true });
          }}
          options={KINDS.map((each) => ({ value: each, label: tableName(each), testId: bgTestid.almanacKind(each) }))}
        />
        <div className="db-filter-row">
          <input
            type="search"
            className="db-search"
            data-testid={bgTestid.almanacSearch}
            placeholder={t("Search cards")}
            aria-label={t("Search cards")}
            value={search}
            onChange={(event) => {
              setSearch(event.currentTarget.value);
            }}
          />
          <Filters
            lines={entries}
            filter={filter}
            onFilter={(next) => {
              setNarrowed({ kind, filter: next });
            }}
          />
        </div>
      </div>
      <div className="db-pool-frame">
        {shown.length === 0 ? (
          <EmptyState
            text={t("Nothing matches the filters.")}
            testId={bgTestid.almanacEmpty}
            action={{
              label: t("Clear filters"),
              onPress: () => {
                setSearch("");
                setNarrowed({ kind, filter: NO_FILTER });
              },
            }}
          />
        ) : (
          <ul key={kind} className={kind === "heroes" || kind === "augments" ? "db-pool bg-almanac__entries" : "db-pool"} aria-label={tableName(kind)}>
            {shown.map((entry) =>
              entry.what === "card" ? (
                <Card key={entry.id} id={entry.id} face={entry.face} token={entry.token} tribes={entry.tribes} />
              ) : entry.what === "hero" ? (
                <Hero key={entry.id} id={entry.id} name={entry.name} />
              ) : (
                <Augment key={entry.id} id={entry.id} name={entry.name} />
              ),
            )}
          </ul>
        )}
      </div>
    </section>
  );
}
