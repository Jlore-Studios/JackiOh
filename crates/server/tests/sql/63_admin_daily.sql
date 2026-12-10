-- The dev dashboard's figures by UTC day (migration 0111, R6026000; issue #6026). Runs after
-- 62_run_daily.sql. The client's refusal on admin_daily is also 02_rls_as_client.sql's CHECK 3, with the
-- other server-only tables.
\set ON_ERROR_STOP on

-- Same rules as 01-62: every check raises on failure (`raise exception 'FAIL (…): …'`), every expected
-- refusal is matched on its sqlstate, and every block that writes runs inside a transaction that is
-- rolled back. Each heading names the issue this file proves, as `### R6026000: … ###`.

\echo '### R6026000: public.admin_daily holds one row a day, no account, and is the server''s alone ###'
do $$
declare
  v_text text;
  op     text;
  who    text;
  wrong  text[] := array[]::text[];
begin
  if not exists (select 1 from pg_class where oid = 'public.admin_daily'::regclass and relrowsecurity) then
    raise exception 'FAIL (#6026): public.admin_daily has no row level security';
  end if;

  select string_agg(format('%s %s %s', column_name, data_type, is_nullable), ', ' order by ordinal_position)
    into v_text
    from information_schema.columns
   where table_schema = 'public' and table_name = 'admin_daily';
  if v_text is distinct from 'day date NO, figures jsonb NO, built_at timestamp with time zone NO' then
    raise exception 'FAIL (#6026): public.admin_daily has the columns [%]', coalesce(v_text, '(none)');
  end if;

  select string_agg(a.attname, ', ' order by k.ord) into v_text
    from pg_constraint c
    cross join lateral unnest(c.conkey) with ordinality as k(attnum, ord)
    join pg_attribute a on a.attrelid = c.conrelid and a.attnum = k.attnum
   where c.conrelid = 'public.admin_daily'::regclass and c.contype = 'p';
  if v_text is distinct from 'day' then
    raise exception 'FAIL (#6026): the primary key is (%), expected (day)', coalesce(v_text, 'none');
  end if;

  if exists (select 1 from pg_constraint where conrelid = 'public.admin_daily'::regclass and contype = 'f') then
    raise exception 'FAIL (#6026): admin_daily has a foreign key, so a row would be someone''s';
  end if;

  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'admin_daily') then
    raise exception 'FAIL (#6026): admin_daily has a policy, so a client could reach it';
  end if;
  foreach who in array array['authenticated', 'anon'] loop
    foreach op in array array['SELECT', 'INSERT', 'UPDATE', 'DELETE', 'TRUNCATE', 'REFERENCES', 'TRIGGER'] loop
      if has_table_privilege(who, 'public.admin_daily', op) then
        wrong := wrong || format('%s %s', who, op);
      end if;
    end loop;
  end loop;
  if cardinality(wrong) > 0 then
    raise exception 'FAIL (#6026): a client holds [%] on admin_daily', array_to_string(wrong, ', ');
  end if;
  raise notice 'OK (#6026): admin_daily has RLS on, its columns, one row a day, no foreign key, and no policy or client privilege';
end $$;

\echo '### R6026000: a day''s reads each have an index leading with their time column, the ledgers'' partial on not dev ###'
do $$
declare
  -- [index, its definition as pg_indexes shows it].
  wanted constant text[][] := array[
    ['jlore_grants_at_idx', 'CREATE INDEX jlore_grants_at_idx ON public.jlore_grants USING btree (at) WHERE (NOT dev)'],
    ['inventory_grants_pack_open_at_idx',
     'CREATE INDEX inventory_grants_pack_open_at_idx ON public.inventory_grants USING btree (at) WHERE ((reason = ''pack_open''::text) AND (NOT dev))'],
    ['cosmetic_grants_at_idx', 'CREATE INDEX cosmetic_grants_at_idx ON public.cosmetic_grants USING btree (at) WHERE (NOT dev)'],
    ['profiles_human_created_at_idx',
     'CREATE INDEX profiles_human_created_at_idx ON public.profiles USING btree (created_at) WHERE (kind = ''human''::text)']];
  v_def text;
  i     int;
begin
  for i in 1 .. array_length(wanted, 1) loop
    select indexdef into v_def from pg_indexes where schemaname = 'public' and indexname = wanted[i][1];
    if v_def is distinct from wanted[i][2] then
      raise exception 'FAIL (#6026): % is [%], expected [%]', wanted[i][1], coalesce(v_def, 'missing'), wanted[i][2];
    end if;
  end loop;
  raise notice 'OK (#6026): the % indexes a day''s build seeks are there', array_length(wanted, 1);
end $$;

\echo '### R6026000: the figures are an object, and the store''s upsert merges a rebuild into the day''s row ###'
begin;
do $$
declare
  d constant date := date '1970-01-11';
  v_figures jsonb;
begin
  begin
    insert into public.admin_daily (day, figures, built_at) values (d, '[]', now());
    raise exception 'FAIL (#6026): the schema took figures that are no object';
  exception
    when check_violation then null;
  end;

  insert into public.admin_daily (day, figures, built_at)
  values (d, '{"peaks": {"online": 3}, "games": {"total": 1}}', to_timestamp(1));
  begin
    insert into public.admin_daily (day, figures, built_at) values (d, '{}', now());
    raise exception 'FAIL (#6026): a second row for one day was taken';
  exception
    when unique_violation then null;
  end;

  -- The store's put (src/admin/daily.rs): each group replaced whole, the others kept.
  insert into public.admin_daily as kept (day, figures, built_at)
  values (d, '{"games": {"total": 2, "ranked": 0}}', to_timestamp(2))
  on conflict (day) do update set figures = kept.figures || excluded.figures, built_at = excluded.built_at;
  select figures into v_figures from public.admin_daily where day = d;
  if v_figures is distinct from '{"peaks": {"online": 3}, "games": {"total": 2, "ranked": 0}}'::jsonb then
    raise exception 'FAIL (#6026): the upsert left [%]', v_figures;
  end if;
  if (select built_at from public.admin_daily where day = d) <> to_timestamp(2) then
    raise exception 'FAIL (#6026): the upsert did not move built_at';
  end if;
  raise notice 'OK (#6026): figures are an object, one row a day, and a rebuild replaces its groups and keeps the rest';
end $$;
rollback;

\echo '### R6026000: 0111 re-applies over rows of its own and changes none ###'
begin;
insert into public.admin_daily (day, figures, built_at) values (date '1970-01-11', '{"games": {"total": 5}}', to_timestamp(5));
set local client_min_messages = warning;
\i /tmp/0111_admin_daily.sql
set local client_min_messages = notice;
do $$
begin
  if (select count(*) from public.admin_daily) <> 1
     or (select figures from public.admin_daily) is distinct from '{"games": {"total": 5}}'::jsonb then
    raise exception 'FAIL (#6026): re-applying 0111 changed the rows';
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'admin_daily') then
    raise exception 'FAIL (#6026): re-applying 0111 left a policy on admin_daily';
  end if;
  raise notice 'OK (#6026): 0111 re-applies over its own rows and changes none';
end $$;
rollback;

\echo '=== ALL CHECKS RAN ==='
