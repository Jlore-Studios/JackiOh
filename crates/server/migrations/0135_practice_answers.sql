-- ============================================================================
-- Migration 0135: a practice claim's answer kept with its mark (issue #9566) --
-- a claim sent again after its answer was lost is answered as the first was
-- ============================================================================
-- Serves SPEC §14.8 (R9566000): the pay happened but its answer never reached
-- the player, who could only be told the game was already counted.
--
--   * public.practice_seeds gains `answer` -- the body the claim answered with,
--     paid or refused, written in the transaction that marks the seed settled
--     (0071's `settled`), so the two commit together or not at all.
--   * practice_seeds_answer_check -- only a settled seed holds an answer. A
--     check of its own: 0071 rebuilds practice_seeds_settled_check when it is
--     applied again.
--
-- No row is rewritten. A seed settled before this file holds no answer, so a
-- claim of it is refused `already_claimed` as before.
--
-- TRUST BOUNDARY: 0047's. The server alone writes and reads the table: RLS on,
-- no policy, no grant.
--
-- Apply order: ... -> 0071 (public.practice_seeds.settled) -> ... -> 0134 ->
-- 0135 (this file).
-- Safe to re-apply: add-column-if-not-exists, drop-constraint-if-exists-then-
-- add, comment-on.
-- ============================================================================

alter table public.practice_seeds
  add column if not exists answer jsonb;

alter table public.practice_seeds drop constraint if exists practice_seeds_answer_check;
alter table public.practice_seeds add constraint practice_seeds_answer_check check (
  answer is null or settled is not null
);

comment on column public.practice_seeds.answer is
  $$R9566000: the body the claim answered with once it settled, paid or refused,
  so the claim sent again answers the same. Null while it is unsettled and for a
  seed settled before migration 0135.$$;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on public.practice_seeds -- no SELECT, INSERT,
--                UPDATE or DELETE, and no policy (0047's, unchanged).
-- service_role:  BYPASSRLS covers the server's writes and reads.
-- ============================================================================
