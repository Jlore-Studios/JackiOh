// What a seat has in Jlore Jlards, where the duel draws its crystals: its Valor on a track to the goal, with a mark at
// each Glory threshold, its Prophet and Buys, and its mana as a plain number.

import type { ReactElement } from "react";

import type { JlardsSideView, JlardsView, PlayerView } from "@jackioh/shared";

import type { AnimatingMap } from "../game/contract.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { jlardsTestid } from "./testids.ts";
import "./purse.css";

type Side = "you" | "opponent";

function percent(value: number, goal: number): string {
  return `${String(Math.min(100, Math.max(0, (value / goal) * 100)))}%`;
}

function ValorTrack({ side, seat, jlards, animating }: { side: Side; seat: JlardsSideView; jlards: JlardsView; animating: string | undefined }): ReactElement {
  const words = t("Valor {valor} of {goal}", { valor: formatNumber(seat.valor), goal: formatNumber(jlards.goal) });
  const next = jlards.thresholds.find((threshold) => threshold > seat.valor);
  const title = next === undefined ? words : t("{valor}. Next Glory reward at {next}", { valor: words, next: formatNumber(next) });
  return (
    <span className="jl-valor" data-testid={jlardsTestid.valor(side)} data-valor={seat.valor} data-animating={animating} title={title}>
      <span className="jl-valor-track" role="img" aria-label={title}>
        <span className="jl-valor-fill" style={{ inlineSize: percent(seat.valor, jlards.goal) }} />
        {jlards.thresholds.map((threshold) => (
          <span
            key={threshold}
            className="jl-valor-mark"
            data-reached={seat.valor >= threshold ? "true" : undefined}
            style={{ insetInlineStart: percent(threshold, jlards.goal) }}
          />
        ))}
      </span>
      <span className="jl-valor-count" aria-hidden="true">
        <Icon name="crown" size="sm" />
        {formatNumber(seat.valor)}
        <small>/{formatNumber(jlards.goal)}</small>
      </span>
    </span>
  );
}

export function Purse({ view, jlards, side, animating }: { view: PlayerView; jlards: JlardsView; side: Side; animating?: AnimatingMap }): ReactElement {
  useLocale();
  const seat = side === "you" ? jlards.you : jlards.opponent;
  const player = side === "you" ? view.you : view.opponent;
  const manaId = `mana-${side}`;
  const mana = player.infiniteMana === true ? "∞" : formatNumber(player.mana.current);
  return (
    <span className="mana jl-purse" data-testid={manaId} data-current={player.mana.current} data-max={player.mana.max} data-animating={animating?.get(manaId)}>
      <ValorTrack side={side} seat={seat} jlards={jlards} animating={animating?.get(jlardsTestid.valor(side))} />
      <span className="jl-chip" data-kind="prophet" data-testid={jlardsTestid.prophet(side)} title={t("Prophet buys from the Prophet Shop. Invoke gives it.")}>
        <small>{t("Prophet")}</small> {formatNumber(seat.prophet)}
      </span>
      <span className="jl-chip" data-kind="buys" data-testid={jlardsTestid.buys(side)} title={t("How many cards can still be bought this turn")}>
        <small>{t("Buys")}</small> {formatNumber(seat.buys)}
      </span>
      <span className="jl-mana" title={t("Mana: {n}", { n: mana })}>
        <small>{t("Mana")}</small> <span className="mana-text">{mana}</span>
      </span>
    </span>
  );
}
