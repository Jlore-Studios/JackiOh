import { useEffect, useRef, type KeyboardEvent } from "react";

import type { ActionBody, PendingOption, PendingView, PlayerView } from "@jackioh/shared";

import { drawnName } from "../cards/chinese.ts";
import { flaggedLang } from "../cards/model.ts";
import { CardFace, useInspectTrigger } from "../cards/index.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { answerAction } from "./actions.ts";
import { useCardInfo } from "./catalog.ts";
import { useFaceModel } from "./faces.ts";
import { MarketEmpty } from "./MarketEmpty.tsx";
import { PromptCountdown } from "./PromptCountdown.tsx";
import "./market.css";

/** ME-MARKET (Meditative #42 CN Flea Market, R1000–R1002): the night market's stall. The engine
 * offers the deals (CLAUDE.md rule 7): each lot the yuan covers (`cost` its price), on the Radiant
 * face a barter per hand card (`cost` its yuan, written negative), and Leave. A click sends one deal;
 * the market reopens with the engine's next prompt. Nothing here prices, filters or refuses.
 * R7769010 (VG #101 VG Item Shop): the same stall in gold when the prompt's `money` says so. */
type MarketProps = {
  view: PlayerView;
  pending: Extract<PendingView, { forYou: true }>;
  legal: readonly ActionBody[];
  onAction: (action: ActionBody) => void;
  /** The event type animating the open modal, for `data-animating` (as `PromptModal`'s). */
  animating?: string;
  /** As `Prompt`'s. */
  promptEndsAt?: number | null | undefined;
};

const LEAVE = "none";
const LANTERNS = 5;

function isLot(option: PendingOption): boolean {
  return option.instanceId === undefined && option.key !== LEAVE;
}

/** R7769010: the prompt's money, yuan unless it names gold. */
type Money = "yuan" | "gold";

function moneyOf(pending: { money?: Money | undefined }): Money {
  return pending.money ?? "yuan";
}

function priced(amount: number, money: Money): string {
  return money === "gold" ? t("{amount} gold", { amount: formatNumber(amount) }) : `¥${formatNumber(amount)}`;
}

/**
 * Like a Discover's card option (Prompt.tsx), the face opens the hover preview and, on a phone, the
 * long-press sheet, so a lot can be read before it is bought: the click a long-press ends with is
 * swallowed (`useInspectTrigger`), and only a tap buys (#552).
 */
function Lot(props: { option: PendingOption; money: Money; onPick: () => void }) {
  const defId = props.option.defId ?? "";
  // R831002: every lot is also sold on its Radiant face, at its Radiant price.
  const radiant = props.option.radiant === true;
  const info = useCardInfo(defId, radiant);
  const price = props.option.cost ?? 0;
  // #8678: the lot's printed face memoized on what it prints (#4511): a re-render with the same
  // options builds no face. The reader's language stays a key (R711000), as `useFaceModel` keeps it.
  const face = useFaceModel({ defId, def: info.def, name: info.name, radiant, chinese: false, inPlay: {} });
  const caption = drawnName(props.option.chinese === true, defId, props.option.label, info.def);
  const testId = `prompt-option-${props.option.key}`;
  // Lines of code is a hidden stat in matches.
  const inspect = useInspectTrigger({ key: testId, face }, { prefer: "above", showLoc: false });
  return (
    <li className="market-lot">
      <button
        type="button"
        className="market-deal"
        data-testid={testId}
        aria-label={
          props.money === "gold"
            ? t("{name}, {price} gold", { name: drawnName(false, defId, props.option.label, info.def), price: formatNumber(price) })
            : t("{name}, {price} yuan", { name: drawnName(false, defId, props.option.label, info.def), price: formatNumber(price) })
        }
        onClick={props.onPick}
        {...inspect.handlers}
      >
        <CardFace face={face} layout="full" eagerArt fetchPriority="high" />
        <span className="market-caption" lang={flaggedLang(props.option.chinese)}>{caption}</span>
        <span className="market-price">{priced(price, props.money)}</span>
      </button>
      {inspect.overlay}
    </li>
  );
}

function Barter(props: { option: PendingOption; money: Money; onPick: () => void }) {
  useLocale();
  const defId = props.option.defId ?? "";
  const info = useCardInfo(defId, props.option.radiant === true);
  // ME-CN, R1301: a card the view says is Chinese is named in Chinese here too.
  const name = drawnName(props.option.chinese === true, defId, props.option.label, info.def);
  const gain = -(props.option.cost ?? 0);
  return (
    <li className="market-barter">
      <button
        type="button"
        className="market-deal"
        data-testid={`prompt-option-${props.option.key}`}
        aria-label={
          props.money === "gold"
            ? t("Barter {name} for {gain} gold", { name, gain: formatNumber(gain) })
            : t("Barter {name} for {gain} yuan", { name, gain: formatNumber(gain) })
        }
        onClick={props.onPick}
      >
        <span className="market-caption" lang={flaggedLang(props.option.chinese)}>{name}</span>
        <span className="market-price">+{priced(gain, props.money)}</span>
      </button>
    </li>
  );
}

export default function MarketPrompt(props: MarketProps) {
  useLocale();
  const root = useRef<HTMLDivElement>(null);
  const lots = props.pending.options.filter(isLot);
  const barters = props.pending.options.filter((option) => option.instanceId !== undefined);
  const leave = props.pending.options.find((option) => option.key === LEAVE);
  const money = moneyOf(props.pending);
  const title = money === "gold" ? t("Item shop") : t("Night market");

  const pick = (key: string): void => {
    props.onAction(answerAction(props.pending, [key], props.view, props.legal));
  };

  // The first deal takes the focus as the market opens, so the keyboard starts at the stall.
  useEffect(() => {
    root.current?.querySelector<HTMLButtonElement>('[data-testid^="prompt-option-"]')?.focus();
  }, []);

  // Arrows walk the deals in order, as the stall lays them out.
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
    if (step === 0 || root.current === null) return;
    const buttons = [...root.current.querySelectorAll<HTMLButtonElement>('[data-testid^="prompt-option-"]')];
    const at = buttons.findIndex((button) => button === document.activeElement);
    const next = buttons[(at + step + buttons.length) % buttons.length];
    if (next === undefined) return;
    event.preventDefault();
    next.focus();
  };

  return (
    <div className="prompt-scrim" data-testid="prompt-scrim">
      <div
        ref={root}
        className="prompt market"
        data-testid="prompt-modal"
        data-prompt-kind="market"
        data-animating={props.animating}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onKeyDown={onKeyDown}
      >
        <header className="market-header">
          <div className="market-lanterns" aria-hidden="true">
            {Array.from({ length: LANTERNS }, (_, at) => (
              <span key={at} className="market-lantern" />
            ))}
          </div>
          <h2 className="market-title">{title}</h2>
          <PromptCountdown endsAt={props.promptEndsAt} />
          <p className="market-purse" data-testid="market-purse" data-money={money} role="status">
            {priced(props.pending.budget ?? 0, money)}
          </p>
        </header>
        {lots.length === 0 ? (
          <MarketEmpty text={money === "gold" ? t("Item shop empty") : t("Night market empty")} testId="market-empty" />
        ) : (
          <ul className="market-stall" aria-label={t("The stall")}>
            {lots.map((option) => (
              <Lot key={option.key} option={option} money={money} onPick={() => pick(option.key)} />
            ))}
          </ul>
        )}
        {barters.length > 0 ? (
          <section className="market-barters" aria-label={t("Barter from your hand")}>
            <h3>{t("Barter from your hand")}</h3>
            <ul className="market-barter-list">
              {barters.map((option) => (
                <Barter key={option.key} option={option} money={money} onPick={() => pick(option.key)} />
              ))}
            </ul>
          </section>
        ) : null}
        {leave === undefined ? null : (
          <button type="button" className="market-leave" data-testid={`prompt-option-${LEAVE}`} onClick={() => pick(LEAVE)}>
            {t("Leave")}
          </button>
        )}
      </div>
    </div>
  );
}
