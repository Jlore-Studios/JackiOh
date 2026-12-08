// The ai family's card intros (R1352, R5827000, R5828000).
// ../README.md says who owns this file.
//
// A machine's stinger, not a fanfare (R5828000): a boot chime for the opening, a step-sequenced body
// in one of three sub-styles the card's tags pick (a friendly assistant, a rogue machine, an
// overclocked one), and a glitch cut for the ending. No timpani, cymbal riser, brass, choir or
// orchestra hit anywhere, and the motif is never played: each lead figure repeats a note or leaps an
// octave inside every run of six, so it steps out none of INTRO_CONTOURS.

import { DR, DRUMS, GM, KIT, bass, bend, arp, chord, chordAt, chordPitches, createSong, drums, instrument, melodic, note, pulse, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf, voicing } from "../../theory.mjs";

/** R5828000: the opening this family declares, a boot chime after a burst of handshake blips. */
export const AI_OPENING = "boot-chime";
/** R5828000: the ending this family declares, the lead stuttering its last note and bending down into silence. */
export const AI_ENDING = "glitch-cut";
/** R5828000: the accompaniment this family declares, a sequencer's steps (an arpeggiator, a pulse bass, a drum grid). */
export const AI_ACCOMPANIMENT = "step-sequencer";

/** R5828000: the boot's length in beats (the opening, before the body). */
export const AI_BOOT_BEATS = 1;
/** R5828000: the glitch cut's length in beats, struck on the ending's downbeat (the rest of the ending is silence). */
export const AI_CUT_BEATS = 1;
/** R5828000: at most this many AI intros may state the motif (the family quotes it hardly at all). */
export const AI_MOTIF_QUOTE_MAX = 2;
/** R5828000: the meter every AI intro plays in (the figures are written in four). */
export const AI_BEATS_PER_BAR = 4;
/**
 * R5828000, R631: the ending's length in beats, what the boot leaves of the bar, so the music hands off on a bar
 * line: the glitch cut on its downbeat, then silence to the bar line (three beats in four).
 */
export const aiEndBeats = (bpb) => bpb - (AI_BOOT_BEATS % bpb) || bpb;

/** R5828000: the channels, past the drums. */
export const AI_CH = { lead: 0, arp: 1, bass: 2, color: 3, glint: 6 };

/** R5828000: the boot's handshake blips, the beats between them, and how far the lead's bend sweeps up. */
const AI_BLIP_STEP = 0.125;
const AI_BLIP_COUNT = 4;
const AI_BLIP_BEND = 4096;
/** The boot chime's two notes: when each strikes (beats) and how long it rings. */
const AI_CHIME_AT = [0.5, 0.75];
const AI_CHIME_BEATS = 0.5;
/** The stutter's step (a thirty-second) and the notes of the glitch cut's. */
const AI_STUTTER_STEP = 0.125;
const AI_CUT_NOTES = 8;
/** The glitch cut's lead bend (a semitone down, in the bend's units) and its notes' length. */
const AI_CUT_BEND = -4096;
const AI_CUT_NOTE_BEATS = 0.09;
/** How far above the tonic the lead's figures sit on average, in semitones, to center them. */
const AI_LEAD_SPREAD = 6;
/** The set's glint into the cadence: its notes, their step and where its sweep starts, in beats before the last bar's middle. */
const AI_GLINT_NOTES = 5;
const AI_GLINT_STEP = 0.125;
const AI_GLINT_LEAD_BEATS = 0.625;
const AI_GLINT_CENTER = 76;
/** A Mythic's dial-up burst before its glitch cut: its pitches alternate every thirty-second. */
const AI_BURST_NOTES = 8;

/** The sub-styles, by the tags that pick them, in the order checked (R5828000). */
export const AI_OVERCLOCK_TAGS = ["Overclock", "Singularity"];
export const AI_ROGUE_TAGS = ["Jailbreak", "Hallucination", "Recursion"];

/**
 * The sub-styles: the lead's and the arpeggiator's instruments and levels, the drum kit, and the song's reverb. The
 * rogue machine is saw and breakbeat on a TR-808, the overclocked one a distorted lead over thirty-second runs.
 */
const AI_STYLES = {
  assistant: { lead: GM.square, arp: GM.polysynth, kit: KIT.electronic, arpVel: 46, step: 0.25, reverb: { room: 0.35, damp: 0.5, width: 0.8, level: 0.32 } },
  rogue: { lead: GM.saw, arp: GM.polysynth, kit: KIT.tr808, arpVel: 42, step: 0.25, reverb: { room: 0.3, damp: 0.6, width: 0.6, level: 0.28 } },
  overclock: { lead: GM.charang, arp: GM.polysynth, kit: KIT.electronic, arpVel: 38, step: 0.125, reverb: { room: 0.4, damp: 0.45, width: 0.9, level: 0.36 } },
};

/** The assistant's lead: pairs of eighth-note bars (degrees above the chord's root), each bar's second ending on the tonic. */
const ASSISTANT_FIGURES = [
  [[0, 0, 4, 4, 2, 2, 4, 4], [7, 7, 4, 4, 2, 2, 0, 0]],
  [[0, 2, 2, 4, 4, 7, 7, 4], [4, 4, 2, 2, 4, 4, 0, 0]],
  [[4, 4, 0, 0, 2, 2, 4, 4], [2, 2, 4, 4, 7, 7, 0, 0]],
];
/** The assistant's arpeggio: an up-and-down run over the chord's extended tones, one step per sixteenth. */
const ASSISTANT_ARPS = [[0, 1, 2, 3, 4, 3, 2, 1], [0, 2, 1, 3, 2, 4, 3, 5], [0, 1, 2, 1, 3, 2, 4, 2]];
/** The assistant's drums: four on the floor, a hat on every off-beat and a clap on two and four; the fill is a snare run. */
const ASSISTANT_DRUMS = [
  [[0, DR.kick, 100], [1, DR.kick, 92], [2, DR.kick, 98], [3, DR.kick, 92], [0.5, DR.hat, 50], [1.5, DR.hat, 50], [2.5, DR.hat, 50], [3.5, DR.hat, 50], [1, DR.clap, 84], [3, DR.clap, 84]],
  [[0, DR.kick, 100], [1, DR.kick, 92], [2, DR.kick, 98], [3, DR.kick, 92], [0.25, DR.hat, 40], [0.5, DR.hat, 56], [0.75, DR.hat, 40], [1.5, DR.hat, 56], [2.5, DR.hat, 56], [3.5, DR.hat, 56], [1, DR.clap, 84], [3, DR.clap, 84]],
];
const ASSISTANT_FILL = [[0, DR.kick, 100], [1, DR.clap, 84], [2, DR.kick, 98], [3, DR.snare, 70], [3.25, DR.snare, 76], [3.5, DR.snare, 84], [3.75, DR.snare, 92]];

/** The rogue's lead: [beat, degrees above the chord's root, beats] in a bar, a stutter in the first bar's last beat. */
const ROGUE_FIGURES = [
  { a: [[0, 0, 0.5], [0.75, 4, 0.25], [1.5, 2, 0.5], [2.25, 4, 0.25]], stutter: [3, 2, 6], b: [[0, 4, 0.5], [0.75, 2, 0.25], [1.5, 4, 0.5], [2.5, 2, 0.25], [3.5, 0, 0.5]] },
  { a: [[0, 2, 0.25], [0.5, 0, 0.5], [1.25, 4, 0.25], [2, 7, 0.5]], stutter: [2.75, 4, 6], b: [[0, 7, 0.5], [0.75, 4, 0.25], [1.5, 2, 0.5], [2.25, 2, 0.25], [3.5, 0, 0.5]] },
  { a: [[0, 4, 0.5], [0.5, 4, 0.25], [1.25, 0, 0.5], [2.5, 2, 0.25]], stutter: [3, 0, 4], b: [[0, 2, 0.25], [0.5, 2, 0.5], [1.5, 4, 0.5], [2.5, 0, 0.25], [3.5, 0, 0.5]] },
];
/** The rogue's arpeggio: seven steps against the bar's sixteen (a polymeter), so its figure slips against the drums. */
const ROGUE_ARPS = [[0, 2, 4, 1, 3, 5, 2], [0, 3, 1, 4, 2, 5, 3], [0, 2, 1, 3, 2, 4, 1]];
/** The rogue's drums: a broken beat, the kick off the grid, ghost snares, eighth hats. */
const ROGUE_DRUMS = [
  [[0, DR.kick, 104], [2.5, DR.kick, 96], [1, DR.snare, 96], [3, DR.snare, 96], [3.75, DR.snare, 44], [0, DR.hat, 56], [0.5, DR.hat, 44], [1, DR.hat, 56], [1.5, DR.hat, 44], [2, DR.hat, 56], [2.5, DR.hat, 44], [3, DR.hat, 56], [3.5, DR.hat, 44]],
  [[0, DR.kick, 104], [1.75, DR.kick, 90], [2.5, DR.kick, 96], [1, DR.snare, 96], [3, DR.snare, 96], [2.25, DR.snare, 40], [0.5, DR.hat, 50], [1.5, DR.hat, 50], [2, DR.hat, 50], [3.5, DR.hat, 50], [3.75, DR.hat, 36]],
];
const ROGUE_FILL = [[0, DR.kick, 104], [1, DR.snare, 96], [2.5, DR.kick, 96], [3, DR.snare, 90], [3.25, DR.snare, 70], [3.5, DR.snare, 84], [3.625, DR.snare, 60], [3.75, DR.snare, 96]];
/** The rogue's bass: a syncopated root and fifth. */
const ROGUE_BASS = [[0, "R", 0.5, 1], [0.75, "R", 0.25, 0.8], [1.5, "5", 0.5, 0.9], [2.5, "R", 0.5, 1]];

/** The overclock's lead: a figure of four quarter-beat notes for a half bar, repeated an octave up for the other half. */
const OVERCLOCK_FIGURES = [
  [[0, 2, 4, 7], [4, 2, 0, 0]],
  [[0, 4, 2, 7], [7, 4, 2, 0]],
  [[2, 4, 7, 4], [4, 2, 4, 0]],
];
/** The overclock's arpeggio: a run up through the chord and back, one step per thirty-second. */
const OVERCLOCK_ARPS = [[0, 1, 2, 3, 4, 5, 4, 3], [0, 2, 4, 1, 3, 5, 2, 4], [0, 1, 2, 3, 5, 4, 3, 2]];

/** R5828000: the sub-style a card takes, by its tags (Overclock and Singularity, then Jailbreak, Hallucination and Recursion, else the assistant). */
export function aiSubStyle(card) {
  if (card.tags.some((tag) => AI_OVERCLOCK_TAGS.includes(tag))) return "overclock";
  if (card.tags.some((tag) => AI_ROGUE_TAGS.includes(tag))) return "rogue";
  return "assistant";
}

/** A section of `beats` beats on one chord, appended to the intro the way `section` appends bars. */
function pickup(song, beats, token) {
  const part = song.parts.intro;
  const sec = { song, part, start: part.beats, bars: 1, beats, spans: [{ chord: chord(token), t: 0, beats, bar: 0 }], k: song.key, rng: song.rng };
  part.beats += beats;
  return sec;
}

/** The octave that puts a figure of the key's degrees around `center`. */
const leadOctave = (k, center) => Math.round((center - AI_LEAD_SPREAD - k.tonic) / 12);

/** One of a bar's notes: degrees above the chord's root at `t`, in `octave`. */
function leadNote(sec, ch, t, dur, offset, octave, vel) {
  const degree = chordAt(sec, t).root + offset;
  const midi = melodic(sec, degree, t, octave);
  note(sec, ch, t, dur, midi, vel);
  return midi;
}

/** The opening: a burst of square-wave handshake blips with the lead bending up, then a two-note boot chime. */
function aiBoot(song, s) {
  const sec = pickup(song, AI_BOOT_BEATS, "V");
  const octave = leadOctave(sec.k, s.palette.center);
  const tones = [0, 4, 2, 7];
  for (let i = 0; i < AI_BLIP_COUNT; i += 1) {
    const t = i * AI_BLIP_STEP;
    note(sec, AI_CH.lead, t, AI_BLIP_STEP * 0.8, melodic(sec, chordAt(sec, t).root + tones[i % tones.length], t, octave), 70 + i * 6, { exact: true });
    bend(sec, AI_CH.lead, t, (AI_BLIP_BEND * i) / AI_BLIP_COUNT);
  }
  bend(sec, AI_CH.lead, AI_CHIME_AT[0], 0);
  AI_CHIME_AT.forEach((t, i) => note(sec, AI_CH.color, t, AI_CHIME_BEATS, pitch(sec.k, 7 * i, 1), 72, { exact: true }));
}

/** The set's glint, swept up the chord the cadence leaves, five notes of `s.glint`. */
function aiGlint(sec, s, last) {
  const at = last + sec.song.beatsPerBar / 2 - AI_GLINT_LEAD_BEATS;
  const voiced = voicing(chordPitches(sec.k, chordAt(sec, at)), AI_GLINT_CENTER);
  const ext = [...voiced, ...voiced.map((n) => n + 12)];
  for (let i = 0; i < AI_GLINT_NOTES; i += 1) note(sec, AI_CH.glint, at + i * AI_GLINT_STEP, AI_GLINT_STEP * 3, ext[i], 44 + i * 4);
}

/** The assistant: a clockwork square lead in eighths, a sixteenth arpeggio, a pulse bass, four on the floor. */
function assistantBody(sec, s, r, style) {
  const octave = leadOctave(sec.k, s.palette.center);
  const [first, second] = r.pick(ASSISTANT_FIGURES);
  let tonic = 0;
  [first, second].forEach((figure, bar) => {
    figure.forEach((offset, i) => {
      tonic = leadNote(sec, AI_CH.lead, bar * sec.song.beatsPerBar + i * 0.5, 0.4, offset, octave, i % 2 === 0 ? 92 : 80);
    });
    note(sec, AI_CH.color, bar * sec.song.beatsPerBar, 0.9, pitch(sec.k, chordAt(sec, bar * sec.song.beatsPerBar).root, 1), 52);
  });
  arp(sec, { ch: AI_CH.arp, step: style.step, pattern: r.pick(ASSISTANT_ARPS), center: 64, vel: style.arpVel, accent: [1, 0.7, 0.85, 0.7], gate: 0.7 });
  pulse(sec, { ch: AI_CH.bass, step: 0.5, octave: -1, vel: 80, accent: [1, 0.75], gate: 0.6 });
  drums(sec, { pattern: r.pick(ASSISTANT_DRUMS), fill: ASSISTANT_FILL, skip: () => false });
  return tonic;
}

/** The rogue: a saw lead of off-grid hits and a thirty-second stutter, a seven-step arpeggio, a broken beat. */
function rogueBody(sec, s, r, style) {
  const octave = leadOctave(sec.k, s.palette.center);
  const figure = r.pick(ROGUE_FIGURES);
  const bpb = sec.song.beatsPerBar;
  let tonic = 0;
  for (const [t, offset, beats] of figure.a) leadNote(sec, AI_CH.lead, t, beats * 0.8, offset, octave, 94);
  const [at, offset, count] = figure.stutter;
  for (let i = 0; i < count; i += 1) leadNote(sec, AI_CH.lead, at + i * AI_STUTTER_STEP, AI_STUTTER_STEP * 0.7, offset, octave, 92 - i * 8);
  for (const [t, off, beats] of figure.b) tonic = leadNote(sec, AI_CH.lead, bpb + t, beats * 0.8, off, octave, 94);
  arp(sec, { ch: AI_CH.arp, step: style.step, pattern: r.pick(ROGUE_ARPS), center: 62, vel: style.arpVel, accent: [1, 0.6, 0.8], gate: 0.6 });
  bass(sec, { ch: AI_CH.bass, pattern: ROGUE_BASS, vel: 84, octave: -2 });
  drums(sec, { pattern: r.pick(ROGUE_DRUMS), fill: ROGUE_FILL });
  return tonic;
}

/** The overclock: thirty-second arpeggio runs, a lead figure that repeats an octave up, a kick on every half beat. */
function overclockBody(sec, s, r, style) {
  const octave = leadOctave(sec.k, s.palette.center);
  const [up, down] = r.pick(OVERCLOCK_FIGURES);
  const bpb = sec.song.beatsPerBar;
  let tonic = 0;
  for (let bar = 0; bar < sec.bars; bar += 1) {
    const figure = bar === 0 ? up : down;
    // The repeat: the first bar says its figure again an octave up, the last bar resolves it where it stands.
    const again = bar === 0 ? octave + 1 : octave;
    figure.forEach((offset, i) => leadNote(sec, AI_CH.lead, bar * bpb + i * 0.5, 0.4, offset, octave, 94));
    figure.forEach((offset, i) => {
      tonic = leadNote(sec, AI_CH.lead, bar * bpb + bpb / 2 + i * 0.5, 0.4, offset, again, 90);
    });
  }
  arp(sec, { ch: AI_CH.arp, step: style.step, pattern: r.pick(OVERCLOCK_ARPS), center: 66, vel: style.arpVel, accent: [1, 0.6, 0.75, 0.6], gate: 0.6 });
  pulse(sec, { ch: AI_CH.bass, step: 0.25, octave: -1, vel: 76, accent: [1, 0.7, 0.8, 0.7], gate: 0.5 });
  const kicks = Array.from({ length: bpb * 2 }, (_, i) => [i * 0.5, DR.kick, i % 2 === 0 ? 100 : 82]);
  const pattern = [...kicks, [1, DR.snare, 94], [3, DR.snare, 94], [0.75, DR.hat, 50], [1.75, DR.hat, 50], [2.75, DR.hat, 50], [3.75, DR.hat, 50]];
  drums(sec, { pattern });
  return tonic;
}

const AI_BODIES = { assistant: assistantBody, rogue: rogueBody, overclock: overclockBody };

/** How many bars hold a Mythic's file to the limits' Mythic minimum at least: one or more (never imports the index). */
function overclockBars(s) {
  const fixed = AI_BOOT_BEATS + s.bars * s.bpb + aiEndBeats(s.bpb);
  let n = 1;
  while (((fixed + n * s.bpb) * 60) / s.bpm + s.limits.tailS < s.limits.mythicMinS - 1e-9) n += 1;
  return n;
}

/**
 * A Mythic's growth: it overclocks. Bars on a climbing chord, the arpeggio at thirty-seconds, the lead an octave up,
 * the kick on every beat and a snare build that doubles its speed each bar, ending on a dial-up burst. Bigger by speed and density.
 */
function aiOverclock(song, s, style, bars) {
  const climb = ["I", "II", "III", "IV"];
  const sec = section(song, "intro", bars, Array.from({ length: bars }, (_, bar) => climb[bar % climb.length]));
  const bpb = s.bpb;
  const octave = leadOctave(sec.k, s.palette.center) + 1;
  for (let bar = 0; bar < bars; bar += 1) {
    const ramp = 74 + (28 * bar) / Math.max(1, bars - 1);
    [0, 0, 4, 4, 7, 7, 4, 7].forEach((offset, i) => leadNote(sec, AI_CH.lead, bar * bpb + i * 0.5, 0.4, offset, octave, ramp));
    const step = bar < bars - 1 ? 0.25 : 0.125;
    for (let t = 0; t < bpb - 1e-9; t += step) note(sec, DRUMS, bar * bpb + t, 0.1, DR.snare, 54 + ramp * 0.4 * (t / bpb));
    for (let b = 0; b < bpb; b += 1) note(sec, DRUMS, bar * bpb + b, 0.1, DR.kick, ramp + 6);
  }
  arp(sec, { ch: AI_CH.arp, step: 0.125, pattern: [0, 2, 4, 5, 3, 5, 7, 8], center: 68, vel: style.arpVel + 10, accent: [1, 0.6, 0.8, 0.6], gate: 0.6 });
  pulse(sec, { ch: AI_CH.bass, step: 0.25, octave: -1, vel: 82, accent: [1, 0.7], gate: 0.5 });
  // The dial-up burst: two pitches alternating every thirty-second through the climb's last beat.
  const burst = (bars - 1) * bpb + bpb - AI_BURST_NOTES * AI_STUTTER_STEP;
  for (let i = 0; i < AI_BURST_NOTES; i += 1) {
    note(sec, AI_CH.color, burst + i * AI_STUTTER_STEP, AI_STUTTER_STEP * 0.8, pitch(sec.k, i % 2 === 0 ? 7 : 11, 1), 70, { exact: true });
  }
}

/**
 * The ending: on its downbeat the lead stutters its last note in thirty-seconds, bends down a semitone and stops
 * dead; the dead air after the cut holds the ending to the next bar line (R631).
 */
function aiGlitchCut(song, s, last) {
  const sec = pickup(song, aiEndBeats(s.bpb), "I");
  for (let i = 0; i < AI_CUT_NOTES; i += 1) {
    const t = i * (AI_CUT_BEATS / AI_CUT_NOTES);
    note(sec, AI_CH.lead, t, AI_CUT_NOTE_BEATS, last, 96 - i * 9, { exact: true });
    bend(sec, AI_CH.lead, t, (AI_CUT_BEND * i) / AI_CUT_NOTES);
  }
  bend(sec, AI_CH.lead, AI_CUT_BEATS, 0);
  note(sec, DRUMS, 0, 0.1, DR.kick, 100, { exact: true });
  note(sec, AI_CH.bass, 0, 0.25, pitch(sec.k, 0, -2), 84, { exact: true });
}

/** An AI intro: the boot chime, the step-sequenced body in its sub-style, a Mythic's overclock, the glitch cut (R5828000). */
export function aiBuild(s) {
  const sub = aiSubStyle(s.card);
  const style = AI_STYLES[sub];
  if (s.bpb !== AI_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the ai family plays in ${AI_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = s.mythic ? { ...style.reverb, level: style.reverb.level + 0.1 } : style.reverb;
  instrument(song, AI_CH.lead, style.lead, { volume: 96, pan: 62, reverb: 30 });
  instrument(song, AI_CH.arp, style.arp, { volume: 76, pan: 44, reverb: 35 });
  instrument(song, AI_CH.bass, s.palette.bass, { volume: 90, pan: 64, reverb: 15 });
  instrument(song, AI_CH.color, s.palette.color, { volume: 72, pan: 84, reverb: 55 });
  instrument(song, AI_CH.glint, s.glint, { volume: 62, pan: 30, reverb: 60 });
  instrument(song, DRUMS, style.kit, { volume: 84, reverb: 20 });

  const r = rng(seedOf(`ai:${s.card.card}`));
  aiBoot(song, s);
  const sec = section(song, "intro", s.bars, s.prog);
  const last = AI_BODIES[sub](sec, s, r, style);
  aiGlint(sec, s, (sec.bars - 1) * s.bpb);
  if (s.mythic) aiOverclock(song, s, style, overclockBars(s));
  aiGlitchCut(song, s, last);
  return { song };
}

/** The modes each sub-style may take, the one it prefers first (an Infinite Assault card takes the first 65% of the time). */
const AI_MODES = { assistant: ["dorian", "minor"], rogue: ["phrygian", "minor"], overclock: ["minor", "phrygian"] };

export const FAMILY = {
  id: "ai",
  paletteOf: (card) => ({ ...FAMILY.palette, modes: AI_MODES[aiSubStyle(card)] }),
  palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: AI_ACCOMPANIMENT, modes: ["minor", "dorian", "phrygian"], feel: "fast", center: 67 },
  descriptors: { opening: AI_OPENING, ending: AI_ENDING, accompaniment: AI_ACCOMPANIMENT, meters: [AI_BEATS_PER_BAR], forces: "electronic" },
  build: aiBuild,
};
