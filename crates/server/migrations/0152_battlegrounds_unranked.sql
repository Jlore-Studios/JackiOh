-- ============================================================================
-- Migration 0152: unranked Battlegrounds
-- (SPEC §18.13; R10421000; issue #10421)
-- ============================================================================
-- battlegrounds_tickets.ranked: which of the two queues a ticket waits in. An
-- account still has one ticket (battlegrounds_tickets_profile_key), whichever
-- it is. The rating of an unranked one is never compared.
--
-- Apply order: 0137 (battlegrounds_tickets) -> ... -> 0152 (this file).
-- Safe to re-apply: `if not exists`. The table's grants and RLS are 0137's.
-- ============================================================================

alter table public.battlegrounds_tickets
  add column if not exists ranked boolean not null default true;

comment on table public.battlegrounds_tickets is
  $$SPEC §18.13, R9257000, R10421000: who waits for a Battlegrounds game, ranked or not, one ticket an account.
  Server-only: RLS on, no policy, no grant.$$;
