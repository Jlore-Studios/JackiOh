// The cosmetic packs (#1309, #1667, §14.6): a reveal of an opening's slots with both token bars pinned on top,
// each slot's points flying into them (R1953000, R1999000), and the Chase Shard bar, which bursts when full.
//
// THE SERVER DECIDES (rule 7). The packs held, every slot, both bars and the shard bar come from the answers;
// the reveal only reads them out, slot by slot in order. The shard bar plays from the points read before the
// opening to the answer's, with no `fills`: a full bar holds (R1306002). The odds are on `/purchases`
// (R1665000). A refusal shows the server's words through `t()` (R711000) with nothing changed on screen. A
// slot's new cosmetic is equipped from the reveal (R1955000).
//
// R10042000: the pack's tile sells packs for Jlore through the card packs' own detail (`PackDetail.tsx`), at the price
// the read gives; `onBought` hands the balance to the page.
//
// A chase spends the whole bar and nothing takes it back, so its Buy asks first; only Confirm sends `buyChase`
// (R2683000, as R2480000; R3221000: Cancel first and its close, Confirm last). Open and the chase Buy wait
// while one of the tab's spends is out (R2378000), and their handlers check again.

import { useEffect, useState, type CSSProperties, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import { COSMETIC_PACK_FLOOR_RARITY, COSMETIC_PACK_SLOTS } from "@jackioh/server-config";

import { CosmeticLook, hasLook } from "../collection/CosmeticLook.tsx";
import EquipButton from "../collection/EquipButton.tsx";
import { cardNameOf } from "../collection/collection.ts";
import { markNewLevels } from "../collection/newLevels.ts";
import { BURST_MS, flightsOf, type RevealItem } from "../economy/bars.ts";
import FillBar, { useReducedMotion } from "../economy/FillBar.tsx";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import OpeningBars from "../economy/OpeningBars.tsx";
import RewardReveal from "../economy/RewardReveal.tsx";
import "../economy/spend.css";
import { EmptyState } from "../empty/EmptyState.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import JloreMark from "../economy/JloreMark.tsx";
import { announceWallet, useWallet } from "../economy/wallet.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import {
  buyChase,
  buyCosmeticPacks,
  getCollection,
  getCosmeticPacks,
  getOwnedCosmetics,
  keptPaths,
  openCosmeticPack,
  type CollectionResponse,
  type BoughtCosmeticPacksResponse,
  type CosmeticPacksResponse,
  type OpenedCosmeticPackResponse,
  type OwnedCosmeticsResponse,
} from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { cachedRead } from "../net/readCache.ts";
import { spendOutNow, useSpendOut } from "../net/spending.ts";
import PackObject from "../packs/PackObject.tsx";
import { COSMETIC_PACK, orderGrantsRarestLast, } from "../packs/packs.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { PackBuyDetail, focusFirstOf } from "./PackDetail.tsx";
import {
  REGISTRY,
  buyableThere,
  chaseCandidates,
  cosmeticSlotOutcome,
  fittingCards,
  isPerCardKind,
  quantitiesOf,
  shardFull,
  shopTestid,
  type RegistryCosmetic,
} from "./shop.ts";
import { messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import "./cosmetics-tokens.css";

/** The chase tiles' grid (#5821); every other id here is `shopTestid`'s. */
export const cosmeticPacksTestid = { chaseGrid: "cosmetic-chase-grid" } as const;

/**
 * `revision` counts the page's asks to read again; `settled` counts settled openings: the packs are read again,
 * and the chase choice's inputs only when the bar is full (R3211000). `onChanged` tells the page an opening or a
 * chase changed the account, with an opening's answer, whose bars the page folds into the token picker.
 * `registry` is the cosmetics the chase choice reads, the shipped one unless a test passes its own (no shipped
 * Legendary or Mythic is buyable yet).
 */
export default function CosmeticPacks({
  token,
  revision = 0,
  settled = 0,
  onChanged,
  onBought,
  registry = REGISTRY,
}: {
  token: string;
  revision?: number;
  settled?: number;
  onChanged?: (opened?: OpenedCosmeticPackResponse) => void;
  /** A pack bought (R10042000): the balance and the packs held after it. */
  onBought?: (bought: BoughtCosmeticPacksResponse) => void;
  registry?: readonly RegistryCosmetic[];
}): ReactElement {
  // R2125000: a revisit starts on the answers the last visit kept and reads again behind them.
  const [info, setInfo] = useState<CosmeticPacksResponse | null>(
    () => cachedRead<CosmeticPacksResponse>(token, keptPaths.cosmeticPacks) ?? null,
  );
  const [collection, setCollection] = useState<CollectionResponse | null>(
    () => cachedRead<CollectionResponse>(token, keptPaths.collection) ?? null,
  );
  const [owned, setOwned] = useState<OwnedCosmeticsResponse | null>(
    () => cachedRead<OwnedCosmeticsResponse>(token, keptPaths.cosmetics) ?? null,
  );
  const [opened, setOpened] = useState<OpenedCosmeticPackResponse | null>(null);
  // R3349000: the opened slots' cosmetic grants, rarest last.
  const [grants, setGrants] = useState<GrantItem[] | null>(null);
  // R3349000: a bought chase, revealed before the choice closes.
  const [chaseGrant, setChaseGrant] = useState<GrantItem | null>(null);
  const [loadError, setLoadError] = useState<ReadFailure | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [cardFor, setCardFor] = useState<Record<string, string>>({});
  // Where the bar plays from; none when it rests.
  const [shardFrom, setShardFrom] = useState<number | undefined>(undefined);
  const [attempt, setAttempt] = useState(0);
  const readKey = JSON.stringify([token, revision, attempt]);
  const [readDone, setReadDone] = useState<string | null>(null);
  const reading = readDone !== readKey;
  // R2378000: Open and the chase Buy wait while one of the tab's spends is out.
  const spendOut = useSpendOut();
  const jlore = useWallet(token);
  const [buying, setBuying] = useState(false);

  useEffect(() => {
    let canceled = false;
    Promise.all([getCosmeticPacks(token), getCollection(token), getOwnedCosmetics(token)]).then(
      ([packs, collectionAnswer, ownedAnswer]) => {
        if (!canceled) {
          setInfo(packs);
          setShardFrom(undefined);
          setCollection(collectionAnswer);
          setOwned(ownedAnswer);
          setLoadError(null);
          setReadDone(readKey);
        }
      },
      (cause: unknown) => {
        if (!canceled) {
          setReadDone(readKey);
          // R2125000: a failed read behind kept answers leaves them silently; only a first visit says why.
          const keptInfo = cachedRead<CosmeticPacksResponse>(token, keptPaths.cosmeticPacks);
          const keptCollection = cachedRead<CollectionResponse>(token, keptPaths.collection);
          const keptOwned = cachedRead<OwnedCosmeticsResponse>(token, keptPaths.cosmetics);
          if (keptInfo === undefined || keptCollection === undefined || keptOwned === undefined) {
            setLoadError(readFailureOf(cause));
          } else {
            setInfo(keptInfo);
            setCollection(keptCollection);
            setOwned(keptOwned);
            setLoadError(null);
          }
        }
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, readKey]);

  // R3211000: a settled opening reads the packs once, and the chase choice's two reads only when the bar is full.
  useEffect(() => {
    if (settled === 0) return undefined;
    let canceled = false;
    getCosmeticPacks(token).then(
      (packs) => {
        if (canceled) return;
        setInfo(packs);
        if (shardFull(packs.shardBar)) {
          Promise.all([getCollection(token), getOwnedCosmetics(token)]).then(
            ([nextCollection, nextOwned]) => {
              if (canceled) return;
              setCollection(nextCollection);
              setOwned(nextOwned);
            },
            (cause: unknown) => {
              if (!canceled) setError(messageOf(cause));
            },
          );
        }
      },
      (cause: unknown) => {
        if (!canceled) setError(messageOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, settled]);

  const open = (): void => {
    if (busy !== null || info === null || spendOutNow()) return;
    setBusy("open");
    setError(null);
    openCosmeticPack(token).then(
      (next) => {
        setOpened(next);
        setShardFrom(next.shardBefore);
        setInfo((before) => (before === null ? before : { ...before, unopened: next.unopened, shardBar: next.shardBar }));
        // R3349000: each new cosmetic reveals the card wearing it, the rarest last.
        setGrants(grantsOf(next, registry));
        markNewLevels(
          token,
          next.slots.flatMap((slot) => {
            const grant = slot.grant;
            if (grant.kind !== "cosmetic") return [];
            return [{ id: grant.cosmeticId, cardId: grant.cardId }, ...(grant.below ?? []).map((below) => ({ id: below, cardId: grant.cardId }))];
          }),
        );
        onChanged?.(next);
        // Only a full bar's choice prices the collection and owned cosmetics: read them then.
        if (shardFull(next.shardBar)) {
          Promise.all([getCollection(token), getOwnedCosmetics(token)]).then(
            ([nextCollection, nextOwned]) => {
              setCollection(nextCollection);
              setOwned(nextOwned);
            },
            (cause: unknown) => {
              setError(messageOf(cause));
            },
          );
        }
      },
      (cause: unknown) => {
        setError(messageOf(cause));
      },
    ).finally(() => {
      setBusy(null);
    });
  };

  const chase = (cosmetic: RegistryCosmetic, cardId: string | undefined): void => {
    if (busy !== null || spendOutNow()) return;
    setBusy(cosmetic.id);
    setError(null);
    buyChase(token, cosmetic.id, cardId).then(
      (next) => {
        setInfo(next);
        setShardFrom(undefined);
        // R3349000: the bought chase reveals the card wearing it before the choice closes.
        setChaseGrant({ cosmeticId: cosmetic.id, cardId: cardId ?? null, rarity: cosmetic.rarity, chase: true, name: t(cosmetic.name) });
        markNewLevels(token, [{ id: cosmetic.id, cardId: cardId ?? null }]);
        onChanged?.();
      },
      (cause: unknown) => {
        setError(messageOf(cause));
      },
    ).finally(() => {
      setBusy(null);
    });
  };

  return (
    <div className="shop-section cosmetic-packs-panel" data-testid={shopTestid.packsPanel}>
      <h2 className="shop-heading">{t("Cosmetic packs")}</h2>
      {loadError === null ? null : (
        <LoadFailed
          what={t("The cosmetic packs didn't load.")}
          failure={loadError}
          busy={reading}
          testId={shopTestid.packsLoadError}
          retryTestId={shopTestid.packsRetry}
          onRetry={() => {
            setAttempt((before) => before + 1);
          }}
        />
      )}
      {info === null || collection === null || owned === null ? (
        loadError === null ? (
          <Skeleton variant="panel" label={t("Loading your cosmetic packs…")} testId={shopTestid.packsLoading} />
        ) : null
      ) : (
        <>
          {info.unopened > 0 ? (
            <div className="cosmetic-held">
              <PackObject
                pack={COSMETIC_PACK}
                size="shelf"
                state={busy === "open" ? "pressed" : "idle"}
                testid={shopTestid.cosmeticPackObject}
              />
              <div className="cosmetic-held__info">
                <p className="cosmetic-packs-held" data-testid={shopTestid.unopened}>
                  {t("{pack}: {count} unopened", { pack: t("Cosmetic pack"), count: formatNumber(info.unopened) })}
                </p>
                <div className="account-actions">
                  <button
                    type="button"
                    className="spend-wait"
                    data-testid={shopTestid.open}
                    disabled={busy !== null || spendOut}
                    aria-busy={spendOut}
                    onClick={open}
                  >
                    {busy === "open" ? t("Opening…") : t("Open")}
                  </button>
                </div>
              </div>
            </div>
          ) : (
            <>
              <p className="cosmetic-packs-held" data-testid={shopTestid.unopened}>
                {t("{pack}: {count} unopened", { pack: t("Cosmetic pack"), count: formatNumber(info.unopened) })}
              </p>
              <EmptyState text={t("No unopened packs.")} />
            </>
          )}
          <button
            type="button"
            className="shop-tile cosmetic-buy"
            data-testid={shopTestid.tile(COSMETIC_PACK)}
            aria-haspopup="dialog"
            disabled={jlore === null}
            onClick={() => {
              setBuying(true);
            }}
          >
            <span className="shop-tile__name">{t("Buy a cosmetic pack")}</span>
            <span className="shop-tile__price shop-plate" data-testid={shopTestid.price(COSMETIC_PACK)}>
              <JloreMark />
              {t("{price} Jlore", { price: formatNumber(info.price) })}
            </span>
          </button>
          {buying && jlore !== null ? (
            <PackBuyDetail
              pack={COSMETIC_PACK}
              description={t("{slots} cosmetics · one is always {rarity} or better", {
                slots: formatNumber(COSMETIC_PACK_SLOTS),
                rarity: t(COSMETIC_PACK_FLOOR_RARITY),
              })}
              oddsWords={t("Odds")}
              price={info.price}
              walletJlore={jlore}
              flyTo={shopTestid.unopened}
              buy={(count) => buyCosmeticPacks(token, count)}
              onBought={(bought) => {
                setInfo((before) => (before === null ? before : { ...before, unopened: bought.unopened }));
                announceWallet(bought.jlore);
                onBought?.(bought);
              }}
              onOpenNow={() => {
                setBuying(false);
                focusFirstOf([shopTestid.open, shopTestid.tile(COSMETIC_PACK)]);
              }}
              onClose={() => {
                setBuying(false);
              }}
            />
          ) : null}
          {opened === null ? null : (
            <div className="pack-slots" data-testid={shopTestid.reveal}>
              {opened.slots.map((slot, index) => {
                // R1827000, R1833000: a cosmetic shows its look, a per-card one on its card.
                const look =
                  slot.grant.kind === "cosmetic" && hasLook(slot.grant.cosmeticId, slot.grant.cardId)
                    ? { id: slot.grant.cosmeticId, cardId: slot.grant.cardId }
                    : null;
                return (
                  <div
                    key={index}
                    className="pack-slot"
                    data-testid={shopTestid.slot(index)}
                    data-rarity={slot.rarity}
                    data-grant={slot.grant.kind}
                    data-revealed="true"
                  >
                    <p className="pack-slot__outcome">{cosmeticSlotOutcome(slot, opened.bars.slotPoints[index] ?? 0)}</p>
                    {/* R3015003: an out-of-order pull granted the levels below it too. */}
                    {slot.grant.kind === "cosmetic" && (slot.grant.below?.length ?? 0) > 0 ? (
                      <p className="pack-slot__below" data-testid={shopTestid.below(index)}>
                        {t("and every level below it")}
                      </p>
                    ) : null}
                    {look === null ? null : <CosmeticLook id={look.id} cardId={look.cardId} />}
                    {slot.grant.kind === "cosmetic" && slot.grant.cardId !== null ? (
                      <p className="pack-slot__card">
                        {t("On {card}", { card: cardNameOf(slot.grant.cardId) })}
                        {slot.grant.cardGranted ? ` · ${t("Its card was granted too")}` : null}
                      </p>
                    ) : null}
                    {slot.grant.kind === "cosmetic" ? (
                      <EquipButton cosmeticId={slot.grant.cosmeticId} cardId={slot.grant.cardId} testid={shopTestid.equip(index)} />
                    ) : null}
                  </div>
                );
              })}
            </div>
          )}
          {opened === null ? null : (
            <OpeningBars
              bars={opened.bars}
              flights={flightsOf(opened.bars, opened.slots.map((slot) => slot.rarity), shopTestid.slot)}
              testid={shopTestid.openingBars}
            />
          )}
          {opened === null ? null : (
            <p>
              <a
                href={paths.collectionSection("cosmetics")}
                data-testid={shopTestid.equipLink}
                onClick={followInApp(paths.collectionSection("cosmetics"))}
              >
                {t("See and equip your cosmetics in the Collection")}
              </a>
            </p>
          )}
          <ShardBar
            key={`${String(shardFrom ?? "-")}:${String(info.shardBar.points)}:${String(info.shardBar.size)}`}
            info={info}
            from={shardFrom}
            registry={registry}
            collection={collection}
            owned={owned}
            busy={busy}
            spendOut={spendOut}
            cardFor={cardFor}
            onCardFor={setCardFor}
            onChase={chase}
          />
        </>
      )}
      {grants === null || grants.length === 0 ? null : (
        <GrantReveal
          items={grants}
          onDone={() => {
            setGrants(null);
          }}
        />
      )}
      {chaseGrant === null ? null : (
        <GrantReveal
          items={[chaseGrant]}
          onDone={() => {
            setChaseGrant(null);
          }}
        />
      )}
      {error === null ? null : (
        <p className="notice" role="alert" data-testid={shopTestid.packsError}>
          {t(error)}
        </p>
      )}
    </div>
  );
}

/** R3349000: an opening's grants, rarest last, ties in slot order; a spent duplicate reveals nothing. */
function grantsOf(opened: OpenedCosmeticPackResponse, registry: readonly RegistryCosmetic[]): GrantItem[] {
  return orderGrantsRarestLast(
    opened.slots.flatMap((slot) => {
      const grant = slot.grant;
      if (grant.kind !== "cosmetic") return [];
      const name = registry.find((entry) => entry.id === grant.cosmeticId)?.name;
      const item: GrantItem = {
        cosmeticId: grant.cosmeticId,
        cardId: grant.cardId,
        rarity: grant.cosmeticRarity,
        below: grant.below,
      };
      return [name === undefined ? item : { ...item, name: t(name) }];
    }),
  );
}

function chaseReveal(): RevealItem[] {
  return [
    { key: "chase", kind: "cosmeticToken", label: t("The bar is full — pick a chase:"), rarity: "Legendary" },
  ];
}

/**
 * The Chase Shard bar, and its choice only when full. An opening that filled it plays the sweep, then the
 * bar bursts and reveals the choice; a bar read full, or held full by a further opening, shows it at once.
 */
function ShardBar({
  info,
  from,
  registry,
  collection,
  owned,
  busy,
  spendOut,
  cardFor,
  onCardFor,
  onChase,
}: {
  info: CosmeticPacksResponse;
  from: number | undefined;
  registry: readonly RegistryCosmetic[];
  collection: CollectionResponse;
  owned: OwnedCosmeticsResponse;
  busy: string | null;
  /** Whether one of the tab's spends is out (R2378000). */
  spendOut: boolean;
  cardFor: Record<string, string>;
  onCardFor: (next: Record<string, string>) => void;
  onChase: (cosmetic: RegistryCosmetic, cardId: string | undefined) => void;
}): ReactElement {
  const { points, size } = info.shardBar;
  const full = shardFull(info.shardBar);
  const filled = from !== undefined && from < size && full;
  const [reached, setReached] = useState(!filled);
  const reduced = useReducedMotion();
  const [reveal] = useState(chaseReveal);
  const quantities = quantitiesOf(collection);
  const candidates = full && reached ? chaseCandidates(owned, quantities, registry) : [];
  // R2683000: `asking` is the cosmetic asked about, `asked` the one whose Buy takes the focus back on Cancel.
  const [asking, setAsking] = useState<string | null>(null);
  const [asked, setAsked] = useState<string | null>(null);
  const ask = (cosmeticId: string): void => {
    if (busy !== null || spendOutNow()) return;
    setAsked(cosmeticId);
    setAsking(cosmeticId);
  };
  const cancel = (): void => {
    setAsking(null);
  };
  // The spend is checked before the question closes, so a Confirm met by a spend out keeps the question.
  const confirm = (cosmetic: RegistryCosmetic, cardId: string | undefined): void => {
    if (busy !== null || spendOutNow()) return;
    setAsking(null);
    onChase(cosmetic, cardId);
  };
  return (
    <>
      <div className="shard-bar shard-banner">
        <FillBar
          label={t("Chase Shard")}
          size={size}
          value={points}
          from={from}
          onDone={() => {
            setReached(true);
          }}
          testid={shopTestid.shardBar}
        />
        {filled && reached && !reduced ? (
          <span
            className="fill-bar__burst shard-bar__burst"
            aria-hidden="true"
            data-testid={shopTestid.shardBurst}
            style={{ "--burst-ms": `${String(BURST_MS)}ms` } as CSSProperties}
          />
        ) : null}
      </div>
      {!full || !reached ? null : candidates.length === 0 ? (
        <EmptyState text={t("Nothing to buy yet")} testId={shopTestid.shardEmpty} />
      ) : (
        <div data-testid={shopTestid.shardChoice}>
          {/* The moment only for the opening that filled the bar; read full, the words at once. */}
          {filled ? <RewardReveal items={reveal} testid={shopTestid.shardReveal} /> : <p>{t("The bar is full — pick a chase:")}</p>}
          <div className="chase-grid" data-testid={cosmeticPacksTestid.chaseGrid}>
            {candidates.map((cosmetic) => {
              const fits = fittingCards(cosmetic, quantities);
              // R3015004: a level only where it is the next one and not already owned.
              const open = fits === null ? [] : fits.filter((cardId) => CATALOG[cardId] !== undefined && buyableThere(cosmetic.id, cardId, owned));
              const chosen =
                cardFor[cosmetic.id] !== undefined && open.includes(cardFor[cosmetic.id]!)
                  ? cardFor[cosmetic.id]!
                  : open[0];
              const cardId = fits === null ? undefined : chosen;
              if (asking === cosmetic.id) {
                // R3221000: a dialog whose Escape answers Cancel and goes no further.
                return (
                  <Dialog
                    key={`ask-${cosmetic.id}`}
                    role="alertdialog"
                    testid={shopTestid.chaseAsk(cosmetic.id)}
                    title={t("Buy {name}? This spends your full Chase Shard bar.", { name: t(cosmetic.name) })}
                    onClose={cancel}
                    cancel={{ label: t("Cancel"), kind: "secondary", testid: shopTestid.chaseCancel(cosmetic.id) }}
                    actions={[
                      {
                        label: t("Confirm"),
                        kind: "primary",
                        onClick: () => {
                          confirm(cosmetic, cardId);
                        },
                        testid: shopTestid.chaseConfirm(cosmetic.id),
                        disabled: busy !== null || spendOut,
                      },
                    ]}
                  />
                );
              }
              return (
                <div key={cosmetic.id} className="chase-tile" data-rarity={cosmetic.rarity}>
                  <span>
                    {t(cosmetic.name)} · {t(cosmetic.rarity)}
                    {cosmetic.chase ? ` · ${t("Chase")}` : null}
                  </span>
                  {/* R1833000: the chase's look, a per-card one on the card it would go on. */}
                  {hasLook(cosmetic.id, chosen ?? null) ? (
                    <div className="chase-tile__preview" data-testid={shopTestid.chasePreview(cosmetic.id)}>
                      <CosmeticLook id={cosmetic.id} cardId={chosen ?? null} />
                    </div>
                  ) : null}
                  {isPerCardKind(cosmetic.kind) && open.length > 1 ? (
                    <label className="chase-tile__cards">
                      {t("Card for {name}", { name: t(cosmetic.name) })}
                      <select
                        data-testid={shopTestid.chaseCards(cosmetic.id)}
                        value={chosen ?? ""}
                        onChange={(event) => {
                          onCardFor({ ...cardFor, [cosmetic.id]: event.target.value });
                        }}
                      >
                        {open.map((cardId) => (
                          <option key={cardId} value={cardId}>
                            {cardNameOf(cardId)}
                          </option>
                        ))}
                      </select>
                    </label>
                  ) : null}
                  <div className="account-actions">
                    <button
                      type="button"
                      className="spend-wait"
                      data-testid={shopTestid.chasePick(cosmetic.id)}
                      disabled={busy !== null || asking !== null || spendOut || (fits !== null && chosen === undefined)}
                      aria-busy={spendOut && (fits === null || chosen !== undefined)}
                      autoFocus={asked === cosmetic.id}
                      onClick={() => {
                        ask(cosmetic.id);
                      }}
                    >
                      {busy === cosmetic.id ? t("Buying…") : t("Buy")}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </>
  );
}
