// The week's public Assault deal, record, ladder, decks and history; the store decides every move (rule 7).

import { useMemo, useState, type ReactElement, type ReactNode } from "react";

import { countdownWords, useSecondsUntil } from "../../auth/cooldown.ts";
import { formatDay, formatNumber, joined, t, useLocale } from "../../i18n/i18n.ts";
import { assaultAttemptsWord, boostsWord, daysAndTimeWord } from "../../game/countWords.ts";
import { paths } from "../../net/navigate.ts";
import type { StatusLine } from "../../statusLine.ts";
import type { SavedDecks } from "../../practice/PracticeSetup.tsx";
import { BackLink } from "../../routes/nav.tsx";
import { Wordmark } from "../../routes/Wordmark.tsx";
import { FinishRow } from "../../shell/FinishRow.tsx";
import {
  ASSAULT_DAYS_PER_WEEK,
  ASSAULT_FIRST_LEVEL,
  ASSAULT_HOURS_PER_DAY,
  ASSAULT_MILLISECONDS_PER_SECOND,
  ASSAULT_MINUTES_PER_HOUR,
  ASSAULT_RARITIES,
  ASSAULT_SECONDS_PER_MINUTE,
} from "../config.ts";
import { assaultWeekStart } from "../../wasm/index.ts";
import type { Assault } from "../store.ts";
import { assaultTestid } from "../testids.ts";
import { climberFloor, highestCheckpoint } from "../tower.ts";
import { Tower } from "./Tower.tsx";
import { DeckPicker, dayDeckChoice, type AssaultDeckChoice } from "./DeckPicker.tsx";

type DayScreenProps = {
  assault: Assault;
  saved: SavedDecks;
  /** R4582001: Resume picks up the fight its Menu left. */
  onResume?: () => void;
  /** R1581000: the page's refusal line, drawn above the scrolling region. */
  refusalLine?: ReactNode;
};

type RefusalInputs = { deckKey: string; startLevel: number; date: string };

function sameInputs(a: RefusalInputs, b: RefusalInputs): boolean {
  return a.deckKey === b.deckKey && a.startLevel === b.startLevel && a.date === b.date;
}

const SECONDS_PER_DAY = ASSAULT_HOURS_PER_DAY * ASSAULT_MINUTES_PER_HOUR * ASSAULT_SECONDS_PER_MINUTE;

/** R9498000: when the week after `date`'s begins. `date` is a kept attempt's own, so it may be any day. */
function nextWeek(date: string): number {
  const monday = Date.parse(`${assaultWeekStart(date)}T00:00:00.000Z`);
  return monday + ASSAULT_DAYS_PER_WEEK * SECONDS_PER_DAY * ASSAULT_MILLISECONDS_PER_SECOND;
}

/** The time left: whole days before it while more than a day is left, then only the clock. */
function timeLeftWords(seconds: number): string {
  if (seconds <= SECONDS_PER_DAY) return countdownWords(seconds);
  const days = Math.floor(seconds / SECONDS_PER_DAY);
  return daysAndTimeWord(days, countdownWords(seconds - days * SECONDS_PER_DAY));
}

export function DayScreen({ assault, saved, onResume, refusalLine }: DayScreenProps): ReactElement {
  useLocale();
  const { constants, content, day, record, records } = assault;
  const checkpoint = highestCheckpoint(record.checkpoints);
  const starts = checkpoint === ASSAULT_FIRST_LEVEL ? [ASSAULT_FIRST_LEVEL] : [ASSAULT_FIRST_LEVEL, checkpoint];
  const dayDeck = useMemo(() => dayDeckChoice(day.date), [day.date]);
  const [pickedLevel, setStartLevel] = useState(checkpoint);
  const [picked, setChoice] = useState<AssaultDeckChoice>(dayDeck);
  // R4581000: a screen moved on to a new week never keeps the week before's picks (#5005).
  const startLevel = starts.includes(pickedLevel) ? pickedLevel : checkpoint;
  const choice = picked.source === "dayDeck" && picked.key !== dayDeck.key ? dayDeck : picked;
  // The refusal is kept with the inputs it was given at (R6707000's pattern): it was about that deck, start
  // level and date, so it goes when any of them changes, though this screen stays mounted. A Start the store
  // refuses because the week moved on (R4581000) answers in the same pass that moves the screen on, so the
  // inputs are taken at the first render after the refusal, the new week's, not the click's.
  const [refusal, setRefusal] = useState<{ line: StatusLine; given: RefusalInputs | null } | null>(null);
  const inputs: RefusalInputs = { deckKey: choice.key, startLevel, date: day.date };
  if (refusal !== null) {
    // State adjusted while rendering, React's way to reset it when an input changes.
    if (refusal.given === null) setRefusal({ line: refusal.line, given: inputs });
    else if (!sameInputs(refusal.given, inputs)) setRefusal(null);
  }
  const shown = refusal !== null && (refusal.given === null || sameInputs(refusal.given, inputs)) ? refusal.line : null;
  const secondsToNextWeek = useSecondsUntil(nextWeek(day.date));
  const strength = day.levels.find((level) => level.level === startLevel) ?? day.levels[0];
  const history = useMemo(
    () => Object.values(records).sort((a, b) => b.date.localeCompare(a.date)),
    [records],
  );

  /** The open attempt Resume picks up (R4582001), else the screen sets up a new one. */
  const resume = onResume === undefined || assault.state === null ? null : { level: assault.state.level, onResume };

  return (
    <div className="app-shell tavern assault-screen one-screen">
      <BackLink to={paths.tower} title={t("The Tower")} />
      {refusalLine}
      <section className="panel panel--auth assault-panel one-screen__frame">
        <Wordmark />
        <div className="one-screen__body one-screen__stack">
          <p className="assault-kicker">{t("Infinite Assault")}</p>
          <p>{t("This week's Assault · {date}", { date: formatDay(day.date) })}</p>
          <p>{t("Next week's Assault in {time}", { time: timeLeftWords(secondsToNextWeek) })}</p>
          <section className="assault-block">
            <h2>{t("This week's record")}</h2>
            <p data-testid={assaultTestid.record}>
              {t("Best: level {best} · Attempts: {attempts} · Checkpoints: {checkpoints}", {
                best: formatNumber(record.best),
                attempts: formatNumber(record.attempts),
                checkpoints:
                  record.checkpoints.length === 0
                    ? t("none")
                    : joined(record.checkpoints.map((checkpoint) => formatNumber(checkpoint)), t(", ")),
              })}
            </p>
          </section>

          <section className="assault-block">
            <h2>{t("This week's tower")}</h2>
            <Tower
              day={day}
              content={content}
              constants={constants}
              record={record}
              climber={climberFloor(record, constants, assault.state)}
            />
          </section>

          {resume === null ? (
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
                      {boostsWord(strength.upgrades.length)}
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
            </>
          ) : (
            <section className="assault-block">
              <p>{t("Your attempt waits at level {level}.", { level: formatNumber(resume.level) })}</p>
              {assault.unkept ? (
                <p className="notice" role="status" data-testid={assaultTestid.attemptUnkept}>
                  {t("This device couldn't keep your attempt, so a reload will lose it.")}
                </p>
              ) : null}
            </section>
          )}

          <section className="assault-block" data-testid={assaultTestid.history}>
            <h2>{t("History")}</h2>
            {history.length === 0 ? <p>{t("No earlier Assaults on this device.")}</p> : (
              <ol className="assault-history">
                {history.map((past) => (
                  <li key={past.date}>
                    {assaultAttemptsWord(formatDay(past.date), past.best, past.attempts)}
                  </li>
                ))}
              </ol>
            )}
          </section>
          {/* R9712000: Start or Resume, in view before any scrolling. */}
          <FinishRow>
            {resume === null ? (
              <>
                {shown === null ? null : <p className="notice" role="alert" data-testid={assaultTestid.startRefusal}>{shown.say()}</p>}
                <button
                  type="button"
                  className="button-primary"
                  data-testid={assaultTestid.start}
                  onClick={() => {
                    const refused = assault.start({
                      date: day.date,
                      deck: choice.cards,
                      source: choice.source,
                      startLevel,
                      ...(choice.looks === undefined ? {} : { looks: choice.looks }),
                    });
                    setRefusal(refused === null ? null : { line: refused, given: null });
                  }}
                >
                  {t("Start at level {level}", { level: formatNumber(startLevel) })}
                </button>
              </>
            ) : (
              <button type="button" className="button-primary" data-testid={assaultTestid.resume} onClick={resume.onResume}>
                {t("Resume the fight")}
              </button>
            )}
          </FinishRow>
        </div>
      </section>
    </div>
  );
}
