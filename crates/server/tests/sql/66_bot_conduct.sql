-- Bot conduct (migration 0118, SPEC §9.14; R7859005; issue #7859). Runs after 65_bot_tokens.sql; profiles
-- 1 and 2 (11111111-…, 22222222-…) are active by then (03 activated them). One row per match, home seat and
-- token, its counts never negative, the server's alone. The client's refusal on bot_conduct is also
-- 02_rls_as_client.sql's CHECK 3, with the other server-only tables.
\set ON_ERROR_STOP on

-- Same rules as 01-65: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R7859005: public.bot_conduct has RLS on, its columns, one row per (match, seat, token), and no policy or client privilege ###'
do $$
declare
  v_text text;
  op     text;
  who    text;
  wrong  text[] := array[]::text[];
begin
  if not exists (select 1 from pg_class where oid = 'public.bot_conduct'::regclass and relrowsecurity) then
    raise exception 'FAIL (R7859005): public.bot_conduct has no row level security';
  end if;

  select string_agg(format('%s %s %s', column_name, data_type, is_nullable), ', ' order by ordinal_position)
    into v_text
    from information_schema.columns
   where table_schema = 'public' and table_name = 'bot_conduct';
  -- 0119 (R7860000) widened the table; 67_bot_standing.sql checks its columns.
  if v_text is distinct from 'match_id uuid NO, seat text NO, token_id uuid NO, refused integer NO, '
                             'too_fast integer NO, expired integer NO, malformed integer NO, recorded_at bigint NO, '
                             'actions_sent integer NO, turns integer NO, clock_turns integer NO, idle_turns integer NO, '
                             'ending text YES, ended_turn integer YES, vs_person boolean NO, objected boolean NO' then
    raise exception 'FAIL (R7859005): public.bot_conduct has the columns [%]', coalesce(v_text, '(none)');
  end if;

  select string_agg(a.attname, ', ' order by k.ord) into v_text
    from pg_constraint c
    cross join lateral unnest(c.conkey) with ordinality as k(attnum, ord)
    join pg_attribute a on a.attrelid = c.conrelid and a.attnum = k.attnum
   where c.conrelid = 'public.bot_conduct'::regclass and c.contype = 'p';
  if v_text is distinct from 'match_id, seat, token_id' then
    raise exception 'FAIL (R7859005): the primary key is (%), expected (match_id, seat, token_id)', coalesce(v_text, 'none');
  end if;

  -- The match is a foreign key (cascading); the token is none, so a revoked token's rows stay.
  select string_agg(format('%s -> %s (%s)', a.attname, c.confrelid::regclass, c.confdeltype), ', ') into v_text
    from pg_constraint c
    join pg_attribute a on a.attrelid = c.conrelid and a.attnum = any(c.conkey)
   where c.conrelid = 'public.bot_conduct'::regclass and c.contype = 'f';
  if v_text is distinct from 'match_id -> matches (c)' then
    raise exception 'FAIL (R7859005): bot_conduct''s foreign keys are [%], expected only match_id -> matches on delete cascade',
      coalesce(v_text, '(none)');
  end if;

  if not exists (select 1 from pg_indexes where schemaname = 'public' and tablename = 'bot_conduct'
                    and indexname = 'bot_conduct_token_idx'
                    and indexdef like '%(token_id, recorded_at DESC)%') then
    raise exception 'FAIL (R7859005): no index on bot_conduct (token_id, recorded_at desc)';
  end if;

  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'bot_conduct') then
    raise exception 'FAIL (R7859005): bot_conduct has a policy, so a client could reach it';
  end if;
  foreach who in array array['authenticated', 'anon'] loop
    foreach op in array array['SELECT', 'INSERT', 'UPDATE', 'DELETE', 'TRUNCATE', 'REFERENCES', 'TRIGGER'] loop
      if has_table_privilege(who, 'public.bot_conduct', op) then
        wrong := wrong || format('%s %s', who, op);
      end if;
    end loop;
  end loop;
  if cardinality(wrong) > 0 then
    raise exception 'FAIL (R7859005): a client holds [%] on bot_conduct', array_to_string(wrong, ', ');
  end if;
  raise notice 'OK (R7859005): bot_conduct has RLS on, its columns and keys, its index, and no policy or client privilege';
end $$;

\echo '### R7859005: the checks refuse a seat no match has and a negative count, the key one row per (match, seat, token), and a voided match takes its rows ###'
begin;
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, started_at, ceiling_at)
values ('e7859005-0000-4000-8000-000000000001', 'live', 'seed-7859',
        '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222',
        '[]', '[]', 'core-1', now(), now() + interval '1 hour');
insert into public.bot_conduct (match_id, seat, token_id, refused, too_fast, expired, malformed, recorded_at)
values ('e7859005-0000-4000-8000-000000000001', 'p1', 'b7859005-0000-4000-8000-000000000001', 1, 2, 3, 4, 10);

do $$
declare
  -- [what, seat, refused, too_fast, expired, malformed]. Each breaks one of 0118's checks and nothing else.
  breaks constant text[][] := array[
    ['a seat no 1v1 match has', 'p3', '0', '0', '0', '0'],
    ['a negative refused', 'p2', '-1', '0', '0', '0'],
    ['a negative too_fast', 'p2', '0', '-1', '0', '0'],
    ['a negative expired', 'p2', '0', '0', '-1', '0'],
    ['a negative malformed', 'p2', '0', '0', '0', '-1']];
  i int;
begin
  for i in 1 .. array_length(breaks, 1) loop
    begin
      insert into public.bot_conduct (match_id, seat, token_id, refused, too_fast, expired, malformed, recorded_at)
      values ('e7859005-0000-4000-8000-000000000001', breaks[i][2], 'b7859005-0000-4000-8000-000000000002',
              breaks[i][3]::int, breaks[i][4]::int, breaks[i][5]::int, breaks[i][6]::int, 10);
      raise exception 'FAIL (R7859005): bot_conduct took %', breaks[i][1];
    exception when check_violation then
      raise notice 'OK (R7859005): bot_conduct refuses % (%)', breaks[i][1], sqlstate;
    end;
  end loop;

  begin
    insert into public.bot_conduct (match_id, seat, token_id, recorded_at)
    values ('e7859005-0000-4000-8000-000000000001', 'p1', 'b7859005-0000-4000-8000-000000000001', 11);
    raise exception 'FAIL (R7859005): two rows took one (match, seat, token)';
  exception when unique_violation then
    raise notice 'OK (R7859005): one row per (match, seat, token)';
  end;

  begin
    insert into public.bot_conduct (match_id, seat, token_id, recorded_at)
    values ('e7859005-0000-4000-8000-0000000000ff', 'p1', 'b7859005-0000-4000-8000-000000000001', 11);
    raise exception 'FAIL (R7859005): a row named no match';
  exception when foreign_key_violation then
    raise notice 'OK (R7859005): a row names a match';
  end;

  -- Vacuity guard: the same key on the other seat, or another token, is a row of its own, and the counts
  -- default to 0.
  insert into public.bot_conduct (match_id, seat, token_id, recorded_at)
  values ('e7859005-0000-4000-8000-000000000001', 'p2', 'b7859005-0000-4000-8000-000000000001', 12),
         ('e7859005-0000-4000-8000-000000000001', 'p1', 'b7859005-0000-4000-8000-000000000002', 12);
  if (select count(*) from public.bot_conduct where match_id = 'e7859005-0000-4000-8000-000000000001'
        and refused = 0 and too_fast = 0 and expired = 0 and malformed = 0) <> 2 then
    raise exception 'FAIL (R7859005): another seat or token is not a row of its own with counts of 0';
  end if;

  delete from public.matches where id = 'e7859005-0000-4000-8000-000000000001';
  if exists (select 1 from public.bot_conduct where match_id = 'e7859005-0000-4000-8000-000000000001') then
    raise exception 'FAIL (R7859005): a deleted match left its conduct rows';
  end if;
  raise notice 'OK (R7859005): another seat or token is its own row, and a deleted match takes its rows';
end $$;
rollback;

\echo '### R7859005: neither anon nor authenticated reads or writes a row ###'
begin;
set local role authenticated;
select set_config('request.jwt.claim.sub', '11111111-1111-1111-1111-111111111111', true);
do $$
declare
  probe text;
  probes constant text[][] := array[
    ['SELECT', $q$select count(*) from public.bot_conduct$q$],
    ['INSERT', $q$insert into public.bot_conduct (match_id, seat, token_id, recorded_at)
                  values ('e7859005-0000-4000-8000-000000000002', 'p1',
                          'b7859005-0000-4000-8000-000000000003', 1)$q$],
    ['UPDATE', $q$update public.bot_conduct set refused = 0$q$],
    ['DELETE', $q$delete from public.bot_conduct$q$]];
  i int;
begin
  if current_user <> 'authenticated' then
    raise exception 'FAIL (R7859005): running as %, not authenticated', current_user;
  end if;
  for i in 1 .. array_length(probes, 1) loop
    probe := probes[i][1];
    begin
      execute probes[i][2];
      raise exception 'FAIL (R7859005): an authenticated % on public.bot_conduct succeeded', probe;
    exception
      when insufficient_privilege then
        raise notice 'OK (R7859005): an authenticated % on public.bot_conduct is refused (%)', probe, sqlstate;
      when others then
        if sqlerrm like 'FAIL%' then raise; end if;
        raise exception 'FAIL (R7859005): % raised "%" (%), not insufficient_privilege', probe, sqlerrm, sqlstate;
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
    raise exception 'FAIL (R7859005): running as %, not anon', current_user;
  end if;
  begin
    select count(*) into n from public.bot_conduct;
    raise exception 'FAIL (R7859005): anon read public.bot_conduct';
  exception when insufficient_privilege then
    raise notice 'OK (R7859005): anon reads no conduct';
  end;
  begin
    insert into public.bot_conduct (match_id, seat, token_id, recorded_at)
    values ('e7859005-0000-4000-8000-000000000002', 'p1', 'b7859005-0000-4000-8000-000000000003', 1);
    raise exception 'FAIL (R7859005): anon wrote public.bot_conduct';
  exception when insufficient_privilege then
    raise notice 'OK (R7859005): anon writes no conduct';
  end;
end $$;
reset role;
rollback;
