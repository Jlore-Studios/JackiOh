// The keyword treatments on a board minion (R438; the map and its caps are keywordVisuals.ts, the
// look and the loops keywords.css). MinionFace mounts this right after the portrait.
// Each part is an aria-hidden SVG with no <text> or <title> (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md B12). A looping
// part carries `kw-anim`, run only while `data-kw-motion="on"` and never under reduced motion. The
// numbers a treatment prints come from its `data-n` through CSS, so the unit's text content stays
// what it was: the chips still name every keyword.

import type { ReactElement, ReactNode } from "react";

import { keywordFxAttributes, type KeywordFxPlan } from "./keywordVisuals.ts";
import type { KeywordKind } from "@jackioh/shared";

/** The treatments MinionFace draws with elements it already has. */
export const DRAWN_BY_MINION: readonly KeywordKind[] = ["Divine Shield", "Armor"];

type PartProps = { className: string; anim?: boolean; fit?: "fill" | "contain"; children: ReactNode };

/** One layer of a treatment: a span sized by keywords.css with its SVG drawn in a 100x100 box. */
function Part({ className, anim = false, fit = "fill", children }: PartProps): ReactElement {
  return (
    <span className={anim ? `kw-part kw-anim ${className}` : `kw-part ${className}`}>
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio={fit === "fill" ? "none" : "xMidYMid meet"}
        aria-hidden="true"
        focusable="false"
      >
        {children}
      </svg>
    </span>
  );
}

/** A dark underlay stroke and a light stroke over it, so a line reads on any art. */
function Inked({ d, ink, width, className }: { d: string; ink: string; width: number; className?: string }): ReactElement {
  return (
    <g className={className}>
      <path d={d} fill="none" stroke="#0b0d12" strokeWidth={width + 2.2} strokeLinecap="round" strokeLinejoin="round" />
      <path d={d} fill="none" stroke={ink} strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />
    </g>
  );
}

/** A four-pointed sparkle centered on (x, y). */
function sparkle(x: number, y: number, r: number): string {
  const w = r * 0.28;
  return `M${x} ${y - r} L${x + w} ${y - w} L${x + r} ${y} L${x + w} ${y + w} L${x} ${y + r} L${x - w} ${y + w} L${x - r} ${y} L${x - w} ${y - w} Z`;
}

/** Chain links along the x axis at y = 50, alternating flat and edge-on; rotated into place by the caller. */
function chainLinks(): string {
  const links: string[] = [];
  for (let i = 0; i < 9; i += 1) {
    const x = -8 + i * 15;
    links.push(
      i % 2 === 0
        ? `M${x} 45 H${x + 12} A5 5 0 0 1 ${x + 12} 55 H${x} A5 5 0 0 1 ${x} 45 Z`
        : `M${x - 1} 49 H${x + 13} A1 1 0 0 1 ${x + 13} 51 H${x - 1} A1 1 0 0 1 ${x - 1} 49 Z`,
    );
  }
  return links.join(" ");
}

/** A cog of `teeth` teeth round (50, 50), outer radius 46. */
function cog(teeth: number): string {
  const points: string[] = [];
  const outer = 46;
  const inner = 36;
  for (let i = 0; i < teeth * 4; i += 1) {
    const angle = (i / (teeth * 4)) * Math.PI * 2;
    const r = i % 4 === 1 || i % 4 === 2 ? outer : inner;
    points.push(`${(50 + r * Math.cos(angle)).toFixed(2)} ${(50 + r * Math.sin(angle)).toFixed(2)}`);
  }
  return `M${points.join(" L")} Z`;
}

const CHAINS = chainLinks();
const COG_8 = cog(8);
const COG_6 = cog(6);

/** The drawing of every treatment this component owns, by kind. */
const DRAW: Readonly<Record<Exclude<KeywordKind, "Divine Shield" | "Armor">, () => ReactNode>> = {
  // Frame: the steel shield, a ring over the art's edge (R5358000); CSS draws it.
  Taunt: () => <span className="kw-part kw-taunt-shield" />,

  "Immune to Spells": () => (
    <>
      <Part className="kw-ward">
        <polygon points="50,2 97,26 97,74 50,98 3,74 3,26" fill="none" stroke="#0b0d12" strokeWidth="6" />
        <polygon points="50,2 97,26 97,74 50,98 3,74 3,26" fill="none" stroke="#c9a6ff" strokeWidth="3" />
        <polygon points="50,9 90,30 90,70 50,91 10,70 10,30" fill="none" stroke="#c9a6ff" strokeWidth="1.2" strokeOpacity="0.7" />
      </Part>
      <Part className="kw-ward-sparks" anim>
        {[
          [50, 2],
          [97, 26],
          [97, 74],
          [50, 98],
          [3, 74],
          [3, 26],
        ].map(([x = 0, y = 0]) => (
          <path key={`${x}-${y}`} d={sparkle(x, y, 7)} fill="#f3e9ff" stroke="#3b1f6e" strokeWidth="1" />
        ))}
      </Part>
    </>
  ),

  Reborn: () => (
    <>
      <Part className="kw-echo" anim>
        <ellipse cx="50" cy="50" rx="46" ry="46" fill="none" stroke="#0b0d12" strokeWidth="5" strokeOpacity="0.5" />
        <ellipse cx="50" cy="50" rx="46" ry="46" fill="none" stroke="#b6f4ff" strokeWidth="3" strokeDasharray="10 6" />
      </Part>
      <Part className="kw-halo">
        <ellipse cx="50" cy="50" rx="44" ry="26" fill="none" stroke="#0b0d12" strokeWidth="14" strokeOpacity="0.45" />
        <ellipse cx="50" cy="50" rx="44" ry="26" fill="none" stroke="#dffaff" strokeWidth="9" />
      </Part>
    </>
  ),

  Indestructible: () => (
    <>
      <Part className="kw-plating">
        <ellipse cx="50" cy="50" rx="46" ry="46" fill="none" stroke="#0b0d12" strokeWidth="11" pathLength="100" strokeDasharray="10 2.5" />
        <ellipse cx="50" cy="50" rx="46" ry="46" fill="none" stroke="#8c94a3" strokeWidth="7.5" pathLength="100" strokeDasharray="10 2.5" />
        <ellipse cx="50" cy="50" rx="46" ry="46" fill="none" stroke="#c8ced9" strokeWidth="1.6" pathLength="100" strokeDasharray="1.2 11.3" strokeDashoffset="-4.4" />
      </Part>
      <Part className="kw-runes" anim>
        <ellipse cx="50" cy="50" rx="46" ry="46" fill="none" stroke="#ffb347" strokeWidth="6" pathLength="100" strokeDasharray="1.2 11.3" strokeDashoffset="1.2" />
      </Part>
    </>
  ),

  // R5391000: the two edges are drawn inside one animated wrapper, so they shift as one layer.
  Stack: () => (
    <span className="kw-part kw-anim kw-edges">
      <span className="kw-part kw-edge kw-edge--far" />
      <span className="kw-part kw-edge kw-edge--near" />
    </span>
  ),

  // Veil: over the art, clipped to its box.
  "Can't attack": () => (
    <Part className="kw-chains" anim>
      <g transform="rotate(38 50 50)">
        <path d={CHAINS} fill="none" stroke="#0b0d12" strokeWidth="5" />
        <path d={CHAINS} fill="none" stroke="#d5d9e2" strokeWidth="2.6" />
      </g>
      <g transform="rotate(-38 50 50)">
        <path d={CHAINS} fill="none" stroke="#0b0d12" strokeWidth="5" />
        <path d={CHAINS} fill="none" stroke="#d5d9e2" strokeWidth="2.6" />
      </g>
      <circle cx="50" cy="50" r="7" fill="#3a3f4b" stroke="#0b0d12" strokeWidth="2" />
      <circle cx="50" cy="50" r="7" fill="none" stroke="#d5d9e2" strokeWidth="2" />
    </Part>
  ),

  Poisonous: () => (
    <>
      <Part className="kw-venom">
        <path
          d="M0 0 H100 V9 C94 14 90 8 84 12 C79 16 75 11 70 13 C64 16 60 10 54 13 C48 17 44 10 38 13 C32 16 28 11 22 14 C16 17 12 10 6 13 C3 15 1 12 0 11 Z"
          fill="#48d85a"
          stroke="#0e4a16"
          strokeWidth="2"
        />
      </Part>
      <Part className="kw-venom-drops" anim>
        <path d="M32 11 C35 18 39 23 39 28 A7 7 0 0 1 25 28 C25 23 29 18 32 11 Z" fill="#62ef72" stroke="#0e4a16" strokeWidth="2" />
        <path d="M68 12 C70 17 73 20 73 24 A5 5 0 0 1 63 24 C63 20 66 17 68 12 Z" fill="#62ef72" stroke="#0e4a16" strokeWidth="2" />
      </Part>
    </>
  ),

  Charge: () => (
    <>
      <Part className="kw-streaks" anim>
        <Inked d="M18 30 H74 M8 44 H62 M24 58 H80 M12 72 H58" ink="#ff7a45" width={3.4} />
      </Part>
      <Part className="kw-chevrons">
        <Inked d="M70 38 L82 50 L70 62 M82 38 L94 50 L82 62" ink="#ffd1b8" width={4.2} />
      </Part>
    </>
  ),

  Rush: () => (
    <Part className="kw-dashes" anim>
      <Inked d="M74 38 H94 M78 50 H98 M74 62 H94" ink="#ffbe55" width={4} />
    </Part>
  ),

  Brittle: () => (
    <Part className="kw-cracks" anim>
      <Inked className="kw-crack kw-crack-1" d="M74 14 L64 28 L68 36 L58 50 L62 58 L52 74" ink="#eaf5ff" width={1.3} />
      <Inked className="kw-crack kw-crack-2" d="M64 28 L50 32 L42 44 L28 46 M58 50 L44 58" ink="#eaf5ff" width={1.6} />
      <Inked className="kw-crack kw-crack-3" d="M62 58 L74 64 L78 78 L90 82 M42 44 L36 30 L20 26 M52 74 L40 86" ink="#eaf5ff" width={1.9} />
    </Part>
  ),

  Lifesteal: () => (
    <Part className="kw-veins" anim>
      <Inked
        d="M2 46 C14 44 18 52 28 50 C34 49 36 44 42 46 M28 50 C30 58 26 64 30 70 M98 42 C86 44 82 36 72 40 C66 42 64 48 58 46 M72 40 C70 32 74 26 70 20 M22 90 C28 80 36 82 40 74 M80 90 C74 82 66 84 62 76"
        ink="#ff2f52"
        width={2.2}
      />
    </Part>
  ),

  "Spell Damage": () => (
    <Part className="kw-rune-ring" anim fit="contain">
      <circle cx="50" cy="50" r="44" fill="none" stroke="#0b0d12" strokeWidth="6" />
      <circle cx="50" cy="50" r="44" fill="none" stroke="#9cc2ff" strokeWidth="3" />
      <circle cx="50" cy="50" r="33" fill="none" stroke="#9cc2ff" strokeWidth="1.4" strokeOpacity="0.8" />
      {[0, 60, 120, 180, 240, 300].map((angle) => (
        <path
          key={angle}
          d="M50 7 L54 13 L50 19 L46 13 Z"
          transform={`rotate(${angle} 50 50)`}
          fill="#dbe8ff"
          stroke="#0b0d12"
          strokeWidth="1.2"
        />
      ))}
    </Part>
  ),

  "Animated on your turn": () => (
    <>
      <Part className="kw-dial" fit="contain">
        <circle cx="50" cy="50" r="42" fill="rgb(44 30 8 / 0.55)" stroke="#0b0d12" strokeWidth="7" />
        <circle cx="50" cy="50" r="42" fill="none" stroke="#e2b04a" strokeWidth="4" />
        {Array.from({ length: 12 }, (_, i) => (
          <path key={i} d="M50 13 V21" transform={`rotate(${i * 30} 50 50)`} stroke="#f7dc98" strokeWidth={i % 3 === 0 ? 4 : 2} />
        ))}
      </Part>
      <Part className="kw-hand" anim fit="contain">
        <path d="M50 50 V20" stroke="#0b0d12" strokeWidth="7" strokeLinecap="round" />
        <path d="M50 50 V20" stroke="#fff3cf" strokeWidth="3.5" strokeLinecap="round" />
        <circle cx="50" cy="50" r="5" fill="#e2b04a" stroke="#0b0d12" strokeWidth="1.5" />
      </Part>
    </>
  ),

  // R5391000: its two cogs turn at two rates, in opposite ways, so no one animation can drive both:
  // this treatment keeps its two (KEYWORD_COGS_ANIMATIONS_MAX).
  Animated: () => (
    <>
      <Part className="kw-cog kw-cog--big" anim fit="contain">
        <path d={COG_8} fill="#d6a13f" stroke="#3d2805" strokeWidth="3" strokeLinejoin="round" />
        <circle cx="50" cy="50" r="15" fill="#3d2805" />
        <circle cx="50" cy="50" r="24" fill="none" stroke="#f6d38a" strokeWidth="2" />
      </Part>
      <Part className="kw-cog kw-cog--small" anim fit="contain">
        <path d={COG_6} fill="#c28b2c" stroke="#3d2805" strokeWidth="3.5" strokeLinejoin="round" />
        <circle cx="50" cy="50" r="13" fill="#3d2805" />
      </Part>
    </>
  ),

  // Glyphs: a shaped emblem on a dark disc.
  "First Strike": () => (
    <>
      <Part className="kw-glyph-art" fit="contain">
        <path d="M50 3 L65 22 L65 60 L35 60 L35 22 Z" fill="#f1f5fb" stroke="#0b0d12" strokeWidth="4" strokeLinejoin="round" />
        <path d="M50 12 V56" stroke="#8d99af" strokeWidth="4" />
        <path d="M20 60 H80 V72 H20 Z" fill="#f0bd4f" stroke="#0b0d12" strokeWidth="4" strokeLinejoin="round" />
        <path d="M43 72 H57 V96 H43 Z" fill="#8a5220" stroke="#0b0d12" strokeWidth="4" />
      </Part>
      <Part className="kw-glint" anim fit="contain">
        <path d={sparkle(62, 16, 13)} fill="#ffffff" stroke="#0b0d12" strokeWidth="1.5" />
      </Part>
    </>
  ),

  Trample: () => (
    <>
      <Part className="kw-shock" anim fit="contain">
        <circle cx="50" cy="50" r="44" fill="none" stroke="#ffd08a" strokeWidth="5" />
      </Part>
      <Part className="kw-glyph-art" fit="contain">
        <path
          d="M30 34 C30 16 70 16 70 34 L70 62 C70 71 61 73 57 66 L55 46 C55 39 45 39 45 46 L43 66 C39 73 30 71 30 62 Z"
          fill="#c98a45"
          stroke="#0b0d12"
          strokeWidth="3.5"
          strokeLinejoin="round"
        />
        <path d="M36 30 C40 24 60 24 64 30" fill="none" stroke="#f3c690" strokeWidth="2.5" strokeLinecap="round" />
      </Part>
    </>
  ),

  Cleave: () => (
    <Part className="kw-glyph-art kw-crescent" anim fit="contain">
      <path d="M10 82 A48 48 0 0 1 90 18 A62 62 0 0 0 10 82 Z" fill="#dccfff" stroke="#0b0d12" strokeWidth="4" strokeLinejoin="round" />
      <path d="M22 66 A40 40 0 0 1 72 22" fill="none" stroke="#ffffff" strokeWidth="3" strokeLinecap="round" />
    </Part>
  ),

  Pierce: () => (
    <Part className="kw-glyph-art kw-spear" anim fit="contain">
      <path d="M50 4 L64 34 L50 46 L36 34 Z" fill="#9fe9ee" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M50 10 V40" stroke="#e6fdff" strokeWidth="2.5" />
      <path d="M43 46 H57 V52 H43 Z" fill="#e2b04a" stroke="#0b0d12" strokeWidth="2.5" />
      <path d="M46 52 H54 V96 H46 Z" fill="#8a5a2b" stroke="#0b0d12" strokeWidth="2.5" />
    </Part>
  ),

  Windfury: () => (
    <Part className="kw-glyph-art kw-gust" anim fit="contain">
      <path d="M8 36 H62 C84 36 84 12 66 14" fill="none" stroke="#0b0d12" strokeWidth="9" strokeLinecap="round" />
      <path d="M8 36 H62 C84 36 84 12 66 14" fill="none" stroke="#bfe8ff" strokeWidth="4.5" strokeLinecap="round" />
      <path d="M8 66 H70 C94 66 94 90 74 88" fill="none" stroke="#0b0d12" strokeWidth="9" strokeLinecap="round" />
      <path d="M8 66 H70 C94 66 94 90 74 88" fill="none" stroke="#bfe8ff" strokeWidth="4.5" strokeLinecap="round" />
    </Part>
  ),

  Temporary: () => (
    <>
      <Part className="kw-glyph-art" fit="contain">
        <path d="M24 8 H76 L76 20 L56 50 L76 80 L76 92 H24 L24 80 L44 50 L24 20 Z" fill="#f3e3b4" stroke="#0b0d12" strokeWidth="4" strokeLinejoin="round" />
        <path d="M34 20 H66 L50 44 Z" fill="#d9a441" />
      </Part>
      <Part className="kw-sand" anim fit="contain">
        <path d="M50 56 V84" stroke="#d9a441" strokeWidth="4" strokeLinecap="round" />
        <path d="M34 84 H66 L50 66 Z" fill="#d9a441" />
      </Part>
    </>
  ),

  Deft: () => (
    <Part className="kw-glyph-art kw-dart" anim fit="contain">
      <path d="M22 74 L66 22 L78 22 L78 34 L34 78 Z" fill="#e8b4e0" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M30 62 L58 34" stroke="#fdf3fb" strokeWidth="3" strokeLinecap="round" />
    </Part>
  ),

  Untributable: () => (
    <Part className="kw-glyph-art kw-anchor" anim fit="contain">
      <path d="M50 14 L50 78 M28 34 L72 34" stroke="#0b0d12" strokeWidth="8" strokeLinecap="round" />
      <path d="M50 14 L50 78 M28 34 L72 34" stroke="#c9b88a" strokeWidth="4" strokeLinecap="round" />
      <path d="M26 56 C26 76 38 86 50 86 C62 86 74 76 74 56" fill="none" stroke="#c9b88a" strokeWidth="4" strokeLinecap="round" />
    </Part>
  ),

  Equip: () => (
    <Part className="kw-glyph-art kw-magnet" anim fit="contain">
      <path d="M28 24 V56 A22 22 0 0 0 72 56 V24 H58 V54 A8 8 0 0 1 42 54 V24 Z" fill="#e0574f" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M28 24 H42 V38 H28 Z M58 24 H72 V38 H58 Z" fill="#f3e3b4" />
    </Part>
  ),

  // #783's keywords (R783000, R783002, R783004, R783010, R783012).
  Ranged: () => (
    <Part className="kw-glyph-art kw-bow" anim fit="contain">
      <path d="M30 10 C66 26 66 74 30 90" fill="none" stroke="#0b0d12" strokeWidth="9" strokeLinecap="round" />
      <path d="M30 10 C66 26 66 74 30 90" fill="none" stroke="#c98a45" strokeWidth="4.5" strokeLinecap="round" />
      <path d="M30 10 V90" stroke="#f1f5fb" strokeWidth="2" />
      <Inked d="M14 50 H84 M74 42 L86 50 L74 58" ink="#e6fdff" width={3.4} />
    </Part>
  ),

  Flying: () => (
    <Part className="kw-glyph-art kw-wings" anim fit="contain">
      <path d="M50 58 C38 36 20 28 4 30 C14 40 18 52 30 58 C22 60 16 66 12 72 C28 72 42 68 50 58 Z" fill="#e6f0ff" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M50 58 C62 36 80 28 96 30 C86 40 82 52 70 58 C78 60 84 66 88 72 C72 72 58 68 50 58 Z" fill="#e6f0ff" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
    </Part>
  ),

  Cloaked: () => (
    <Part className="kw-glyph-art kw-cloak" anim fit="contain">
      <path d="M50 6 C26 6 16 30 16 52 C16 72 12 84 8 94 H92 C88 84 84 72 84 52 C84 30 74 6 50 6 Z" fill="#5b4a7a" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M50 26 C36 26 30 40 30 54 C30 64 40 72 50 72 C60 72 70 64 70 54 C70 40 64 26 50 26 Z" fill="#14101f" />
      <path d="M40 52 H46 M54 52 H60" stroke="#c9b8f0" strokeWidth="3" strokeLinecap="round" />
    </Part>
  ),

  Crater: () => (
    <Part className="kw-glyph-art kw-crater" anim fit="contain">
      <path d="M6 62 C18 50 30 56 34 48 L66 48 C70 56 82 50 94 62 C82 88 18 88 6 62 Z" fill="#8a6a4a" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M28 62 C36 74 64 74 72 62 C62 56 38 56 28 62 Z" fill="#3a2a1a" />
      <path d="M22 36 L30 28 L34 38 Z M46 24 L54 14 L58 26 Z M70 34 L78 26 L80 38 Z" fill="#c9a27a" stroke="#0b0d12" strokeWidth="2" strokeLinejoin="round" />
    </Part>
  ),

  Flashback: () => (
    <Part className="kw-glyph-art kw-rewind" anim fit="contain">
      <path d="M76 30 A32 32 0 1 0 82 56" fill="none" stroke="#0b0d12" strokeWidth="10" strokeLinecap="round" />
      <path d="M76 30 A32 32 0 1 0 82 56" fill="none" stroke="#ffb35c" strokeWidth="5" strokeLinecap="round" />
      <path d="M64 12 L82 28 L60 36 Z" fill="#ffb35c" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
    </Part>
  ),

  Tradable: () => (
    <Part className="kw-glyph-art kw-trade" anim fit="contain">
      <path d="M14 34 H74" stroke="#0b0d12" strokeWidth="10" strokeLinecap="round" />
      <path d="M14 34 H74" stroke="#9fe0a8" strokeWidth="5" strokeLinecap="round" />
      <path d="M66 18 L88 34 L66 50 Z" fill="#9fe0a8" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
      <path d="M86 66 H26" stroke="#0b0d12" strokeWidth="10" strokeLinecap="round" />
      <path d="M86 66 H26" stroke="#9fe0a8" strokeWidth="5" strokeLinecap="round" />
      <path d="M34 50 L12 66 L34 82 Z" fill="#9fe0a8" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
    </Part>
  ),

  // R1852000: a hull plate with its rivets, a part waiting to be built into a ship.
  "Starship Piece": () => (
    <Part className="kw-glyph-art kw-starship-piece" anim fit="contain">
      <path d="M18 24 H70 L84 38 V78 H18 Z" fill="#7d8ea8" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M18 50 H84" stroke="#0b0d12" strokeWidth="3" />
      {[
        [28, 34],
        [60, 34],
        [28, 66],
        [72, 66],
      ].map(([x = 0, y = 0]) => (
        <circle key={`${x}-${y}`} cx={x} cy={y} r="4" fill="#d9e2f0" stroke="#0b0d12" strokeWidth="2" />
      ))}
    </Part>
  ),

  // R1852003: a launched ship, nose up, its flame below.
  Starship: () => (
    <Part className="kw-glyph-art kw-starship" anim fit="contain">
      <path d="M50 6 C66 20 70 40 66 70 H34 C30 40 34 20 50 6 Z" fill="#e6ecf7" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <circle cx="50" cy="36" r="8" fill="#5b8cff" stroke="#0b0d12" strokeWidth="3" />
      <path d="M34 56 L20 74 L34 70 Z M66 56 L80 74 L66 70 Z" fill="#c23b3b" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
      <path d="M40 72 C42 84 46 90 50 96 C54 90 58 84 60 72 Z" fill="#ffb35c" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
    </Part>
  ),

  // R2657000: Can't Defend, a shield split down the middle, the two halves apart.
  "Can't Defend": () => (
    <Part className="kw-glyph-art kw-split-shield" anim fit="contain">
      <path d="M46 8 L14 18 V46 C14 68 28 84 46 92 L40 64 L48 46 L40 30 Z" fill="#9aa3b5" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M54 8 L86 18 V46 C86 68 72 84 54 92 L60 64 L52 46 L60 30 Z" fill="#9aa3b5" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M24 26 L36 22 M64 22 L76 26" stroke="#e6ecf7" strokeWidth="3" strokeLinecap="round" />
    </Part>
  ),

  // R3572000, R5357000: the Stinkyscape+ kinds. Frenzy and Evasive draw on the field; GIGA and the others are drawn
  // only so the map stays total (their `onField` is false, so no board minion mounts them).
  GIGA: () => (
    <Part className="kw-glyph-art kw-giga" anim fit="contain">
      <rect x="8" y="8" width="84" height="84" rx="6" fill="none" stroke="#0b0d12" strokeWidth="8" />
      <rect x="8" y="8" width="84" height="84" rx="6" fill="none" stroke="#f0b24a" strokeWidth="4" />
      {[
        [14, 14],
        [52, 14],
        [14, 52],
        [52, 52],
      ].map(([x = 0, y = 0]) => (
        <rect key={`${x}-${y}`} x={x} y={y} width="34" height="34" rx="3" fill="#ffd98a" stroke="#0b0d12" strokeWidth="3" />
      ))}
    </Part>
  ),

  // R10308000: Wide, a block pulled out sideways by an arrow at each end.
  Wide: () => (
    <Part className="kw-glyph-art kw-stretch" anim fit="contain">
      <rect x="30" y="30" width="40" height="40" rx="5" fill="#ffd98a" stroke="#0b0d12" strokeWidth="3.5" />
      <Inked d="M28 50 H6 M18 36 L5 50 L18 64 M72 50 H94 M82 36 L95 50 L82 64" ink="#f0b24a" width={5} />
    </Part>
  ),

  // R10343020: Two-Man, two cards in one zone, the one in front (left or right of it) drawn whole.
  "Two-Man-L": () => (
    <Part className="kw-glyph-art kw-duo" anim fit="contain">
      <rect x="46" y="20" width="36" height="52" rx="4" fill="#8f7bd8" stroke="#0b0d12" strokeWidth="3" />
      <rect x="18" y="28" width="36" height="52" rx="4" fill="#ffd98a" stroke="#0b0d12" strokeWidth="3" />
    </Part>
  ),
  "Two-Man-R": () => (
    <Part className="kw-glyph-art kw-duo" anim fit="contain">
      <rect x="46" y="20" width="36" height="52" rx="4" fill="#ffd98a" stroke="#0b0d12" strokeWidth="3" />
      <rect x="18" y="28" width="36" height="52" rx="4" fill="#8f7bd8" stroke="#0b0d12" strokeWidth="3" />
    </Part>
  ),

  Flexible: () => (
    <Part className="kw-glyph-art kw-flexible" anim fit="contain">
      <path d="M12 26 H88 M12 74 H88" stroke="#0b0d12" strokeWidth="9" strokeLinecap="round" />
      <path d="M12 26 H88 M12 74 H88" stroke="#a9c4e8" strokeWidth="4" strokeLinecap="round" />
      <path d="M50 34 V66 M38 54 L50 68 L62 54 M38 46 L50 32 L62 46" fill="none" stroke="#0b0d12" strokeWidth="9" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M50 34 V66 M38 54 L50 68 L62 54 M38 46 L50 32 L62 46" fill="none" stroke="#e6fdff" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" />
    </Part>
  ),

  Frenzy: () => (
    <Part className="kw-glyph-art kw-claws" anim fit="contain">
      <Inked d="M22 10 L46 90 M44 10 L68 90 M66 10 L90 90" ink="#ff6a5c" width={6} />
    </Part>
  ),

  Evasive: () => (
    <Part className="kw-glyph-art kw-slip" anim fit="contain">
      <circle cx="40" cy="50" r="28" fill="none" stroke="#0b0d12" strokeWidth="9" />
      <circle cx="40" cy="50" r="28" fill="none" stroke="#9fb4d0" strokeWidth="4" strokeDasharray="6 5" />
      <Inked d="M8 78 C34 90 62 78 68 54 C72 38 80 30 92 30 M82 20 L94 30 L82 42" ink="#e6fdff" width={4} />
    </Part>
  ),

  Woozy: () => (
    <Part className="kw-glyph-art kw-stein" anim fit="contain">
      <path d="M62 34 H78 C90 34 90 70 74 70 H62" fill="none" stroke="#0b0d12" strokeWidth="9" strokeLinecap="round" />
      <path d="M62 34 H78 C90 34 90 70 74 70 H62" fill="none" stroke="#d9dde6" strokeWidth="4" strokeLinecap="round" />
      <path d="M18 30 H64 V86 H18 Z" fill="#e8a93a" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M14 30 C14 14 28 12 34 20 C40 10 54 12 56 22 C66 18 70 30 66 32 H14 Z" fill="#fff6dc" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
      <path d="M30 44 V76 M44 44 V76" stroke="#fbd98c" strokeWidth="3" strokeLinecap="round" />
    </Part>
  ),

  Evolve: () => (
    <Part className="kw-glyph-art kw-helix" anim fit="contain">
      <Inked d="M30 8 C30 34 70 34 70 50 C70 66 30 66 30 92" ink="#7fe0a0" width={5} />
      <Inked d="M70 8 C70 34 30 34 30 50 C30 66 70 66 70 92" ink="#b6f4ff" width={5} />
      <path d="M36 21 H64 M32 50 H68 M36 79 H64" stroke="#f1f5fb" strokeWidth="3" strokeLinecap="round" />
    </Part>
  ),

  Burn: () => (
    <Part className="kw-glyph-art kw-flame" anim fit="contain">
      <path d="M50 4 C58 24 82 36 82 62 A32 32 0 0 1 18 62 C18 44 30 36 34 22 C40 30 44 34 46 40 C50 30 50 18 50 4 Z" fill="#ff7a2e" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M50 44 C56 56 66 62 66 72 A16 16 0 0 1 34 72 C34 62 46 58 50 44 Z" fill="#ffd45a" />
    </Part>
  ),

  Toxic: () => (
    <Part className="kw-glyph-art kw-drip" anim fit="contain">
      <path d="M50 6 C60 30 78 46 78 64 A28 28 0 0 1 22 64 C22 46 40 30 50 6 Z" fill="#7bd93f" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M36 62 C36 70 42 76 50 76" fill="none" stroke="#e8ffd0" strokeWidth="3.5" strokeLinecap="round" />
      <path d="M50 88 C54 92 54 96 50 98 C46 96 46 92 50 88 Z" fill="#7bd93f" stroke="#0b0d12" strokeWidth="2" strokeLinejoin="round" />
    </Part>
  ),

  Lucky: () => (
    <>
      <Part className="kw-glyph-art" fit="contain">
        <path d="M50 58 C52 72 58 82 70 90" fill="none" stroke="#0b0d12" strokeWidth="7" strokeLinecap="round" />
        <path d="M50 58 C52 72 58 82 70 90" fill="none" stroke="#2f9e55" strokeWidth="3.5" strokeLinecap="round" />
        {[
          [36, 34],
          [64, 34],
          [36, 60],
          [64, 60],
        ].map(([x = 0, y = 0]) => (
          <circle key={`${x}-${y}`} cx={x} cy={y} r="15" fill="#48d17a" stroke="#0b0d12" strokeWidth="3" />
        ))}
        <circle cx="50" cy="47" r="5" fill="#2f9e55" />
      </Part>
      <Part className="kw-sparkle" anim fit="contain">
        <path d={sparkle(84, 14, 12)} fill="#fffbd0" stroke="#0b0d12" strokeWidth="1.5" />
      </Part>
    </>
  ),

  Immutable: () => (
    <>
      <Part className="kw-glyph-art" fit="contain">
        <path d="M34 48 V34 A16 16 0 0 1 66 34 V48" fill="none" stroke="#0b0d12" strokeWidth="12" />
        <path d="M34 48 V34 A16 16 0 0 1 66 34 V48" fill="none" stroke="#c9d3e6" strokeWidth="6" />
        <rect x="24" y="46" width="52" height="44" rx="7" fill="#aeb9cf" stroke="#0b0d12" strokeWidth="3.5" />
        <path d="M50 60 A5 5 0 0 1 53 69 L55 80 H45 L47 69 A5 5 0 0 1 50 60 Z" fill="#20252f" />
      </Part>
      <Part className="kw-seal" anim fit="contain">
        <path d="M30 86 L44 50 L52 50 L38 86 Z" fill="#ffffff" />
      </Part>
    </>
  ),

  // R5264500: the Felinors vs Humans kinds. Durability's crossed tools wear as its uses run out, its count on the
  // disc's corner as Lucky's is; Fragile crazes the portrait like a pane of glass, its glint crossing the cracks;
  // Unlucky is Lucky's clover gone wrong, three leaves wilting under a dark cloud, its count on the corner.
  Durability: () => (
    <Part className="kw-glyph-art kw-tools" anim fit="contain">
      <path d="M20 84 L60 44" stroke="#0b0d12" strokeWidth="13" strokeLinecap="round" />
      <path d="M20 84 L60 44" stroke="#b07a46" strokeWidth="8" strokeLinecap="round" />
      <path d="M48 20 L80 52 L70 62 L38 30 Z" fill="#aeb9cf" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      <path d="M80 84 L46 50" stroke="#0b0d12" strokeWidth="11" strokeLinecap="round" />
      <path d="M80 84 L46 50" stroke="#d8dfeb" strokeWidth="6" strokeLinecap="round" />
      <path d="M38 22 A14 14 0 1 0 22 38 L30 36 L36 30 Z" fill="#d8dfeb" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
    </Part>
  ),

  Fragile: () => (
    <>
      <Part className="kw-pane">
        <rect x="0" y="0" width="100" height="100" fill="#dff4ff" fillOpacity="0.14" />
        <Inked d="M50 46 L48 4 M50 46 L90 26 M50 46 L84 80 M50 46 L42 96 M50 46 L8 70 M50 46 L14 18" ink="#f2fbff" width={1.4} />
        <Inked d="M34 32 L46 22 L62 28 L68 44 L60 60 L44 64 L32 54 Z" ink="#f2fbff" width={1.1} />
      </Part>
      <Part className="kw-pane-glint" anim>
        <path d="M14 96 L46 4 L56 4 L24 96 Z" fill="#ffffff" fillOpacity="0.32" />
      </Part>
    </>
  ),

  Unlucky: () => (
    <>
      <Part className="kw-glyph-art" fit="contain">
        <path d="M50 54 C50 70 44 82 30 90" fill="none" stroke="#0b0d12" strokeWidth="7" strokeLinecap="round" />
        <path d="M50 54 C50 70 44 82 30 90" fill="none" stroke="#5b5a3a" strokeWidth="3.5" strokeLinecap="round" />
        {[
          [50, 42],
          [34, 58],
          [66, 58],
        ].map(([x = 0, y = 0]) => (
          <circle key={`${x}-${y}`} cx={x} cy={y} r="14" fill="#6f7a4a" stroke="#0b0d12" strokeWidth="3" />
        ))}
        <circle cx="50" cy="54" r="5" fill="#3f4630" />
      </Part>
      <Part className="kw-cloud" anim fit="contain">
        <path d="M22 26 A12 12 0 0 1 40 14 A14 14 0 0 1 66 16 A11 11 0 0 1 80 30 H22 Z" fill="#3a3550" stroke="#0b0d12" strokeWidth="2.5" strokeLinejoin="round" />
      </Part>
    </>
  ),
  // R5865000: the Vainglorious set's Crit, a crosshair on a gold burst that flashes as a crit would land, its
  // chance on the corner as Lucky's count is.
  Crit: () => (
    <>
      <Part className="kw-burst" anim fit="contain">
        <path d={sparkle(50, 50, 44)} fill="#ffcf4a" stroke="#0b0d12" strokeWidth="3" strokeLinejoin="round" />
      </Part>
      <Part className="kw-glyph-art" fit="contain">
        <circle cx="50" cy="50" r="24" fill="none" stroke="#0b0d12" strokeWidth="9" />
        <circle cx="50" cy="50" r="24" fill="none" stroke="#e5483d" strokeWidth="4.5" />
        <path d="M50 14 V34 M50 66 V86 M14 50 H34 M66 50 H86" stroke="#0b0d12" strokeWidth="8" strokeLinecap="round" />
        <path d="M50 14 V34 M50 66 V86 M14 50 H34 M66 50 H86" stroke="#e5483d" strokeWidth="3.5" strokeLinecap="round" />
        <circle cx="50" cy="50" r="5" fill="#e5483d" stroke="#0b0d12" strokeWidth="2" />
      </Part>
    </>
  ),
  // R7760020: a card broken in two over a spark, its halves drifting apart as it is Disenchanted. A hand keyword,
  // drawn only so the map stays total (its `onField` is false, as Tradable's is).
  Disenchant: () => (
    <>
      <Part className="kw-glyph-art" fit="contain">
        <path d={sparkle(50, 56, 20)} fill="#c9a0ff" stroke="#0b0d12" strokeWidth="2.5" strokeLinejoin="round" />
      </Part>
      <Part className="kw-glyph-art kw-disenchant" anim fit="contain">
        <path d="M22 12 H52 L44 40 L54 58 L46 88 H22 Z" fill="#e9dcff" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
        <path d="M60 12 H78 V88 H54 L62 58 L52 40 Z" fill="#e9dcff" stroke="#0b0d12" strokeWidth="3.5" strokeLinejoin="round" />
      </Part>
    </>
  ),
};

function isDrawnHere(kind: KeywordKind): kind is Exclude<KeywordKind, "Divine Shield" | "Armor"> {
  return !DRAWN_BY_MINION.includes(kind);
}

function Treatment({ entry }: { entry: KeywordFxPlan }): ReactElement | null {
  const kind = entry.kind;
  if (!isDrawnHere(kind)) return null;
  return (
    <span className="kw-fx" {...keywordFxAttributes(entry)}>
      {DRAW[kind]()}
    </span>
  );
}

/**
 * The frame, veil and glyph treatments of one unit, in priority order: frames and veils as the
 * portrait's neighbours, glyphs in their row. `plan` is `keywordFxPlan(unit)`.
 */
export function KeywordFx({ plan }: { plan: readonly KeywordFxPlan[] }): ReactElement | null {
  const drawn = plan.filter((entry) => isDrawnHere(entry.kind));
  if (drawn.length === 0) return null;
  const glyphs = drawn.filter((entry) => entry.visual.layer === "glyph");
  return (
    <>
      {drawn
        .filter((entry) => entry.visual.layer !== "glyph")
        .map((entry) => (
          <Treatment key={entry.kind} entry={entry} />
        ))}
      {glyphs.length > 0 && (
        <span className="kw-glyphs">
          {glyphs.map((entry) => (
            <Treatment key={entry.kind} entry={entry} />
          ))}
        </span>
      )}
    </>
  );
}
