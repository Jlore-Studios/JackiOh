-- ============================================================================
-- Migration 0115: Closing or starting a lobby finds its invited friends
-- through an index (issue #7238)
-- ============================================================================
-- When a host closes a private lobby or starts its game, lobby::tell_invite_gone
-- (src/lobby/mod.rs) takes the invite off every invited friend's toast, bell
-- and inbox (R5476000). It finds them through notifications_invitees
-- (src/notifications/store.rs, INVITEES_SQL): the profiles holding a
-- `lobbyInvite` row about the lobby's code. 0093's indexes all lead with
-- profile_id, actor_id or created_at, so that read walked every account's feed.
--
-- notifications_lobby_invite_subject_idx is keyed on subject and partial on the
-- query's literal `kind = 'lobbyInvite'`, so a generic plan (the server
-- prepares its statements) matches it too, as 0098's `is_private = false` does.
-- It holds only lobby-invite rows, and only their inserts pay to write it. The
-- query compares with `subject = $1`: `is not distinct from` is no btree
-- operator, so no index could answer it, and the bound code is never null.
--
-- Only an index, no data. It is built in this file's transaction, so without
-- `concurrently`, holding writes to notifications while it builds.
--
-- Apply order: 0093 (notifications) -> ... -> 0114 -> 0115 (this file).
-- Safe to re-apply: `create index if not exists`.
-- ============================================================================

create index if not exists notifications_lobby_invite_subject_idx
  on public.notifications (subject)
  where kind = 'lobbyInvite';
