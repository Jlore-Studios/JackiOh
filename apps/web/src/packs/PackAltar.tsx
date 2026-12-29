// R10189000: the room a pack is opened in: its altar, whose socket is the shape of a pack, and the tray of held packs
// beside it. PRESENTATION ONLY (rule 7): `PackScene` says when the socket is lit and what the tray counts, and every
// count is the server's. The sealed pack itself is the scene's one button, laid over the tray's spot or the socket by
// `altar.css`, so it is never remounted between the two. Drawn in SVG from the palette, with no image file.

import { useId, type ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import type { PacksResponse } from "../net/api.ts";
import PackObject from "./PackObject.tsx";
import { packName, packTestid } from "./packs.ts";
import "./altar.css";

/** The channels cut from the slab's corners to the socket's, each ending in a gem. */
const CHANNELS = "M28 62L51 74M62 18L72 31M148 18L138 31M182 62L159 74M182 148L159 136M148 192L138 179M62 192L72 179M28 148L51 136";
const GEMS: readonly (readonly [number, number])[] = [
  [28, 62],
  [62, 18],
  [148, 18],
  [182, 62],
  [182, 148],
  [148, 192],
  [62, 192],
  [28, 148],
];

/** The room's back wall and floor. */
export function PackRoomWall(): ReactElement {
  const bricks = useId();
  return (
    <svg className="pack-room__wall" viewBox="0 0 1600 900" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
      <defs>
        <pattern id={bricks} width="160" height="90" patternUnits="userSpaceOnUse">
          <path d="M0 0H160M0 45H160M40 0V45M120 45V90" className="pack-room__joint" />
        </pattern>
      </defs>
      <rect width="1600" height="900" className="pack-room__stone" />
      <rect width="1600" height="700" fill={`url(#${bricks})`} />
      <path d="M0 700H1600V900H0Z" className="pack-room__floor" />
      <path d="M0 700H1600M0 770H1600M500 700L380 900M800 700V900M1100 700L1220 900" className="pack-room__joint" />
    </svg>
  );
}

/** The slab and its socket. `lit`: a pack is in hand (or the keyboard is on it), so the channels glow. */
export function PackAltar({ lit, empty }: { lit: boolean; empty: boolean }): ReactElement {
  const glow = useId();
  return (
    <div className="pack-altar" data-testid={packTestid.altar} data-lit={lit ? "true" : "false"}>
      <svg className="pack-altar__slab" viewBox="0 0 210 210" aria-hidden="true">
        <defs>
          <radialGradient id={glow}>
            <stop offset="35%" className="pack-altar__glow-in" />
            <stop offset="100%" className="pack-altar__glow-out" />
          </radialGradient>
        </defs>
        <path d="M58 6H152L204 58V160L152 208H58L6 160V58Z" className="pack-altar__foot" />
        <path d="M58 2H152L204 54V150L152 202H58L6 150V54Z" className="pack-altar__edge" />
        <path d="M62 10H148L196 58V148L148 196H62L14 148V58Z" className="pack-altar__top" />
        <path d={CHANNELS} className="pack-altar__channel" />
        <rect x="49" y="29" width="112" height="152" rx="6" className="pack-altar__rim" />
        <rect x="53" y="33" width="104" height="144" rx="4" className="pack-altar__socket" />
        <path d="M53 48H157M53 162H157" className="pack-altar__crimp" />
        <g className="pack-altar__light">
          <circle cx="105" cy="105" r="104" fill={`url(#${glow})`} />
          <path d={CHANNELS} className="pack-altar__flow" />
          <rect x="51" y="31" width="108" height="148" rx="5" className="pack-altar__flow" />
          {GEMS.map(([cx, cy]) => (
            <circle key={`${String(cx)}-${String(cy)}`} cx={cx} cy={cy} r="4.5" className="pack-altar__gem" />
          ))}
        </g>
      </svg>
      {empty ? (
        <p className="pack-altar__empty" role="status" data-testid={packTestid.altarEmpty}>
          {t("No unopened packs.")}
        </p>
      ) : null}
    </div>
  );
}

/**
 * The room's tray: where the forward pack waits, the ones of its kind still under it, the other held kinds, and the way
 * to the Shop once nothing is held. `waiting`: the packs of the forward kind in the tray, the forward one included
 * while it is there (`away` false).
 */
export function PackRoomTray({
  pack,
  waiting,
  away,
  others,
  locked,
  onPick,
  onShop,
}: {
  pack: string | null;
  waiting: number;
  away: boolean;
  others: PacksResponse["unopened"];
  /** A pack is being opened: the other kinds wait until it is finished. */
  locked: boolean;
  onPick: (pack: string) => void;
  onShop: () => void;
}): ReactElement {
  const under = away ? waiting : waiting - 1;
  return (
    <>
      <span className="pack-room__shelf" aria-hidden="true" />
      <span className="pack-room__spot" data-testid={packTestid.roomSpot} aria-hidden="true">
        {pack !== null && under > 0 ? <PackObject pack={pack} size="scene" /> : null}
      </span>
      {pack === null ? (
        <button type="button" className="pack-room__shop" data-testid={packTestid.roomShop} onClick={onShop}>
          {t("Get packs in the Shop")}
        </button>
      ) : null}
      {pack !== null && waiting > 0 ? (
        <p className="pack-room__count" data-testid={packTestid.roomCount}>
          {t("{pack}: {count} unopened", { pack: packName(pack), count: formatNumber(waiting) })}
        </p>
      ) : null}
      {others.length === 0 ? null : (
        <ul className="pack-room__others" aria-label={t("Unopened packs")}>
          {others.map((entry) => (
            <li key={entry.pack}>
              <button
                type="button"
                className="pack-room__stack"
                data-testid={packTestid.roomStack(entry.pack)}
                disabled={locked}
                onClick={() => {
                  onPick(entry.pack);
                }}
              >
                <span aria-hidden="true">
                  <PackObject pack={entry.pack} size="shelf" />
                </span>
                <span className="pack-room__label">
                  {t("{pack}: {count} unopened", { pack: packName(entry.pack), count: formatNumber(entry.count) })}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
