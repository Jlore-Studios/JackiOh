-- Bot standing (migration 0119, SPEC §9.14, Conduct; R7860000, R7860010, R7860012, R7860019; issue #7860).
-- Runs after 66_bot_conduct.sql; profiles 1 and 2 (11111111-…, 22222222-…) are active by then (03 activated
-- them). bot_conduct's new columns and their checks, bot_tokens' standing columns and their checks (none
-- readable by the owner), bot_hour_counts the server's alone, and the feed's new kind. The client's refusal
-- on bot_hour_counts is also 02_rls_as_client.sql's CHECK 3, with the other server-only tables.
\set ON_ERROR_STOP on

-- Same rules as 01-66: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R7860010: public.bot_hour_counts has RLS on, its columns, one row per (token, hour), and no policy or client privilege ###'
do $$
declare
  v_text text;
  op     text;
  who    text;
  wrong  text[] := array[]::text[];
begin
  if not exists (select 1 from pg_class where oid = 'public.bot_hour_counts'::regclass and relrowsecurity) then
    raise exception 'FAIL (R7860010): public.bot_hour_counts has no row level security';
  end if;
  select string_agg(format('%s %s %s', column_name, data_type, is_nullable), ', ' order by ordinal_position)
    into v_text
    from information_schema.columns
   where table_schema = 'public' and table_name = 'bot_hour_counts';
  if v_text is distinct from 'token_id uuid NO, hour_start bigint NO, refusals integer NO, queue_churn integer NO' then
    raise exception 'FAIL (R7860010): public.bot_hour_counts has the columns [%]', coalesce(v_text, '(none)');
  end if;
  select string_agg(a.attname, ', ' order by k.ord) into v_text
    from pg_constraint c
    cross join lateral unnest(c.conkey) with ordinality as k(attnum, ord)
    join pg_attribute a on a.attrelid = c.conrelid and a.attnum = k.attnum
   where c.conrelid = 'public.bot_hour_counts'::regclass and c.contype = 'p';
  if v_text is distinct from 'token_id, hour_start' then
    raise exception 'FAIL (R7860010): the primary key is (%), expected (token_id, hour_start)', coalesce(v_text, 'none');
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'bot_hour_counts') then
    raise exception 'FAIL (R7860010): bot_hour_counts has a policy, so a client could reach it';
  end if;
  foreach who in array array['authenticated', 'anon'] loop
    foreach op in array array['SELECT', 'INSERT', 'UPDATE', 'DELETE', 'TRUNCATE', 'REFERENCES', 'TRIGGER'] loop
      if has_table_privilege(who, 'public.bot_hour_counts', op) then
        wrong := wrong || format('%s %s', who, op);
      end if;
    end loop;
  end loop;
  if cardinality(wrong) > 0 then
    raise exception 'FAIL (R7860010): a client holds [%] on bot_hour_counts', array_to_string(wrong, ', ');
  end if;
  raise notice 'OK (R7860010): bot_hour_counts has RLS on, its columns and key, and no policy or client privilege';
end $$;

\echo '### R7860012: bot_tokens keeps strikes, a suspension''s end, the standing''s start and its reasons, none of them the owner''s to read ###'
do $$
declare
  col text;
begin
  foreach col in array array['strikes', 'suspended_until', 'standing_since', 'standing_reasons'] loop
    if not exists (select 1 from information_schema.columns
                    where table_schema = 'public' and table_name = 'bot_tokens' and column_name = col) then
      raise exception 'FAIL (R7860012): bot_tokens has no column %', col;
    end if;
    if has_column_privilege('authenticated', 'public.bot_tokens', col, 'SELECT') then
      raise exception 'FAIL (R7860012): the owner may read bot_tokens.%', col;
    end if;
  end loop;
  -- Vacuity guard: the owner still reads the standing itself, as 0117 granted.
  if not has_column_privilege('authenticated', 'public.bot_tokens', 'standing', 'SELECT') then
    raise exception 'FAIL (R7860012): the owner lost the read of bot_tokens.standing';
  end if;
  raise notice 'OK (R7860012): bot_tokens'' standing columns are the server''s alone';
end $$;

\echo '### R7860000, R7860012, R7860019: the checks refuse a standing, an ending and a count outside their sets, and the feed takes a botStanding row ###'
begin;
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, started_at, ceiling_at)
values ('e7860000-0000-4000-8000-000000000001', 'live', 'seed-7860',
        '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222',
        '[]', '[]', 'core-1', now(), now() + interval '1 hour');
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b7860000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111', 'runner',
        repeat('a', 64), array['play:ranked'], 1, 9000000000000);

do $$
declare
  each_standing text;
  i int;
  -- [what, column, value]: each breaks one of 0119's bot_conduct checks and nothing else.
  breaks constant text[][] := array[
    ['an ending outside the five', 'ending', 'quit'],
    ['a negative actions_sent', 'actions_sent', '-1'],
    ['a negative turns', 'turns', '-1'],
    ['a negative clock_turns', 'clock_turns', '-1'],
    ['a negative idle_turns', 'idle_turns', '-1'],
    ['a negative ended_turn', 'ended_turn', '-1']];
begin
  -- Vacuity guard: a row with every new column in range is taken, its flags off by default.
  insert into public.bot_conduct (match_id, seat, token_id, recorded_at, actions_sent, turns, clock_turns,
                                  idle_turns, ending, ended_turn)
  values ('e7860000-0000-4000-8000-000000000001', 'p1', 'b7860000-0000-4000-8000-000000000001', 10,
          40, 10, 1, 2, 'loss', 12);
  if (select count(*) from public.bot_conduct
       where token_id = 'b7860000-0000-4000-8000-000000000001' and not vs_person and not objected) <> 1 then
    raise exception 'FAIL (R7860000): a row in range was not taken with its flags off';
  end if;
  for i in 1 .. array_length(breaks, 1) loop
    begin
      execute format(
        'insert into public.bot_conduct (match_id, seat, token_id, recorded_at, %I) values ($1, $2, $3, 11, $4%s)',
        breaks[i][2], case when breaks[i][2] = 'ending' then '' else '::int' end)
        using 'e7860000-0000-4000-8000-000000000001'::uuid, 'p2',
              'b7860000-0000-4000-8000-000000000001'::uuid, breaks[i][3];
      raise exception 'FAIL (R7860000): bot_conduct took %', breaks[i][1];
    exception when check_violation then
      raise notice 'OK (R7860000): bot_conduct refuses % (%)', breaks[i][1], sqlstate;
    end;
  end loop;

  foreach each_standing in array array['probation', 'good', 'watch', 'throttled', 'suspended', 'disabled'] loop
    update public.bot_tokens set standing = each_standing where id = 'b7860000-0000-4000-8000-000000000001';
  end loop;
  begin
    update public.bot_tokens set standing = 'banned' where id = 'b7860000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7860012): bot_tokens took the standing "banned"';
  exception when check_violation then
    raise notice 'OK (R7860012): a standing outside the six is refused';
  end;
  begin
    update public.bot_tokens set strikes = -1 where id = 'b7860000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7860012): bot_tokens took negative strikes';
  exception when check_violation then
    raise notice 'OK (R7860012): negative strikes are refused';
  end;

  begin
    insert into public.bot_hour_counts (token_id, hour_start, refusals) values
      ('b7860000-0000-4000-8000-000000000001', 0, -1);
    raise exception 'FAIL (R7860010): bot_hour_counts took a negative count';
  exception when check_violation then
    raise notice 'OK (R7860010): bot_hour_counts refuses a negative count';
  end;

  insert into public.notifications (profile_id, kind, subject, payload, created_at)
  values ('11111111-1111-1111-1111-111111111111', 'botStanding', 'b7860000-0000-4000-8000-000000000001',
          '{"standing": "throttled"}', 1);
  if (select count(*) from public.notifications where kind = 'botStanding' and actor_id is null) <> 1 then
    raise exception 'FAIL (R7860019): the feed did not take an actor-less botStanding row';
  end if;
  raise notice 'OK (R7860000, R7860012, R7860019): the new checks hold and the feed takes botStanding';
end $$;
rollback;
