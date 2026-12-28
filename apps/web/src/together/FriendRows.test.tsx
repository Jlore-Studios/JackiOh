// R10039002: a friend's row draws their profile picture and frame beside the name, the default for none.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { Friend } from "../net/social.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { FriendRow } from "./FriendRows.tsx";

afterEach(cleanup);

const FRIEND: Friend = {
  profileId: "f-gil",
  username: "Gil#3",
  status: "online",
  matchId: null,
  watchable: false,
  since: "2026-11-01T20:00:00.000Z",
};

it("R10039002 a friend's row shows their picture and frame, and the default for a friend with none", () => {
  const row = (friend: Friend) => (
    <ul>
      <FriendRow friend={friend} unread={0} busy={false} now={0} onChallenge={() => undefined} onChat={() => undefined} />
    </ul>
  );
  const { rerender } = render(row({ ...FRIEND, face: { picture: "picture-void", frame: "frame-ink" } }));
  const face = screen.getByTestId(faceTestid);
  expect(face).toHaveAttribute("data-picture", "picture-void");
  expect(face).toHaveAttribute("data-frame-worn", "frame-ink");
  expect(face.nextElementSibling).toHaveTextContent("Gil#3");
  rerender(row(FRIEND));
  expect(screen.getByTestId(faceTestid)).toHaveAttribute("data-picture", "picture-standard");
});
