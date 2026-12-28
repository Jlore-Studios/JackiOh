import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, it } from "vitest";

import { together } from "../i18n/i18n.ts";
import { expectOneLanguage } from "../test/oneLanguage.ts";
import { SignInFirst } from "./SignInFirst.tsx";

afterEach(cleanup);

describe("R9596000 a guest's line and its link", () => {
  it.each([
    ["{signIn} to keep a puzzle rating.", "{signIn} para guardar tu puntuación."],
    ["Puzzle Rush keeps your score, so it needs an account.", "Rush guarda tu puntuación y pide una cuenta."],
  ])("R9596000 %s reads in one language", (english, spanish) => {
    expectOneLanguage({ [english]: spanish, "Sign in": "Iniciar sesión" }, () => {
      cleanup();
      return render(<SignInFirst why={together(english, "Sign in")} />).container.textContent;
    });
  });
});
