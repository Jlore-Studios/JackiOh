// The run's rewards (DR6, DR14 part F, #2707): the dropped relic, then the four packs, one opened pack, and both
// extractions. Players read "relic"; the code keeps the run's word, artifact. Presentation only (rule 7): the run
// answers every rule, and every word goes through `t()` at render.

import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactElement } from "react";

import type { RunContent, RunPackKind, RunPhase, RunState } from "@jackioh/run";
import type { Tag } from "@jackioh/shared";

import { readerTerms } from "../../cards/chinese.ts";
import { pointerFrames } from "../../cards/pointerFrame.ts";
import { resolveAnchor } from "../../fx/anchors.ts";
import { FX_DEFAULT_SEED, FX_INTENSITY_SCALE } from "../../fx/constants.ts";
import { capacityFor, createFxDirector, type FxDirector } from "../../fx/director.ts";
import { defaultNow, defaultVisibility } from "../../fx/FxLayer.tsx";
import { useFxSettings } from "../../fx/settings.ts";
import { createSurface } from "../../fx/surface.ts";
import type { FxShakeSink } from "../../fx/types.ts";
import { reducedMotionNow } from "../../game/animations.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { keepCardsWord } from "../../game/countWords.ts";
import {
  DUNGEON_BOSS_PACK,
  DUNGEON_ENEMY_PACK,
  DUNGEON_FILTER_PACK,
  DUNGEON_RANDOM_PACK,
  PACK_TEAR_MS,
  packBurstCues,
} from "../../packs/packs.ts";
import PackObject from "../../packs/PackObject.tsx";
import { useSetting } from "../../settings/store.ts";
import { FinishRow } from "../../shell/FinishRow.tsx";
import { dungeonMapTestid } from "./testids.ts";
import {
  cardName,
  hasSkipPassive,
  IndexedCardChoices,
  PassiveChoice,
  RunCardFace,
  type SendRunAction,
} from "./RunDisplay.tsx";

type RewardPhase = Extract<RunPhase, { phase: "reward" }>;
type PackPhase = Extract<RunPhase, { phase: "pack" }>;

/** The enemy just beaten and whether its node was a boss's (#3588); null before the first step. */
function beatenEnemy(run: RunState): { name: string | null; boss: boolean } | null {
  if (run.row === null) return null;
  const node = run.map[run.row]?.[run.col];
  if (node === undefined) return null;
  return { name: node.enemy?.name ?? null, boss: node.kind === "miniBoss" || node.kind === "boss" };
}

/** The shop-style pack a reward kind draws as (#3588); the enemy's deck takes a boss look on a boss node. */
function packIdFor(kind: RunPackKind, boss: boolean): string {
  switch (kind.type) {
    case "set":
      return kind.set;
    case "boss":
      return boss ? DUNGEON_BOSS_PACK : DUNGEON_ENEMY_PACK;
    case "random":
      return DUNGEON_RANDOM_PACK;
    case "cardType":
    case "tag":
    case "rarity":
      return DUNGEON_FILTER_PACK;
  }
}

/**
 * What the sealed tear wears (#3588). Null after a refresh: the tear falls back to the neutral filter look,
 * since `RunPhase::Pack` carries no kind.
 */
export type OpenedPackLook = {
  pack: string;
  enemyName: string | null;
  boss: boolean;
};

/** #3588 */
export function openedPackLook(run: RunState, index: number): OpenedPackLook | null {
  if (run.phase.phase !== "reward") return null;
  const kind = run.phase.packs[index];
  if (kind === undefined) return null;
  const enemy = beatenEnemy(run);
  const boss = kind.type === "boss" && (enemy?.boss ?? false);
  return {
    pack: packIdFor(kind, enemy?.boss ?? false),
    enemyName: kind.type === "boss" ? (enemy?.name ?? null) : null,
    boss,
  };
}

/** The beaten deck reads "Boss deck" only after a boss's node, else "Enemy deck" (#5749). */
function packLabel(kind: RunPackKind, boss: boolean): string {
  switch (kind.type) {
    case "boss":
      return boss ? t("Boss deck") : t("Enemy deck");
    case "random":
      return t("Random");
    case "set":
      return t("Set: {set}", { set: t(kind.set) });
    case "cardType":
      return t("Type: {type}", { type: readerTerms()?.types[kind.cardType] ?? kind.cardType });
    case "tag":
      return t("Tag: {tag}", { tag: readerTerms()?.tags[kind.tag as Tag] ?? kind.tag });
    case "rarity":
      return t("Rarity: {rarity}", { rarity: readerTerms()?.rarities[kind.rarity] ?? kind.rarity });
  }
}

type RewardScreenProps = {
  run: RunState;
  content: RunContent;
  phase: RewardPhase;
  send: SendRunAction;
};

/** The dropped relic first, taken or left, and only after it the four packs. */
export function RewardScreen({ run, content, phase, send }: RewardScreenProps): ReactElement {
  if (phase.artifact !== null) {
    const id = phase.artifact;
    return (
      <section className="dungeon-run-reward" data-testid={dungeonMapTestid.reward}>
        <h2 className="dungeon-run-title">{t("Take the relic?")}</h2>
        <div className="dungeon-run-passive-row" data-testid={dungeonMapTestid.rewardArtifact}>
          <PassiveChoice id={id} content={content} />
        </div>
        <div className="dungeon-run-actions">
          <button
            type="button"
            className="button-primary"
            data-testid={dungeonMapTestid.artifactTake}
            onClick={() => {
              send({ type: "takeArtifact", take: true });
            }}
          >
            {t("Take")}
          </button>
          <button
            type="button"
            data-testid={dungeonMapTestid.artifactLeave}
            onClick={() => {
              send({ type: "takeArtifact", take: false });
            }}
          >
            {t("Leave")}
          </button>
        </div>
      </section>
    );
  }
  const enemy = beatenEnemy(run);
  return (
    <section className="dungeon-run-reward" data-testid={dungeonMapTestid.reward}>
      <h2 className="dungeon-run-title">{t("Choose a pack")}</h2>
      <ul className="dungeon-run-packs" data-testid={dungeonMapTestid.packs}>
        {phase.packs.map((kind, index) => (
          <li key={index}>
            <button
              type="button"
              className="dungeon-run-pack-pick"
              data-testid={dungeonMapTestid.pack(index)}
              onClick={() => {
                send({ type: "openPack", index });
              }}
            >
              <PackObject
                pack={packIdFor(kind, enemy?.boss ?? false)}
                size="shelf"
                testid={dungeonMapTestid.packObject(index)}
              >
                {kind.type === "boss" && enemy?.name !== null && enemy?.name !== undefined ? (
                  <span className="dungeon-run-pack-pick__enemy">{enemy.name}</span>
                ) : undefined}
              </PackObject>
              <span className="dungeon-run-pack-pick__label">{packLabel(kind, enemy?.boss ?? false)}</span>
              {kind.type === "boss" && enemy?.boss === true ? (
                <span className="dungeon-run-pack-pick__boss">{t("Boss")}</span>
              ) : null}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

type PackScreenProps = {
  run: RunState;
  content: RunContent;
  phase: PackPhase;
  send: SendRunAction;
  /** Remembered when it was opened (#3588); null on a refresh. */
  opened?: OpenedPackLook | null;
};

function packTitle(keep: number): string {
  return keepCardsWord(keep);
}

const DUNGEON_NO_SHAKE: FxShakeSink = { apply: () => undefined, clear: () => undefined };

/** R10190000: a tearing pack's place in the window, and the room it leaves in the page. */
type TearFlight = { button: CSSProperties; room: CSSProperties };

/**
 * R10190000: the run's body scrolls, so it cuts whatever swells past it. The torn pack leaves that box for the window:
 * `button` pins it where it lay and flies it to the window's center (run.css), and `room` keeps the page from moving.
 */
function tearFlight(button: HTMLElement): TearFlight {
  const at = button.getBoundingClientRect();
  const pack = (button.querySelector(".pack-object") ?? button).getBoundingClientRect();
  const room = button.parentElement?.getBoundingClientRect() ?? at;
  return {
    button: {
      left: at.left,
      top: at.top,
      width: at.width,
      "--fly-x": `${String(window.innerWidth / 2 - (pack.left + pack.width / 2))}px`,
      "--fly-y": `${String(window.innerHeight / 2 - (pack.top + pack.height / 2))}px`,
      "--fly-ms": `${String(PACK_TEAR_MS)}ms`,
    } as CSSProperties,
    room: { minWidth: room.width, minHeight: room.height },
  };
}

/** Exactly `keep` cards are kept, or none with a Skip passive. */
export function PackScreen({ run, content, phase, send, opened }: PackScreenProps): ReactElement {
  const [selected, setSelected] = useState<readonly string[]>([]);
  // #3588: reduced motion or fx intensity off shows the cards at once.
  const [fx] = useFxSettings();
  const panelReduces = useSetting("reduceMotion");
  const reduced = panelReduces || reducedMotionNow(fx);
  const instant = reduced || fx.intensity === "off";
  const intensity: number = FX_INTENSITY_SCALE[fx.intensity];
  const [stage, setStage] = useState<"sealed" | "tearing" | "open">(() => (instant ? "open" : "sealed"));
  const [flight, setFlight] = useState<TearFlight | null>(null);
  const director = useRef<FxDirector | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const domRef = useRef<HTMLDivElement | null>(null);

  // R10190000: the sealed tear plays through the packs' own burst builder, on the same director the
  // shop's scene mounts, so both tears burst alike; the instant path mounts none and plays nothing. Its layer is
  // mounted exactly while `instant` is false, whatever the stage: the burst flies on over the cards it uncovers, and
  // turning effects on over an open pack finds the canvas.
  useLayoutEffect(() => {
    if (instant) return undefined;
    const surface = createSurface(canvasRef.current!);
    const created = createFxDirector({
      surface,
      domRoot: domRef.current!,
      now: defaultNow,
      frames: pointerFrames(),
      visibility: defaultVisibility(),
      measure: resolveAnchor,
      shakeSink: DUNGEON_NO_SHAKE,
      seed: FX_DEFAULT_SEED,
      capacity: capacityFor(window.innerWidth),
    });
    director.current = created;
    return () => {
      if (director.current === created) director.current = null;
      created.dispose();
      surface?.dispose();
    };
  }, [instant]);

  useEffect(() => {
    if (stage !== "tearing") return undefined;
    const timer = window.setTimeout(() => {
      setStage("open");
    }, PACK_TEAR_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [stage]);
  const toggle = (id: string): void => {
    setSelected((was) => {
      if (was.includes(id)) return was.filter((kept) => kept !== id);
      if (was.length >= phase.keep) return was;
      return [...was, id];
    });
  };
  const skip = hasSkipPassive(run, content);
  // Keyed, so React keeps the one canvas from the tear to the cards.
  const fxLayer = instant ? null : (
    <div key="fx" className="fx-layer dungeon-run-pack-fx" data-fx="on" aria-hidden="true">
      <canvas ref={canvasRef} className="fx-canvas" />
      <div ref={domRef} className="fx-dom" />
    </div>
  );
  // The run already decided the cards, so this is its own tear, not the server-driven `PackScene`: the look
  // tears for `PACK_TEAR_MS`, then reveals the cards face up.
  if (stage !== "open") {
    return (
      <section className="dungeon-run-pack" data-testid={dungeonMapTestid.packScreen} style={flight?.room}>
        <h2 className="dungeon-run-title">{packTitle(phase.keep)}</h2>
        <button
          type="button"
          className="dungeon-run-pack-tear"
          data-testid={dungeonMapTestid.packTear}
          data-tearing={stage === "tearing" ? "true" : undefined}
          style={flight?.button}
          onClick={(event) => {
            if (stage === "tearing") return;
            setFlight(tearFlight(event.currentTarget));
            setStage("tearing");
            director.current?.play(
              packBurstCues(opened?.pack ?? DUNGEON_FILTER_PACK, dungeonMapTestid.packTearObject, intensity, PACK_TEAR_MS),
            );
          }}
        >
          <PackObject
            pack={opened?.pack ?? DUNGEON_FILTER_PACK}
            size="scene"
            state={stage === "tearing" ? "tearing" : "idle"}
            testid={dungeonMapTestid.packTearObject}
          >
            {opened?.enemyName == null ? undefined : (
              <span className="dungeon-run-pack-tear__enemy">{opened.enemyName}</span>
            )}
            <span className="dungeon-run-pack-tear__hint">{t("Tap to open")}</span>
          </PackObject>
          {opened?.boss === true ? <span className="dungeon-run-pack-tear__boss">{t("Boss")}</span> : null}
        </button>
        {fxLayer}
      </section>
    );
  }
  return (
    <section className="dungeon-run-pack" data-testid={dungeonMapTestid.packScreen}>
      <h2 className="dungeon-run-title">{packTitle(phase.keep)}</h2>
      <p className="dungeon-run-pack-counter" data-testid={dungeonMapTestid.packCounter}>
        {t("{kept} of {keep} kept", { kept: formatNumber(selected.length), keep: formatNumber(phase.keep) })}
      </p>
      <ul className="dungeon-run-cards">
        {phase.cards.map((id) => (
          <li className="dungeon-run-cards__item" key={id}>
            <RunCardFace
              id={id}
              radiant={false}
              content={content}
              testid={dungeonMapTestid.packCard(id)}
              label={cardName(content, id)}
              selected={selected.includes(id)}
              onSelect={() => {
                toggle(id);
              }}
            />
          </li>
        ))}
      </ul>
      <FinishRow>
        <button
          type="button"
          className="button-primary"
          data-testid={dungeonMapTestid.packKeep}
          disabled={selected.length !== phase.keep}
          onClick={() => {
            send({ type: "keep", cards: [...selected] });
          }}
        >
          {t("Keep")}
        </button>
        {skip ? (
          <button
            type="button"
            data-testid={dungeonMapTestid.packSkip}
            onClick={() => {
              send({ type: "keep", cards: [] });
            }}
          >
            {t("Skip this pack")}
          </button>
        ) : null}
      </FinishRow>
      {fxLayer}
    </section>
  );
}

type ExtractProps = {
  run: RunState;
  content: RunContent;
  send: SendRunAction;
};

function ExtractNothing({ send }: { send: SendRunAction }): ReactElement {
  return (
    <FinishRow>
      <button
        type="button"
        data-testid={dungeonMapTestid.extractNone}
        onClick={() => {
          send({ type: "extract", index: null });
        }}
      >
        {t("Extract nothing")}
      </button>
    </FinishRow>
  );
}

export function ExtractCardScreen({ run, content, send }: ExtractProps): ReactElement {
  return (
    <section className="dungeon-run-extract" data-testid={dungeonMapTestid.extractCard}>
      <h2 className="dungeon-run-title">{t("Extract a card")}</h2>
      <p className="dungeon-run-note">{t("The card leaves the run and is unlocked forever.")}</p>
      <IndexedCardChoices
        run={run}
        content={content}
        testid={(index) => dungeonMapTestid.extractCardChoice(index)}
        label={(card) => cardName(content, card.id)}
        onPick={(index) => {
          send({ type: "extract", index });
        }}
      />
      <ExtractNothing send={send} />
    </section>
  );
}

/** The boss's own Unobtainable relic stays a live choice: the run refuses it, and the refusal is shown. */
export function ExtractArtifactScreen({ run, content, send }: ExtractProps): ReactElement {
  return (
    <section className="dungeon-run-extract" data-testid={dungeonMapTestid.extractArtifact}>
      <h2 className="dungeon-run-title">{t("Extract a relic")}</h2>
      <p className="dungeon-run-note">{t("The relic leaves the run and is unlocked forever.")}</p>
      <ul className="dungeon-run-choices">
        {run.artifacts.map((artifact, index) => (
          <li key={`${String(index)}-${artifact.id}`}>
            <button
              type="button"
              className="dungeon-run-choice"
              data-testid={dungeonMapTestid.extractArtifactChoice(index)}
              onClick={() => {
                send({ type: "extract", index });
              }}
            >
              <PassiveChoice id={artifact.id} level={artifact.level} content={content} />
            </button>
          </li>
        ))}
      </ul>
      <ExtractNothing send={send} />
    </section>
  );
}
