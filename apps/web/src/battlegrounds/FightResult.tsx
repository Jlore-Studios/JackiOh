// The end of a fight (R9261001) where there is no board to tell it on (fight/Finale.tsx): whom the viewer fought, how it
// went, the tiers its damage adds up from, and the hero who takes it. All of it is the host's result.

import { useContext, useEffect, useRef, type CSSProperties, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import type { BgDamageParts, BgFightView, BgView } from "@jackioh/run";

import { CardArt } from "../cards/art/CardArt.tsx";
import { readerName } from "../cards/chinese.ts";
import { DORMANT_STARSHIP_ID } from "../cards/fused.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { PageTitle } from "../routes/PageTitle.tsx";
import { DamageCount } from "./DamageCount.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { readHealth } from "./heroState.ts";
import { Standings, seatName } from "./Standings.tsx";
import { PuzzleTableContext, SpectatorContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

/** The other side's name, a copied warband named as a ghost. */
export function foeName(view: BgView, foe: BgFightView["foe"], viewer: number | null): string {
  if (foe.ghost && foe.seat === viewer) return t("your ghost");
  const name = seatName(view, foe.seat, viewer);
  return foe.ghost ? t("{name}'s ghost", { name }) : name;
}

type Outcome = "won" | "lost" | "tied";

export function outcomeOf({ result, side }: BgFightView): Outcome {
  if (result.winner === "draw") return "tied";
  return result.winner === side ? "won" : "lost";
}

/** `watched` is the name of the player watched, for one who did not fight (R9939000). */
export function headline(outcome: Outcome, watched: string | null): string {
  if (watched !== null && outcome !== "tied") {
    return outcome === "won" ? t("{name} won the fight", { name: watched }) : t("{name} lost the fight", { name: watched });
  }
  if (outcome === "won") return t("You won the fight");
  return outcome === "lost" ? t("You lost the fight") : t("The fight was a tie");
}

export function damageLine(fight: BgFightView, outcome: Outcome, watched: string | null): string {
  const damage = formatNumber(fight.damage);
  if (outcome === "tied") return t("No one takes damage.");
  if (outcome === "lost" && watched !== null) return t("{name} takes {damage} damage.", { name: watched, damage });
  if (outcome === "lost") return t("You take {damage} damage.", { damage });
  return fight.foe.ghost ? t("A ghost takes no damage.") : t("They take {damage} damage.", { damage });
}

export const capLine = (cap: number): string => t("At most {damage} this round", { damage: formatNumber(cap) });

/** Its place in the order the sum is told in, which between.css turns into a delay. */
const told = (at: number): CSSProperties => ({ "--told": at }) as CSSProperties;

function Tier({ tier }: { tier: number }): ReactElement {
  return (
    <span className="bg-sum__tier">
      <Icon name="star" size="xs" />
      {formatNumber(tier)}
    </span>
  );
}

/** The winner's tavern tier and each survivor's, in the crate's order, into the damage. */
function Sum({ fight, parts }: { fight: BgFightView; parts: BgDamageParts }): ReactElement {
  const { result, damage } = fight;
  const survivors = result.winner === "draw" ? [] : result.survivors[result.winner];
  const end = parts.survivors.length + 1;
  return (
    <div className="bg-sum" data-testid={bgTestid.sum}>
      <ul>
        <li style={told(0)} data-part={parts.tier}>
          <span className="bg-sum__tavern">{t("Tavern")}</span>
          <Tier tier={parts.tier} />
        </li>
        {parts.survivors.map((tier, index) => {
          const card = survivors[index]?.card ?? "";
          // A Starship's card is made as it launches, so no catalog has it: the hull's picture stands for it.
          const def = CATALOG[card.includes(DORMANT_STARSHIP_ID) ? DORMANT_STARSHIP_ID : card];
          return (
            <li key={index} style={told(index + 1)} data-part={tier}>
              <span className="bg-portrait" aria-hidden="true">
                {def !== undefined && <CardArt defId={def.id} radiant={false} tags={def.tags} type={def.type} shape="oval" name={def.name} />}
              </span>
              <span className="bg-heard">{def === undefined ? "" : def.id === DORMANT_STARSHIP_ID ? t("Starship") : readerName(def)}</span>
              <Tier tier={tier} />
            </li>
          );
        })}
      </ul>
      <p className="bg-sum__damage" style={told(end)}>
        <DamageCount count={damage} landed />
        {parts.cap !== undefined && <span className="bg-sum__cap">{capLine(parts.cap)}</span>}
      </p>
    </div>
  );
}

type Left = NonNullable<BgDamageParts["left"]>;

/** Whom it left with what, for a reader; a portrait shows the same. */
export const hitWords = (view: BgView, seat: number, viewer: number | null, { health, armor }: Left): string =>
  `${seatName(view, seat, viewer)}. ${t("{health} Health, {armor} Armor", { health: readHealth(health), armor: formatNumber(armor) })}`;

/** The hero who takes it, before and after. */
function Hit({ view, seat, viewer, left, at }: { view: BgView; seat: number; viewer: number | null; left: Left; at: number }): ReactElement {
  const own = view.seats[seat];
  const figure = ({ health, armor }: Left): string => (armor > 0 ? `${readHealth(health)}+${formatNumber(armor)}` : readHealth(health));
  return (
    <div className="bg-hit" style={told(at)} data-testid={bgTestid.hit} data-out={left.health <= 0 ? "true" : undefined}>
      <HeroPortrait hero={own?.hero} state={left.health <= 0 ? "out" : "hurt"} />
      <span className="bg-heard">{hitWords(view, seat, viewer, left)}</span>
      <span className="bg-hit__health" aria-hidden="true">
        {own !== undefined && <s>{figure(own)}</s>} <strong>{figure(left)}</strong>
      </span>
    </div>
  );
}

type FightResultProps = {
  /** All of it at once, for one who skipped to it. */
  whole: boolean;
  /** The host knows it has been seen, and waits for the others. */
  sent: boolean;
  onSeen: () => void;
};

export function FightResult({ whole, sent, onSeen }: FightResultProps): ReactElement {
  useLocale();
  const { view, fight } = useBattlegrounds();
  const viewer = useContext(SpectatorContext);
  const puzzle = useContext(PuzzleTableContext) !== null;
  const watched = viewer === null ? null : seatName(view, view.seat, viewer);
  const go = useRef<HTMLButtonElement>(null);
  // Skip and the board went with the keyboard's place on them.
  useEffect(() => {
    go.current?.focus({ preventScroll: true });
  }, []);
  const outcome = fight === null ? undefined : outcomeOf(fight);
  const parts = fight?.parts;
  const loser = fight === null || outcome === "tied" ? undefined : outcome === "lost" ? view.seat : fight.foe.seat;
  const end = (parts?.survivors.length ?? 0) + 2;
  return (
    <div className="bg-between" data-testid={bgTestid.fight} data-outcome={outcome} data-whole={whole ? "true" : undefined}>
      {!puzzle && <Standings view={view} />}
      <div className="bg-between__card">
        <PageTitle>{outcome === undefined ? t("No fight this round") : headline(outcome, watched)}</PageTitle>
        {fight !== null && outcome !== undefined && (
          <>
            <p>{t("Against {name}", { name: foeName(view, fight.foe, viewer) })}</p>
            {/* R10317003: a ghost, which takes nothing, has nothing to add up. */}
            {parts?.left !== undefined && <Sum fight={fight} parts={parts} />}
            {parts?.left !== undefined && loser !== undefined && <Hit view={view} seat={loser} viewer={viewer} left={parts.left} at={end} />}
            <p className="bg-between__line" style={told(end)}>
              {damageLine(fight, outcome, watched)}
            </p>
          </>
        )}
        {viewer !== null ? null : sent ? (
          <p role="status">{t("Waiting for the others")}</p>
        ) : (
          <button ref={go} type="button" className="button-primary" data-testid={bgTestid.next} onClick={onSeen}>
            {t("Continue")}
          </button>
        )}
      </div>
    </div>
  );
}
