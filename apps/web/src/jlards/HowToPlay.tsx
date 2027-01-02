// `/jlards/how-to-play` (#10378): the rules on one page, linked from the door, as the picked complexity level plays them
// (R10807001). Rule 9: every number, and what a level has, is the engine's.

import { useState, type ReactElement, type ReactNode } from "react";

import {
  JLARDS_BUYS_PER_TURN,
  JLARDS_COPPER_DEF_ID,
  JLARDS_DRAFT_PILES,
  JLARDS_GLORY_CHAOS_CASTS,
  JLARDS_GLORY_DISCOVER_COST,
  JLARDS_GLORY_PRIZES,
  JLARDS_GLORY_THRESHOLDS,
  JLARDS_GOAL,
  JLARDS_HAND,
  JLARDS_HERO_HEALTH,
  JLARDS_PROPHET_PILES,
  JLARDS_RADIANT_PRICE_MULTIPLIER,
  JLARDS_RADIANT_PRICE_STEP,
  JLARDS_STARTING_COPPERS,
  JLARDS_STARTING_OTHERS,
  TURN_CAP_PLAYER_TURNS,
} from "@jackioh/engine/config";

import { cardNameOf } from "../collection/collection.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { BackLink } from "../routes/nav.tsx";
import { levelRules, readComplexity } from "./complexity.ts";
import { ComplexityPicker } from "./ComplexityPicker.tsx";
import { jlardsTestid } from "./testids.ts";
import type { LevelRules } from "../wire/generated/LevelRules.ts";
import "../auth/tavern.css";
import "../battlegrounds/door.css";

function Part({ id, title, children }: { id: string; title: string; children: ReactNode }): ReactElement {
  return (
    <section aria-labelledby={`jl-rules-${id}`}>
      <h2 id={`jl-rules-${id}`}>{title}</h2>
      {children}
    </section>
  );
}

/** What each Glory threshold gives, in order. */
function gloryRewards(rules: LevelRules): readonly string[] {
  const [first, second] = JLARDS_GLORY_PRIZES.map(cardNameOf);
  const prizes = { first: first ?? "", second: second ?? "" };
  const prize = t("Choose {first} or {second}. It costs (0) this turn.", prizes);
  const radiant = t("Choose Radiant {first} or Radiant {second}. It costs (0) this turn.", prizes);
  return [
    t("Discover a card that costs ({cost}). It costs (0) this turn.", { cost: formatNumber(JLARDS_GLORY_DISCOVER_COST) }),
    prize,
    rules.chaos
      ? t("Choose Radiant {first}, Radiant {second}, or {casts} random Calls to Chaos cast for you at once.", {
          ...prizes,
          casts: formatNumber(JLARDS_GLORY_CHAOS_CASTS),
        })
      : rules.radiant
        ? radiant
        : prize,
  ];
}

export default function HowToPlay(): ReactElement {
  useLocale();
  // Reading about a level picks none: the next game starts from the level of the last one.
  const [complexity, setComplexity] = useState(readComplexity);
  const rules = levelRules(complexity);
  const rewards = gloryRewards(rules);
  return (
    <div className="app-shell tavern bg-rules one-screen" data-testid={jlardsTestid.rules}>
      <BackLink to={paths.jlards} title={t("How to play Jlore Jlards")} />
      <section className="panel one-screen__frame">
        <div className="one-screen__body one-screen__stack" tabIndex={0} role="region" aria-labelledby={PAGE_TITLE_ID}>
          <ComplexityPicker value={complexity} onChange={setComplexity} />
          <Part id="goal" title={t("How to win")}>
            <p>{t("Reach {goal} Valor, or bring the enemy hero down to 0 Health.", { goal: formatNumber(JLARDS_GOAL) })}</p>
            <p>{t("Each hero starts with {health} Health.", { health: formatNumber(JLARDS_HERO_HEALTH) })}</p>
            <p>{t("After {turns} turns, counting both players', the player with more Valor wins.", { turns: formatNumber(TURN_CAP_PLAYER_TURNS) })}</p>
          </Part>
          <Part id="deck" title={t("Your deck")}>
            <p>
              {t("You both start with the same deck: {coppers} {copper} cards and {acolytes} {acolyte} cards. Everything else you buy while you play.", {
                coppers: formatNumber(JLARDS_STARTING_COPPERS),
                copper: cardNameOf(JLARDS_COPPER_DEF_ID),
                acolytes: formatNumber(JLARDS_STARTING_OTHERS),
                acolyte: cardNameOf(rules.starter),
              })}
            </p>
            <p>{t("When your deck runs out, your graveyard is shuffled into a new one. A card you buy or play comes back that way, again and again.")}</p>
          </Part>
          <Part id="turn" title={t("Your turn")}>
            <p>
              {rules.permanents
                ? t("Units, Spells, Traps and attacks work as in a normal game. In your turn you can also buy from the shop.")
                : t("Units, Spells and attacks work as in a normal game. In your turn you can also buy from the shop.")}
            </p>
            <p>
              {t("When you end your turn, the rest of your hand goes to your graveyard and you draw {hand} new cards. Mana you didn't spend is lost.", {
                hand: formatNumber(JLARDS_HAND),
              })}
            </p>
            <p>{t("You get no mana by yourself: it comes from your cards. Resources like {copper} are cast as you draw them, and what they give is for your next turn.", { copper: cardNameOf(JLARDS_COPPER_DEF_ID) })}</p>
          </Part>
          <Part id="shop" title={t("The shop")}>
            <p>
              {t("You share one shop. It always sells the cards that give mana and Valor, and {draft} piles that are different in every game.", {
                draft: formatNumber(JLARDS_DRAFT_PILES),
              })}
            </p>
            <p>
              {t("A card costs its mana cost and a Buy. You can buy {buys} card each turn, and some cards give you more Buys. What you buy goes to your graveyard, so you draw it later.", {
                buys: formatNumber(JLARDS_BUYS_PER_TURN),
              })}
            </p>
            <p>
              {rules.radiant
                ? t("Pay {times} times the price, and at least {step} mana more, for the Radiant version. A pile that is empty is gone.", {
                    times: formatNumber(JLARDS_RADIANT_PRICE_MULTIPLIER),
                    step: formatNumber(JLARDS_RADIANT_PRICE_STEP),
                  })
                : t("A pile that is empty is gone.")}
            </p>
          </Part>
          <Part id="valor" title={rules.glory ? t("Valor and Glory") : t("Valor")}>
            <p>{t("Valor is your score. Some Resources give it as you draw them, and other cards give it too.")}</p>
            {rules.glory ? (
              <>
                <p>{t("The first time you reach each of these, you get a Glory reward at the start of your next turn:")}</p>
                <dl className="bg-words">
                  {JLARDS_GLORY_THRESHOLDS.map((threshold, index) => (
                    <div key={threshold}>
                      <dt>{t("{valor} Valor", { valor: formatNumber(threshold) })}</dt>
                      <dd>{rewards[index]}</dd>
                    </div>
                  ))}
                </dl>
              </>
            ) : null}
          </Part>
          {rules.prophet ? (
            <Part id="invoke" title={t("Invoke and Prophet")}>
              <p>{t("Cards with Invoke give you Prophet, which you keep until you spend it.")}</p>
              <p>
                {t("The shop's {piles} Prophet piles are paid with Prophet alone: no mana, no Buy. The card goes straight to your hand.", {
                  piles: formatNumber(JLARDS_PROPHET_PILES),
                })}
              </p>
            </Part>
          ) : null}
          <Part id="premoves" title={t("Premoves")}>
            <p>{t("You can plan your turn while your opponent plays. Plays, attacks, buys and End turn line up with a number on each.")}</p>
            <p>{t("Press one to take back that move and all after it, or clear them all. Your opponent sees none of it.")}</p>
            <p>{t("They happen in order as your turn starts. If one can't happen, or a card asks you something, the rest are dropped and you're told why.")}</p>
          </Part>
        </div>
      </section>
    </div>
  );
}
