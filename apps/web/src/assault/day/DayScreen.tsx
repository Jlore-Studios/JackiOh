// The UTC day's public Assault deal, record, ladder, deck choices and history. Every transition is
// handed to the store; the screen derives no legal move (CLAUDE.md rule 7).

import { useMemo, useState, type ReactElement } from "react";

import { countdownWords, useSecondsUntil } from "../../auth/cooldown.ts";
import { formatDay, formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { paths } from "../../net/navigate.ts";
import type { StatusLine } from "../../statusLine.ts";
import type { SavedDecks } from "../../practice/PracticeSetup.tsx";
import { BackLink } from "../../routes/nav.tsx";
import { Wordmark } from "../../routes/Wordmark.tsx";
import {
  ASSAULT_FIRST_LEVEL,
  ASSAULT_HOURS_PER_DAY,
  ASSAULT_MILLISECONDS_PER_SECOND,
  ASSAULT_MINUTES_PER_HOUR,
  ASSAULT_RARITIES,
  ASSAULT_SECONDS_PER_MINUTE,
} from "../config.ts";
import type { Assault } from "../store.ts";
import { assaultTestid } from "../testids.ts";
import { DeckPicker, dayDeckChoice, type AssaultDeckChoice } from "./DeckPicker.tsx";

type DayScreenProps = {
  assault: Assault;
  saved: SavedDecks;
  /** R4582001: the open attempt's fight was left by its Menu; Resume picks it up where it stood. */
  onResume?: () => void;
};

type RefusalInputs = { deckKey: string; startLevel: number; date: string };

function sameInputs(a: RefusalInputs, b: RefusalInputs): boolean {
  return a.deckKey === b.deckKey && a.startLevel === b.startLevel && a.date === b.date;
}

function highestCheckpoint(checkpoints: readonly number[]): number {
  return checkpoints.length === 0 ? ASSAULT_FIRST_LEVEL : Math.max(...checkpoints);
}

function nextUtcDay(date: string): number {
  const dayStart = Date.parse(`${date}T00:00:00.000Z`);
  return dayStart
    + ASSAULT_HOURS_PER_DAY
      * ASSAULT_MINUTES_PER_HOUR
      * ASSAULT_SECONDS_PER_MINUTE
      * ASSAULT_MILLISECONDS_PER_SECOND;
}

export function DayScreen({ assault, saved, onResume }: DayScreenProps): ReactElement {
  useLocale();
  const { constants, content, day, record, records } = assault;
  const checkpoint = highestCheckpoint(record.checkpoints);
  const starts = checkpoint === ASSAULT_FIRST_LEVEL ? [ASSAULT_FIRST_LEVEL] : [ASSAULT_FIRST_LEVEL, checkpoint];
  const dayDeck = useMemo(() => dayDeckChoice(day.date), [day.date]);
  const [pickedLevel, setStartLevel] = useState(checkpoint);
  const [picked, setChoice] = useState<AssaultDeckChoice>(dayDeck);
  // R4581000: a screen the store moved on to a new day (a Start refused past UTC midnight) offers that
  // day's deck and a start level its record holds, never the picks it made from the day before (#5005).
  const startLevel = starts.includes(pickedLevel) ? pickedLevel : checkpoint;
  const choice = picked.source === "dayDeck" && picked.key !== dayDeck.key ? dayDeck : picked;
  // The refusal is kept with the inputs it was given at (R6707000's pattern): it was about that deck, start
  // level and day, so it goes when any of them changes, though this screen stays mounted. A Start the store
  // refuses because the day moved on (R4581000) answers in the same pass that moves the screen on, so the
  // inputs are taken at the first render after the refusal, the new day's, not the click's.
  const [refusal, setRefusal] = useState<{ line: StatusLine; given: RefusalInputs | null } | null>(null);
  const inputs: RefusalInputs = { deckKey: choice.key, startLevel, date: day.date };
  if (refusal !== null) {
    // State adjusted while rendering, React's way to reset it when an input changes.
    if (refusal.given === null) setRefusal({ line: refusal.line, given: inputs });
    else if (!sameInputs(refusal.given, inputs)) setRefusal(null);
  }
  const shown = refusal !== null && (refusal.given === null || sameInputs(refusal.given, inputs)) ? refusal.line : null;
  const secondsToNextDay = useSecondsUntil(nextUtcDay(day.date));
  const strength = day.levels.find((level) => level.level === startLevel) ?? day.levels[0];
  const history = useMemo(
    () => Object.values(records).sort((a, b) => b.date.localeCompare(a.date)),
    [records],
  );

  return (
    <div className="app-shell tavern assault-screen">
      <BackLink to={paths.play} title={t("Infinite Assault")} />
      <section className="panel panel--auth assault-panel">
        <Wordmark />
        <p>{t("Today's Assault · {date}", { date: formatDay(day.date) })}</p>
        <p>{t("Next Assault in {time}", { time: countdownWords(secondsToNextDay) })}</p>
        <section className="assault-block">
          <h2>{t("Today's record")}</h2>
          <p data-testid={assaultTestid.record}>
            {t("Best: level {best} · Attempts: {attempts} · Checkpoints: {checkpoints}", {
              best: formatNumber(record.best),
              attempts: formatNumber(record.attempts),
              checkpoints:
                record.checkpoints.length === 0
                  ? t("none")
                  : record.checkpoints.map((checkpoint) => formatNumber(checkpoint)).join(t(", ")),
            })}
          </p>
        </section>

        <section className="assault-block">
          <h2>{t("The ladder")}</h2>
          <ol className="assault-ladder">
            {day.levels.map((level) => {
              const doctrine = content.doctrines.find((candidate) => candidate.id === level.doctrine);
              return (
                <li
                  key={level.level}
                  data-testid={assaultTestid.level(level.level)}
                  data-beaten={level.level <= record.best ? "true" : undefined}
                >
                  <span>{t("Level {level}: {enemy}", { level: formatNumber(level.level), enemy: t(level.enemy) })}</span>
                  {doctrine === undefined ? null : <span>{t(doctrine.name)}</span>}
                  {constants.commanderLevels.includes(level.level) ? <span>{t("Commander")}</span> : null}
                  {constants.checkpoints.includes(level.level) ? <span>{t("Checkpoint")}</span> : null}
                  {level.level <= record.best ? <span>{t("Beaten")}</span> : null}
                </li>
              );
            })}
          </ol>
        </section>

        {onResume === undefined || assault.state === null ? (
          <>
            <section className="assault-block">
              <h2>{t("Start level")}</h2>
              <div className="assault-start-levels">
                {starts.map((level) => (
                  <label key={level}>
                    <input
                      type="radio"
                      name="assault-start-level"
                      checked={startLevel === level}
                      data-testid={assaultTestid.startLevel(level)}
                      onChange={() => {
                        setStartLevel(level);
                        setRefusal(null);
                      }}
                    />
                    {t("Level {level}", { level: formatNumber(level) })}
                  </label>
                ))}
              </div>
              {strength === undefined ? null : (
                <div className="assault-strength">
                  <h3>{t("Assault strength at level {level}", { level: formatNumber(strength.level) })}</h3>
                  <p>
                    {ASSAULT_RARITIES.map((rarity, index) =>
                      t("{rarity}: {count}", { rarity: t(rarity), count: formatNumber(strength.rarities[index] ?? 0) }),
                    ).join(t(" · "))}
                  </p>
                  <p>
                    {strength.upgrades.length === 1
                      ? t("{count} boost", { count: formatNumber(strength.upgrades.length) })
                      : t("{count} boosts", { count: formatNumber(strength.upgrades.length) })}
                  </p>
                </div>
              )}
            </section>

            <DeckPicker
              date={day.date}
              saved={saved}
              choice={choice}
              onChange={(next) => {
                setChoice(next);
                setRefusal(null);
              }}
            />
            {shown === null ? null : <p className="notice" role="alert" data-testid={assaultTestid.startRefusal}>{shown.say()}</p>}
            <button
              type="button"
              className="button-primary assault-start"
              data-testid={assaultTestid.start}
              onClick={() => {
                const refused = assault.start({
                  date: day.date,
                  deck: choice.cards,
                  source: choice.source,
                  startLevel,
                });
                setRefusal(refused === null ? null : { line: refused, given: null });
              }}
            >
              {t("Start at level {level}", { level: formatNumber(startLevel) })}
            </button>
          </>
        ) : (
          <section className="assault-block">
            <p>{t("Your attempt waits at level {level}.", { level: formatNumber(assault.state.level) })}</p>
            {assault.unkept ? (
              <p className="notice" role="status" data-testid={assaultTestid.attemptUnkept}>
                {t("This device could not keep your attempt, so a reload will lose it.")}
              </p>
            ) : null}
            <button type="button" className="button-primary assault-start" data-testid={assaultTestid.resume} onClick={onResume}>
              {t("Resume the fight")}
            </button>
          </section>
        )}

        <section className="assault-block" data-testid={assaultTestid.history}>
          <h2>{t("History")}</h2>
          {history.length === 0 ? <p>{t("No earlier Assaults on this device.")}</p> : (
            <ol className="assault-history">
              {history.map((past) => (
                <li key={past.date}>
                  {past.attempts === 1
                    ? t("{date} · Best level {best} · {attempts} attempt", {
                      date: formatDay(past.date),
                      best: formatNumber(past.best),
                      attempts: formatNumber(past.attempts),
                    })
                    : t("{date} · Best level {best} · {attempts} attempts", {
                      date: formatDay(past.date),
                      best: formatNumber(past.best),
                      attempts: formatNumber(past.attempts),
                    })}
                </li>
              ))}
            </ol>
          )}
        </section>
      </section>
    </div>
  );
}
