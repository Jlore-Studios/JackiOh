// The panel's controls for the stores tasks 1 and 6 own (slots.ts mounts them). Each reads its own
// store and writes straight back, so a change applies at once: the animation runner reads the effects
// speed at every enqueue (R201).

import { useId, type CSSProperties, type ReactElement } from "react";

import { CARD_SETTINGS_FIELDS, isBoardNamesOption, isCardSettingsUnsaved, retryCardSettingsPersist, subscribeCardSettings, useCardSettings, writeCardSettings, type CardSettings } from "../cards/settings.ts";
import { FX_SPEED_DEFAULT, FX_SPEED_MAX, FX_SPEED_MIN, FX_SPEED_STEP } from "../fx/constants.ts";
import { setFxSettings, useChosenFxSettings, type FxBigMoments, type FxIntensity } from "../fx/settings.ts";
import { vibrationSupported } from "../haptics/haptics.ts";
import { isHapticsSettingsUnsaved, retryHapticsSettingsPersist, subscribeHapticsSettings, useHapticsSettings, writeHapticsSettings } from "../haptics/settings.ts";
import { isLocaleUnsaved, LOCALES, parseLocale, retryLocalePersist, setLocale, subscribeLocale, t, useLocale, useLocaleSettled } from "../i18n/i18n.ts";
import { useSetting } from "./store.ts";
import { useKeptNotice } from "./StorageNotice.tsx";

const INTENSITIES: readonly { value: FxIntensity; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
];

/** R2785000: how long a set piece holds the board. */
const BIG_MOMENTS: readonly { value: FxBigMoments; label: string }[] = [
  { value: "full", label: "Full" },
  { value: "short", label: "Short" },
  { value: "off", label: "Off" },
];

/** The readout rounds the speed to hundredths: "0.25×", never "0.2500000001×". */
const SPEED_LABEL_SCALE = 100;

/** The speed as the slider's readout and its value text say it (R435). */
export function speedLabel(speed: number): string {
  return `${String(Math.round(speed * SPEED_LABEL_SCALE) / SPEED_LABEL_SCALE)}×`;
}

function trackFill(speed: number): number {
  return (speed - FX_SPEED_MIN) / (FX_SPEED_MAX - FX_SPEED_MIN);
}

/**
 * R435: the effects speed. A native range input, so the keys move it and assistive tech reads it; the
 * row is the 44px touch target.
 */
function SpeedSlider(props: { speed: number; onChange: (speed: number) => void }): ReactElement {
  const id = useId();
  const style = { "--fx-speed-fill": String(trackFill(props.speed)) } as CSSProperties;
  return (
    <div className="settings-row settings-row--slider">
      <div className="settings-control settings-control--slider">
        <label className="settings-label" htmlFor={`${id}-range`}>
          {t("Effects speed")}
        </label>
        <output className="settings-slider-value" htmlFor={`${id}-range`} data-testid="setting-fxSpeed-value" aria-live="off">
          {speedLabel(props.speed)}
        </output>
      </div>
      <input
        id={`${id}-range`}
        type="range"
        className="settings-slider"
        data-testid="setting-fxSpeed"
        min={FX_SPEED_MIN}
        max={FX_SPEED_MAX}
        step={FX_SPEED_STEP}
        value={props.speed}
        aria-valuetext={speedLabel(props.speed)}
        aria-describedby={`${id}-hint`}
        style={style}
        list={`${id}-ticks`}
        onChange={(event) => {
          props.onChange(Number(event.currentTarget.value));
        }}
      />
      <datalist id={`${id}-ticks`}>
        <option value={FX_SPEED_MIN} label={speedLabel(FX_SPEED_MIN)} />
        <option value={FX_SPEED_DEFAULT} label={speedLabel(FX_SPEED_DEFAULT)} />
        <option value={FX_SPEED_MAX} label={speedLabel(FX_SPEED_MAX)} />
      </datalist>
      <div className="settings-slider-scale" aria-hidden="true">
        <span>{speedLabel(FX_SPEED_MIN)}</span>
        <span>{speedLabel(FX_SPEED_MAX)}</span>
      </div>
      <p className="settings-hint" id={`${id}-hint`}>
        {t("How fast cards move, hit and die. Faster also shortens the pauses between them.")}
      </p>
    </div>
  );
}

/** A labeled native select: the platform's own picker on a phone, a 44 px row everywhere. */
export function SelectRow(props: {
  label: string;
  hint: string;
  testId: string;
  value: string;
  options: readonly { value: string; label: string }[];
  onChange: (value: string) => void;
  /** R5128000: shown but held, as Low graphics holds the effects' intensity and Big moments. */
  disabled?: boolean;
}): ReactElement {
  const id = useId();
  return (
    <div className="settings-row">
      <label className="settings-control" htmlFor={`${id}-select`}>
        <span className="settings-label">{props.label}</span>
        <select
          id={`${id}-select`}
          className="settings-select"
          data-testid={props.testId}
          value={props.value}
          disabled={props.disabled}
          aria-describedby={`${id}-hint`}
          onChange={(event) => {
            props.onChange(event.currentTarget.value);
          }}
        >
          {props.options.map((option) => (
            <option key={option.value} value={option.value}>
              {t(option.label)}
            </option>
          ))}
        </select>
      </label>
      <p className="settings-hint" id={`${id}-hint`}>
        {props.hint}
      </p>
    </div>
  );
}

export function FxControls(): ReactElement {
  // R5128000: the player's own choices; Low graphics holds intensity and Big moments off without writing over them.
  const settings = useChosenFxSettings();
  const held = useSetting("lowGraphics");
  const heldHint = t("Off while Low graphics is on.");
  return (
    <>
      <SpeedSlider
        speed={settings.speed}
        onChange={(speed) => {
          setFxSettings({ speed });
        }}
      />
      <SelectRow
        label={t("Effects intensity")}
        hint={held ? heldHint : t("Fire, sparks, light rays and the board shake. Off keeps the card motion only.")}
        testId="setting-fxIntensity"
        value={settings.intensity}
        options={INTENSITIES}
        disabled={held}
        onChange={(value) => {
          const next = INTENSITIES.find((option) => option.value === value);
          if (next !== undefined) setFxSettings({ intensity: next.value });
        }}
      />
      <SelectRow
        label={t("Big moments")}
        hint={held ? heldHint : t("The biggest moments hold the board for a beat; a tap, a click or Space skips one. Short holds them briefly, Off not at all.")}
        testId="setting-fxBigMoments"
        value={settings.bigMoments}
        options={BIG_MOMENTS}
        disabled={held}
        onChange={(value) => {
          const next = BIG_MOMENTS.find((option) => option.value === value);
          if (next !== undefined) setFxSettings({ bigMoments: next.value });
        }}
      />
    </>
  );
}

/** iOS Safari's ask for the device's orientation, which only a tap may call; null where the platform asks nothing. */
function deviceOrientationPermission(): (() => Promise<string>) | null {
  if (typeof DeviceOrientationEvent === "undefined") return null;
  const ask = (DeviceOrientationEvent as unknown as { requestPermission?: unknown }).requestPermission;
  return typeof ask === "function" ? (ask as () => Promise<string>).bind(DeviceOrientationEvent) : null;
}

/** A card presentation switch in Task 6's words (cards/settings.ts), so the panel and the module agree. */
function CardSettingSwitch({ setting }: { setting: "animatedFoil" | "fullArt" | "opponentCosmetics" | "setWatermarks" | "rarityFoil" }): ReactElement {
  const settings = useCardSettings();
  const hintId = useId();
  const field = CARD_SETTINGS_FIELDS.find((entry) => entry.key === setting);
  // R6984000: the notice when the device refused to keep this switch's flip, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeCardSettings,
    isUnsaved: isCardSettingsUnsaved,
    retryPersist: () => {
      retryCardSettingsPersist();
    },
    testId: `storage-notice-${setting}`,
    retryTestId: `storage-retry-${setting}`,
  });
  return (
    <div className="settings-row">
      <label className="settings-control">
        <span className="settings-label">{t(field?.label ?? setting)}</span>
        <input
          type="checkbox"
          role="switch"
          className="settings-switch"
          data-testid={`setting-${setting}`}
          checked={settings[setting]}
          aria-describedby={hintId}
          onChange={(event) => {
            const patch: Partial<CardSettings> = {};
            patch[setting] = event.currentTarget.checked;
            writeCardSettings(patch);
            kept.afterWrite();
          }}
        />
      </label>
      <p className="settings-hint" id={hintId}>
        {field === undefined ? null : t(field.description)}
      </p>
      {kept.notice}
    </div>
  );
}

/** R2721000: the Mythic's rarity foil, off by default. */
export function RarityFoilSwitch(): ReactElement {
  return <CardSettingSwitch setting="rarityFoil" />;
}

/** Task 6's animated foil on Mythic and Radiant faces. */
export function AnimatedFoilSwitch(): ReactElement {
  return <CardSettingSwitch setting="animatedFoil" />;
}

/** R1017001: the hero portraits' cards drawn as full art, or with their text like any card. */
export function FullArtSwitch(): ReactElement {
  return <CardSettingSwitch setting="fullArt" />;
}

/** R2718000: each set's watermark behind a card's rules text, or the plain box. */
export function SetWatermarksSwitch(): ReactElement {
  return <CardSettingSwitch setting="setWatermarks" />;
}

/** R1834004: the other seats' cards and side wearing what they equipped, or drawn plain. */
export function OpponentCosmeticsSwitch(): ReactElement {
  return <CardSettingSwitch setting="opponentCosmetics" />;
}

/**
 * R3344001: the card views tilting with the phone's orientation. Where the platform asks leave for it (iOS Safari's
 * `DeviceOrientationEvent.requestPermission`, which only a tap may call) the switch asks inside its tap and holds on only
 * if the player grants it; elsewhere it turns on at once. Turning it off asks nothing.
 */
export function DeviceTiltSwitch(): ReactElement {
  const settings = useCardSettings();
  const hintId = useId();
  const field = CARD_SETTINGS_FIELDS.find((entry) => entry.key === "deviceTilt");
  // R6984000: the notice when the device refused to keep this switch's flip, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeCardSettings,
    isUnsaved: isCardSettingsUnsaved,
    retryPersist: () => {
      retryCardSettingsPersist();
    },
    testId: "storage-notice-deviceTilt",
    retryTestId: "storage-retry-deviceTilt",
  });
  const turn = (on: boolean): void => {
    writeCardSettings({ deviceTilt: on });
    kept.afterWrite();
  };
  return (
    <div className="settings-row">
      <label className="settings-control">
        <span className="settings-label">{t(field?.label ?? "deviceTilt")}</span>
        <input
          type="checkbox"
          role="switch"
          className="settings-switch"
          data-testid="setting-deviceTilt"
          checked={settings.deviceTilt}
          aria-describedby={hintId}
          onChange={(event) => {
            if (!event.currentTarget.checked) {
              turn(false);
              return;
            }
            const ask = deviceOrientationPermission();
            if (ask === null) {
              turn(true);
              return;
            }
            void ask().then(
              (answer) => {
                turn(answer === "granted");
              },
              () => {
                turn(false);
              },
            );
          }}
        />
      </label>
      <p className="settings-hint" id={hintId}>
        {field === undefined ? null : t(field.description)}
      </p>
      {kept.notice}
    </div>
  );
}

export const BOARD_NAMES_OPTIONS = [
  { value: "artFirst", label: "Art first" },
  { value: "always", label: "Always" },
  { value: "never", label: "Never" },
] as const;

/** R3339000: whether cards in play drop their name band to prioritize art, always show names, or never. */
export function BoardNamesSelect(): ReactElement {
  const settings = useCardSettings();
  const field = CARD_SETTINGS_FIELDS.find((entry) => entry.key === "boardNames");
  // R6984000: the notice when the device refused to keep this row's pick, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeCardSettings,
    isUnsaved: isCardSettingsUnsaved,
    retryPersist: () => {
      retryCardSettingsPersist();
    },
    testId: "storage-notice-boardNames",
    retryTestId: "storage-retry-boardNames",
  });
  return (
    <>
      <SelectRow
        label={t(field?.label ?? "Names on the board")}
        hint={t(field?.description ?? "Full-art and Legendary/Mythic cards hide their name and words in play; hover or press to read. Always shows every name; Never hides all names.")}
        testId="setting-boardNames"
        value={settings.boardNames}
        options={BOARD_NAMES_OPTIONS}
        onChange={(value) => {
          if (isBoardNamesOption(value)) {
            writeCardSettings({ boardNames: value });
            kept.afterWrite();
          }
        }}
      />
      {kept.notice}
    </>
  );
}

/** R669: the vibration on a drop, a hit and the viewer's turn start, on a phone that has one. */
export function VibrationSwitch(): ReactElement {
  const settings = useHapticsSettings();
  const hintId = useId();
  const supported = vibrationSupported();
  // R6984000: the notice when the device refused to keep this switch's flip, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeHapticsSettings,
    isUnsaved: isHapticsSettingsUnsaved,
    retryPersist: () => {
      retryHapticsSettingsPersist();
    },
    testId: "storage-notice-vibration",
    retryTestId: "storage-retry-vibration",
  });
  return (
    <div className="settings-row">
      <label className="settings-control">
        <span className="settings-label">{t("Vibration")}</span>
        <input
          type="checkbox"
          role="switch"
          className="settings-switch"
          data-testid="setting-vibration"
          checked={settings.vibration}
          aria-describedby={hintId}
          disabled={!supported}
          onChange={(event) => {
            if (!supported) return;
            writeHapticsSettings({ vibration: event.currentTarget.checked });
            kept.afterWrite();
          }}
        />
      </label>
      <p className="settings-hint" id={hintId}>
        {supported
          ? t("A short buzz when your card lands, a hit lands and your turn starts, on a phone that can. Off under Reduce motion.")
          : t("This device cannot vibrate, so nothing buzzes here. Your choice is kept and applies on a phone that can.")}
      </p>
      {kept.notice}
    </div>
  );
}

/** R711000: each language named in its own words. */
const LANGUAGE_OPTIONS = Object.entries(LOCALES).map(([value, spec]) => ({ value, label: spec.name }));

/** R711000: the language every screen and card reads in, on this device; the one control left once the device has settled (R1916000). */
export function LanguageSelect(): ReactElement {
  const locale = useLocale();
  const settled = useLocaleSettled();
  // R6984000: the notice when the device refused to keep this row's pick, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeLocale,
    isUnsaved: isLocaleUnsaved,
    retryPersist: retryLocalePersist,
    testId: "storage-notice-language",
    retryTestId: "storage-retry-language",
  });
  return (
    <>
      <SelectRow
        label={t("Language")}
        hint={t(
          settled
            ? "The screens and the cards read in this language."
            : "The screens and the cards read in this language. The button at the top of every screen switches it too.",
        )}
        testId="setting-language"
        value={locale}
        options={LANGUAGE_OPTIONS}
        onChange={(value) => {
          const next = parseLocale(value);
          // The write lands after the dictionary loads; the flag read then is that write's.
          if (next !== null) void setLocale(next).then(() => kept.afterWrite());
        }}
      />
      {kept.notice}
    </>
  );
}
