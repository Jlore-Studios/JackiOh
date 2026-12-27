// The run's shared card faces, relic and blessing details and deck-index lists (DR14 part F, #2707). Players read
// "relic"; the code keeps the run's word, artifact. Presentation only (rule 7): every word goes through `t()` at
// render.

import { useId, type ReactElement, type ReactNode } from "react";

import type { CardDef } from "@jackioh/shared";
import type { RunAction, RunCard, RunContent, RunCurseDef, RunPassiveDef, RunState } from "@jackioh/run";

import { CardDefsProvider, CardFace, faceModel } from "../../cards/index.ts";
import { readerName } from "../../cards/chinese.ts";
import { useInspectTrigger } from "../../cards/inspect/useInspectTrigger.tsx";
import { currentCatalog } from "../../game/currentCatalog.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { useToastClearance } from "../../toast/Toast.tsx";
import { TIER_LABEL } from "../fight/ArtifactTray.tsx";

export type SendRunAction = (action: RunAction) => void;

export function catalogDef(id: string): CardDef | undefined {
  return currentCatalog().cards[id];
}

/** The catalog's name, else the run pool's, else the id, so a card the catalog lacks never crashes (DR1). */
export function cardName(content: RunContent, id: string): string {
  const def = catalogDef(id);
  if (def !== undefined) return readerName(def);
  return content.pool.find((card) => card.id === id)?.name ?? id;
}

/** R9069000: the pool marks the faces no Buff changes; the run refuses to Buff a card on one. */
export function noBuffChanges(content: RunContent, card: RunCard): boolean {
  const def = content.pool.find((entry) => entry.id === card.id);
  if (def === undefined) return false;
  return card.radiant ? def.immutableRadiant : def.immutable;
}

function passiveDef(content: RunContent, id: string): RunPassiveDef | undefined {
  return content.passives.find((passive) => passive.id === id);
}

export function passiveName(content: RunContent, id: string): string {
  const def = passiveDef(content, id);
  return def === undefined ? id : t(def.name);
}

/**
 * The run's refusals that name a card or relic open with its id (`crates/run`, #9310); the reader gets its name
 * instead. Any other sentence is left as it is.
 */
export function namedRefusal(content: RunContent, refusal: string): string {
  const [first = ""] = refusal.split(" ", 1);
  const rest = refusal.slice(first.length);
  if (passiveDef(content, first) !== undefined) return passiveName(content, first) + rest;
  if (content.pool.some((card) => card.id === first)) return cardName(content, first) + rest;
  return refusal;
}

function curseDef(content: RunContent, id: string): RunCurseDef | undefined {
  return content.curses.find((curse) => curse.id === id);
}

/** Falls back to its id: a record may name a curse the content dropped. */
export function curseName(content: RunContent, id: string): string {
  const def = curseDef(content, id);
  return def === undefined ? id : t(def.name);
}

/** A relic or blessing with a positive `skip` (its Coins) lets an opened pack stay empty; levels only raise it. */
export function hasSkipPassive(run: RunState, content: RunContent): boolean {
  const held = [...run.artifacts.map((artifact) => artifact.id), ...run.blessings];
  return held.some((id) => {
    const effect = passiveDef(content, id)?.effect;
    return effect !== null && effect !== undefined && effect.type === "skip" && effect.coins > 0;
  });
}

type RunCardFaceProps = {
  id: string;
  /** The face is dealt on the run deck's Radiant mark. */
  radiant: boolean;
  buffs?: number;
  content: RunContent;
  /** Carried by the button when `onSelect` is set, else the plain face's. */
  testid?: string;
  /** The face inside stays decoration, as in the deck builder. */
  label?: string;
  selected?: boolean;
  disabled?: boolean;
  /** Set, the face is drawn in a real button that calls it; absent, a plain face. */
  onSelect?: () => void;
};

/**
 * The deck builder's full face, in a real button only when it does something; a card the catalog lacks still draws.
 * R2617000: a hover or a held touch previews it. The overlay sits beside the element with the handlers, whose click
 * capture would otherwise hear the overlay's own clicks. A button's handlers are on a wrapper, since a disabled
 * button takes no pointer (run.css).
 */
export function RunCardFace({
  id,
  radiant,
  buffs = 0,
  content,
  testid,
  label,
  selected = false,
  disabled = false,
  onSelect,
}: RunCardFaceProps): ReactElement {
  const def = catalogDef(id);
  const face = faceModel({ defId: id, def, radiant });
  const name = cardName(content, id);
  // One key per place drawn: a deck holds copies, and Your run draws the deck over the screen's own list.
  const place = useId();
  const inspect = useInspectTrigger(def === undefined ? null : { key: `${place}-${id}`, face });
  // The preview shows the cards the text names, which it looks up in the catalog.
  const overlay =
    inspect.overlay === null ? null : (
      <CardDefsProvider defs={currentCatalog().cards}>{inspect.overlay}</CardDefsProvider>
    );
  const inner = (
    <>
      <span className="dungeon-run-card__face" aria-hidden={onSelect === undefined ? undefined : true}>
        <CardFace face={face} layout="full" />
      </span>
      {buffs <= 0 ? null : (
        <span className="dungeon-run-card__buffs">{t("Buffs: {count}", { count: formatNumber(buffs) })}</span>
      )}
    </>
  );
  if (onSelect === undefined) {
    return (
      <>
        <span className="dungeon-run-card" data-testid={testid} data-card={id} {...inspect.handlers}>
          {inner}
        </span>
        {overlay}
      </>
    );
  }
  return (
    <>
      <div className="dungeon-run-card__inspect" {...inspect.handlers}>
        <button
          type="button"
          className="dungeon-run-card"
          data-testid={testid}
          data-card={id}
          data-selected={selected ? "true" : undefined}
          aria-label={label ?? name}
          aria-pressed={selected}
          disabled={disabled}
          onClick={onSelect}
        >
          {inner}
        </button>
      </div>
      {overlay}
    </>
  );
}

type PassiveChoiceProps = {
  id: string;
  /** Null for a blessing or an offer. */
  level?: number | null;
  content: RunContent;
};

/** An unknown id shows under its id rather than hiding. */
export function PassiveChoice({ id, level = null, content }: PassiveChoiceProps): ReactElement {
  const def = passiveDef(content, id);
  if (def === undefined) {
    return <span className="dungeon-run-passive">{id}</span>;
  }
  const tier = def.tier === null ? null : TIER_LABEL[def.tier];
  return (
    <span className="dungeon-run-passive">
      <strong className="dungeon-run-passive__name">{t(def.name)}</strong>
      {tier === null || tier === undefined ? null : (
        <span className="dungeon-run-passive__meta">{t(tier)}</span>
      )}
      {def.god === null ? null : <span className="dungeon-run-passive__meta">{t(def.god)}</span>}
      {level === null ? null : (
        <span className="dungeon-run-passive__level">{t("Level {level}", { level: formatNumber(level) })}</span>
      )}
      <span className="dungeon-run-passive__text">{t(def.text)}</span>
    </span>
  );
}

/** An unknown id shows under its id rather than hiding. */
export function CurseChoice({ id, content }: { id: string; content: RunContent }): ReactElement {
  const def = curseDef(content, id);
  if (def === undefined) {
    return <span className="dungeon-run-passive">{id}</span>;
  }
  return (
    <span className="dungeon-run-passive">
      <strong className="dungeon-run-passive__name">{t(def.name)}</strong>
      <span className="dungeon-run-passive__meta">{t("Points: {points}", { points: formatNumber(def.points) })}</span>
      <span className="dungeon-run-passive__text">{t(def.text)}</span>
    </span>
  );
}

type IndexedCardChoicesProps = {
  run: RunState;
  content: RunContent;
  /** By the card's place in the deck: the action's own `index`. */
  testid: (index: number) => string;
  label: (card: RunCard, index: number) => string;
  /** Sends the deck index on, never the card's id. */
  onPick: (index: number) => void;
  disabledIndex?: (card: RunCard, index: number) => boolean;
  /** A removal form's toggles. */
  selectedIndex?: (card: RunCard, index: number) => boolean;
};

/** The run's deck in source order, never sorted or filtered, so a rendered place is the action's `index`. */
export function IndexedCardChoices({
  run,
  content,
  testid,
  label,
  onPick,
  disabledIndex,
  selectedIndex,
}: IndexedCardChoicesProps): ReactElement {
  return (
    <ul className="dungeon-run-cards">
      {run.deck.map((card, index) => (
        <li className="dungeon-run-cards__item" key={`${String(index)}-${card.id}`}>
          <RunCardFace
            id={card.id}
            radiant={card.radiant}
            buffs={card.buffs}
            content={content}
            testid={testid(index)}
            label={label(card, index)}
            selected={selectedIndex?.(card, index) ?? false}
            disabled={disabledIndex?.(card, index) ?? false}
            onSelect={() => {
              onPick(index);
            }}
          />
        </li>
      ))}
    </ul>
  );
}

export function TileSection({ title, children }: { title: string; children: ReactNode }): ReactElement {
  return (
    <section className="dungeon-run-section">
      <h3 className="dungeon-run-section__title">{title}</h3>
      {children}
    </section>
  );
}

/**
 * R1581000: the row that finishes a run screen stays at the foot of what scrolls while the list scrolls behind it
 * (run.css), and the toasts' stack keeps above it (R7325000).
 */
export function RunFinish({ children }: { children: ReactNode }): ReactElement {
  const clearance = useToastClearance("bottom");
  return (
    <div className="dungeon-run-actions dungeon-run-finish" ref={clearance}>
      {children}
    </div>
  );
}
