// R1953001 (#1953): a held token, offered only in a locked item's fullscreen preview (ItemPreview.tsx,
// R2730000), and only where a held token covers it (R1305003, §14.2): a Legendary token covers a
// Legendary chase too, and no token a Mythic (R2728000), a default or a starter; a card token covers
// any unowned card (§14.5). R3335002: nor an earned-only one (`earnedOnly`), a Fleet track reward or a Jlorious one.
//
// THE SERVER DECIDES (CLAUDE.md rule 7): the held counts are `GET /api/tokens`' and the offer only
// hides what the server would refuse. A refusal shows the server's words and changes nothing.
//
// R2480000 (#2480): a redemption cannot be undone, so the first press asks in the offer's place, Cancel
// focused. R3221000: the question is an `alertdialog` drawn through `Dialog.tsx`, over the preview it
// opens from: Cancel first and its close, Confirm last, and Escape and Back answer Cancel alone.

import { useCallback, useEffect, useState, type ReactElement } from "react";

import { earnedOnly } from "../cards/cosmetics.ts";
import { rereadOwnedCosmetics } from "../cards/ownedFullArt.ts";
import type { GrantItem } from "../economy/GrantReveal.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import {
  buyChase,
  getCosmeticPacks,
  getTokens,
  redeemCardToken,
  redeemCosmeticToken,
  type CosmeticTokenTier,
  type TokenBarState,
  type TokenBarsResponse,
} from "../net/api.ts";
import { spendOutNow } from "../net/spending.ts";
import { REGISTRY, cosmeticTier, type RegistryCosmetic } from "../shop/shop.ts";
import { collectionTestid as T } from "./collection.ts";
import { messageOf } from "../net/errors.ts";
import { markNewLevels } from "./newLevels.ts";

import "./tokenOffer.css";

export type HeldTokens = TokenBarsResponse["tokens"];

const OFFERED_TOKENS: readonly CosmeticTokenTier[] = ["Rare", "Epic", "Legendary"];

export function heldOf(held: HeldTokens, tier: CosmeticTokenTier): number {
  switch (tier) {
    case "Rare":
      return held.cosmeticRare;
    case "Epic":
      return held.cosmeticEpic;
    case "Legendary":
      return held.cosmeticLegendary;
  }
}

type OfferedCosmetic = Pick<RegistryCosmetic, "rarity" | "default" | "starter" | "kind" | "jlorious" | "track">;

/**
 * The lowest held token whose tier covers `cosmetic`'s rarity on its own scale (R1305003), so a chase
 * only a Legendary token covers, and a Mythic none (R2728000). Null for a default or a starter, an earned-only one
 * (R3335002), and where nothing held covers it or the held tokens are unread.
 */
export function offerTier(cosmetic: OfferedCosmetic, held: HeldTokens | null): CosmeticTokenTier | null {
  // R2725000: a retired full art is sold no more (the server's 400); R3015004: nor a retired augment.
  if (held === null || cosmetic.default || cosmetic.starter || cosmetic.kind === "fullArt" || cosmetic.kind === "augment") return null;
  // R3335002: a Fleet track reward and a Jlorious one are earned, never bought.
  if (earnedOnly(cosmetic)) return null;
  return OFFERED_TOKENS.find((tier) => cosmeticTier(cosmetic.rarity) <= cosmeticTier(tier) && heldOf(held, tier) > 0) ?? null;
}

/** R3016001: every held token whose tier covers `cosmetic`, the cheapest first (`offerTier` is the first); none where it offers none. */
export function coveringTiers(cosmetic: OfferedCosmetic, held: HeldTokens | null): CosmeticTokenTier[] {
  if (held === null || offerTier(cosmetic, held) === null) return [];
  return OFFERED_TOKENS.filter((tier) => cosmeticTier(cosmetic.rarity) <= cosmeticTier(tier) && heldOf(held, tier) > 0);
}

export type ReadState = "reading" | "failed" | "read";

/** The tokens `token`'s account holds, read as the screen mounts and again on `retry`, the setter a redemption's answer moves them with, and where the read stands (R5857000). No token, a pending read or a failed one holds none. */
export function useHeldTokens(
  token: string | null | undefined,
): [HeldTokens | null, (held: HeldTokens) => void, ReadState, () => void] {
  const [held, setHeld] = useState<HeldTokens | null>(null);
  const [tries, setTries] = useState(0);
  const [failedTry, setFailedTry] = useState<number | null>(null);
  useEffect(() => {
    if (token === null || token === undefined) return undefined;
    let current = true;
    getTokens(token).then(
      (answer) => {
        if (current) setHeld(answer.tokens);
      },
      () => {
        if (current) setFailedTry(tries);
      },
    );
    return () => {
      current = false;
    };
  }, [token, tries]);
  const state: ReadState = held !== null ? "read" : failedTry === tries ? "failed" : "reading";
  const retry = useCallback((): void => {
    setTries((count) => count + 1);
  }, []);
  return [held, setHeld, state, retry];
}

/** The Chase Shard bar `token`'s account fills, read once and again on `retry`, and where the read stands (R5857000); null with no token, while unread, or after a failed read. */
export function useShardBar(token: string | null): [TokenBarState | null, (bar: TokenBarState) => void, ReadState, () => void] {
  const [bar, setBar] = useState<TokenBarState | null>(null);
  const [tries, setTries] = useState(0);
  const [failedTry, setFailedTry] = useState<number | null>(null);
  useEffect(() => {
    if (token === null) return undefined;
    let current = true;
    getCosmeticPacks(token).then(
      (answer) => {
        if (current) setBar(answer.shardBar);
      },
      () => {
        if (current) setFailedTry(tries);
      },
    );
    return () => {
      current = false;
    };
  }, [token, tries]);
  const state: ReadState = bar !== null ? "read" : failedTry === tries ? "failed" : "reading";
  const retry = useCallback((): void => {
    setTries((count) => count + 1);
  }, []);
  return [bar, setBar, state, retry];
}

export type TokenSpend =
  | { kind: "cosmetic"; tier: CosmeticTokenTier; cosmeticId: string; cardId?: string }
  | { kind: "card"; cardId: string }
  /** R10041001: a full Chase Shard bar, for an account chase. */
  | { kind: "chase"; cosmeticId: string };

function offerWords(spend: TokenSpend, held: HeldTokens): string {
  if (spend.kind === "card") {
    return t("Unlock with a card token ({count} held)", { count: formatNumber(held.card) });
  }
  if (spend.kind === "chase") return t("Unlock with your full Chase Shard bar");
  const count = heldOf(held, spend.tier);
  switch (spend.tier) {
    case "Rare":
      return t("Unlock with a Rare token ({count} held)", { count: formatNumber(count) });
    case "Epic":
      return t("Unlock with an Epic token ({count} held)", { count: formatNumber(count) });
    case "Legendary":
      return t("Unlock with a Legendary token ({count} held)", { count: formatNumber(count) });
  }
}

function questionWords(spend: TokenSpend, name: string): string {
  if (spend.kind === "card") {
    return t("Unlock {name}? This spends 1 card token.", { name });
  }
  if (spend.kind === "chase") return t("Buy {name}? This spends your full Chase Shard bar.", { name });
  switch (spend.tier) {
    case "Rare":
      return t("Unlock {name}? This spends 1 Rare token.", { name });
    case "Epic":
      return t("Unlock {name}? This spends 1 Epic token.", { name });
    case "Legendary":
      return t("Unlock {name}? This spends 1 Legendary token.", { name });
  }
}

export default function TokenOffer({
  token,
  spend,
  held,
  name,
  onRedeemed,
  onBar,
  onReveal,
}: {
  token: string;
  spend: TokenSpend;
  held: HeldTokens;
  name: string;
  onRedeemed?: (held: HeldTokens) => void;
  /** The Chase Shard bar as a `chase` spend leaves it. */
  onBar?: (bar: TokenBarState) => void;
  /** R3349000: called with the bought level so the preview can reveal the card wearing it; the offer unmounts on success, so the reveal lives with the caller. */
  onReveal?: (item: GrantItem) => void;
}): ReactElement | null {
  // Once redeemed the offer is spent: the item shows owned as the re-read answers. R2480000: the
  // press asks first; `asked` puts the focus back on the offer when Cancel or Escape answers.
  const [state, setState] = useState<"ready" | "asking" | "busy" | "redeemed">("ready");
  const [asked, setAsked] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // One preview may offer a chase for a token and for the bar both, so the bar's offer has ids of its own.
  const id = spend.kind === "card" ? spend.cardId : spend.kind === "chase" ? `${spend.cosmeticId}-shard` : spend.cosmeticId;
  const cardId = spend.kind === "cosmetic" ? spend.cardId : undefined;

  const ask = (): void => {
    if (state !== "ready") return;
    setAsked(true);
    setError(null);
    setState("asking");
  };
  const cancel = (): void => {
    setError(null);
    setState("ready");
  };

  const redeem = (): void => {
    // R2683000: a chase's Confirm waits out another of the tab's spends, the question kept open.
    if (state !== "asking" || (spend.kind === "chase" && spendOutNow())) return;
    setState("busy");
    setError(null);
    const send = async (): Promise<void> => {
      if (spend.kind === "chase") {
        onBar?.((await buyChase(token, spend.cosmeticId)).shardBar);
        return;
      }
      const answer =
        spend.kind === "card"
          ? await redeemCardToken(token, spend.cardId)
          : await redeemCosmeticToken(token, spend.tier, spend.cosmeticId, spend.cardId);
      onRedeemed?.(answer.tokens);
    };
    send().then(
      () => {
        setState("redeemed");
        if (spend.kind !== "card") {
          rereadOwnedCosmetics();
          const entry = REGISTRY.find((cosmetic) => cosmetic.id === spend.cosmeticId);
          if (entry !== undefined) {
            markNewLevels(token, [{ id: spend.cosmeticId, cardId: cardId ?? null }]);
            onReveal?.({
              cosmeticId: spend.cosmeticId,
              cardId: cardId ?? null,
              rarity: entry.rarity,
              chase: entry.chase,
              name: t(entry.name),
            });
          }
        }
      },
      (cause: unknown) => {
        setState("ready");
        setError(messageOf(cause));
      },
    );
  };

  if (state === "redeemed") return null;
  return (
    <div className="token-offer">
      {state === "asking" ? (
        // R3221000: drawn in the offer's place, a dialog over the preview's; Escape answers it alone.
        <Dialog
          role="alertdialog"
          testid={T.tokenOfferDialog(id)}
          title={questionWords(spend, name)}
          onClose={cancel}
          cancel={{ label: t("Cancel"), kind: "secondary", testid: T.tokenOfferCancel(id) }}
          actions={[{ label: t("Confirm"), kind: "primary", onClick: redeem, testid: T.tokenOfferConfirm(id) }]}
        />
      ) : (
        <button
          type="button"
          className="button-primary token-offer__button"
          data-testid={T.tokenOffer(id)}
          disabled={state === "busy"}
          autoFocus={asked}
          onClick={ask}
        >
          {state === "busy" ? t("Redeeming…") : offerWords(spend, held)}
        </button>
      )}
      {error === null ? null : (
        <p className="notice" role="alert" data-testid={T.tokenOfferError(id)}>
          {t(error)}
        </p>
      )}
    </div>
  );
}
