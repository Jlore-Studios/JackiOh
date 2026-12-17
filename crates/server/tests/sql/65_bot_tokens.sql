-- Bot tokens (migration 0117, SPEC §9.14; R7858000, R7858004; issue #7858). Runs after 64_formats.sql;
-- profiles 1 and 2 (11111111-…, 22222222-…) are active by then (03 activated them). An owner reads their
-- own tokens but never a hash, no client writes one, a ban revokes every live token, and every stamped
-- ledger takes its token id from the transaction's jackioh.bot_token_id.
\set ON_ERROR_STOP on

-- Same rules as 01-64: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R7858000: an owner reads only their own tokens, never token_hash or last_ip_hash (RLS) ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b7858000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111', 'mine',
        repeat('a', 64), array['account:read'], 1, 9999999999999),
       ('b7858000-0000-4000-8000-000000000002', '22222222-2222-2222-2222-222222222222', 'theirs',
        repeat('b', 64), array['account:read'], 1, 9999999999999);

do $$
begin
  begin
    insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
    values ('b7858000-0000-4000-8000-000000000003', '11111111-1111-1111-1111-111111111111', 'dup',
            repeat('a', 64), array['account:read'], 1, 2);
    raise exception 'FAIL (R7858000): two tokens took one hash';
  exception when unique_violation then
    null;
  end;
  begin
    insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
    values ('b7858000-0000-4000-8000-000000000004', '11111111-1111-1111-1111-111111111111', 'none',
            repeat('c', 64), array[]::text[], 1, 2);
    raise exception 'FAIL (R7858000): a token took no scope';
  exception when check_violation then
    null;
  end;
  begin
    insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
    values ('b7858000-0000-4000-8000-000000000005', '11111111-1111-1111-1111-111111111111', 'plain',
            'jkb_not_a_hash', array['account:read'], 1, 2);
    raise exception 'FAIL (R7858000): a token row took a token where its hash goes';
  exception when check_violation then
    null;
  end;
  raise notice 'OK (R7858000): a hash is unique and a hash, and a token holds a scope';
end $$;

set local role authenticated;
select set_config('request.jwt.claim.sub', '11111111-1111-1111-1111-111111111111', true);
do $$
declare
  seen  text;
  probe text;
  probes constant text[][] := array[
    ['token_hash', $q$select token_hash from public.bot_tokens$q$],
    ['last_ip_hash', $q$select last_ip_hash from public.bot_tokens$q$],
    ['INSERT', $q$insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
                  values ('b7858000-0000-4000-8000-000000000006', '11111111-1111-1111-1111-111111111111',
                          'forged', repeat('d', 64), array['account:read'], 1, 2)$q$],
    ['UPDATE', $q$update public.bot_tokens set revoked_at = null$q$],
    ['DELETE', $q$delete from public.bot_tokens$q$]];
  i int;
begin
  if current_user <> 'authenticated' then
    raise exception 'FAIL (R7858000): running as %, not authenticated', current_user;
  end if;
  select string_agg(name, ', ' order by name) into seen from public.bot_tokens;
  if seen is distinct from 'mine' then
    raise exception 'FAIL (R7858000): profile 1 reads the tokens [%], expected only its own', coalesce(seen, '(none)');
  end if;
  for i in 1 .. array_length(probes, 1) loop
    probe := probes[i][1];
    begin
      execute probes[i][2];
      raise exception 'FAIL (R7858000): an authenticated % on public.bot_tokens succeeded', probe;
    exception
      when insufficient_privilege then
        raise notice 'OK (R7858000): an authenticated % on public.bot_tokens is refused (%)', probe, sqlstate;
      when others then
        if sqlerrm like 'FAIL%' then raise; end if;
        raise exception 'FAIL (R7858000): % raised "%" (%), not insufficient_privilege', probe, sqlerrm, sqlstate;
    end;
  end loop;
end $$;
reset role;

set local role anon;
do $$
declare
  n bigint;
begin
  begin
    select count(*) into n from public.bot_tokens;
    raise exception 'FAIL (R7858000): anon read public.bot_tokens';
  exception when insufficient_privilege then
    raise notice 'OK (R7858000): anon reads no token';
  end;
end $$;
reset role;
rollback;

\echo '### R7858004: a ban revokes every live token, and an earlier revoke stands ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at, revoked_at)
values ('b7858004-0000-4000-8000-000000000001', '22222222-2222-2222-2222-222222222222', 'live',
        repeat('e', 64), array['account:read'], 1, 9999999999999, null),
       ('b7858004-0000-4000-8000-000000000002', '22222222-2222-2222-2222-222222222222', 'old',
        repeat('f', 64), array['account:read'], 1, 9999999999999, 5),
       ('b7858004-0000-4000-8000-000000000003', '11111111-1111-1111-1111-111111111111', 'bystander',
        repeat('0', 64), array['account:read'], 1, 9999999999999, null);
update public.profiles set status = 'banned' where id = '22222222-2222-2222-2222-222222222222';
do $$
begin
  if (select revoked_at from public.bot_tokens where name = 'live') is null then
    raise exception 'FAIL (R7858004): a ban left a live token unrevoked';
  end if;
  if (select revoked_at from public.bot_tokens where name = 'old') is distinct from 5 then
    raise exception 'FAIL (R7858004): a ban rewrote an earlier revoke';
  end if;
  if (select revoked_at from public.bot_tokens where name = 'bystander') is not null then
    raise exception 'FAIL (R7858004): a ban revoked another account''s token';
  end if;
  raise notice 'OK (R7858004): a ban revokes every live token of its account, and only those';
end $$;
rollback;

\echo '### R7858000: every stamped ledger takes its token id from jackioh.bot_token_id ###'
do $$
declare
  ledgers constant text[] := array['collection_grants', 'jlore_grants', 'inventory_grants',
                                   'economy_counter_grants', 'set_track_grants', 'quest_grants',
                                   'cosmetic_grants', 'news_claims', 'rating_grants', 'fleet_track_grants',
                                   'admin_actions'];
  tbl text;
  fallback text;
begin
  foreach tbl in array ledgers loop
    select column_default into fallback from information_schema.columns
     where table_schema = 'public' and table_name = tbl and column_name = 'bot_token_id' and data_type = 'uuid';
    if fallback is null or fallback not like '%jackioh.bot_token_id%' then
      raise exception 'FAIL (R7858000): public.%.bot_token_id is missing or not filled from the setting (%)',
        tbl, coalesce(fallback, '(no column)');
    end if;
  end loop;
  raise notice 'OK (R7858000): % ledgers record the token behind a row', cardinality(ledgers);
end $$;

begin;
select set_config('jackioh.bot_token_id', 'b7858000-0000-4000-8000-0000000000aa', true);
insert into public.jlore_grants (profile_id, delta, reason, ref, dev, at)
values ('11111111-1111-1111-1111-111111111111', 1, 'dev', null, true, to_timestamp(1));
select set_config('jackioh.bot_token_id', '', true);
insert into public.jlore_grants (profile_id, delta, reason, ref, dev, at)
values ('11111111-1111-1111-1111-111111111111', 1, 'dev', null, true, to_timestamp(2));
do $$
begin
  if (select bot_token_id::text from public.jlore_grants
       where profile_id = '11111111-1111-1111-1111-111111111111' and at = to_timestamp(1))
     is distinct from 'b7858000-0000-4000-8000-0000000000aa' then
    raise exception 'FAIL (R7858000): a stamped transaction''s ledger row lost its token id';
  end if;
  if (select bot_token_id from public.jlore_grants
       where profile_id = '11111111-1111-1111-1111-111111111111' and at = to_timestamp(2)) is not null then
    raise exception 'FAIL (R7858000): an unstamped ledger row names a token';
  end if;
  raise notice 'OK (R7858000): a stamped row records its token, an unstamped one none';
end $$;
rollback;
