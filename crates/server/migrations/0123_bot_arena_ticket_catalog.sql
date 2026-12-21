-- ============================================================================
-- Migration 0123: an arena ticket carries its catalog version (SPEC §9.14, R8555000, issue #8555)
-- ============================================================================
-- public.bot_arena_tickets gains catalog_version: the running catalog's version
-- when the token queued, the one its frozen deck was checked against. The
-- arena's sweep cancels an open ticket of another version before it pairs,
-- as the player queue's does (R5159000).
--
-- A ticket written before this file reads '' and is cancelled at the first
-- sweep after boot: nothing says which catalog froze its deck, and its token
-- queues again. The default only backfills those rows and is dropped at once,
-- so an insert that names no version fails rather than writing a ticket every
-- sweep cancels.
--
-- A later migration that renames catalog versions (as 0025, 0049, 0068 and
-- 0087 rewrite tickets.catalog_version) rewrites this column too, or every
-- open arena ticket is cancelled at its deploy.
--
-- Apply order: 0001 (profiles) -> ... -> 0122 -> 0123 (this file).
-- Safe to re-apply: `if not exists` and a dropped default.
-- ============================================================================

alter table public.bot_arena_tickets add column if not exists catalog_version text not null default '';
alter table public.bot_arena_tickets alter column catalog_version drop default;

comment on column public.bot_arena_tickets.catalog_version is
  $$R8555000: the running catalog's version when the ticket was taken; the sweep cancels an open ticket
  of another.$$;
