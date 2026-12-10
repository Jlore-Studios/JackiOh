-- Finished runs, counted per UTC day, mode, floor, outcome and catalog (migration 0108, R6027000; issue #6027).
-- Runs after 61_card_rollups.sql. The client's refusal on run_daily is also 02_rls_as_client.sql's CHECK 3,
-- with the other server-only tables.
\set ON_ERROR_STOP on

-- Same rules as 01-61: every check raises on failure (`raise exception 'FAIL (…): …'`), every expected
-- refusal is matched on its sqlstate, and every block that writes runs inside a transaction that is
-- rolled back. Each heading names the issue this file proves, as `### R6027000: … ###`.

\echo '### R6027000: public.run_daily holds one count per day, mode, floor, outcome and catalog, no account, and is the server''s alone ###'
do $$
declare
  v_text text;
  op     text;
  who    text;
  wrong  text[] := array[]::text[];
begin
  if not exists (select 1 from pg_class where oid = 'public.run_daily'::regclass and relrowsecurity) then
    raise exception 'FAIL (#6027): public.run_daily has no row level security';
  end if;

  select string_agg(format('%s %s %s', column_name, data_type, is_nullable), ', ' order by ordinal_position)
    into v_text
    from information_schema.columns
   where table_schema = 'public' and table_name = 'run_daily';
  if v_text is distinct from
     'day date NO, mode text NO, floor smallint NO, won boolean NO, catalog text NO, count bigint NO' then
    raise exception 'FAIL (#6027): public.run_daily has the columns [%]', coalesce(v_text, '(none)');
  end if;

  select string_agg(a.attname, ', ' order by k.ord) into v_text
    from pg_constraint c
    cross join lateral unnest(c.conkey) with ordinality as k(attnum, ord)
    join pg_attribute a on a.attrelid = c.conrelid and a.attnum = k.attnum
   where c.conrelid = 'public.run_daily'::regclass and c.contype = 'p';
  if v_text is distinct from 'day, mode, floor, won, catalog' then
    raise exception 'FAIL (#6027): the primary key is (%), expected (day, mode, floor, won, catalog)', coalesce(v_text, 'none');
  end if;

  if exists (select 1 from pg_constraint where conrelid = 'public.run_daily'::regclass and contype = 'f') then
    raise exception 'FAIL (#6027): run_daily has a foreign key, so a count would be someone''s';
  end if;

  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'run_daily') then
    raise exception 'FAIL (#6027): run_daily has a policy, so a client could reach it';
  end if;
  foreach who in array array['authenticated', 'anon'] loop
    foreach op in array array['SELECT', 'INSERT', 'UPDATE', 'DELETE', 'TRUNCATE', 'REFERENCES', 'TRIGGER'] loop
      if has_table_privilege(who, 'public.run_daily', op) then
        wrong := wrong || format('%s %s', who, op);
      end if;
    end loop;
  end loop;
  if cardinality(wrong) > 0 then
    raise exception 'FAIL (#6027): a client holds [%] on run_daily', array_to_string(wrong, ', ');
  end if;
  raise notice 'OK (#6027): run_daily has RLS on, its columns, one row per key, no foreign key, and no policy or client privilege';
end $$;

\echo '### R6027000: the checks take both modes and refuse another, and the store''s upsert adds one to the day''s row ###'
begin;
do $$
declare
  d constant date := date '1970-01-11';
  -- [what, mode, floor, catalog, count]. Each breaks one of 0108's checks and nothing else.
  refused constant text[][] := array[
    ['a mode no run is', 'practice', '1', 'v1', '1'],
    ['a floor below 0', 'dungeon', '-1', 'v1', '1'],
    ['an empty catalog', 'dungeon', '1', '', '1'],
    ['a count of 0', 'dungeon', '1', 'v1', '0']];
  i int;
begin
  insert into public.run_daily (day, mode, floor, won, catalog, count) values (d, 'dungeon', 0, false, 'v1', 1);
  insert into public.run_daily (day, mode, floor, won, catalog, count) values (d, 'assault', 20, true, 'v1', 1);
  if (select count(*) from public.run_daily where day = d) <> 2 then
    raise exception 'FAIL (#6027): the two modes were not both written';
  end if;

  for i in 1 .. array_length(refused, 1) loop
    begin
      insert into public.run_daily (day, mode, floor, won, catalog, count)
      values (d + 1, refused[i][2], refused[i][3]::smallint, false, refused[i][4], refused[i][5]::bigint);
      raise exception 'FAIL (#6027): the schema took %', refused[i][1];
    exception
      when check_violation then null;
    end;
  end loop;

  begin
    insert into public.run_daily (day, mode, floor, won, catalog, count) values (d, 'dungeon', 0, false, 'v1', 1);
    raise exception 'FAIL (#6027): a second row for one key was taken';
  exception
    when unique_violation then null;
  end;

  -- The store's count (src/runs.rs): one more on the row.
  insert into public.run_daily as counts (day, mode, floor, won, catalog, count)
  values (d, 'dungeon', 0, false, 'v1', 1)
  on conflict (day, mode, floor, won, catalog) do update set count = counts.count + 1;
  if (select count from public.run_daily where day = d and mode = 'dungeon') <> 2 then
    raise exception 'FAIL (#6027): the store''s upsert did not add one to the day''s row';
  end if;
  raise notice 'OK (#6027): both modes are taken, % rows the checks refuse are refused, a second row for one key too, and the upsert adds one',
    array_length(refused, 1);
end $$;
rollback;

\echo '### R6027000: 0108 re-applies over counts of its own and changes none ###'
begin;
insert into public.run_daily (day, mode, floor, won, catalog, count) values (date '1970-01-11', 'assault', 3, false, 'v1', 3);
set local client_min_messages = warning;
\i /tmp/0108_run_daily.sql
set local client_min_messages = notice;
do $$
begin
  if (select count(*) from public.run_daily) <> 1
     or (select count from public.run_daily where mode = 'assault') <> 3 then
    raise exception 'FAIL (#6027): re-applying 0108 changed the counts';
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'run_daily') then
    raise exception 'FAIL (#6027): re-applying 0108 left a policy on run_daily';
  end if;
  raise notice 'OK (#6027): 0108 re-applies over its own counts and changes none';
end $$;
rollback;

\echo '=== ALL CHECKS RAN ==='
