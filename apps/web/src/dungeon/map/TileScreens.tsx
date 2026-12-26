// The run's tiles (DR7, DR14 part F, #2707). Each shop service names the price `runShopPrices` answers; one the purse
// cannot pay is disabled while the run still decides. Players read "relic"; the code keeps the run's word, artifact.
// Presentation only (rule 7): the run answers every rule, and every word goes through `t()` at render.

import { useMemo, useState, type ComponentProps, type ReactElement, type ReactNode } from "react";

import type { RunContent, RunPhase, RunState } from "@jackioh/run";

import { formatNumber, t } from "../../i18n/i18n.ts";
import { Segmented } from "../../tabs/Segmented.tsx";
import { runConstants, runShopPrices } from "../../wasm/index.ts";
import { dungeonMapTestid } from "./testids.ts";
import {
  cardName,
  IndexedCardChoices,
  noBuffChanges,
  PassiveChoice,
  passiveName,
  RunCardFace,
  TileSection,
  type SendRunAction,
} from "./RunDisplay.tsx";

type ShopPhase = Extract<RunPhase, { phase: "shop" }>;
type EventPhase = Extract<RunPhase, { phase: "event" }>;
type ShrinePhase = Extract<RunPhase, { phase: "shrine" }>;

type TileProps = {
  run: RunState;
  content: RunContent;
  send: SendRunAction;
};

/** #9338: what a tap on a deck card does, in the control's order; the first is picked on entry. */
const DECK_ACTIONS = ["remove", "radiant", "buff"] as const;
type DeckAction = (typeof DECK_ACTIONS)[number];

type DeckActionSpec = {
  /** The control's word for it, and in the shop its price. */
  name: string;
  price?: string;
  /** The section's heading while it is picked. */
  title: string;
  /** What the deck's cards do while it is picked. */
  cards: Omit<ComponentProps<typeof IndexedCardChoices>, "run" | "content" | "label">;
};

/** #9338: the deck once, under a control that picks what a tap on it does. */
function DeckSection({
  run,
  content,
  actions,
  action,
  onAction,
  testid,
  actionTestid,
  children,
}: {
  run: RunState;
  content: RunContent;
  actions: Record<DeckAction, DeckActionSpec>;
  action: DeckAction;
  onAction: (action: DeckAction) => void;
  testid: string;
  actionTestid: (action: DeckAction) => string;
  children?: ReactNode;
}): ReactElement {
  const picked = actions[action];
  return (
    <TileSection title={picked.title}>
      <Segmented
        className="dungeon-run-deck-actions"
        testId={testid}
        label={t("Action")}
        value={action}
        onChange={onAction}
        options={DECK_ACTIONS.map((value) => {
          const { name, price } = actions[value];
          return {
            value,
            testId: actionTestid(value),
            label:
              price === undefined ? (
                name
              ) : (
                <>
                  <span>{name}</span> <span className="dungeon-run-deck-actions__price">{price}</span>
                </>
              ),
          };
        })}
      />
      <IndexedCardChoices run={run} content={content} label={(card) => cardName(content, card.id)} {...picked.cards} />
      {children}
    </TileSection>
  );
}

export function ShopScreen({ run, content, phase, send }: TileProps & { phase: ShopPhase }): ReactElement {
  const prices = useMemo(() => runShopPrices(run, content), [run, content]);
  const [action, setAction] = useState<DeckAction>("remove");
  const actions: Record<DeckAction, DeckActionSpec> = {
    remove: {
      name: t("Remove"),
      price: t("{price} Coins", { price: formatNumber(prices.removeCoins) }),
      title: t("Remove a card for {price} Coins", { price: formatNumber(prices.removeCoins) }),
      cards: {
        testid: dungeonMapTestid.shopRemove,
        disabledIndex: () => run.coins < prices.removeCoins,
        onPick: (index) => {
          send({ type: "removeCard", index });
        },
      },
    },
    radiant: {
      name: t("Radiant"),
      price: t("{price} Tickets", { price: formatNumber(prices.radiantTickets) }),
      title: t("Make a card Radiant for {price} Tickets", { price: formatNumber(prices.radiantTickets) }),
      cards: {
        testid: dungeonMapTestid.shopRadiant,
        disabledIndex: (card) => run.tickets < prices.radiantTickets || card.radiant,
        onPick: (index) => {
          send({ type: "makeRadiant", index });
        },
      },
    },
    buff: {
      name: t("Buff"),
      price: t("{price} Tickets", { price: formatNumber(prices.buffTickets) }),
      title: t("Buff a card for {price} Tickets", { price: formatNumber(prices.buffTickets) }),
      cards: {
        testid: dungeonMapTestid.shopBuff,
        disabledIndex: (card) => run.tickets < prices.buffTickets || noBuffChanges(content, card),
        onPick: (index) => {
          send({ type: "buff", index });
        },
      },
    },
  };
  return (
    <section className="dungeon-run-shop" data-testid={dungeonMapTestid.shop}>
      <h2 className="dungeon-run-title">{t("Shop")}</h2>
      <TileSection title={t("Stock")}>
        <ul className="dungeon-run-choices">
          {phase.stock.map((item, index) => (
            <li className="dungeon-run-stock" data-testid={dungeonMapTestid.shopStock(index)} key={index}>
              {item.good.type === "card" ? (
                <RunCardFace id={item.good.id} radiant={false} content={content} />
              ) : (
                <PassiveChoice id={item.good.id} content={content} />
              )}
              <span className="dungeon-run-stock__price">
                {t("{price} Coins", { price: formatNumber(prices.stockCoins[index] ?? item.price) })}
              </span>
              {item.sold ? (
                <span className="dungeon-run-stock__sold">{t("Sold")}</span>
              ) : (
                <button
                  type="button"
                  data-testid={dungeonMapTestid.shopBuy(index)}
                  aria-label={t("Buy {name}", {
                    name:
                      item.good.type === "card"
                        ? cardName(content, item.good.id)
                        : passiveName(content, item.good.id),
                  })}
                  onClick={() => {
                    send({ type: "buy", index });
                  }}
                >
                  {t("Buy")}
                </button>
              )}
            </li>
          ))}
        </ul>
      </TileSection>
      <DeckSection
        run={run}
        content={content}
        actions={actions}
        action={action}
        onAction={setAction}
        testid={dungeonMapTestid.shopActions}
        actionTestid={dungeonMapTestid.shopAction}
      />
      {run.artifacts.length === 0 ? null : (
        <TileSection title={t("Level a relic for Tickets")}>
          <ul className="dungeon-run-choices">
            {run.artifacts.map((artifact, index) => {
              const price = prices.levelTickets[index] ?? null;
              return (
                <li key={`${String(index)}-${artifact.id}`}>
                  <PassiveChoice id={artifact.id} level={artifact.level} content={content} />
                  {price === null ? (
                    <span className="dungeon-run-note" data-testid={dungeonMapTestid.shopLevelMax(index)}>
                      {t("Highest level")}
                    </span>
                  ) : (
                    <button
                      type="button"
                      data-testid={dungeonMapTestid.shopLevel(index)}
                      disabled={run.tickets < price}
                      onClick={() => {
                        send({ type: "levelArtifact", index });
                      }}
                    >
                      {t("Level up for {price} Tickets", { price: formatNumber(price) })}
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        </TileSection>
      )}
      <div className="dungeon-run-actions">
        <button
          type="button"
          data-testid={dungeonMapTestid.shopLeave}
          onClick={() => {
            send({ type: "leave" });
          }}
        >
          {t("Leave")}
        </button>
      </div>
    </section>
  );
}

export function CampfireScreen({ run, content, send }: TileProps): ReactElement {
  const { campfireMaxHp, campfireRemove } = useMemo(() => runConstants(), []);
  const [removing, setRemoving] = useState<readonly number[]>([]);
  // A picked card is put back; another is taken only while fewer than `campfireRemove` are.
  const toggleRemove = (index: number): void => {
    setRemoving((was) => {
      if (was.includes(index)) return was.filter((kept) => kept !== index);
      return was.length < campfireRemove ? [...was, index] : was;
    });
  };
  const [action, setAction] = useState<DeckAction>("remove");
  // Another action drops a half-made removal; a tap on the one already picked keeps it.
  const pickAction = (next: DeckAction): void => {
    if (next !== action) setRemoving([]);
    setAction(next);
  };
  const actions: Record<DeckAction, DeckActionSpec> = {
    remove: {
      name: t("Remove"),
      title: t("Remove {count} cards", { count: formatNumber(campfireRemove) }),
      cards: {
        testid: dungeonMapTestid.campfireRemoveCard,
        selectedIndex: (_card, index) => removing.includes(index),
        disabledIndex: (_card, index) => removing.length >= campfireRemove && !removing.includes(index),
        onPick: toggleRemove,
      },
    },
    radiant: {
      name: t("Radiant"),
      title: t("Make a card Radiant"),
      cards: {
        testid: dungeonMapTestid.campfireRadiant,
        disabledIndex: (card) => card.radiant,
        onPick: (index) => {
          send({ type: "makeRadiant", index });
        },
      },
    },
    buff: {
      name: t("Buff"),
      title: t("Buff a card"),
      cards: {
        testid: dungeonMapTestid.campfireBuff,
        disabledIndex: (card) => noBuffChanges(content, card),
        onPick: (index) => {
          send({ type: "buff", index });
        },
      },
    },
  };
  return (
    <section className="dungeon-run-campfire" data-testid={dungeonMapTestid.campfire}>
      <h2 className="dungeon-run-title">{t("Campfire")}</h2>
      <div className="dungeon-run-actions">
        <button
          type="button"
          className="button-primary"
          data-testid={dungeonMapTestid.campfireMaxHp}
          onClick={() => {
            send({ type: "gainMaxHp" });
          }}
        >
          {t("Gain {n} max Health", { n: formatNumber(campfireMaxHp) })}
        </button>
      </div>
      <DeckSection
        run={run}
        content={content}
        actions={actions}
        action={action}
        onAction={pickAction}
        testid={dungeonMapTestid.campfireActions}
        actionTestid={dungeonMapTestid.campfireAction}
      >
        {action !== "remove" ? null : (
          <div className="dungeon-run-actions">
            <button
              type="button"
              data-testid={dungeonMapTestid.campfireRemove}
              disabled={removing.length !== campfireRemove}
              onClick={() => {
                send({ type: "removeCards", indices: [...removing] });
              }}
            >
              {t("Remove these cards")}
            </button>
          </div>
        )}
      </DeckSection>
    </section>
  );
}

export function EventScreen({ content, phase, send }: TileProps & { phase: EventPhase }): ReactElement {
  const def = content.events.find((event) => event.id === phase.id);
  return (
    <section className="dungeon-run-event" data-testid={dungeonMapTestid.event}>
      <h2 className="dungeon-run-title">{t("Event")}</h2>
      {def === undefined ? null : (
        <>
          <p className="dungeon-run-note">{t(def.text)}</p>
          <ul className="dungeon-run-choices">
            {def.options.map((option, index) => (
              <li key={index}>
                <button
                  type="button"
                  className="dungeon-run-choice"
                  data-testid={dungeonMapTestid.eventOption(index)}
                  onClick={() => {
                    send({ type: "choose", index });
                  }}
                >
                  {t(option.text)}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

export function ShrineScreen({ content, phase, send }: TileProps & { phase: ShrinePhase }): ReactElement {
  return (
    <section className="dungeon-run-shrine" data-testid={dungeonMapTestid.shrine}>
      <h2 className="dungeon-run-title">{t("Shrine")}</h2>
      <ul className="dungeon-run-choices">
        {phase.offers.map((id, index) => (
          <li key={`${String(index)}-${id}`}>
            <button
              type="button"
              className="dungeon-run-choice"
              data-testid={dungeonMapTestid.shrineOffer(index)}
              onClick={() => {
                send({ type: "bless", index });
              }}
            >
              <PassiveChoice id={id} content={content} />
            </button>
          </li>
        ))}
      </ul>
      <div className="dungeon-run-actions">
        <button
          type="button"
          data-testid={dungeonMapTestid.shrineLeave}
          onClick={() => {
            send({ type: "bless", index: null });
          }}
        >
          {t("Leave")}
        </button>
      </div>
    </section>
  );
}
