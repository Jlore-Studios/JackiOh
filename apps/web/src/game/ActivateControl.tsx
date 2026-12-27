// Activate control (B3.2, SPEC §6.2, R384; presentation R510, R1751000).
// It renders view data only (CLAUDE.md rule 7): `highlight.legal` decides what a press sends, while `usable`
// and `reason` are displayed only. A press reports `{ on: "activate", instanceId, ability? }`, a greyed one
// too (R3768000: the board shows its reason and sends nothing);
// cards with multiple abilities wear a single button opening an ability picker modal (R1751000).
// It flashes for its `activated` animation row; reduced motion uses a static ring.

import type { KeyboardEvent, MouseEvent, ReactElement } from "react";

import { fillParams, type ActivationView, type CardDef, type CardView } from "@jackioh/shared";

import { chineseName } from "../cards/chinese.ts";
import { useCardInfo, type CardInfo } from "./catalog.ts";
import { NO_HIGHLIGHT, NOT_NOW, testid, type AnimatingMap, type ClickTarget, type Highlight } from "./contract.ts";
import { glowAttr } from "./glow.ts";
import { formatNumber, isZhCn, t } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { cooldownTurnsWord, usesLeftWord } from "./countWords.ts";

import "./activate.css";

export const ACTIVATED_EVENT = "activated";

export const UNLIMITED_USES = "∞";

/** R5865208: how an Alt-Attack's own label starts, so its tooltip does not call it an Activate too. */
const ALT_ATTACK_LABEL = "Alt-Attack:";

/** The attribute a drag reads a control's card off (game/drag/targets.ts). */
export const ACTIVATE_FOR_ATTRIBUTE = "data-activate-for";
/** The attribute a drag reads the ability a control names off, when it names one. */
export const ACTIVATE_ABILITY_ATTRIBUTE = "data-activate-ability";

export function usesText(usesLeft: number | null): string {
  return usesLeft === null ? UNLIMITED_USES : formatNumber(usesLeft);
}

export function usesWords(usesLeft: number | null): string {
  if (usesLeft === null) return t("unlimited uses this turn");
  return usesLeftWord(usesLeft);
}

/** R3550003: what a cooling-down ability's badge, title and label say while it sits out `turns` of its user's turns. */
export function cooldownWords(turns: number): string {
  return cooldownTurnsWord(turns);
}

/** `text` without its trailing spaces and full stops (#4009: `/[\s.。]+$/` scans super-linearly). */
function stripTrailingStops(text: string): string {
  let end = text.length;
  while (end > 0) {
    const char = text.charAt(end - 1);
    if (char !== "." && char !== "。" && !/\s/.test(char)) break;
    end--;
  }
  return text.slice(0, end);
}

/** The words as one sentence, ending in a single full stop however the label ended ("。" for a Chinese reader). */
function sentence(text: string): string {
  return `${stripTrailingStops(text)}${t(".")}`;
}

function capitalised(text: string): string {
  return text.length === 0 ? text : `${text.charAt(0).toUpperCase()}${text.slice(1)}`;
}

/** R3291000: the ingredient that prints a fused card's ability: its definition, and the face it runs on. */
export type AbilityPrinter = { def: CardDef | undefined; radiant: boolean };

/**
 * R5049000: the view's numbers for the keys the card's tuning moved, and no others: it keeps one number a
 * key, the first ingredient's (R4334000), so an untuned ingredient prints its own.
 */
function tunedParams(card: CardView): Record<string, number> {
  const moved = [...Object.keys(card.tuning?.numbers ?? {}), ...Object.keys(card.tuning?.set ?? {})];
  return Object.fromEntries(
    moved.flatMap((key) => {
      const value = card.params?.[key];
      return value === undefined ? [] : [[key, value] as const];
    }),
  );
}

/**
 * The ability's words with its declared numbers filled in, B3.4, so no raw `{key}` reaches the screen: the
 * card's numbers now (the view's `params`), or, on a fused card, whose definition declares none, those of
 * the ingredient that prints the ability (`printer`, R5049000).
 */
export function abilityLabel(info: CardInfo | undefined, card: CardView, label: string, printer?: AbilityPrinter): string {
  if (!label.includes("{")) return label;
  const def = printer?.def ?? info?.def;
  if (def === undefined) return label;
  const radiant = printer?.def === undefined ? card.radiant : printer.radiant;
  return fillParams(
    { params: def.params, base: { ...def.base, text: label }, radiant: { ...def.radiant, text: label } },
    radiant ? "radiant" : "base",
    printer?.def === undefined ? card.params : tunedParams(card),
  );
}

export type ActivateControlsProps = {
  /** The card as the view lists it: a `UnitView` on top of its pile, or a face-up `BackrowView`. */
  card: CardView;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
};

export default function ActivateControls(props: ActivateControlsProps): ReactElement | null {
  const { card } = props;
  const info = useCardInfo(card.defId, card.radiant);
  const activations = card.activations ?? [];
  // A card with one ability is the one whose words its control says; a fused card's are an ingredient's.
  const printedOn = activations.length === 1 ? activations[0]?.printedOn : undefined;
  const printerInfo = useCardInfo(printedOn?.defId ?? "", printedOn?.radiant === true);
  if (activations.length === 0) return null;
  const flashing = props.animating?.get(testid.card(card.instanceId)) === ACTIVATED_EVENT;

  if (activations.length === 1 && activations[0] !== undefined) {
    const activation = activations[0];
    return (
      <span className="activate-controls" data-count={1}>
        <ActivateButton
          card={card}
          name={isZhCn() ? chineseName(card.defId, info.name, info.def) : info.name}
          label={t(
            abilityLabel(
              info,
              card,
              activation.label,
              printedOn === undefined ? undefined : { def: printerInfo.def, radiant: printedOn.radiant === true },
            ),
          )}
          activation={activation}
          ability={undefined}
          highlight={props.highlight ?? NO_HIGHLIGHT}
          flashing={flashing}
          onClick={props.onClick}
        />
      </span>
    );
  }

  const anyUnlimited = activations.some((a) => a.usesLeft === null);
  const totalUses = anyUnlimited
    ? null
    : activations.reduce((sum, a) => sum + (a.usesLeft ?? 0), 0);
  const anyUsable = activations.some((a) => a.usable);
  const firstReason = activations.find((a) => a.reason !== undefined)?.reason;

  const combinedActivation: ActivationView = {
    ability: "",
    label: t("Activate"),
    usesLeft: totalUses,
    usable: anyUsable,
    reason: firstReason,
  };

  return (
    <span className="activate-controls" data-count={1}>
      <ActivateButton
        card={card}
        name={isZhCn() ? chineseName(card.defId, info.name, info.def) : info.name}
        label={t("Activate")}
        activation={combinedActivation}
        ability={undefined}
        highlight={props.highlight ?? NO_HIGHLIGHT}
        flashing={flashing}
        onClick={props.onClick}
      />
    </span>
  );
}

function ActivateButton(props: {
  card: CardView;
  name: string;
  label: string;
  activation: ActivationView;
  ability: string | undefined;
  highlight: Highlight;
  flashing: boolean;
  onClick?: (target: ClickTarget) => void;
}): ReactElement {
  const { card, activation, ability } = props;
  const testId = testid.activate(card.instanceId, ability);
  const legal = props.highlight.legal.has(testId);
  const selected = props.highlight.selected.has(testId);
  const why = legal ? null : capitalised(t(activation.reason ?? NOT_NOW));
  const target: ClickTarget =
    ability === undefined ? { on: "activate", instanceId: card.instanceId } : { on: "activate", instanceId: card.instanceId, ability };

  function press(event: MouseEvent<HTMLButtonElement>): void {
    // The card under the control has its own click (an attack, a target): this one is the control's.
    event.stopPropagation();
    // A greyed press is reported too (R3768000): `onClickTarget` turns it into the view's reason and sends nothing.
    props.onClick?.(target);
  }

  function key(event: KeyboardEvent<HTMLButtonElement>): void {
    // Enter and Space press the button natively; the card's own key handler must not take them too.
    if (event.key === "Enter" || event.key === " ") event.stopPropagation();
  }

  const named = props.label.startsWith(ALT_ATTACK_LABEL);
  // R3550003: a cooling-down ability wears its turns left, not its uses.
  const cooling = activation.cooldownTurnsLeft;
  const uses = cooling !== undefined ? cooldownWords(cooling) : usesWords(activation.usesLeft);
  const badge =
    cooling !== undefined ? (
      <>
        <Icon name="hourglass" />
        {formatNumber(cooling)}
      </>
    ) : (
      usesText(activation.usesLeft)
    );
  return (
    <button
      type="button"
      className="activate-control"
      data-testid={testId}
      data-cooldown={cooling}
      // ACTIVATE_FOR_ATTRIBUTE and ACTIVATE_ABILITY_ATTRIBUTE: what a drag reads the control's build off.
      data-activate-for={card.instanceId}
      data-activate-ability={ability}
      data-legal={legal ? "true" : "false"}
      data-glow={glowAttr(props.highlight, testId)}
      data-selected={selected ? "true" : undefined}
      data-usable={activation.usable ? "true" : "false"}
      data-uses={activation.usesLeft ?? "unlimited"}
      data-flash={props.flashing ? ACTIVATED_EVENT : undefined}
      aria-disabled={legal ? undefined : "true"}
      aria-label={`${t("Activate {name}: {ability} {uses}", { name: props.name, ability: sentence(props.label), uses: sentence(cooling !== undefined ? uses : capitalised(uses)) })}${why === null ? "" : ` ${sentence(why)}`}`}
      title={
        // R3550003: a cooling-down ability's title names its turns left, greyed or not.
        why === null || cooling !== undefined
          ? t(named ? "{ability} ({uses})" : "Activate: {ability} ({uses})", { ability: props.label, uses })
          : t(named ? "{ability} — {why}" : "Activate: {ability} — {why}", { ability: props.label, why })
      }
      onClick={press}
      onKeyDown={key}
    >
      <svg className="activate-glyph" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
        <path d="M9.5 1 3 9.2h4.3L6.2 15 13 6.6H8.6z" />
      </svg>
      <span
        className="activate-uses"
        data-testid={testid.activateUses(card.instanceId, ability)}
        data-uses={activation.usesLeft ?? "unlimited"}
        aria-hidden="true"
      >
        {badge}
      </span>
    </button>
  );
}
