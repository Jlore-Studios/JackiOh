// One level's public facts before Fight; the Assault day supplies every rule-bearing value (rule 7).

import { useId, useMemo, useState, type ReactElement, type ReactNode } from "react";

import type { AssaultContent, AssaultLevel } from "@jackioh/run";

import { CardRef } from "../../cards/CardRef.tsx";
import { readerName } from "../../cards/chinese.ts";
import { RefsInteractive } from "../../cards/refContext.tsx";
import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { paths } from "../../net/navigate.ts";
import { BackLink } from "../../routes/nav.tsx";
import { Wordmark } from "../../routes/Wordmark.tsx";
import { FinishRow } from "../../shell/FinishRow.tsx";
import { registeredCatalog } from "../../wasm/index.ts";
import { ASSAULT_COMMANDER_CARDS_SHOWN, ASSAULT_RARITIES } from "../config.ts";
import { upgradeLine, upgradeName } from "../fight/UpgradeTray.tsx";
import { assaultTestid } from "../testids.ts";

type BriefingProps = {
  content: AssaultContent;
  level: AssaultLevel;
  onFight(): void;
  onAbandon(): void;
  /** R1581000: the page's refusal line, drawn above the scrolling region. */
  refusalLine?: ReactNode;
};

export function Briefing({ content, level, onFight, onAbandon, refusalLine }: BriefingProps): ReactElement {
  const locale = useLocale();
  const [asking, setAsking] = useState(false);
  const questionId = useId();
  const doctrine = content.doctrines.find((candidate) => candidate.id === level.doctrine);
  const commander = content.commanders.find((candidate) => candidate.id === level.commander);
  const commanderCards = useMemo(() => {
    // A language switch rebuilds the names (R711000, #6312).
    void locale;
    const defs = registeredCatalog();
    return commander?.cards.slice(0, ASSAULT_COMMANDER_CARDS_SHOWN).map((id) => {
      const def = defs[id];
      return { id, def, name: def === undefined ? id : readerName(def) };
    }) ?? [];
  }, [commander, locale]);
  const newUpgrades = new Set(
    level.escalations.flatMap((escalation) => (escalation.kind === "upgrade" ? [escalation.upgrade] : [])),
  );
  return (
    <div className="app-shell tavern assault-screen one-screen" data-testid={assaultTestid.briefing}>
      <BackLink to={paths.tower} title={t("The Tower")} />
      {refusalLine}
      <section className="panel panel--auth assault-panel one-screen__frame">
        <Wordmark />
        <div className="one-screen__body one-screen__stack">
          <p className="assault-kicker">{t("Level {level}", { level: formatNumber(level.level) })}</p>
          <h2>{t(level.enemy)}</h2>
          {doctrine === undefined ? null : (
            <p>{t("{doctrine}: {line}", { doctrine: t(doctrine.name), line: t(doctrine.line) })}</p>
          )}
          {commander === undefined ? null : (
            <section className="assault-block">
              <h3>{t(commander.name)}</h3>
              <p>{t("Commander rank {rank}", { rank: formatNumber(commander.rank) })}</p>
              {/* R279: each name opens the card as printed. */}
              <RefsInteractive>
                <ul>
                  {commanderCards.map(({ id, def, name }) => (
                    <li key={id}>{def === undefined ? name : <CardRef def={def} radiant={false}>{name}</CardRef>}</li>
                  ))}
                </ul>
              </RefsInteractive>
            </section>
          )}
          <section className="assault-block">
            <h3>{t("Assault strength")}</h3>
            <ul className="assault-upgrades">
              {level.upgrades.map((upgrade) => (
                <li
                  key={upgrade.kind}
                  data-new={newUpgrades.has(upgrade.kind) ? "true" : undefined}
                >
                  {t("{stacks} × {name}", { name: upgradeName(upgrade.kind), stacks: formatNumber(upgrade.stacks) })}
                  {newUpgrades.has(upgrade.kind) ? ` ${t("New this level")}` : null}
                  <p className="assault-upgrades__effect">{upgradeLine(upgrade.kind)}</p>
                </li>
              ))}
            </ul>
            <p>{t("Deck: {count} cards", { count: formatNumber(level.deck.length) })}</p>
            <p>
              {ASSAULT_RARITIES.map((rarity, index) =>
                t("{rarity}: {count}", { rarity: t(rarity), count: formatNumber(level.rarities[index] ?? 0) }),
              ).join(t(" · "))}
            </p>
          </section>
          <FinishRow>
            <button type="button" className="button-primary" data-testid={assaultTestid.fightStart} onClick={onFight}>
              {t("Fight")}
            </button>
            {asking ? (
              <div className="assault-abandon" role="alertdialog" aria-labelledby={questionId}>
                <p id={questionId}>{t("Abandon this attempt?")}</p>
                <div className="assault-actions">
                  <button type="button" onClick={() => { setAsking(false); }}>{t("Cancel")}</button>
                  <button type="button" className="button-danger" onClick={onAbandon}>{t("Abandon attempt")}</button>
                </div>
              </div>
            ) : (
              <button type="button" className="button-secondary" onClick={() => { setAsking(true); }}>
                {t("Abandon attempt")}
              </button>
            )}
          </FinishRow>
        </div>
      </section>
    </div>
  );
}
