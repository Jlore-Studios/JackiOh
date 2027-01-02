// `/battlegrounds/how-to-play` (#9262): the rules on one page, linked from the door. Rule 9: every number is the pure
// crate's (`bgConstants()`).

import type { ReactElement, ReactNode } from "react";

import type { BgTribe } from "@jackioh/run";

import { formatList, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { BackLink } from "../routes/nav.tsx";
import { bgConstants } from "./content.ts";
import { tribeWord } from "./face.ts";
import { TRIBES, modeWords, type Explained } from "./terms.ts";
import { bgTestid } from "./testids.ts";
import "../auth/tavern.css";
import "./door.css";

function Part({ id, title, children }: { id: string; title: string; children: ReactNode }): ReactElement {
  return (
    <section aria-labelledby={`bg-rules-${id}`}>
      <h2 id={`bg-rules-${id}`}>{title}</h2>
      {children}
    </section>
  );
}

function Words({ words }: { words: readonly Explained[] }): ReactElement {
  return (
    <dl className="bg-words">
      {words.map(({ id, label, rule }) => (
        <div key={id}>
          <dt>{label}</dt>
          <dd>{rule}</dd>
        </div>
      ))}
    </dl>
  );
}

export default function HowToPlay(): ReactElement {
  useLocale();
  const rules = bgConstants();
  const number = (value: number | undefined): string => formatNumber(value ?? 0);
  return (
    <div className="app-shell tavern bg-rules one-screen" data-testid={bgTestid.rules}>
      <BackLink to={paths.battlegrounds} title={t("How to play Battlegrounds")} />
      <section className="panel one-screen__frame">
      <div className="one-screen__body one-screen__stack" tabIndex={0} role="region" aria-labelledby={PAGE_TITLE_ID}>
          <Part id="round" title={t("A round")}>
            <p>
              {t("Up to {players} players each pick 1 of {heroes} heroes. Every round you shop, then your warband fights another player's by itself. The last player left wins.", {
                players: number(rules.seatsMax),
                heroes: number(rules.heroOptions),
              })}
            </p>
          </Part>
          <Part id="heroes" title={t("Heroes")}>
            <p>{t("You start with {health} Health and your hero's Armor. Damage takes the Armor first.", { health: number(rules.heroHealth) })}</p>
            <p>{t("Each hero has a power. Some work by themselves. The others you use in the shop, once a round unless the power says otherwise.")}</p>
          </Part>
          <Part id="shop" title={t("The shop")}>
            <p>{t("Each shop has Units, one Tavern Spell and one backrow card, of your tavern's tier or lower. A Tavern Spell you've bought is free to cast.")}</p>
            <p>
              {t("You get more gold each round, from {start} up to {most}. Gold you don't spend is lost.", {
                start: number(rules.goldStart),
                most: number(rules.goldMax),
              })}
            </p>
            <p>
              {t("Most Units cost {price} gold and sell for {sale}. A refresh costs {refresh} and shows you new cards. Freeze is free and keeps the shop for the next round.", {
                price: formatNumber(rules.unitPrice),
                sale: formatNumber(rules.sellPrice),
                refresh: formatNumber(rules.refreshPrice),
              })}
            </p>
            <p>{t("Raise your tavern's tier to see stronger cards. It gets cheaper each round you wait.")}</p>
          </Part>
          <Part id="triples" title={t("Triples")}>
            <p>
              {t("{copies} copies of a Unit become one Radiant copy with {factor} times its Attack and Health. It keeps what the copies gained.", {
                copies: number(rules.fuseCopies),
                factor: number(rules.radiantFactor),
              })}
            </p>
            <p>{t("Play the Radiant copy to pick 1 of {options} Units from the tier above yours.", { options: number(rules.findOptions) })}</p>
          </Part>
          <Part id="backrow" title={t("The backrow")}>
            <p>
              {t("Traps, Field Spells and Field Traps go behind your Units. At the start you can use {open} of the {slots} slots, and more as your tavern's tier goes up.", { open: number(rules.backrowSlots[0]), slots: number(rules.backrowSlots.at(-1)) })}
            </p>
            <p>
              {t("A Unit with Flexible or Flying can also stand and fight in the backrow, where {units} Units fit at most.", { units: number(rules.backrowUnits) })}
            </p>
            <p>{t("A Field Spell can be sold for {sale} gold.", { sale: formatNumber(rules.sellPrice) })}</p>
            <p>{t("Your opponent can't see what a Trap or a Field Trap is until something sets it off.")}</p>
          </Part>
          <Part id="augments" title={t("Augments")}>
            <p>
              {t("At the start of rounds {rounds} you pick 1 of {options} augments. It lasts for the rest of the game. You can swap each one offered once, for free.", {
                rounds: formatList(rules.augmentRounds.map(number)),
                options: number(rules.augmentOptions),
              })}
            </p>
            <p>{t("Some augments grow as you play. Their cards say what they give now.")}</p>
          </Part>
          <Part id="damage" title={t("Damage")}>
            <p>{t("The loser of a fight takes damage: the winner's tavern tier, plus the tier of each of their Units still standing. A tie hurts nobody.")}</p>
            <p>
              {t("There is a limit on the damage of one fight until {alive} players are left. At 0 Health you're out, and the later you go out, the better your place.", {
                alive: number(rules.damageUncappedAlive),
              })}
            </p>
            <p>
              {t("Damage of one fight is at most {first} through round {firstRound}, at most {second} through round {secondRound}, and {late} after that.", {
                first: number(rules.damageCaps[0]?.[1]),
                firstRound: number(rules.damageCaps[0]?.[0]),
                second: number(rules.damageCaps[1]?.[1]),
                secondRound: number(rules.damageCaps[1]?.[0]),
                late: number(rules.damageCapLate),
              })}
            </p>
            <p>{t("With an odd number of players left, one of you fights a ghost: a copy of a warband. It can hurt you, but you can't hurt it.")}</p>
            <p>{t("Your Units are back for the next round, whatever happened in the fight.")}</p>
          </Part>
          <Part id="tribes" title={t("Tribes")}>
            <Words words={(Object.keys(TRIBES) as BgTribe[]).map((id) => ({ id, label: tribeWord(id), rule: TRIBES[id]() }))} />
          </Part>
          <Part id="words" title={t("Words on the cards")}>
            <p>{t("A random card is of your tavern's tier or lower, unless the text says another tier. What a Unit gains in a fight is gone after it, unless the text says for good.")}</p>
            <Words words={modeWords()} />
          </Part>
          <Part id="ranked" title={t("Ranked games")}>
            <p>{t("Your rating goes by your place: it's a win over everyone who goes out before you and a loss to everyone who outlasts you.")}</p>
            <p>{t("Every place pays Jlore, and the top {places} pay more, up to the daily limit. You get XP for the rounds you play.", { places: number(rules.topPlaces) })}</p>
            <p>{t("A custom lobby doesn't change your rating and pays no Jlore or XP.")}</p>
          </Part>
        </div>
      </section>
    </div>
  );
}
