// `/purchases`: the odds and the pity of every pack (#1665, part of #1651, SPEC §14.4, R1665000), every
// figure in a table (#3188). Public like `/terms` (main.tsx serves it ungated); a visitor with no session
// makes no request, and each read is `withSession`'s (R194). The client computes nothing (CLAUDE.md rule
// 7): every figure is the server's, only formatted, and a rate of 0 shows as a dash. A failed read
// offers Try again in its place (#1774), as elsewhere (#1691). R3015003: both odds list the chance a pull
// grants a variant's levels out of order (`levelSkip`). R10042000: the cosmetic packs also list the chance of a hero, an
// emote, a picture and a frame, for what the reader owns; R10042001, R10042002: what the featured section and the bundles
// cost.

import { COSMETIC_PACK_FLOOR_RARITY, COSMETIC_PACK_SLOTS, PACK_FLOOR_RARITY } from "@jackioh/server-config";
import { useEffect, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import {
  getCosmeticPacks,
  getPacks,
  getShop,
  type CosmeticPacksResponse,
  type KindOdds,
  type PacksResponse,
  type ShopResponse,
  type TierOdds,
} from "../net/api.ts";
import { readFailureOf, withSession, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { readSession } from "../net/session.ts";
import { ODDS_RARITIES, PITY_RARITIES, percent } from "../packs/packs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import type { SkeletonVariant } from "../skeleton/Skeleton.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import { Wordmark } from "./Wordmark.tsx";

import "../auth/tavern.css";
import "./privacy.css";
import "./purchases.css";

export const purchasesTestid = {
  screen: "purchases-screen",
  disclaimer: "purchases-disclaimer",
  signIn: "purchases-sign-in",
  loading: (place: PurchasesPlace) => `purchases-${place}-loading`,
  loadError: (place: PurchasesPlace) => `purchases-${place}-load-error`,
  retry: (place: PurchasesPlace) => `purchases-${place}-retry`,
  cardPacks: "purchases-card-packs",
  cardPacksSummary: "purchases-card-packs-summary",
  odds: "purchases-odds",
  oddsRow: (key: string) => `purchases-odds-${key}`,
  duplicates: "purchases-duplicates",
  duplicate: "purchases-duplicate",
  duplicateRow: (key: string) => `purchases-duplicate-${key}`,
  duplicateNote: "purchases-duplicate-note",
  levelSkip: "purchases-level-skip",
  cosmeticLevelSkip: "purchases-cosmetic-level-skip",
  cosmeticPacks: "purchases-cosmetic-packs",
  cosmeticPacksSummary: "purchases-cosmetic-packs-summary",
  cosmetic: "purchases-cosmetic",
  cosmeticRow: (key: string) => `purchases-cosmetic-${key}`,
  kinds: "purchases-kinds",
  kindRow: (key: string) => `purchases-kind-${key}`,
  byName: "purchases-by-name",
  priceRow: (key: string) => `purchases-price-${key}`,
  bundles: "purchases-bundles",
  pity: "purchases-pity",
  pityRow: (key: string) => `purchases-pity-${key}`,
} as const;

/** Where a read's wait or failure shows: the card packs', the duplicates' and the pity's all read `GET /api/packs`. */
export type PurchasesPlace = "card-packs" | "duplicates" | "cosmetic-packs" | "by-name" | "pity";

type Read<T> =
  | { kind: "loading" }
  | { kind: "ready"; value: T }
  | ({ kind: "failed"; retry: () => void } & ReadFailure);

/** `read` with the session as it is then (R194), at first and again each time Try again asks. */
function useRead<T>(read: (token: string) => Promise<T>): Read<T> {
  const [state, setState] = useState<Read<T>>({ kind: "loading" });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let canceled = false;
    withSession(read).then(
      (value) => {
        if (!canceled) setState({ kind: "ready", value });
      },
      (cause: unknown) => {
        if (canceled) return;
        setState({
          kind: "failed",
          ...readFailureOf(cause),
          retry: () => {
            setState({ kind: "loading" });
            setAttempt((before) => before + 1);
          },
        });
      },
    );
    return () => {
      canceled = true;
    };
  }, [read, attempt]);
  return state;
}

function failedWords(place: PurchasesPlace): string {
  switch (place) {
    case "cosmetic-packs":
      return t("The cosmetic pack odds didn't load.");
    case "by-name":
      return t("The featured cosmetics' prices didn't load.");
    default:
      return t("The card pack odds didn't load.");
  }
}

/** The read's answer, or its wait or its failure with Try again, in the same place. */
function Answered<T>({
  read,
  place,
  loading,
  skeleton,
  children,
}: {
  read: Read<T>;
  place: PurchasesPlace;
  loading: string;
  skeleton: SkeletonVariant;
  children: (value: T) => ReactElement;
}): ReactElement {
  switch (read.kind) {
    case "loading":
      return <Skeleton variant={skeleton} label={loading} testId={purchasesTestid.loading(place)} />;
    case "failed":
      return (
        <LoadFailed
          what={failedWords(place)}
          failure={read}
          onRetry={read.retry}
          testId={purchasesTestid.loadError(place)}
          retryTestId={purchasesTestid.retry(place)}
        />
      );
    case "ready":
      return children(read.value);
  }
}

/** What a rate with no chance shows in a table (a rarity a roll never lands on). */
const NO_ODDS = "—";

/** The server's bundle percent is out of this. */
const PERCENT_WHOLE = 100;

function oddsCell(rate: number): string {
  return rate === 0 ? NO_ODDS : percent(rate);
}

/** A table of two rolls' odds, a rarity to a row: Common to Mythic, each roll's chance in its own column. */
function RarityTable({
  testId,
  rowTestId,
  first,
  second,
}: {
  testId: string;
  rowTestId: (key: string) => string;
  first: { head: string; rates: TierOdds };
  second: { head: string; rates: TierOdds };
}): ReactElement {
  return (
    <table className="purchases-odds" data-testid={testId}>
      <thead>
        <tr>
          <th scope="col">{t("Rarity")}</th>
          <th scope="col">{first.head}</th>
          <th scope="col">{second.head}</th>
        </tr>
      </thead>
      <tbody>
        {ODDS_RARITIES.map(({ key, rarity }) => (
          <tr key={key} data-testid={rowTestId(key)}>
            <th scope="row">{t(rarity)}</th>
            <td>{oddsCell(first.rates[key])}</td>
            <td>{oddsCell(second.rates[key])}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A card pack slot's odds and the guaranteed slot's, as `GET /api/packs` states them (R1339000). */
function SlotOdds({ odds }: { odds: PacksResponse["odds"] }): ReactElement {
  return (
    <RarityTable
      testId={purchasesTestid.odds}
      rowTestId={purchasesTestid.oddsRow}
      first={{ head: t("Each card"), rates: odds.slot }}
      second={{ head: t("Guaranteed card"), rates: odds.flooredSlot }}
    />
  );
}

/**
 * R3015003: how a pull grants a variant's levels: its next level, and `chance` of the time, where a higher one is
 * left, that one and every level below it instead.
 */
function LevelSkip({ chance, testid }: { chance: number; testid: string }): ReactElement {
  return (
    <p data-testid={testid}>
      {t(
        "A variant drops its next level. {chance} of the time, when a higher level is left, it drops that level and every level below it instead.",
        { chance: percent(chance) },
      )}
    </p>
  );
}

/** What a duplicate becomes: a cosmetic of the table's rarity, or, on the global roll, an account cosmetic (R1661001). */
function DuplicateOdds({ odds }: { odds: PacksResponse["odds"] }): ReactElement {
  const { chance, tiers } = odds.globalCosmetic;
  return (
    <>
      <p>{t("A card you already own becomes a cosmetic.")}</p>
      <RarityTable
        testId={purchasesTestid.duplicate}
        rowTestId={purchasesTestid.duplicateRow}
        first={{ head: t("Cosmetic"), rates: odds.duplicateCosmetic }}
        second={{ head: t("Account cosmetic ({chance} of duplicates)", { chance: percent(chance) }), rates: tiers }}
      />
      <p data-testid={purchasesTestid.duplicateNote}>
        {t("If you already own every cosmetic of that rarity, the duplicate fills both token bars instead.")}
      </p>
      <LevelSkip chance={odds.levelSkip} testid={purchasesTestid.levelSkip} />
    </>
  );
}

/** R10042000: each kind an account wears or plays, by its key in the answer; read at draw time, so in the reader's language. */
function kindRows(): readonly { key: keyof KindOdds; name: string }[] {
  return [
    { key: "hero", name: t("Hero") },
    { key: "emote", name: t("Emote") },
    { key: "picture", name: t("Picture") },
    { key: "frame", name: t("Frame") },
  ];
}

/** R10042000: a cosmetic pack slot's chance of each new kind, as the server worked it out for what the reader owns. */
function KindTable({ odds }: { odds: CosmeticPacksResponse["odds"] }): ReactElement {
  return (
    <>
      <table className="purchases-odds" data-testid={purchasesTestid.kinds}>
        <thead>
          <tr>
            <th scope="col">{t("Kind")}</th>
            <th scope="col">{t("Each slot")}</th>
            <th scope="col">{t("Guaranteed slot")}</th>
          </tr>
        </thead>
        <tbody>
          {kindRows().map(({ key, name }) => (
            <tr key={key} data-testid={purchasesTestid.kindRow(key)}>
              <th scope="row">{name}</th>
              <td>{oddsCell(odds.kinds[key])}</td>
              <td>{oddsCell(odds.flooredKinds[key])}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p>{t("These are the odds for your collection. They change as you collect, because a pack never repeats a cosmetic you own.")}</p>
    </>
  );
}

/** R10042001, R10042002: what a cosmetic costs by name, by its rarity, and what a bundle takes off. */
function ByName({ shop }: { shop: ShopResponse }): ReactElement {
  const { prices, bundlePercent, periodDays } = shop;
  return (
    <>
      <p>
        {t("The Shop's Featured section sells a few cosmetics by name. Everyone sees the same ones, and they change every {days} days.", {
          days: formatNumber(periodDays),
        })}
      </p>
      <table className="purchases-odds" data-testid={purchasesTestid.byName}>
        <thead>
          <tr>
            <th scope="col">{t("Rarity")}</th>
            <th scope="col">{t("Price")}</th>
          </tr>
        </thead>
        <tbody>
          {ODDS_RARITIES.flatMap(({ key, rarity }) =>
            key === "common" || key === "rare"
              ? []
              : [
                  <tr key={key} data-testid={purchasesTestid.priceRow(key)}>
                    <th scope="row">{t(rarity)}</th>
                    <td>{t("{price} Jlore", { price: formatNumber(prices[key]) })}</td>
                  </tr>,
                ],
          )}
        </tbody>
      </table>
      <p data-testid={purchasesTestid.bundles}>
        {t("In a hero bundle, each piece costs {percent} of its price, and a piece you own costs nothing. Cosmetics that are only earned are never sold.", {
          percent: percent(bundlePercent / PERCENT_WHOLE),
        })}
      </p>
    </>
  );
}

/** A cosmetic pack's slot and its guaranteed slot, as `GET /api/cosmetic-packs` states them (R1339000). */
function CosmeticOdds({ odds }: { odds: CosmeticPacksResponse["odds"] }): ReactElement {
  return (
    <>
      <RarityTable
        testId={purchasesTestid.cosmetic}
        rowTestId={purchasesTestid.cosmeticRow}
        first={{ head: t("Each slot"), rates: odds.slot }}
        second={{ head: t("Guaranteed slot"), rates: odds.flooredSlot }}
      />
      <KindTable odds={odds} />
      <LevelSkip chance={odds.levelSkip} testid={purchasesTestid.cosmeticLevelSkip} />
    </>
  );
}

/** How close each tracked rarity's pity is; one counter set counts every card pack (R1298000), so it shows once. */
function Pity({ info }: { info: PacksResponse }): ReactElement {
  const { pity, thresholds } = info;
  return (
    <>
      <p>{t("All card packs count toward the same pity.")}</p>
      <table className="purchases-odds" data-testid={purchasesTestid.pity}>
        <thead>
          <tr>
            <th scope="col">{t("Rarity")}</th>
            <th scope="col">{t("Guaranteed within")}</th>
            <th scope="col">{t("Your progress")}</th>
          </tr>
        </thead>
        <tbody>
          {PITY_RARITIES.map(({ key, rarity }) => (
            <tr key={key} data-testid={purchasesTestid.pityRow(key)}>
              <th scope="row">{t(rarity)}</th>
              <td>{t("{count} packs", { count: formatNumber(thresholds[key]) })}</td>
              <td>{`${formatNumber(pity[key])} / ${formatNumber(thresholds[key])}`}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

/** The odds and the counters, for a session. */
function Published(): ReactElement {
  const packs = useRead(getPacks);
  const cosmetic = useRead(getCosmeticPacks);
  const shop = useRead(getShop);
  return (
    <>
      <section aria-labelledby="purchases-card-packs-title" data-testid={purchasesTestid.cardPacks}>
        <h2 id="purchases-card-packs-title" className="section-heading">{t("Card packs")}</h2>
        <Answered read={packs} place="card-packs" loading={t("Loading your packs…")} skeleton="table">
          {({ odds, price, slots }) => (
            <>
              <p data-testid={purchasesTestid.cardPacksSummary}>
                {t("{price} Jlore · {slots} cards · one card is always {rarity} or better", {
                  price: formatNumber(price),
                  slots,
                  rarity: t(PACK_FLOOR_RARITY),
                })}
              </p>
              <SlotOdds odds={odds} />
            </>
          )}
        </Answered>
      </section>
      <section aria-labelledby="purchases-duplicates-title" data-testid={purchasesTestid.duplicates}>
        <h2 id="purchases-duplicates-title" className="section-heading">{t("Duplicates")}</h2>
        <Answered read={packs} place="duplicates" loading={t("Loading your packs…")} skeleton="table">
          {({ odds }) => <DuplicateOdds odds={odds} />}
        </Answered>
      </section>
      <section aria-labelledby="purchases-cosmetic-packs-title" data-testid={purchasesTestid.cosmeticPacks}>
        <h2 id="purchases-cosmetic-packs-title" className="section-heading">{t("Cosmetic packs")}</h2>
        <Answered read={cosmetic} place="cosmetic-packs" loading={t("Loading your cosmetic packs…")} skeleton="panel">
          {({ odds, price }) => (
            <>
              <p data-testid={purchasesTestid.cosmeticPacksSummary}>
                {t("{price} Jlore · {slots} cosmetics · one is always {rarity} or better", {
                  price: formatNumber(price),
                  slots: COSMETIC_PACK_SLOTS,
                  rarity: t(COSMETIC_PACK_FLOOR_RARITY),
                })}
              </p>
              <CosmeticOdds odds={odds} />
            </>
          )}
        </Answered>
      </section>
      <section aria-labelledby="purchases-by-name-title">
        <h2 id="purchases-by-name-title" className="section-heading">{t("Featured cosmetics and bundles")}</h2>
        <Answered read={shop} place="by-name" loading={t("Loading the featured cosmetics…")} skeleton="table">
          {(answer) => <ByName shop={answer} />}
        </Answered>
      </section>
      <section aria-labelledby="purchases-pity-title">
        <h2 id="purchases-pity-title" className="section-heading">{t("Pity")}</h2>
        <Answered read={packs} place="pity" loading={t("Loading your packs…")} skeleton="rows">
          {(info) => <Pity info={info} />}
        </Answered>
      </section>
    </>
  );
}

export default function PurchasesRoute(): ReactElement {
  useLocale();
  const [signedIn] = useState(() => readSession() !== null);
  // One sentence, the link where the locale puts it.
  const [signInSentence = "", signIn = ""] = together("{signIn} to see the odds and your pity counters.", "Sign in");
  const [signInBefore = "", signInAfter = ""] = signInSentence.split("{signIn}");
  return (
    <div className="app-shell tavern privacy-screen purchases-screen" data-testid={purchasesTestid.screen}>
      <BackLink title={t("Purchases")} />

      <article className="panel panel--auth privacy-policy">
        <Wordmark />
        <p data-testid={purchasesTestid.disclaimer}>
          {t("You buy packs with Jlore, which you earn by playing. Jlore is never sold for real money.")}
        </p>
        {signedIn ? (
          <Published />
        ) : (
          <p data-testid={purchasesTestid.signIn}>
            {signInBefore}
            <a href={paths.login} onClick={followInApp(paths.login)}>
              {signIn}
            </a>
            {signInAfter}
          </p>
        )}
      </article>
    </div>
  );
}
