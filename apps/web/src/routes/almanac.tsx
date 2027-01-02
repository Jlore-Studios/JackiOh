// `/almanac`: the public Card Almanac (R630), every card tokens included, without signing in: the
// deck builder's browse pane (game/deckbuilder/CardBrowser.tsx) with nothing that edits a deck. The
// catalog is public (§5.1) and ships in the bundle, so the page asks no server or account for it.
// R1956000: signed in to an active account, it also reads the collection and the session's cosmetics
// ledger (almanacOwnership.ts) and draws an owned card as the viewer's copy; signed out, none of it.
// The page decides nothing (CLAUDE.md rule 7): filters.ts filters and sorts, the cards module draws;
// almanac.css holds only what the browse pane needs without the deck editor's grid around it.
// R3838000: its "Show card text" button prints every face's words, no full art (cardText.tsx); R3838001: every card
// with words opens a hover preview with its whole text beside it, and R3838002 a reference's tooltip does too
// (`AlwaysFullText`).
// R10561001: a tab for each game with cards of its own, named by the address: the card game's, Jlore Jlards' and the
// Infinite Assault's sets in the one browse pane, and Battlegrounds' in its own (battlegrounds/AlmanacCards.tsx).
// R8656000: a dev account also gets an Easter eggs button, the list of cards only a rule or a rare roll makes
// (EasterEggs.tsx).
// R9231000: a card's detail is at its own address, `/almanac/<id>`, which this route also draws; a card with no page
// keeps `?card=` (`almanacCardPath`).

import { Suspense, useCallback, useEffect, useMemo, useState, type ReactElement } from "react";

import { RULE_MADE_DEF_IDS } from "@jackioh/engine/config";
import type { CardDef } from "@jackioh/shared";

import { CARD_CLASSES, type CardClass } from "../cards/cardClass.ts";
import { loadCardTables, readerName } from "../cards/chinese.ts";
import { AlwaysFullText, CardDefsProvider, closeInspect } from "../cards/index.ts";
import { currentCatalog } from "../game/currentCatalog.ts";
import CardBrowser from "../game/deckbuilder/CardBrowser.tsx";
import {
  ALMANAC_CHIP_TAGS,
  DEFAULT_FILTER,
  DEFAULT_SORT,
  almanacPool,
  keepOffered,
  type PoolFilter,
  type PoolSort,
} from "../game/deckbuilder/filters.ts";
import { almanacCardPath, almanacSets, hasCardPage, referencesOf, type CardTab } from "../game/deckbuilder/shelf.ts";
import { useCardWinRates } from "../game/deckbuilder/useCardWinRates.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { PanelErrorBoundary } from "../failed/PanelErrorBoundary.tsx";
import { useLocale, t } from "../i18n/i18n.ts";
import { useAccount } from "../net/gate.ts";
import { cardTitle, notFoundTitle, registerMissingPath, registerTitleOverride } from "../net/head.ts";
import {
  almanacCardIdOf,
  almanacPath,
  currentPath,
  navigate,
  paths,
  screenOf,
  usePathname,
  useSearch,
} from "../net/navigate.ts";
import { writeHead } from "../net/writeHead.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { useAlmanacOwnCopies } from "./almanacOwnership.ts";
import { useAlmanacTabs } from "./almanacTabs.ts";
import { CardTextButton, CardTextFaces, useCardText } from "./cardText.tsx";
import { EasterEggsButton } from "./EasterEggs.tsx";
import { GameTabs } from "./GameTabs.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import { PAGE_TITLE_ID } from "./PageTitle.tsx";
import { routeChunk } from "./routeChunk.tsx";

import "../auth/tavern.css";
import "../game/deckbuilder/deckbuilder.css";
import "./almanac.css";

/** R10929000: only the card game's cards have a class. */
const NO_CLASSES: readonly CardClass[] = [];

const battlegroundsCards = routeChunk(() => import("../battlegrounds/AlmanacCards.tsx"));

export const almanacTestid = {
  /** The page's root. */
  screen: "almanac",
  /** R10561001: a tab of a mode the server has not answered for, and its failed answer. */
  waiting: "almanac-waiting",
  failed: "almanac-failed",
} as const;

/**
 * The detail view's line under the glossary: the card's rarity; for a token, the rarity it prints
 * (if any) and that it never goes in a deck (L3), "Rare · Token · not deckable". A rule-made card that is
 * no token (R1857001's Dormant Starship) reads its rarity and "not deckable", "Legendary · not deckable".
 */
export function almanacMeta(def: CardDef): string {
  // #711: wrapped where it is built (called per render), the rarity through the dictionary's rarity words.
  if (!def.token && !def.tags.includes("Token")) {
    return RULE_MADE_DEF_IDS.includes(def.id) ? [t(def.rarity), t("not deckable")].join(" · ") : t(def.rarity);
  }
  const printed = def.printedRarity === undefined ? [] : [t(def.printedRarity)];
  return [...printed, t("Token"), t("not deckable")].join(" · ");
}

export type AlmanacRouteProps = {
  /** R9231000: the app's 404 panel, drawn for `/almanac/<id>` naming no card (`main.tsx`, which a component spec must not reach). */
  notFound?: (path: string) => ReactElement;
};

export default function AlmanacRoute({ notFound }: AlmanacRouteProps): ReactElement | null {
  const locale = useLocale();
  const [chosen, setFilter] = useState<PoolFilter>(DEFAULT_FILTER);
  const [sort, setSort] = useState<PoolSort>(DEFAULT_SORT);
  // R9231000: `/almanac/<id>`, or R630's `?card=<id>`, opens that card's detail and the URL follows the
  // detail, so a card's page can be shared; it follows the address on every move (R2118000: the command
  // menu opens a card there).
  const address = usePathname();
  const pathCardId = almanacCardIdOf(address);
  const search = useSearch();
  const searched = new URLSearchParams(search).get("card");
  const linked = pathCardId ?? searched;
  // #4180: the module's catalog (`game/currentCatalog.ts`); the page sits behind `EngineGate`.
  const catalog = currentCatalog();
  const detailCardId = linked !== null && Object.hasOwn(catalog.cards, linked) ? linked : null;
  const detailDef = detailCardId === null ? undefined : catalog.cards[detailCardId];
  const missing = pathCardId !== null && detailDef === undefined;
  // R9231000: whether the open card has a page of its own, its address, and the cards its text names.
  const card = useMemo(
    () =>
      detailDef === undefined
        ? null
        : { page: hasCardPage(detailDef), path: almanacCardPath(detailDef), named: referencesOf(catalog.cards, detailDef) },
    [catalog, detailDef],
  );
  const winRates = useCardWinRates(sort.key);
  // R1956000: an active account's own cards, as the gated screens' ownership has them (main.tsx).
  const account = useAccount();
  const own = useAlmanacOwnCopies(account.kind === "ready" && account.me.profile.status === "active" ? account.token : null);
  const cardText = useCardText();
  const { tabs, shown, mode } = useAlmanacTabs(search, detailDef?.set ?? null, account.kind);
  const tab: CardTab = shown === "battlegrounds" ? "cards" : shown;
  const sets = almanacSets(tab);
  const tags = ALMANAC_CHIP_TAGS[tab];
  const classes = tab === "cards" ? CARD_CLASSES : NO_CLASSES;
  // The chips chosen on another tab are kept for it, and hide nothing here.
  const filter = useMemo(() => keepOffered(chosen, sets, tags, classes), [chosen, sets, tags, classes]);

  const pool = useMemo(
    () => almanacPool(catalog, filter, sort, winRates.rates ?? undefined, locale, tab),
    [catalog, filter, sort, winRates.rates, locale, tab],
  );
  // R9231000: a card reached by its other address moves to its own, in place.
  // Only on the Almanac's own screen: a move away (to `/stats?card=…`) is not a card's other address.
  const moveTo =
    screenOf(address) === paths.almanac && card !== null && (pathCardId === null) === card.page ? card.path : null;
  useEffect(() => {
    if (moveTo !== null) navigate(moveTo, { replace: true });
  }, [moveTo]);

  // R9231000: a card's own address is titled with its name; one naming no card is a 404, with no canonical.
  const titled = missing || (pathCardId !== null && card?.page === true);
  useEffect(() => {
    if (!titled) return;
    const releaseTitle = registerTitleOverride(
      detailDef === undefined ? notFoundTitle : () => cardTitle(readerName(detailDef)),
    );
    const releaseMissing = detailDef === undefined ? registerMissingPath(address) : null;
    writeHead(address);
    // A Chinese reader's name for the card may still be on its way (#4180): written again once the tables are in.
    let live = true;
    void loadCardTables().then(
      () => {
        if (live) writeHead(address);
      },
      () => undefined,
    );
    return () => {
      live = false;
      releaseTitle();
      releaseMissing?.();
      writeHead(currentPath());
    };
  }, [titled, detailDef, address, locale]);

  const openDetail = useCallback(
    (cardId: string) => {
      const def = catalog.cards[cardId];
      if (def === undefined) return;
      // At most one inspect overlay at a time, as in the deck editor.
      closeInspect();
      navigate(almanacCardPath(def), { replace: true });
    },
    [catalog],
  );
  const named = card?.named ?? [];

  if (missing) return notFound?.(address) ?? null;

  // R279: a reference in a card's text shows the card the catalog names.
  return (
    <CardDefsProvider defs={catalog.cards}>
      <CardTextFaces shown={cardText.shown}>
        <AlwaysFullText>
          <div className="app-shell app-shell--wide tavern deckbuilder almanac" data-testid={almanacTestid.screen}>
            <header className="db-header">
              <BackLink title={t("Almanac")}>
                <CardTextButton shown={cardText.shown} onToggle={cardText.toggle} />
                <EasterEggsButton account={account} cards={catalog.cards} onOpenCard={openDetail} />
              </BackLink>
            </header>
            <GameTabs games={tabs} shown={shown} pathOf={almanacPath} />
            {/* R7363000 */}
            <section className="almanac-main" aria-labelledby={PAGE_TITLE_ID}>
              {mode !== null && mode.failure !== null && mode.open === null ? (
                <LoadFailed what={t("This page didn't load.")} failure={mode.failure} onRetry={mode.retry} testId={almanacTestid.failed} />
              ) : mode?.open === null ? (
                <Skeleton variant="grid" label={t("Loading…")} testId={almanacTestid.waiting} />
              ) : shown === "battlegrounds" ? (
                <PanelErrorBoundary
                  load={battlegroundsCards.load}
                  fallback={({ busy, outdated, retry }) => (
                    <LoadFailed
                      what={t("This page didn't load.")}
                      busy={busy}
                      // R9582000: an old page's chunk is gone from the site, and only a reload gets the new one.
                      onRetry={outdated ? () => window.location.reload() : retry}
                      testId={almanacTestid.failed}
                    />
                  )}
                >
                  <Suspense fallback={<Skeleton variant="grid" label={t("Loading…")} testId={almanacTestid.waiting} />}>
                    <battlegroundsCards.Screen />
                  </Suspense>
                </PanelErrorBoundary>
              ) : (
                <CardBrowser
                  key={tab}
                  catalog={catalog}
                  pool={pool}
                  filter={filter}
                  onFilter={setFilter}
                  sort={sort}
                  onSort={setSort}
                  winRates={winRates}
                  ownedControl={false}
                  tags={tags}
                  sets={sets}
                  classes={classes}
                  onInspect={openDetail}
                  own={own ?? undefined}
                  // #2334: about 700 cards, of which a screen shows a dozen.
                  virtual
                  detail={
                    detailCardId === null || detailDef === undefined
                      ? null
                      : {
                          cardId: detailCardId,
                          meta: (
                            <>
                              <span className="db-detail-meta">{almanacMeta(detailDef)}</span>
                              {/* R9231000: every card its text names, as a link to that card's page. */}
                              {named.length === 0 ? null : (
                                <span className="almanac-refs">
                                  <span>{t("Reference cards")}</span>
                                  {named.map((other) => (
                                    <a
                                      key={other.id}
                                      href={almanacCardPath(other)}
                                      // In place, as every card change here: a pushed one reopened on Back.
                                      onClick={followInApp(almanacCardPath(other), undefined, { replace: true })}
                                    >
                                      {readerName(other)}
                                    </a>
                                  ))}
                                </span>
                              )}
                            </>
                          ),
                        }
                  }
                  // R654: the deck builder's compact statistics block, from the public card aggregates.
                  showStats
                  onCloseDetail={() => {
                    navigate(almanacPath(shown), { replace: true });
                  }}
                />
              )}
            </section>
          </div>
        </AlwaysFullText>
      </CardTextFaces>
    </CardDefsProvider>
  );
}
