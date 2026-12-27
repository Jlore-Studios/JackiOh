// R9586000: `body` refuses page translation while a board is up, whatever the path (a replay opens on
// `/replays`). The live paths' own marks are MenuShell.test.tsx's walk.

import { cleanup, render } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { useMarkBoardShown } from "../game/boardShown.ts";
import { paths } from "../net/navigate.ts";
import { NoTranslate } from "./NoTranslate.tsx";

function Board(): ReactElement {
  useMarkBoardShown();
  return <div />;
}

function Page({ board }: { board: boolean }): ReactElement {
  return (
    <>
      {board ? <Board /> : null}
      <NoTranslate path={paths.replays} />
    </>
  );
}

afterEach(cleanup);

describe("R9586000 what is portalled into body", () => {
  it("R9586000 a board on a translatable page keeps the overlays out of translation until it closes", () => {
    const view = render(<Page board={false} />);
    expect(document.body).not.toHaveAttribute("translate");

    view.rerender(<Page board />);
    expect(document.body).toHaveAttribute("translate", "no");

    view.rerender(<Page board={false} />);
    expect(document.body).not.toHaveAttribute("translate");
  });
});
