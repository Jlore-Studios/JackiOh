-- An arena ticket carries its catalog version (migration 0123, SPEC §9.14, R8555000, issue #8555). Runs after
-- 70_drop_dev_stats.sql, with every migration applied; profile 1 (11111111-…) is active by then (03
-- activated it).
\set ON_ERROR_STOP on

-- Same rules as 01-70: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R8555000: 0123 backfills a ticket taken before it with no version, drops its default, and re-applies ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b8555000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111', 'runner',
        repeat('c', 64), array['play:arena'], 1, 9000000000000);
-- The table as 0120 left it, holding one open ticket.
alter table public.bot_arena_tickets drop column catalog_version;
insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, enqueued_at, status)
values ('a8555000-0000-4000-8000-000000000001', 'b8555000-0000-4000-8000-000000000001',
        '11111111-1111-1111-1111-111111111111', 1000, '{}', 10, 'open');
\i /tmp/0123_bot_arena_ticket_catalog.sql
-- Safe to re-apply: the column stays, and so does the backfilled version.
\i /tmp/0123_bot_arena_ticket_catalog.sql

do $$
begin
  if (select catalog_version from public.bot_arena_tickets
       where id = 'a8555000-0000-4000-8000-000000000001') is distinct from '' then
    raise exception 'FAIL (R8555000): a ticket taken before 0123 did not read the empty version';
  end if;
  if (select column_default from information_schema.columns
       where table_schema = 'public' and table_name = 'bot_arena_tickets'
         and column_name = 'catalog_version') is not null then
    raise exception 'FAIL (R8555000): catalog_version kept a default';
  end if;
  update public.bot_arena_tickets set status = 'cancelled', closed_at = 11
   where id = 'a8555000-0000-4000-8000-000000000001';
  begin
    insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, enqueued_at, status)
    values ('a8555000-0000-4000-8000-000000000002', 'b8555000-0000-4000-8000-000000000001',
            '11111111-1111-1111-1111-111111111111', 1000, '{}', 12, 'open');
    raise exception 'FAIL (R8555000): a ticket was taken with no catalog version';
  exception when not_null_violation then
    raise notice 'OK (R8555000): a ticket naming no catalog version is refused (%)', sqlstate;
  end;
  -- Vacuity guard: a ticket naming its version is taken.
  insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, catalog_version, enqueued_at,
                                         status)
  values ('a8555000-0000-4000-8000-000000000003', 'b8555000-0000-4000-8000-000000000001',
          '11111111-1111-1111-1111-111111111111', 1000, '{}', 'v1', 13, 'open');
  if (select catalog_version from public.bot_arena_tickets
       where id = 'a8555000-0000-4000-8000-000000000003') is distinct from 'v1' then
    raise exception 'FAIL (R8555000): a ticket''s catalog version did not read back';
  end if;
  raise notice 'OK (R8555000): 0123 backfills the empty version, keeps no default, and re-applies';
end $$;
rollback;
