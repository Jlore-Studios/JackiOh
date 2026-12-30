// An emote played outside a match (R1343, R10041001): shown for as long as a game shows it, with its sound.

import { useEffect, useRef, useState } from "react";

import type { EmoteId, PortraitId } from "@jackioh/shared";

import { getAudioEngine } from "../audio/index.ts";
import { useSoundTables } from "../audio/soundTablesLoader.ts";
import { emoteShowInfo, playEmote } from "./play.ts";
import type { EmoteShow } from "./session.ts";

export function usePlayedEmote(): { show: EmoteShow | null; play: (portrait: PortraitId, emote: EmoteId) => void } {
  const [show, setShow] = useState<EmoteShow | null>(null);
  // A voice line's words come with the voice table, which the screen may have to wait for.
  const lines = useSoundTables()?.cardAudio;
  const seq = useRef(0);
  useEffect(() => {
    if (show === null) return undefined;
    const timer = window.setTimeout(() => {
      setShow((now) => (now === show ? null : now));
    }, Math.max(0, show.until - Date.now()));
    return () => {
      window.clearTimeout(timer);
    };
  }, [show]);
  return {
    show,
    play: (portrait, emote) => {
      seq.current += 1;
      const info = emoteShowInfo(portrait, emote, lines);
      setShow({ key: seq.current, emote, text: info.text, until: Date.now() + info.holdMs });
      playEmote(getAudioEngine(), portrait, emote);
    },
  };
}
