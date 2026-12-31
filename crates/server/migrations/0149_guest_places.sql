-- ============================================================================
-- Migration 0149: guest places (SPEC §9.8; R10639000; issue #10639)
-- ============================================================================
-- Visitors (device accounts, and accounts that signed up and are not active
-- yet) hold a limited number of places in games, and one network a share of
-- them. The server counts them in memory. The games on record say who is
-- seated but not from which network, so this says it, for a restart to count
-- by.
--
-- public.guest_places, one row per visitor in a game: the keyed hash of their
-- network, never an address, and when the place was taken, in epoch ms. The
-- server deletes the row within a reaper tick of the place coming free.
--
-- TRUST BOUNDARY: public.guest_places is server-only: RLS on, NO policy, no
-- grant to anon or authenticated.
--
-- Apply order: 0001 (profiles) -> ... -> 0148 -> 0149 (this file).
-- Safe to re-apply: every statement is `if not exists` or idempotent.
-- ============================================================================

create table if not exists public.guest_places (
  profile_id uuid primary key references public.profiles(id) on delete cascade,
  network    text not null constraint guest_places_network_check check (network ~ '^[0-9a-f]{64}$'),
  taken_at   bigint not null
);

comment on table public.guest_places is
  $$R10639000: one row per visitor in a game: the keyed hash of the network their
  place counts against, and when it was taken, in epoch ms. Deleted once the place
  is free. Server-only.$$;

alter table public.guest_places enable row level security;

revoke all on public.guest_places from public, anon, authenticated;
