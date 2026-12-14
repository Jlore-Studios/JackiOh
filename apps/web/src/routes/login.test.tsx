// `/login`: the password reveal, and the mode toggle it shares a screen with. The reveal matters
// most while CREATING a password: a value you cannot read is a value you cannot check before
// submitting, and getting it wrong there costs an email round trip.

import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { expectOnePageTitle } from "../test/pageTitle.ts";
import LoginRoute from "./login.tsx";
import { siteFooterTestid } from "./SiteFooter.tsx";

afterEach(cleanup);

describe("the password reveal", () => {
  it("starts hidden", () => {
    render(<LoginRoute />);
    expect(screen.getByTestId("login-password")).toHaveAttribute("type", "password");
  });

  it("reveals and re-hides the password, and says which it is doing", async () => {
    render(<LoginRoute />);
    const field = screen.getByTestId("login-password");
    const toggle = screen.getByTestId("login-toggle-password");

    // Announced, not just drawn: the label is what a screen reader has to go on.
    expect(toggle).toHaveAttribute("aria-label", "Show password");
    expect(toggle).toHaveAttribute("aria-pressed", "false");

    await userEvent.click(toggle);
    expect(field).toHaveAttribute("type", "text");
    expect(toggle).toHaveAttribute("aria-label", "Hide password");
    expect(toggle).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(toggle);
    expect(field).toHaveAttribute("type", "password");
  });

  it("keeps what was typed when the password is revealed", async () => {
    render(<LoginRoute />);
    const field = screen.getByTestId("login-password");
    await userEvent.type(field, "hunter22222");
    await userEvent.click(screen.getByTestId("login-toggle-password"));

    expect(field).toHaveValue("hunter22222");
  });

  it("is available when creating an account, not only when signing in", async () => {
    render(<LoginRoute />);
    await userEvent.click(screen.getByTestId("login-mode"));

    expect(screen.getByTestId("login-password")).toHaveAttribute("autocomplete", "new-password");
    expect(screen.getByTestId("login-toggle-password")).toBeInTheDocument();
  });
});

describe("R3223000 the sign-in screen's title", () => {
  it("R3223000 sign-in has one visible h1, the PageTitle, and the wordmark is no heading", () => {
    render(<LoginRoute />);
    expectOnePageTitle("Sign in");
    expect(screen.queryByRole("heading", { name: "JackiOh" })).toBeNull();
  });
});

describe("R7326002 the sign-in screen's one scrolling region", () => {
  it("R7326002 the board and the footer under it scroll in one region, so the board grows to its words", () => {
    const { container } = render(<LoginRoute />);
    const regions = container.querySelectorAll(".one-screen__body");
    expect(regions).toHaveLength(1);
    const region = regions[0];
    expect(region).toHaveClass("auth-scroll", "one-screen__stack");
    const board = container.querySelector(".panel--auth");
    expect(region).toContainElement(board as HTMLElement | null);
    expect(board).not.toHaveClass("one-screen__body");
    expect(region).toContainElement(screen.getByTestId(siteFooterTestid.root));
    // The page header stays above it, out of the scroll.
    expect(region?.previousElementSibling).toHaveClass("screen-nav");
  });
});
