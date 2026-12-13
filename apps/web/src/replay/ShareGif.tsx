// "Share as GIF" in the replay player (#513, R513000): the shown turn, or the range marked with the
// scrubber, drawn as a GIF from its steps' views alone and handed to the share sheet or downloaded.
// The state lives in `useGifExport`, which the player calls above its board so a fresh board keeps it.
// The export, the raster and the encoder load on demand, with `import()`, out of the main bundle.
// R3976000: the GIF draws each seat as the portrait the replay's source holds, the default for none.

import { useCallback, useContext, useEffect, useRef, useState } from "react";
import type { ReactElement } from "react";

import { CatalogContext } from "../game/catalog.ts";
import type { SeatPortraits } from "../game/contract.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { REPLAY_GIF_SIZES } from "./config.ts";
import type { ReplayGifPreset } from "./config.ts";
import type * as Gif from "./gif/export.ts";
import { clampClip, loadClip, turnExtent } from "./steps.ts";
import type { StepCache } from "./steps.ts";
import { isAbort, messageOf } from "../net/errors.ts";

export const gifTestid = {
  toggle: "replay-gif",
  panel: "replay-gif-panel",
  clip: "replay-gif-clip",
  start: "replay-gif-start",
  end: "replay-gif-end",
  turn: "replay-gif-turn",
  shape: "replay-gif-shape",
  make: "replay-gif-make",
  progress: "replay-gif-progress",
  cancel: "replay-gif-cancel",
  tooBig: "replay-gif-too-big",
  failed: "replay-gif-failed",
  share: "replay-gif-share",
  retry: "replay-gif-retry",
} as const;

/** A made GIF, and whether the device can hand it to the share sheet (else Share downloads it). */
type GifReady = { kind: "ready"; file: File; share: boolean };

export type GifPhase =
  | { kind: "idle" }
  | { kind: "working"; frame: number; frames: number; attempt: number; attempts: number }
  | GifReady
  | { kind: "tooBig" }
  // `ready`: the made GIF whose share failed, which Try again shares again without drawing it anew;
  // null when the export itself failed, where Make GIF is the way on.
  | { kind: "failed"; message: string; ready: GifReady | null };

export type GifExport = {
  open: boolean;
  /** The marked ends, null while unmarked; one mark alone is a clip of that step. */
  from: number | null;
  to: number | null;
  current: number;
  preset: ReplayGifPreset;
  phase: GifPhase;
  toggle(): void;
  markStart(): void;
  markEnd(): void;
  wholeTurn(): void;
  setPreset(preset: ReplayGifPreset): void;
  make(): void;
  cancel(): void;
  send(): void;
};

const IDLE: GifPhase = { kind: "idle" };

/** The clip marked on the scrubber, clamped to its cap, or null while nothing is marked. */
export function markedClip(from: number | null, to: number | null): [number, number] | null {
  if (from === null && to === null) return null;
  const a = from ?? to ?? 0;
  return clampClip(a, to ?? from ?? a);
}

export function useGifExport(cache: StepCache, current: number, portraits: SeatPortraits | null): GifExport {
  const lookup = useContext(CatalogContext);
  const [open, setOpen] = useState(false);
  const [from, setFrom] = useState<number | null>(null);
  const [to, setTo] = useState<number | null>(null);
  const [preset, setPresetState] = useState<ReplayGifPreset>("landscape");
  const [phase, setPhase] = useState<GifPhase>(IDLE);
  /** The steps the GIF in hand is drawn from, null before they are known and once it is forgotten. */
  const [drawn, setDrawn] = useState<[number, number] | null>(null);
  /** The export in flight, which Cancel and a leaving player abort. */
  const running = useRef<AbortController | null>(null);
  /** The export module once a GIF has been made: Share calls it without waiting, inside the click's gesture. */
  const loaded = useRef<typeof Gif | null>(null);

  useEffect(
    () => () => {
      running.current?.abort();
    },
    [],
  );

  const forget = useCallback((): void => {
    setPhase(IDLE);
    setDrawn(null);
  }, []);

  // With nothing marked the GIF is the turn that was shown when it was made: a move to a step outside the
  // steps it was drawn from forgets it, and aborts one still drawing, so the panel offers only the turn on
  // screen (a marked clip's label names its own steps, so it stays).
  if (markedClip(from, to) === null && drawn !== null && (current < drawn[0] || current > drawn[1])) {
    // State adjusted while rendering, React's way to reset it when an input changes; the abort follows below.
    setDrawn(null);
    setPhase(IDLE);
  }
  // An idle panel has no export in flight: this aborts the one the reset above dropped, as Cancel does.
  const idle = phase.kind === "idle";
  useEffect(() => {
    if (!idle) return;
    running.current?.abort();
    running.current = null;
  }, [idle]);

  const make = useCallback((): void => {
    running.current?.abort();
    const controller = new AbortController();
    running.current = controller;
    setDrawn(null);
    setPhase({ kind: "working", frame: 0, frames: 0, attempt: 1, attempts: 1 });
    void (async () => {
      // Whether `drawn` holds the export's extent yet: a step read that fails before that leaves it null.
      let extentKnown = false;
      try {
        const marked = markedClip(from, to);
        // The turn's whole extent is what the move check reads: a turn past the cap is drawn from its first
        // steps only, yet the viewer anywhere in it is still on the turn the GIF shows.
        const extent = marked ?? (await turnExtent(cache, current));
        const [first, last] = marked ?? clampClip(extent[0], extent[1]);
        extentKnown = true;
        if (!controller.signal.aborted) setDrawn(extent);
        const clip = await loadClip(cache, first, last);
        const gif = await import("./gif/export.ts");
        loaded.current = gif;
        if (controller.signal.aborted) return;
        const result = await gif.exportGif(
          { clip, preset, lookup, ...(portraits === null ? {} : { portraits }) },
          {
            signal: controller.signal,
            onProgress: (progress) => {
              if (!controller.signal.aborted) setPhase({ kind: "working", ...progress });
            },
          },
        );
        if (controller.signal.aborted || result.kind === "canceled") return;
        setPhase(result.kind === "ready" ? { kind: "ready", file: result.file, share: gif.canShareFile(result.file) } : { kind: "tooBig" });
      } catch (cause) {
        if (controller.signal.aborted || isAbort(cause)) return;
        // A failure before the extent was known (the turn's steps could not be read) is about the step the viewer
        // was on: recording it as the drawn range lets the move check above clear the message once they leave it.
        if (!extentKnown && markedClip(from, to) === null) setDrawn([current, current]);
        setPhase({ kind: "failed", message: messageOf(cause), ready: null });
      }
    })();
  }, [cache, current, from, to, preset, lookup, portraits]);

  return {
    open,
    from,
    to,
    current,
    preset,
    phase,
    toggle: () => {
      setOpen(!open);
    },
    markStart: () => {
      setFrom(current);
      forget();
    },
    markEnd: () => {
      setTo(current);
      forget();
    },
    wholeTurn: () => {
      setFrom(null);
      setTo(null);
      forget();
    },
    setPreset: (next) => {
      setPresetState(next);
      forget();
    },
    make,
    cancel: () => {
      running.current?.abort();
      running.current = null;
      setPhase(IDLE);
      setDrawn(null);
    },
    send: () => {
      // Share, or Try again after a share that failed: the made GIF either way, never drawn again.
      const ready = phase.kind === "ready" ? phase : phase.kind === "failed" ? phase.ready : null;
      if (ready === null || loaded.current === null) return;
      setPhase(ready);
      loaded.current.shareGif(ready.file).catch((cause: unknown) => {
        // A dismissed share sheet is the viewer's answer, not a failure.
        if (!isAbort(cause)) setPhase({ kind: "failed", message: messageOf(cause), ready });
      });
    },
  };
}

const PRESETS = Object.keys(REPLAY_GIF_SIZES) as ReplayGifPreset[];

function presetLabel(preset: ReplayGifPreset): string {
  return preset === "landscape" ? t("Landscape") : t("Square");
}

export function ShareGif({ gif }: { gif: GifExport }): ReactElement {
  const { phase } = gif;
  const marked = markedClip(gif.from, gif.to);
  const working = phase.kind === "working";
  return (
    <div className="replay-gif-panel" data-testid={gifTestid.panel}>
      <button type="button" data-testid={gifTestid.toggle} aria-expanded={gif.open} onClick={gif.toggle}>
        {t("Share as GIF")}
      </button>
      {gif.open ? (
        <>
          <span data-testid={gifTestid.clip}>
            {marked === null ? t("Clip: this turn") : t("Clip: steps {from} to {to}", { from: formatNumber(marked[0] + 1), to: formatNumber(marked[1] + 1) })}
          </span>
          <button type="button" data-testid={gifTestid.start} onClick={gif.markStart} disabled={working}>
            {t("Start here")}
          </button>
          <button type="button" data-testid={gifTestid.end} onClick={gif.markEnd} disabled={working}>
            {t("End here")}
          </button>
          <button type="button" data-testid={gifTestid.turn} onClick={gif.wholeTurn} disabled={working || marked === null}>
            {t("This turn")}
          </button>
          <select
            data-testid={gifTestid.shape}
            aria-label={t("Shape")}
            value={gif.preset}
            disabled={working}
            onChange={(event) => {
              gif.setPreset(event.currentTarget.value as ReplayGifPreset);
            }}
          >
            {PRESETS.map((preset) => (
              <option key={preset} value={preset}>
                {presetLabel(preset)}
              </option>
            ))}
          </select>
          <button type="button" data-testid={gifTestid.make} onClick={gif.make} disabled={working}>
            {t("Make GIF")}
          </button>
          {phase.kind === "working" ? (
            <>
              <progress
                data-testid={gifTestid.progress}
                max={phase.frames > 0 ? phase.frames : undefined}
                value={phase.frames > 0 ? phase.frame : undefined}
              />
              {phase.frames > 0 ? (
                <span role="status">
                  {phase.attempt > 1
                    ? t("Drawing frame {frame} of {frames} (try {attempt} of {attempts})", {
                        frame: formatNumber(phase.frame),
                        frames: formatNumber(phase.frames),
                        attempt: formatNumber(phase.attempt),
                        attempts: formatNumber(phase.attempts),
                      })
                    : t("Drawing frame {frame} of {frames}", { frame: formatNumber(phase.frame), frames: formatNumber(phase.frames) })}
                </span>
              ) : null}
              <button type="button" data-testid={gifTestid.cancel} onClick={gif.cancel}>
                {t("Cancel")}
              </button>
            </>
          ) : null}
          {phase.kind === "tooBig" ? (
            <span role="alert" data-testid={gifTestid.tooBig}>
              {t("Pick a shorter clip")}
            </span>
          ) : null}
          {phase.kind === "failed" ? (
            <span role="alert" data-testid={gifTestid.failed}>
              {phase.message}
            </span>
          ) : null}
          {phase.kind === "failed" && phase.ready !== null ? (
            <button type="button" data-testid={gifTestid.retry} onClick={gif.send}>
              {t("Try again")}
            </button>
          ) : null}
          {phase.kind === "ready" ? (
            <button type="button" data-testid={gifTestid.share} onClick={gif.send}>
              {phase.share ? t("Share") : t("Download")}
            </button>
          ) : null}
        </>
      ) : null}
    </div>
  );
}
