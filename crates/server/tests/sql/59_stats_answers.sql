-- The card statistics' kept answers and the totals' generation (migration 0104, SPEC §9.11, R5364000).
-- Runs after 58_moderation_audit.sql. The client's refusal on both tables is 02_rls_as_client.sql's CHECK 3,
-- with the other server-only tables.
\set ON_ERROR_STOP on

-- Same rules as 01-58: every check raises on failure and runs inside a rolled-back transaction.
-- Each SPEC §11 row this file proves is named in a `### Rnnn: … ###` heading.

\echo '### R5364000: the stored answers and the totals generation are server-only, and a fold''s bump makes or moves the one row ###'
begin;
do $$
declare
  n bigint;
  kept bytea;
begin
  if not (select c.relrowsecurity from pg_class c where c.oid = 'public.stats_answers'::regclass) then
    raise exception 'FAIL (R5364000): stats_answers has RLS off';
  end if;
  if not (select c.relrowsecurity from pg_class c where c.oid = 'public.stats_totals_generation'::regclass) then
    raise exception 'FAIL (R5364000): stats_totals_generation has RLS off';
  end if;
  if exists (select 1 from pg_policies
              where schemaname = 'public' and tablename in ('stats_answers', 'stats_totals_generation')) then
    raise exception 'FAIL (R5364000): a policy is on stats_answers or stats_totals_generation, so a client could reach it';
  end if;

  -- The migration seeds the one row at 0.
  select generation into n from public.stats_totals_generation where singleton;
  if n is distinct from 0 then
    raise exception 'FAIL (R5364000): the generation starts at %, expected 0', n;
  end if;

  -- The fold's bump (`stats_totals_add` in db/pg.rs), word for word: it makes the row when none is held (a
  -- truncate, the store contract's reset) and moves it by one each time after.
  delete from public.stats_totals_generation;
  insert into public.stats_totals_generation (singleton, generation) values (true, 1)
    on conflict (singleton)
    do update set generation = public.stats_totals_generation.generation + 1;
  select generation into n from public.stats_totals_generation where singleton;
  if n is distinct from 1 then
    raise exception 'FAIL (R5364000): the first bump left %, expected 1', n;
  end if;
  insert into public.stats_totals_generation (singleton, generation) values (true, 1)
    on conflict (singleton)
    do update set generation = public.stats_totals_generation.generation + 1;
  select generation into n from public.stats_totals_generation where singleton;
  if n is distinct from 2 then
    raise exception 'FAIL (R5364000): the second bump left %, expected 2', n;
  end if;
  select count(*) into n from public.stats_totals_generation;
  if n <> 1 then
    raise exception 'FAIL (R5364000): the generation is % rows, expected 1', n;
  end if;
  -- One row only: a second is refused.
  begin
    insert into public.stats_totals_generation (singleton, generation) values (false, 7);
    raise exception 'FAIL (R5364000): a second generation row was kept';
  exception
    when check_violation then null;
  end;

  -- The store's write (`stats_answers_put`): a second write over a key replaces the row whole.
  insert into public.stats_answers (key, generation, catalog_version, build, built_at, body)
  values ('cards?mode=all&face=all', 1, 'v0.7.0', null, 1, convert_to('{"cards":[]}', 'UTF8'))
  on conflict (key) do update set generation = excluded.generation, catalog_version = excluded.catalog_version,
                                  build = excluded.build, built_at = excluded.built_at, body = excluded.body;
  insert into public.stats_answers (key, generation, catalog_version, build, built_at, body)
  values ('cards?mode=all&face=all', 2, 'v0.7.0', 'abc1234', 2, convert_to('{"cards":[1]}', 'UTF8'))
  on conflict (key) do update set generation = excluded.generation, catalog_version = excluded.catalog_version,
                                  build = excluded.build, built_at = excluded.built_at, body = excluded.body;
  select count(*) into n from public.stats_answers where key = 'cards?mode=all&face=all';
  if n <> 1 then
    raise exception 'FAIL (R5364000): one key holds % rows, expected 1', n;
  end if;
  select body, generation into kept, n from public.stats_answers where key = 'cards?mode=all&face=all';
  if kept is distinct from convert_to('{"cards":[1]}', 'UTF8') or n <> 2 then
    raise exception 'FAIL (R5364000): the second write left generation % and body %, expected the second''s', n, kept;
  end if;
  raise notice 'OK (R5364000): both tables are the server''s alone, the bump makes then moves the one row, and a write replaces its key''s answer';
end $$;
rollback;

\echo '### R5364000: 0104 re-applies over rows of its own and changes none ###'
begin;
update public.stats_totals_generation set generation = 5 where singleton;
insert into public.stats_answers (key, generation, catalog_version, build, built_at, body)
values ('play-rates', 5, 'v0.7.0', null, 1, convert_to('{"decks":0,"cards":[]}', 'UTF8'));
-- What run.sh's apply_migration filters, a re-run's "already exists, skipping", is quieted here.
set local client_min_messages = warning;
\i /tmp/0104_stats_answers.sql
set local client_min_messages = notice;
do $$
begin
  if (select generation from public.stats_totals_generation where singleton) is distinct from 5 then
    raise exception 'FAIL (R5364000): re-applying 0104 moved the generation off 5';
  end if;
  if (select count(*) from public.stats_totals_generation) <> 1 then
    raise exception 'FAIL (R5364000): re-applying 0104 added a generation row';
  end if;
  if (select count(*) from public.stats_answers) <> 1 then
    raise exception 'FAIL (R5364000): re-applying 0104 changed the kept answers';
  end if;
  if exists (select 1 from pg_policies
              where schemaname = 'public' and tablename in ('stats_answers', 'stats_totals_generation')) then
    raise exception 'FAIL (R5364000): re-applying 0104 left a policy on stats_answers or stats_totals_generation';
  end if;
  raise notice 'OK (R5364000): 0104 re-applies over its own rows and changes none';
end $$;
rollback;

\echo '=== ALL CHECKS RAN ==='
