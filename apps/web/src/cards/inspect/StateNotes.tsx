// A face in play's states in words beside an inspect overlay's face (SPEC §10.8), where no badge
// tooltip can be hovered: the tuned ribbon (R386, R1320), badges (R385, E39, R383), quests (B5 E33,
// R404; stages R1854000), copies (B5 E14, R511), the attacks left (R9659001), why it cannot attack (R849000), switch (R3821000)
// or be played (R979000) now, and field counts (R2321000). `LocLine` is E36's meta line.

import type { ReactElement } from "react";
import type { CardMark } from "@jackioh/shared";

import { Icon } from "../../icons/Icon.tsx";
import { t, useLocale } from "../../i18n/i18n.ts";
import { listSeparator } from "../chinese.ts";
import { attacksLeftWords } from "../BoardMarks.tsx";
import { isGlitch } from "../glitch.ts";
import { markWords } from "../marks.ts";
import { setMarkOf } from "../setMark.ts";
import { Icon as CardIcon } from "../icons.tsx";
import type { FaceModel } from "../model.ts";
import { ComplexityRating } from "./ComplexityRating.tsx";
import { locWords } from "./locWords.ts";
import { RulesText } from "../RulesText.tsx";
import { TALLY_GLYPH, tallyWords } from "../tallies.ts";
import { INSPECT_LOC, INSPECT_STATES, INSPECT_TUNED } from "./testids.ts";

/** R404: the glyphs of a quest and of an aura its line holds; R511: of a copier's note. */
const STAGE_GLYPH: Readonly<Record<"current" | "upcoming", string>> = { current: "▸", upcoming: "·" };
/** A stage's state in words, for a reader that cannot see its glyph. */
const STAGE_STATE_WORDS: Readonly<Record<"done" | "current" | "upcoming", string>> = {
  done: "done",
  current: "now",
  upcoming: "to come",
};
/** The glyph each way a number moved is drawn with, so a mark never rests on color alone. */
const TUNED_GLYPH = "◆";
const WAY_GLYPH: Readonly<Record<"better" | "worse", string>> = { better: "▲", worse: "▼" };
/** A quest's progress, "1/2". */
const progressOf = (quest: { progress: number; goal: number }): string => `${String(quest.progress)}/${String(quest.goal)}`;
const COPY_GLYPH = "“";
const ATTACK_REASON_GLYPH = "⊘";
/** R3821000: the attack reason's sibling, for the unit's own switch. */
const SWITCH_REASON_GLYPH = "⊘";
/** R979000: the attack reason's sibling. */
const PLAY_REASON_GLYPH = "⊘";

export function copyingWords(copying: { name: string; radiant: boolean }): string {
  return copying.radiant ? t("Copying: {name} (Radiant)", { name: copying.name }) : t("Copying: {name}", { name: copying.name });
}

export function hasStateNotes(face: FaceModel): boolean {
  return (
    face.badges.length > 0 ||
    (face.quest?.stages ?? []).length > 0 ||
    (face.marks ?? []).length > 0 ||
    (face.quest?.auras ?? []).length > 0 ||
    (face.copying ?? null) !== null ||
    face.attacks !== undefined ||
    face.attackReason !== undefined ||
    face.switchReason !== undefined ||
    face.playReason !== undefined ||
    (face.tallies ?? []).length > 0
  );
}

function TunedRibbon({ face }: { face: FaceModel }): ReactElement | null {
  const tuning = face.tuning;
  if (tuning === undefined || tuning === null) return null;
  return (
    <div className="inspect-tuned" data-testid={INSPECT_TUNED} data-tuned={tuning.verdict}>
      <p className="inspect-tuned-ribbon">
        <span className="inspect-tuned-glyph" aria-hidden="true">
          {tuning.glyph}
        </span>
        {tuning.word}
      </p>
      <ul className="inspect-tuned-changes">
        {tuning.changes.map((change, index) => {
          const words = tuning.changeWords[index] ?? "";
          const way = change.kind === "set" ? null : change.way;
          return (
            <li key={`${String(index)}:${words}`} className="inspect-tuned-change" data-change={change.kind} data-way={way ?? undefined}>
              <span className="inspect-tuned-glyph" aria-hidden="true">
                {way === null ? TUNED_GLYPH : WAY_GLYPH[way]}
              </span>
              {words}
              {way === null ? null : <span className="inspect-sr">{` (${t(way)})`}</span>}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** #7349: the glyph beside the tag-words line: the face prints no artwork for its tags. */
const TAGS_GLYPH = "#";

/**
 * #7349: the set glyph's size in the set-name line, matching the 20px `.inspect-state-glyph`
 * box (inspect.css) it sits in, so the data-URI picture needs no stylesheet of its own.
 */
const SET_GLYPH_SIZE = 20;

/**
 * #7349: a crowded tag row's full words, which the face prints short with each whole word in its
 * hover title only. Gated on a shortened chip, so a whole single chip, All Tribes (R1382) and a
 * Chinese face (R1301) print no line, as they hold no hover words; Glitch prints none either, as
 * its face prints no tags. Sheet-only: the mouse hover preview shows the face itself.
 */
function TagWords({ face }: { face: FaceModel }): ReactElement | null {
  if (isGlitch(face.defId)) return null;
  if (!face.tagChips.some((chip) => chip.text !== chip.full)) return null;
  return (
    <li className="inspect-state" data-state="tags">
      <span className="inspect-state-glyph" aria-hidden="true">
        {TAGS_GLYPH}
      </span>
      <span className="inspect-state-words">{face.tagChips.map((chip) => chip.full).join(listSeparator())}</span>
    </li>
  );
}

/**
 * #7349: the set's name in the sheet, which the face's glyph keeps in its hover title only.
 * The same `setMarkOf` label the glyph's hover holds. Unknown cards and Glitch print no mark
 * on the face, so they print no line. Sheet-only, as the tags line.
 */
function SetWords({ face }: { face: FaceModel }): ReactElement | null {
  if (isGlitch(face.defId) || face.set === null) return null;
  const mark = setMarkOf(face.set);
  return (
    <li className="inspect-state" data-state="set" data-set={face.set}>
      <span className="inspect-state-glyph" aria-hidden="true">
        <img src={mark.src} alt="" aria-hidden="true" draggable={false} width={SET_GLYPH_SIZE} height={SET_GLYPH_SIZE} />
      </span>
      <span className="inspect-state-words">{mark.label}</span>
    </li>
  );
}

/** R437: one mark in words, the line a face-up card's sheet and a face-down back's both print. */
export function MarkState({ mark }: { mark: CardMark }): ReactElement {
  return (
    <li className="inspect-state" data-state="mark" data-mark={mark.mark} data-mark-color={mark.color}>
      <span className="inspect-state-glyph" aria-hidden="true">
        <Icon name="spark" />
      </span>
      <span className="inspect-state-words">{t(markWords(mark.mark).text)}</span>
    </li>
  );
}

export function StateNotes({ face, sheet = false }: { face: FaceModel; sheet?: boolean }): ReactElement | null {
  useLocale();
  const others = face.badges.filter((badge) => badge.kind !== "tuned" && badge.kind !== "quest" && badge.kind !== "questStage");
  const tuned = face.tuning !== undefined && face.tuning !== null;
  // R437: a mark's words, which on the board live only in its badge's tooltip (no hover on touch).
  const marks = face.marks ?? [];
  const quests = face.quest?.open ?? [];
  const auras = face.quest?.auras ?? [];
  const stages = face.quest?.stages ?? [];
  const copying = face.copying ?? null;
  // R2321000: the counts the field keeps on a unit, which the board shows as "2/3" alone.
  const tallies = face.tallies ?? [];
  // #7349: the face's own words the sheet spells for touch (TagWords, SetWords); the hover
  // preview keeps showing the face itself, so it takes none of these.
  const showTags = sheet && !isGlitch(face.defId) && face.tagChips.some((chip) => chip.text !== chip.full);
  const showSet = sheet && !isGlitch(face.defId) && face.set !== null;
  const lines =
    tallies.length +
    others.length +
    marks.length +
    quests.length +
    (stages.length === 0 ? 0 : 1) +
    auras.length +
    (copying === null ? 0 : 1) +
    (face.attacks === undefined ? 0 : 1) +
    (face.attackReason === undefined ? 0 : 1) +
    (face.switchReason === undefined ? 0 : 1) +
    (face.playReason === undefined ? 0 : 1) +
    (showTags ? 1 : 0) +
    (showSet ? 1 : 0);
  if (lines === 0 && !tuned) return null;
  return (
    <>
      <TunedRibbon face={face} />
      {lines === 0 ? null : (
        <ul className="inspect-states" data-testid={INSPECT_STATES}>
          {showSet ? <SetWords face={face} /> : null}
          {showTags ? <TagWords face={face} /> : null}
          {face.attacks === undefined ? null : (
            <li className="inspect-state" data-state="attacks" data-left={face.attacks.left} data-of={face.attacks.of}>
              <span className="inspect-state-glyph" aria-hidden="true">
                <Icon name="swords" />
              </span>
              <span className="inspect-state-words">{attacksLeftWords(face.attacks)}</span>
            </li>
          )}
          {face.attackReason === undefined ? null : (
            <li className="inspect-state" data-state="attackReason">
              <span className="inspect-state-glyph" aria-hidden="true">
                {ATTACK_REASON_GLYPH}
              </span>
              <span className="inspect-state-words">{t(face.attackReason)}</span>
            </li>
          )}
          {face.switchReason === undefined ? null : (
            <li className="inspect-state" data-state="switchReason">
              <span className="inspect-state-glyph" aria-hidden="true">
                {SWITCH_REASON_GLYPH}
              </span>
              <span className="inspect-state-words">{t(face.switchReason)}</span>
            </li>
          )}
          {face.playReason === undefined ? null : (
            <li className="inspect-state" data-state="playReason">
              <span className="inspect-state-glyph" aria-hidden="true">
                {PLAY_REASON_GLYPH}
              </span>
              <span className="inspect-state-words">{t(face.playReason)}</span>
            </li>
          )}
          {tallies.map((tally, index) => (
            <li key={`tally:${String(index)}`} className="inspect-state" data-state="tally" data-value={tally.value} data-goal={tally.goal}>
              <span className="inspect-state-glyph" aria-hidden="true">
                {TALLY_GLYPH}
              </span>
              <span className="inspect-state-words">{tallyWords(tally)}</span>
            </li>
          ))}
          {copying === null ? null : (
            <li className="inspect-state" data-state="copies" data-copies={copying.defId}>
              <span className="inspect-state-glyph" aria-hidden="true">
                {COPY_GLYPH}
              </span>
              <span className="inspect-state-words">{copyingWords(copying)}</span>
            </li>
          )}
          {quests.map((quest) => (
            <li
              key={`quest:${quest.id}`}
              className="inspect-state inspect-quest"
              data-state="quest"
              data-quest={quest.id}
              data-progress={quest.progress}
              data-goal={quest.goal}
            >
              <span className="inspect-state-glyph" aria-hidden="true">
                <Icon name="flag" />
              </span>
              <span className="inspect-state-words">
                {t("Quest: ")}
                <RulesText words={t(quest.text)} /> <span className="inspect-quest-progress">({progressOf(quest)})</span>
                <span className="inspect-quest-label">{t("Rewards")}</span>
                <ul className="inspect-quest-rewards">
                  {quest.rewards.map((reward) => (
                    <li key={reward.id} data-reward={reward.id}>
                      <RulesText words={t(reward.text)} />
                    </li>
                  ))}
                </ul>
              </span>
            </li>
          ))}
          {stages.length === 0 ? null : (
            <li className="inspect-state inspect-quest-stages" data-state="questStages">
              <span className="inspect-state-glyph" aria-hidden="true">
                <Icon name="flag" />
              </span>
              <span className="inspect-state-words">
                {face.badges.find((badge) => badge.kind === "questStage")?.words}
                <ol className="inspect-quest-stage-list">
                  {stages.map((stage, index) => (
                    <li
                      key={`stage:${String(index)}`}
                      data-stage={index + 1}
                      data-stage-state={stage.state}
                      data-hear-back={stage.hearBack}
                    >
                      <span aria-hidden="true">{stage.state === "done" ? <Icon name="check" /> : STAGE_GLYPH[stage.state]} </span>
                      <span className="inspect-quest-stage-name">{t(stage.name)}</span>
                      <span className="inspect-sr">{` (${t(STAGE_STATE_WORDS[stage.state])})`}</span>
                      <ul className="inspect-quest-stage-goals">
                        {stage.goals.map((goal) => (
                          <li key={goal}>
                            <RulesText words={t(goal)} />
                          </li>
                        ))}
                      </ul>
                      <span className="inspect-quest-label">{t("Reward")}</span> <RulesText words={t(stage.reward)} />
                    </li>
                  ))}
                </ol>
              </span>
            </li>
          )}
          {auras.map((aura) => (
            <li key={`aura:${aura.id}`} className="inspect-state" data-state="questAura" data-aura={aura.id}>
              <span className="inspect-state-glyph" aria-hidden="true">
                <Icon name="spark" />
              </span>
              <span className="inspect-state-words">
                <RulesText words={t(aura.text)} />
              </span>
            </li>
          ))}
          {marks.map((mark) => (
            <MarkState key={`mark:${mark.mark}`} mark={mark} />
          ))}
          {others.map((badge) => (
            <li key={`${badge.kind}:${badge.words}`} className="inspect-state" data-state={badge.kind}>
              <span className="inspect-state-glyph" aria-hidden="true">
                {badge.icon === null ? badge.text : <CardIcon name={badge.icon} />}
              </span>
              <span className="inspect-state-words">{badge.words}</span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** E36: "N lines of code", with R5558000's complexity level beside it; nothing for a card with neither. */
export function LocLine({ face }: { face: FaceModel }): ReactElement | null {
  const loc = face.loc;
  const complexity = face.complexity;
  if ((loc === undefined || loc === null) && (complexity === undefined || complexity === null)) return null;
  return (
    <p className="inspect-meta inspect-loc" data-testid={INSPECT_LOC} data-loc={loc}>
      {loc === undefined || loc === null ? null : locWords(loc)}
      {loc === undefined || loc === null || complexity === undefined || complexity === null ? null : " · "}
      {complexity === undefined || complexity === null ? null : (
        <ComplexityRating complexity={complexity} />
      )}
    </p>
  );
}
