// The mix bus (docs/polish/2-sound.md, "engine.ts"; B4, B51): the graph every cue plays through.
//
//   per-cue gain ─▶ (lane pan) ─▶ sfx bus ─▶ sfx duck ──┬───────────────┐
//   persona gain ─▶ voice bus ──────────────────────────┼───────────────┤
//                                  reverb sends ◀───────┘─▶ reverb ─────┤
//   music player ─▶ music bus ─▶ music duck ────────────────────────────┴─▶ master ─▶ limiter ─▶ destination
//
// Music ducks under voice or some effects (R631). Chrome measurements (audio-recipes.cy.tsx, B57) keep
// the limiter at -6 dB; its 3 ms attack catches short transients. Leaf imports only, like sfx.ts, so
// Cypress can render the real mix in an OfflineAudioContext.
function stryNS_9fa48() {
  var g = typeof globalThis === 'object' && globalThis && globalThis.Math === Math && globalThis || new Function("return this")();
  var ns = g.__stryker__ || (g.__stryker__ = {});
  if (ns.activeMutant === undefined && g.process && g.process.env && g.process.env.__STRYKER_ACTIVE_MUTANT__) {
    ns.activeMutant = g.process.env.__STRYKER_ACTIVE_MUTANT__;
  }
  function retrieveNS() {
    return ns;
  }
  stryNS_9fa48 = retrieveNS;
  return retrieveNS();
}
stryNS_9fa48();
function stryCov_9fa48() {
  var ns = stryNS_9fa48();
  var cov = ns.mutantCoverage || (ns.mutantCoverage = {
    static: {},
    perTest: {}
  });
  function cover() {
    var c = cov.static;
    if (ns.currentTestId) {
      c = cov.perTest[ns.currentTestId] = cov.perTest[ns.currentTestId] || {};
    }
    var a = arguments;
    for (var i = 0; i < a.length; i++) {
      c[a[i]] = (c[a[i]] || 0) + 1;
    }
  }
  stryCov_9fa48 = cover;
  cover.apply(null, arguments);
}
function stryMutAct_9fa48(id) {
  var ns = stryNS_9fa48();
  function isActive(id) {
    if (ns.activeMutant === id) {
      if (ns.hitCount !== void 0 && ++ns.hitCount > ns.hitLimit) {
        throw new Error('Stryker: Hit count limit reached (' + ns.hitCount + ')');
      }
      return true;
    }
    return false;
  }
  stryMutAct_9fa48 = isActive;
  return isActive(id);
}
import { REVERB_CHANNELS, REVERB_DECAY_POWER, REVERB_SECONDS, REVERB_SEED, REVERB_SFX_SEND, REVERB_VOICE_SEND } from "./constants.ts";
import type { AudioSettings } from "./types.ts";

/** The master limiter: catches a board wipe's pile-up before it clips, and leaves a lone cue alone. */
export const LIMITER = {
  thresholdDb: -6,
  kneeDb: 0,
  ratio: 20,
  attackS: 0.003,
  releaseS: 0.25
} as const;
export type Mix = {
  master: GainNode;
  sfx: GainNode;
  /** R669: the effects' duck under a voice line, after the effects bus. */
  sfxDuck: GainNode;
  crowd: GainNode;
  voice: GainNode;
  music: GainNode;
  musicDuck: GainNode;
  limiter: DynamicsCompressorNode;
  reverb: ConvolverNode;
};

/** R669: wide, seeded white noise decaying by REVERB_DECAY_POWER, without early reflections. */
export function reverbImpulse(ctx: BaseAudioContext): AudioBuffer {
  if (stryMutAct_9fa48("253")) {
    {}
  } else {
    stryCov_9fa48("253");
    const length = stryMutAct_9fa48("254") ? Math.min(1, Math.round(REVERB_SECONDS * ctx.sampleRate)) : (stryCov_9fa48("254"), Math.max(1, Math.round(stryMutAct_9fa48("255") ? REVERB_SECONDS / ctx.sampleRate : (stryCov_9fa48("255"), REVERB_SECONDS * ctx.sampleRate))));
    const buffer = ctx.createBuffer(REVERB_CHANNELS, length, ctx.sampleRate);
    for (let c = 0; stryMutAct_9fa48("258") ? c >= buffer.numberOfChannels : stryMutAct_9fa48("257") ? c <= buffer.numberOfChannels : stryMutAct_9fa48("256") ? false : (stryCov_9fa48("256", "257", "258"), c < buffer.numberOfChannels); stryMutAct_9fa48("259") ? c -= 1 : (stryCov_9fa48("259"), c += 1)) {
      if (stryMutAct_9fa48("260")) {
        {}
      } else {
        stryCov_9fa48("260");
        let seed = (stryMutAct_9fa48("261") ? REVERB_SEED - c : (stryCov_9fa48("261"), REVERB_SEED + c)) | 0;
        const data = buffer.getChannelData(c);
        // Stryker disable next-line EqualityOperator: `i <= length` runs once more and writes data[length], one past the Float32Array, which a typed array drops; every sample inside it is written the same.
        for (let i = 0; stryMutAct_9fa48("262") ? false : (stryCov_9fa48("262"), i < length); stryMutAct_9fa48("265") ? i -= 1 : (stryCov_9fa48("265"), i += 1)) {
          if (stryMutAct_9fa48("266")) {
            {}
          } else {
            stryCov_9fa48("266");
            // xorshift32: the impulse is the same on every run, and needs no Math.random.
            seed ^= seed << 13;
            seed ^= seed >>> 17;
            seed ^= seed << 5;
            const noise = stryMutAct_9fa48("267") ? (seed >>> 0) * 4294967296 : (stryCov_9fa48("267"), (seed >>> 0) / 4294967296);
            data[i] = stryMutAct_9fa48("268") ? (noise * 2 - 1) / (1 - i / length) ** REVERB_DECAY_POWER : (stryCov_9fa48("268"), (stryMutAct_9fa48("269") ? noise * 2 + 1 : (stryCov_9fa48("269"), (stryMutAct_9fa48("270") ? noise / 2 : (stryCov_9fa48("270"), noise * 2)) - 1)) * (stryMutAct_9fa48("271") ? 1 + i / length : (stryCov_9fa48("271"), 1 - (stryMutAct_9fa48("272") ? i * length : (stryCov_9fa48("272"), i / length)))) ** REVERB_DECAY_POWER);
          }
        }
      }
    }
    return buffer;
  }
}
function buildReverb(ctx: BaseAudioContext, from: {
  sfx: AudioNode;
  voice: AudioNode;
}, master: AudioNode): ConvolverNode {
  if (stryMutAct_9fa48("273")) {
    {}
  } else {
    stryCov_9fa48("273");
    const reverb = ctx.createConvolver();
    reverb.buffer = reverbImpulse(ctx);
    const sfxSend = ctx.createGain();
    sfxSend.gain.value = REVERB_SFX_SEND;
    const voiceSend = ctx.createGain();
    voiceSend.gain.value = REVERB_VOICE_SEND;
    if (stryMutAct_9fa48("274")) {
      ;
    } else {
      stryCov_9fa48("274");
      from.sfx.connect(sfxSend);
    }
    if (stryMutAct_9fa48("275")) {
      ;
    } else {
      stryCov_9fa48("275");
      from.voice.connect(voiceSend);
    }
    if (stryMutAct_9fa48("276")) {
      ;
    } else {
      stryCov_9fa48("276");
      sfxSend.connect(reverb);
    }
    if (stryMutAct_9fa48("277")) {
      ;
    } else {
      stryCov_9fa48("277");
      voiceSend.connect(reverb);
    }
    if (stryMutAct_9fa48("278")) {
      ;
    } else {
      stryCov_9fa48("278");
      reverb.connect(master);
    }
    return reverb;
  }
}

/** Bus levels for a settings value: mute silences master, and voice lines off silence the voice bus. */
export function mixLevels(s: AudioSettings): {
  master: number;
  sfx: number;
  crowd: number;
  voice: number;
  music: number;
} {
  if (stryMutAct_9fa48("279")) {
    {}
  } else {
    stryCov_9fa48("279");
    return stryMutAct_9fa48("280") ? {} : (stryCov_9fa48("280"), {
      master: s.muted ? 0 : s.master,
      sfx: s.sfx,
      crowd: s.crowd,
      voice: s.voiceOn ? s.voice : 0,
      music: s.music
    });
  }
}
export function buildMix(ctx: BaseAudioContext, settings: AudioSettings): Mix {
  if (stryMutAct_9fa48("281")) {
    {}
  } else {
    stryCov_9fa48("281");
    const master = ctx.createGain();
    const sfx = ctx.createGain();
    const sfxDuck = ctx.createGain();
    const crowd = ctx.createGain();
    const voice = ctx.createGain();
    const music = ctx.createGain();
    const musicDuck = ctx.createGain();
    const limiter = ctx.createDynamicsCompressor();
    limiter.threshold.value = LIMITER.thresholdDb;
    limiter.knee.value = LIMITER.kneeDb;
    limiter.ratio.value = LIMITER.ratio;
    limiter.attack.value = LIMITER.attackS;
    limiter.release.value = LIMITER.releaseS;
    if (stryMutAct_9fa48("282")) {
      ;
    } else {
      stryCov_9fa48("282");
      sfx.connect(sfxDuck);
    }
    if (stryMutAct_9fa48("283")) {
      ;
    } else {
      stryCov_9fa48("283");
      sfxDuck.connect(master);
    }
    if (stryMutAct_9fa48("284")) {
      ;
    } else {
      stryCov_9fa48("284");
      crowd.connect(master);
    }
    if (stryMutAct_9fa48("285")) {
      ;
    } else {
      stryCov_9fa48("285");
      voice.connect(master);
    }
    if (stryMutAct_9fa48("286")) {
      ;
    } else {
      stryCov_9fa48("286");
      music.connect(musicDuck);
    }
    if (stryMutAct_9fa48("287")) {
      ;
    } else {
      stryCov_9fa48("287");
      musicDuck.connect(master);
    }
    if (stryMutAct_9fa48("288")) {
      ;
    } else {
      stryCov_9fa48("288");
      master.connect(limiter);
    }
    if (stryMutAct_9fa48("289")) {
      ;
    } else {
      stryCov_9fa48("289");
      limiter.connect(ctx.destination);
    }
    const reverb = buildReverb(ctx, stryMutAct_9fa48("290") ? {} : (stryCov_9fa48("290"), {
      sfx: sfxDuck,
      voice
    }), master);
    const levels = mixLevels(settings);
    master.gain.value = levels.master;
    sfx.gain.value = levels.sfx;
    crowd.gain.value = levels.crowd;
    voice.gain.value = levels.voice;
    music.gain.value = levels.music;
    return stryMutAct_9fa48("291") ? {} : (stryCov_9fa48("291"), {
      master,
      sfx,
      sfxDuck,
      crowd,
      voice,
      music,
      musicDuck,
      limiter,
      reverb
    });
  }
}