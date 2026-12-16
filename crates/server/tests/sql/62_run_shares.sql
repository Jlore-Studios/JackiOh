-- Friends' dungeon runs (migration 0108, SPEC §15.14; R6063300, R6063302; issue #6063). Runs after
-- 61_card_rollups.sql; profiles 1 and 2 (11111111-…, 22222222-…) are active by then (03 activated them).
-- A kept run and its fights are the server's alone: RLS on, no policy, no client privilege, a run id of
-- 1 to 64 characters, a fight numbered from 0, a run's deletion taking its fights and a profile's its runs.
\set ON_ERROR_STOP on

-- Same rules as 01-61: every check raises on failure (`raise exception 'FAIL (…): …'`), every expected
-- refusal is matched on its sqlstate, each check that could pass vacuously carries a guard, and every
-- block that writes runs inside a transaction that is rolled back. Each heading names the ruling this
-- file proves, as `### R6063300: … ###`.

\echo '### R6063300: public.run_shares and public.run_share_fights have their columns and are the server''s alone ###'
do $$
declare
  v_text text;
  tbl    text;
  op     text;
  who    text;
  wrong  text[] := array[]::text[];
begin
  foreach tbl in array array['run_shares', 'run_share_fights'] loop
    if not exists (select 1 from pg_class where oid = ('public.' || tbl)::regclass and relrowsecurity) then
      raise exception 'FAIL (R6063300): public.% has no row level security', tbl;
    end if;
    select string_agg(policyname, ', ') into v_text from pg_policies
     where schemaname = 'public' and tablename = tbl;
    if v_text is not null then
      raise exception 'FAIL (R6063300): public.% has the policies [%], expected none', tbl, v_text;
    end if;
    foreach who in array array['authenticated', 'anon', 'public'] loop
      foreach op in array array['SELECT', 'INSERT', 'UPDATE', 'DELETE', 'TRUNCATE', 'REFERENCES', 'TRIGGER'] loop
        if has_table_privilege(who, 'public.' || tbl, op) then
          wrong := wrong || format('%s %s %s', who, op, tbl);
        end if;
      end loop;
    end loop;
  end loop;
  if cardinality(wrong) > 0 then
    raise exception 'FAIL (R6063300): the clients hold [%]', array_to_string(wrong, ', ');
  end if;

  -- The columns, as the store reads and writes them (src/runs/store.rs).
  select string_agg(format('%s %s %s', column_name, data_type, is_nullable), ', ' order by ordinal_position)
    into v_text from information_schema.columns
   where table_schema = 'public' and table_name = 'run_shares';
  if v_text is distinct from 'profile_id uuid NO, run_id text NO, seed text NO, daily boolean NO, catalog text YES, '
                             'started_at bigint NO, updated_at bigint NO, finished boolean NO, summary jsonb NO, '
                             'file jsonb NO' then
    raise exception 'FAIL (R6063300): public.run_shares has the columns [%]', coalesce(v_text, '(none)');
  end if;
  select string_agg(format('%s %s %s', column_name, data_type, is_nullable), ', ' order by ordinal_position)
    into v_text from information_schema.columns
   where table_schema = 'public' and table_name = 'run_share_fights';
  if v_text is distinct from 'profile_id uuid NO, run_id text NO, fight integer NO, replay jsonb NO' then
    raise exception 'FAIL (R6063300): public.run_share_fights has the columns [%]', coalesce(v_text, '(none)');
  end if;

  -- The profile's reference and the run's both cascade.
  if (select confdeltype from pg_constraint where conname = 'run_shares_profile_id_fkey') is distinct from 'c'
     or (select confdeltype from pg_constraint where conname = 'run_share_fights_run_fkey') is distinct from 'c' then
    raise exception 'FAIL (R6063300): the runs'' references do not cascade';
  end if;

  raise notice 'OK (R6063300): both tables have their columns, RLS on, cascading references, and no policy or client privilege';
end $$;

\echo '### R6063300: a run id or a fight out of range is refused, and a run''s deletion and a profile''s take what they hold ###'
begin;
-- The leaver, whose profile the signup trigger makes (CHECK 8), keeps a run with one fight.
insert into auth.users (id, email, email_confirmed_at)
values ('e6063300-0000-4000-8000-000000000001', 'r6063300-leaver@example.test', now());
insert into public.run_shares (profile_id, run_id, seed, daily, catalog, started_at, updated_at, finished, summary, file)
values ('e6063300-0000-4000-8000-000000000001', 'leaver-run', 'ABCDEF', false, 'v1', 1, 2, false, '{}', '{}'),
       ('11111111-1111-1111-1111-111111111111', 'run-1', 'ABCDEF', true, null, 1, 2, true, '{}', '{}'),
       ('11111111-1111-1111-1111-111111111111', 'run-2', 'GHIJKL', false, 'v1', 3, 4, false, '{}', '{}');
insert into public.run_share_fights (profile_id, run_id, fight, replay)
values ('e6063300-0000-4000-8000-000000000001', 'leaver-run', 0, '{}'),
       ('11111111-1111-1111-1111-111111111111', 'run-1', 0, '{}'),
       ('11111111-1111-1111-1111-111111111111', 'run-1', 1, '{}'),
       ('11111111-1111-1111-1111-111111111111', 'run-2', 0, '{}');

do $$
begin
  begin
    insert into public.run_shares (profile_id, run_id, seed, daily, started_at, updated_at, finished, summary, file)
    values ('11111111-1111-1111-1111-111111111111', '', 'ABCDEF', false, 1, 1, false, '{}', '{}');
    raise exception 'FAIL (R6063300): the schema took an empty run id';
  exception when check_violation then
    null;
  end;
  begin
    insert into public.run_shares (profile_id, run_id, seed, daily, started_at, updated_at, finished, summary, file)
    values ('11111111-1111-1111-1111-111111111111', repeat('a', 65), 'ABCDEF', false, 1, 1, false, '{}', '{}');
    raise exception 'FAIL (R6063300): the schema took a run id of 65 characters';
  exception when check_violation then
    null;
  end;
  begin
    insert into public.run_share_fights (profile_id, run_id, fight, replay)
    values ('11111111-1111-1111-1111-111111111111', 'run-1', -1, '{}');
    raise exception 'FAIL (R6063300): the schema took fight -1';
  exception when check_violation then
    null;
  end;
  begin
    insert into public.run_share_fights (profile_id, run_id, fight, replay)
    values ('22222222-2222-2222-2222-222222222222', 'run-1', 0, '{}');
    raise exception 'FAIL (R6063300): the schema took a fight of a run profile 2 does not hold';
  exception when foreign_key_violation then
    null;
  end;

  -- A run's deletion takes its fights, and no other run's.
  delete from public.run_shares where profile_id = '11111111-1111-1111-1111-111111111111' and run_id = 'run-1';
  if exists (select 1 from public.run_share_fights where run_id = 'run-1') then
    raise exception 'FAIL (R6063300): a deleted run''s fights outlived it';
  end if;
  if (select count(*) from public.run_share_fights where run_id = 'run-2') <> 1 then
    raise exception 'FAIL (R6063300): deleting one run took another''s fights';
  end if;
  raise notice 'OK (R6063300): an empty or overlong run id, a negative fight and a fight with no run are refused, and a run takes its fights';
end $$;

\echo '### R6063302: a client reads and writes no kept run; the server alone serves one to a friend ###'
set local role authenticated;
select set_config('request.jwt.claim.sub', '11111111-1111-1111-1111-111111111111', true);
do $$
declare
  probe  text;
  probes constant text[][] := array[
    ['SELECT run_shares', $q$select count(*) from public.run_shares$q$],
    ['SELECT run_share_fights', $q$select count(*) from public.run_share_fights$q$],
    ['INSERT run_shares',
     $q$insert into public.run_shares (profile_id, run_id, seed, daily, started_at, updated_at, finished, summary, file)
        values ('11111111-1111-1111-1111-111111111111', 'mine', 'ABCDEF', false, 5, 5, false, '{}', '{}')$q$],
    ['UPDATE run_shares', $q$update public.run_shares set finished = true$q$],
    ['DELETE run_share_fights', $q$delete from public.run_share_fights$q$]];
  i int;
begin
  if current_user <> 'authenticated' then
    raise exception 'FAIL (R6063302): running as %, not authenticated — SET LOCAL did not take', current_user;
  end if;
  for i in 1 .. array_length(probes, 1) loop
    probe := probes[i][1];
    begin
      execute probes[i][2];
      raise exception 'FAIL (R6063302): an authenticated % succeeded', probe;
    exception
      when insufficient_privilege then
        if sqlerrm not like '%run_share%' then
          raise exception 'FAIL (R6063302): % was refused by "%" (%), which names no runs table', probe, sqlerrm, sqlstate;
        end if;
        raise notice 'OK (R6063302): an authenticated % is refused (%)', probe, sqlstate;
      when others then
        if sqlerrm like 'FAIL%' then raise; end if;
        raise exception 'FAIL (R6063302): % raised "%" (%), not insufficient_privilege', probe, sqlerrm, sqlstate;
    end;
  end loop;
end $$;
reset role;

set local role anon;
do $$
declare
  n bigint;
begin
  if current_user <> 'anon' then
    raise exception 'FAIL (R6063302): running as %, not anon — SET LOCAL did not take', current_user;
  end if;
  begin
    select count(*) into n from public.run_shares;
    raise exception 'FAIL (R6063302): anon read public.run_shares (% rows)', n;
  exception when insufficient_privilege then
    raise notice 'OK (R6063302): an anon read of public.run_shares is refused (%)', sqlstate;
  end;
end $$;
reset role;

-- Deleting the leaver's account (0012) takes its run and the run's fight, and leaves profile 1's.
do $$
declare
  gone constant uuid := 'e6063300-0000-4000-8000-000000000001';
begin
  if not exists (select 1 from public.profiles where id = gone)
     or not exists (select 1 from public.run_share_fights where profile_id = gone) then
    raise exception 'FAIL (R6063300): the leaver or its run is missing; the cascade below would prove nothing';
  end if;
  delete from auth.users where id = gone;
  if exists (select 1 from public.run_shares where profile_id = gone)
     or exists (select 1 from public.run_share_fights where profile_id = gone) then
    raise exception 'FAIL (R6063300): a run of a deleted profile outlived it';
  end if;
  if (select string_agg(run_id, ', ') from public.run_shares) is distinct from 'run-2' then
    raise exception 'FAIL (R6063300): deleting one account took another''s runs [%]',
      (select string_agg(run_id, ', ') from public.run_shares);
  end if;
  raise notice 'OK (R6063300): a deleted account takes its runs and their fights, and no other';
end $$;
rollback;

\echo '### R6063300: 0108 re-applies over a row of its own and changes none ###'
begin;
insert into public.run_shares (profile_id, run_id, seed, daily, started_at, updated_at, finished, summary, file)
values ('11111111-1111-1111-1111-111111111111', 'kept', 'ABCDEF', false, 1, 2, false, '{"hp":30}', '{"log":[]}');
insert into public.run_share_fights (profile_id, run_id, fight, replay)
values ('11111111-1111-1111-1111-111111111111', 'kept', 0, '{"log":[]}');
-- What run.sh's apply_migration filters, a re-run's "already exists, skipping", is quieted here.
set local client_min_messages = warning;
\i /tmp/0108_run_shares.sql
set local client_min_messages = notice;
do $$
begin
  if (select count(*) from public.run_shares) <> 1 or (select count(*) from public.run_share_fights) <> 1 then
    raise exception 'FAIL (R6063300): % runs and % fights after the re-apply, expected the one of each written',
      (select count(*) from public.run_shares), (select count(*) from public.run_share_fights);
  end if;
  if (select summary from public.run_shares where run_id = 'kept') is distinct from '{"hp":30}'::jsonb then
    raise exception 'FAIL (R6063300): re-applying 0108 changed a row';
  end if;
  if not exists (select 1 from pg_class where oid = 'public.run_shares'::regclass and relrowsecurity)
     or not exists (select 1 from pg_class where oid = 'public.run_share_fights'::regclass and relrowsecurity) then
    raise exception 'FAIL (R6063300): re-applying 0108 turned row level security off';
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public' and tablename in ('run_shares', 'run_share_fights')) then
    raise exception 'FAIL (R6063300): re-applying 0108 left a policy on a runs table';
  end if;
  raise notice 'OK (R6063300): 0108 re-applies over its own rows and changes none';
end $$;
rollback;

\echo '=== ALL CHECKS RAN ==='
