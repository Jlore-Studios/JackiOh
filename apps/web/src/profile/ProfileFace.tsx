// A player's profile picture in its frame (#10039, R10039002), wherever their name stands. It is a box of a fixed
// size from the first draw, so nothing moves when the art arrives; the art is its own chunk, since the queue's
// notice draws one and is in the first load. Decoration: the name beside it says who it is, so it is hidden from a
// screen reader. Presentation only (CLAUDE.md rule 7).

import { Suspense, lazy, type CSSProperties, type ReactElement } from "react";

import { PanelErrorBoundary } from "../failed/PanelErrorBoundary.tsx";
import { FACE_SIZE_PX, type FaceSize } from "./config.ts";
import { drawnFace } from "./face.ts";

import "./profileFace.css";

const load = (): Promise<typeof import("./FaceArt.tsx")> => import("./FaceArt.tsx");
const FaceArt = lazy(load);

export const faceTestid = "profile-face";

export function ProfileFace({
  face,
  size,
  still = false,
}: {
  /** The server's `face`, read as untrusted: none, or an id this build does not know, is the default's. */
  face?: unknown;
  size: FaceSize;
  /** Hold a Legendary or Mythic one still (the board's rail, which leaves the loop budget to the board). */
  still?: boolean;
}): ReactElement {
  const { picture, frame } = drawnFace(face);
  return (
    <span
      className="profile-face"
      data-testid={faceTestid}
      data-picture={picture}
      data-frame-worn={frame}
      aria-hidden="true"
      style={{ "--face-size": `${String(FACE_SIZE_PX[size])}px` } as CSSProperties}
    >
      <PanelErrorBoundary load={load} fallback={() => null}>
        <Suspense fallback={null}>
          <FaceArt picture={picture} frame={frame} still={still} />
        </Suspense>
      </PanelErrorBoundary>
    </span>
  );
}
