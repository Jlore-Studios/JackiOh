// The shop of Jlore Jlards (spec §19.3): the piles of `view.jlards`, grouped, each a button that buys. Beside the board
// where the board has its sidebar, and elsewhere a sheet over it that a button of the control bar opens, the button
// showing the mana and Buys there are. Every price, count, Lock and refusal is the view's, and a purchase is the body
// `legal` lists: nothing here decides one (CLAUDE.md rule 7).

import { useCallback, useContext, useId, useMemo, useRef, useState, type ReactElement } from "react";

import type { ActionBody, JlardsView, PileKind, PlayerView } from "@jackioh/shared";

import { CardListPreview, CardListSheet, useInspectTrigger, type InspectOverlayState } from "../cards/index.ts";
import { CatalogContext } from "../game/catalog.ts";
import { formatNumber, openingCapital, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { BackLayer } from "../net/backLayers.ts";
import { boughtCards, deckCards, sourceOf, totalOf, type CountedCard } from "./cardLists.ts";
import { ShopPile, type BuyAction } from "./ShopPile.tsx";
import { jlardsTestid } from "./testids.ts";
import { usePremoveBoard } from "./usePremoves.ts";
import "./shop.css";

/** The groups in the shop's order, and the caption of each. */
export const SHOP_GROUPS: readonly { kind: PileKind; caption: string }[] = [
  { kind: "resource", caption: "Resources" },
  { kind: "valor", caption: "Valor" },
  { kind: "draft", caption: "Draft" },
  { kind: "prophet", caption: "Prophet Shop" },
];

export type ShopProps = {
  view: PlayerView;
  jlards: JlardsView;
  legal: readonly ActionBody[];
  onAction: (action: ActionBody) => void;
};

export type ShopSheetProps = ShopProps & { open: boolean; onOpenChange: (open: boolean) => void };

function buyKey(pile: string, radiant: boolean): string {
  return `${pile}:${radiant ? "radiant" : "base"}`;
}

/** A list of the foot: hovering shows its first cards, pressing it opens them all. */
function ListButton({
  testId,
  title,
  cards,
  view,
  order,
}: {
  testId: string;
  title: string;
  cards: readonly CountedCard[];
  view: PlayerView;
  order: string;
}): ReactElement {
  const lookup = useContext(CatalogContext);
  const total = totalOf(cards);
  const inspect = useInspectTrigger(
    total === 0
      ? null
      : {
          key: testId,
          render: ({ mode, anchor, close }: InspectOverlayState) => {
            const source = sourceOf(cards, view, lookup);
            return mode === "hover" ? (
              <CardListPreview title={title} source={source} anchor={anchor} order={order} />
            ) : (
              <CardListSheet title={title} source={source} onClose={close} order={order} />
            );
          },
        },
  );
  return (
    <>
      <button
        type="button"
        className="jl-list"
        data-testid={testId}
        data-count={total}
        aria-haspopup="dialog"
        disabled={total === 0}
        onClick={(event) => {
          inspect.openSheet(event.currentTarget);
        }}
        {...inspect.handlers}
      >
        {title} <span className="jl-list-count">{formatNumber(total)}</span>
      </button>
      {inspect.overlay}
    </>
  );
}

function ShopPanel({ view, jlards, legal, onAction, onClose }: ShopProps & { onClose?: () => void }): ReactElement {
  useLocale();
  const lookup = useContext(CatalogContext);
  const titleId = useId();
  const premoves = usePremoveBoard();
  const queuing = premoves?.queuing === true;
  // The switch is for the turn it was thrown on, so a Radiant price never waits for the next turn's first click.
  const [radiantOn, setRadiantOn] = useState<number | null>(null);
  const radiant = radiantOn === view.turn;
  // The refusal last pressed, and the view it was the engine's word for: the next view drops it.
  const [refused, setRefused] = useState<{ reason: string; view: PlayerView } | null>(null);
  const reason = refused !== null && refused.view === view ? refused.reason : null;
  const buys = useMemo(() => {
    const listed = new Map<string, BuyAction>();
    for (const body of legal) if (body.type === "buy") listed.set(buyKey(body.pile, body.radiant === true), body);
    return listed;
  }, [legal]);
  const { you, opponent } = jlards;
  const mine = useMemo(() => deckCards(you.deck ?? [], lookup), [you.deck, lookup]);
  const theirs = useMemo(() => boughtCards(opponent.bought), [opponent.bought]);
  // While the player queues, the engine's reason is only that the turn is not theirs.
  const onRefused = useCallback((said: string) => setRefused({ reason: queuing ? "you can't queue this" : said, view }), [view, queuing]);

  return (
    <section className="jl-shop" data-testid={jlardsTestid.shop} aria-labelledby={titleId}>
      <header className="jl-shop-head">
        <h2 className="jl-shop-title" id={titleId}>
          {t("Shop")}
        </h2>
        <p className="jl-shop-note" data-testid={jlardsTestid.note} data-refused={reason === null ? undefined : "true"} role="status">
          {reason === null ? null : openingCapital(t(reason))}
        </p>
        <button
          type="button"
          role="switch"
          aria-checked={radiant}
          className="jl-radiant"
          data-testid={jlardsTestid.radiant}
          title={t("Show and buy the Radiant copies")}
          onClick={() => {
            setRadiantOn(radiant ? null : view.turn);
          }}
        >
          <Icon name="spark" size="sm" />
          <span>{t("Radiant")}</span>
          <span className="jl-radiant-knob" aria-hidden="true" />
        </button>
        {onClose === undefined ? null : (
          <button type="button" className="jl-shop-close" data-testid={jlardsTestid.close} aria-label={t("Close")} onClick={onClose}>
            <Icon name="close" size="md" />
          </button>
        )}
      </header>
      <div className="jl-shop-groups">
        {SHOP_GROUPS.map(({ kind, caption }) => {
          const piles = jlards.piles.filter((pile) => pile.kind === kind);
          return piles.length === 0 ? null : (
            <div key={kind} className="jl-group" data-kind={kind} role="group" aria-label={t(caption)}>
              <h3 className="jl-group-caption" aria-hidden="true">
                {t(caption)}
              </h3>
              <ul className="jl-piles">
                {piles.map((pile) => {
                  const listed = buys.get(buyKey(pile.id, radiant));
                  return (
                    <ShopPile
                      key={pile.id}
                      pile={pile}
                      radiant={radiant}
                      waiting={view.active !== view.viewer && !queuing}
                      short={listed !== undefined && premoves?.short(listed) === true}
                      listed={listed}
                      onBuy={onAction}
                      onRefused={onRefused}
                    />
                  );
                })}
              </ul>
            </div>
          );
        })}
      </div>
      <footer className="jl-shop-foot">
        <ListButton testId={jlardsTestid.deck} title={t("Your cards")} cards={mine} view={view} order={t("By kind and cost")} />
        <ListButton testId={jlardsTestid.bought} title={t("Enemy bought")} cards={theirs} view={view} order={t("Newest first")} />
      </footer>
    </section>
  );
}

export function DockedShop(props: ShopProps): ReactElement {
  return (
    <div className="jl-dock">
      <ShopPanel {...props} />
    </div>
  );
}

/** The control bar's button and the sheet it opens. The board holds whether it is open, as it does the match menu's. */
export function ShopSheet({ open, onOpenChange, ...shop }: ShopSheetProps): ReactElement {
  useLocale();
  const sheetId = useId();
  const toggle = useRef<HTMLButtonElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const close = useCallback((): void => {
    const focused = document.activeElement;
    const inside = focused === null || focused === document.body || sheet.current?.contains(focused) === true;
    onOpenChange(false);
    if (inside) toggle.current?.focus({ preventScroll: true });
  }, [onOpenChange]);
  const mana = shop.view.you.infiniteMana === true ? "∞" : formatNumber(shop.view.you.mana.current);
  const buys = formatNumber(shop.jlards.you.buys);
  return (
    <>
      <button
        ref={toggle}
        type="button"
        className="jl-shop-toggle"
        data-testid={jlardsTestid.toggle}
        aria-expanded={open}
        aria-controls={sheetId}
        aria-label={t("Shop: {mana} mana, {buys} Buys", { mana, buys })}
        onClick={() => {
          onOpenChange(!open);
        }}
      >
        <span className="jl-shop-toggle-word">{t("Shop")}</span>
        <span className="jl-shop-toggle-mana">{mana}</span>
        <span className="jl-shop-toggle-buys">{buys}</span>
      </button>
      {open ? (
        <div
          ref={sheet}
          id={sheetId}
          className="jl-sheet"
          onKeyDown={(event) => {
            if (event.key === "Escape") close();
          }}
        >
          <BackLayer onClose={close} />
          <ShopPanel {...shop} onClose={close} />
        </div>
      ) : null}
    </>
  );
}
