// The audio panel (SPEC §10.11 "Settings", R631), over the settings store. Volume is set by ear (B54):
// master and effects tick (the retrigger guard stops a drag rattling), the crowd slider murmurs on the crowd's
// own bus so it is heard at the crowd's level; the voice slider's release speaks a sample at the lowest
// priority, never over a card. Unchecking Mute all sound clicks too: the switch has no tick of its own.

import { useId, type ChangeEvent, type ReactElement, type ReactNode } from "react";

import { MUSIC_STATIONS, VOICE_PREVIEW_DEF_ID, VOICE_PRIORITY } from "./constants.ts";
import { getAudioEngine } from "./engine.ts";
import { isAudioSettingsUnsaved, retryAudioSettingsPersist, subscribeAudioSettingsUnsaved, useAudioSettings, writeAudioSettings } from "./settings.ts";
import type { AudioSettings, MusicStation } from "./types.ts";
import { t } from "../i18n/i18n.ts";
import { SettingRow, type ControlNames } from "../settings/SettingRow.tsx";
import { useKeptNotice } from "../settings/StorageNotice.tsx";
import "./audio.css";

export type AudioControlsProps = { className?: string };

/** A volume slider runs 0–100 in steps of 5; the store holds the fraction. */
const RANGE_MAX = 100;
const RANGE_STEP = 5;

type VolumeKey = "master" | "sfx" | "crowd" | "voice" | "music";

function preview(key: VolumeKey): void {
  if (key === "voice") getAudioEngine().playVoice(VOICE_PREVIEW_DEF_ID, "play", 0, VOICE_PRIORITY.summon);
  // B54: the crowd's tick is a murmur on the crowd bus, not the effects click (which follows the effects
  // level). crowd.ts holds the entry chunk's forbidden filter text (#4428's bandpass probe), so the tick loads
  // it lazily, as the recipes loader does; a failed load plays nothing.
  else if (key === "crowd")
    void import("./crowd.ts")
      .then((crowd) => crowd.crowdTick(getAudioEngine()))
      .catch(() => {});
  // The music is its own preview: whatever plays changes level as the slider moves.
  else if (key !== "music") getAudioEngine().playSfx("uiClick");
}

const VOLUMES: readonly { key: VolumeKey; label: string; testid: string }[] = [
  { key: "master", label: "Master volume", testid: "audio-master" },
  { key: "sfx", label: "Sound effects volume", testid: "audio-sfx" },
  { key: "crowd", label: "Crowd volume", testid: "audio-crowd" },
  { key: "voice", label: "Voice volume", testid: "audio-voice" },
  { key: "music", label: "Music volume", testid: "audio-music" },
];

/** R631: what each station sounds like, as the picker names it. */
const STATION_LABELS: Record<MusicStation, string> = {
  tavern: "Tavern",
  edm: "EDM",
  lofi: "Lo-fi",
  epic: "Epic orchestral",
};

type MusicFlag = "dynamicMusic" | "duckMusic" | "playMusicInBackground";

const MUSIC_FLAGS: readonly { key: MusicFlag; label: string; testid: string; hint?: string }[] = [
  { key: "dynamicMusic", label: "Dynamic music", testid: "audio-dynamic-music" },
  { key: "duckMusic", label: "Lower music under voices and big moments", testid: "audio-duck-music" },
  { key: "playMusicInBackground", label: "Keep playing music when this tab is in the background", testid: "audio-music-background",
    hint: "Off: the music fades out when you switch to another tab or window, and back in when you return. Sound effects and voices stay quiet either way, except your own turn, prompt and mulligan countdown beats.",
  },
];

function percent(settings: AudioSettings, key: VolumeKey): number {
  return Math.round(settings[key] * RANGE_MAX);
}

/** A titled run of related controls (issue #128): Volume, Music and Voice in the settings dialog. */
function Group({ title, children }: { title: string; children: ReactNode }): ReactElement {
  const titleId = useId();
  return (
    <div className="audio-controls__group" role="group" aria-labelledby={titleId}>
      <h3 className="audio-controls__group-title" id={titleId}>
        {title}
      </h3>
      {children}
    </div>
  );
}

export default function AudioControls({ className }: AudioControlsProps): ReactElement {
  const [settings] = useAudioSettings();
  const id = useId();
  // R6984000: one notice for the panel, armed by whichever control's write the device refused, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeAudioSettingsUnsaved,
    isUnsaved: isAudioSettingsUnsaved,
    retryPersist: () => {
      retryAudioSettingsPersist();
    },
    testId: "storage-notice-audio",
    retryTestId: "storage-retry-audio",
  });

  return (
    <fieldset
      className={className === undefined || className === "" ? "audio-controls" : `audio-controls ${className}`}
      data-testid="audio-controls"
    >
      <legend>{t("Audio")}</legend>

      <Group title={t("Volume")}>
        {VOLUMES.map(({ key, label, testid }) => {
          const inputId = `${id}-${key}`;
          const value = percent(settings, key);
          return (
            <div className="audio-controls__row" key={key}>
              <label htmlFor={inputId}>{t(label)}</label>
              <input
                id={inputId}
                type="range"
                min={0}
                max={RANGE_MAX}
                step={RANGE_STEP}
                value={value}
                data-testid={testid}
                aria-valuetext={`${value}%`}
                disabled={settings.muted}
                onChange={(event: ChangeEvent<HTMLInputElement>) => {
                  const patch: Partial<AudioSettings> = {};
                  patch[key] = Number(event.currentTarget.value) / RANGE_MAX;
                  writeAudioSettings(patch);
                  kept.afterWrite();
                  if (key !== "voice") preview(key);
                }}
                onPointerUp={key === "voice" ? () => preview(key) : undefined}
                onKeyUp={key === "voice" ? () => preview(key) : undefined}
              />
              <output className="audio-controls__value" htmlFor={inputId} aria-hidden="true">
                {value}%
              </output>
            </div>
          );
        })}

        <div className="audio-controls__row audio-controls__row--check">
          <input
            id={`${id}-mute`}
            type="checkbox"
            checked={settings.muted}
            data-testid="audio-mute"
            onChange={(event: ChangeEvent<HTMLInputElement>) => {
              const next = writeAudioSettings({ muted: event.currentTarget.checked });
              kept.afterWrite();
              if (!next.muted) getAudioEngine().playSfx("uiClick");
            }}
          />
          <label htmlFor={`${id}-mute`}>{t("Mute all sound")}</label>
        </div>
      </Group>

      <Group title={t("Music")}>
        <div className="audio-controls__row">
          <label htmlFor={`${id}-station`}>{t("Music station")}</label>
          <select
            id={`${id}-station`}
            value={settings.station}
            data-testid="audio-station"
            onChange={(event: ChangeEvent<HTMLSelectElement>) => {
              const station = MUSIC_STATIONS.find((s) => s === event.currentTarget.value);
              if (station !== undefined) {
                writeAudioSettings({ station });
                kept.afterWrite();
              }
            }}
          >
            {MUSIC_STATIONS.map((station) => (
              <option key={station} value={station}>
                {t(STATION_LABELS[station])}
              </option>
            ))}
          </select>
        </div>

        {MUSIC_FLAGS.map(({ key, label, testid, hint }) => {
          const flag = (names: ControlNames, className?: string): ReactElement => (
            <input
              {...names}
              type="checkbox"
              className={className}
              checked={settings[key]}
              data-testid={testid}
              onChange={(event: ChangeEvent<HTMLInputElement>) => {
                const patch: Partial<AudioSettings> = {};
                patch[key] = event.currentTarget.checked;
                writeAudioSettings(patch);
                kept.afterWrite();
              }}
            />
          );
          // R9368000: the one with an explanation is a row that opens; it draws its own switch.
          return hint === undefined ? (
            <div className="audio-controls__row audio-controls__row--check" key={key}>
              {flag({ id: `${id}-${key}` })}
              <label htmlFor={`${id}-${key}`}>{t(label)}</label>
            </div>
          ) : (
            <SettingRow key={key} name={t(label)} explanation={t(hint)} control={(names) => flag(names, "settings-switch")} />
          );
        })}
      </Group>

      <Group title={t("Voice")}>
        <div className="audio-controls__row audio-controls__row--check">
          <input
            id={`${id}-voice-on`}
            type="checkbox"
            checked={settings.voiceOn}
            data-testid="audio-voice-on"
            onChange={(event: ChangeEvent<HTMLInputElement>) => {
              writeAudioSettings({ voiceOn: event.currentTarget.checked });
              kept.afterWrite();
            }}
          />
          <label htmlFor={`${id}-voice-on`}>{t("Voice lines")}</label>
        </div>
      </Group>
      {kept.notice}
    </fieldset>
  );
}
