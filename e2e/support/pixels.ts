// What the component specs that compare art read off a screenshot or off a picture: the viewport as Chrome painted
// it, one pixel of it, the sampling grid laid over an art window, and the share of points or pixels that differ.
// Each helper was kept once per spec that needed it (card-versions.cy.tsx's, animated-art.cy.tsx's and the
// `*-scenes.cy.tsx` family's) and is kept here instead (#8493).

/** A point in CSS pixels. */
export type Point = { x: number; y: number };
/** A screenshot decoded to RGBA, with the device pixels per CSS pixel. */
export type Shot = { width: number; height: number; data: Uint8ClampedArray; scale: number };

/** The grid the art windows are sampled on, in CSS pixels, and the inset from their edges. */
export const SAMPLE_STEP_PX = 6;
export const SAMPLE_INSET_PX = 3;
/** A channel must differ this much for a point to count as different: more than compression noise. */
export const PIXEL_DELTA_MIN = 4;

/** Each scene picture is sampled down to this square before its pixels are compared. */
export const SAMPLE_PX = 48;
/** Two channel values within this distance count as the same. */
export const CHANNEL_SLACK = 24;
/** At least this share of a Radiant picture's pixels differs from its base face's. */
export const MIN_CHANGED_SHARE = 0.25;

/**
 * The viewport as Chrome painted it, decoded to RGBA, with the device pixels per CSS pixel. Timers and animations keep
 * running while it is taken; `freeze` has Cypress hold them still for it, its own default.
 */
export function screenshot(name: string, { freeze = false }: { freeze?: boolean } = {}): Cypress.Chainable<Shot> {
  let path = "";
  return cy
    .screenshot(name, {
      capture: "viewport",
      overwrite: true,
      ...(freeze ? {} : { disableTimersAndAnimations: false }),
      onAfterScreenshot: (_el, props) => {
        path = props.path;
      },
    })
    .then(() => cy.readFile(path, null))
    .then((bytes: Uint8Array) => cy.window().then((win) => ({ bytes, innerWidth: win.innerWidth })))
    .then(({ bytes, innerWidth }) =>
      cy.wrap(
        (async (): Promise<Shot> => {
          const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)], { type: "image/png" }));
          const canvas = document.createElement("canvas");
          canvas.width = bitmap.width;
          canvas.height = bitmap.height;
          const ctx = canvas.getContext("2d");
          if (ctx === null) throw new Error("this browser has no 2D canvas");
          ctx.drawImage(bitmap, 0, 0);
          return { width: bitmap.width, height: bitmap.height, data: ctx.getImageData(0, 0, bitmap.width, bitmap.height).data, scale: bitmap.width / innerWidth };
        })(),
        { log: false },
      ),
    );
}

/** The red, green and blue of the pixel of `shot` at `point`, in CSS pixels; -1 for a channel outside it. */
export function pixelAt(shot: Shot, { x, y }: Point): [number, number, number] {
  const at = (Math.round(y * shot.scale) * shot.width + Math.round(x * shot.scale)) * 4;
  return [shot.data[at] ?? -1, shot.data[at + 1] ?? -1, shot.data[at + 2] ?? -1];
}

/** The offsets of the sampling grid over the whole of an art window `box`. */
export function windowOffsets(box: DOMRect): Point[] {
  const points: Point[] = [];
  for (let y = SAMPLE_INSET_PX; y < box.height - SAMPLE_INSET_PX; y += SAMPLE_STEP_PX) {
    for (let x = SAMPLE_INSET_PX; x < box.width - SAMPLE_INSET_PX; x += SAMPLE_STEP_PX) points.push({ x, y });
  }
  return points;
}

/** The share of `offsets` at which the windows `a` and `b` of `shot` differ by `delta` or more in a channel. */
export function differingShare(shot: Shot, a: DOMRect, b: DOMRect, offsets: readonly Point[], delta: number = PIXEL_DELTA_MIN): number {
  const differing = offsets.filter((offset) => {
    const one = pixelAt(shot, { x: a.left + offset.x, y: a.top + offset.y });
    const two = pixelAt(shot, { x: b.left + offset.x, y: b.top + offset.y });
    return one.some((channel, i) => Math.abs(channel - (two[i] ?? -1)) >= delta);
  });
  return differing.length / offsets.length;
}

/** A picture's pixels, sampled down to SAMPLE_PX square. */
export function pixelsOf(uri: string): Promise<Uint8ClampedArray> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = (): void => {
      const canvas = document.createElement("canvas");
      canvas.width = SAMPLE_PX;
      canvas.height = SAMPLE_PX;
      const context = canvas.getContext("2d");
      if (context === null) {
        reject(new Error("no 2d context"));
        return;
      }
      context.drawImage(image, 0, 0, SAMPLE_PX, SAMPLE_PX);
      resolve(context.getImageData(0, 0, SAMPLE_PX, SAMPLE_PX).data);
    };
    image.onerror = (): void => {
      reject(new Error("the art did not load"));
    };
    image.src = uri;
  });
}

/** The share of pixels whose red, green or blue differ by more than CHANNEL_SLACK. */
export function changedShare(a: Uint8ClampedArray, b: Uint8ClampedArray): number {
  let changed = 0;
  const pixels = Math.floor(a.length / 4);
  for (let i = 0; i < pixels; i += 1) {
    const at = i * 4;
    const far = [0, 1, 2].some((channel) => Math.abs((a[at + channel] ?? 0) - (b[at + channel] ?? 0)) > CHANNEL_SLACK);
    if (far) changed += 1;
  }
  return pixels === 0 ? 0 : changed / pixels;
}
