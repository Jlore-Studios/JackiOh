-- §9.4, migration 0148 (R10417000, R10417004, #10417): a device account is named Guest#n and stays apart from
-- people's names, its key is stored as a hash only, one key opens one account, no client role reaches the table,
-- and it goes with its profile.
\set ON_ERROR_STOP on

\echo '### R10417000: device accounts ###'
begin;
insert into public.profiles (id, kind, status) values
  ('10417000-0000-4000-8000-000000000001', 'device', 'pending'),
  ('10417000-0000-4000-8000-000000000002', 'device', 'pending');
insert into public.device_accounts (profile_id, key_hash, created_at, last_used_at) values
  ('10417000-0000-4000-8000-000000000001', repeat('a', 64), 1, 1);
do $$
declare
  r text;
  v_names text[];
begin
  select array_agg(username_base || '#' || username_tag order by id) into v_names
    from public.profiles where kind = 'device';
  if v_names is distinct from array['Guest#1', 'Guest#2'] then
    raise exception 'FAIL (R10417000): device accounts are named %', v_names;
  end if;

  insert into auth.users (id, email, email_confirmed_at)
  values ('10417000-0000-4000-8000-000000000003', 'person@example.test', now());
  if not exists (select 1 from public.profiles
                  where id = '10417000-0000-4000-8000-000000000003' and kind = 'human' and username_key = 'player') then
    raise exception 'FAIL (R10417000): a person who signs up is not named Player#n';
  end if;

  begin
    insert into public.device_accounts (profile_id, key_hash, created_at, last_used_at)
    values ('10417000-0000-4000-8000-000000000002', 'jkd_a-key-itself', 1, 1);
    raise exception 'FAIL (R10417000): a key was stored that is not a hash';
  exception when check_violation then null;
  end;
  begin
    insert into public.device_accounts (profile_id, key_hash, created_at, last_used_at)
    values ('10417000-0000-4000-8000-000000000002', repeat('a', 64), 1, 1);
    raise exception 'FAIL (R10417000): one key opens two accounts';
  exception when unique_violation then null;
  end;

  foreach r in array array['anon', 'authenticated'] loop
    if has_table_privilege(r, 'public.device_accounts', 'select, insert, update, delete') then
      raise exception 'FAIL (R10417000): % can reach device_accounts', r;
    end if;
  end loop;

  delete from public.profiles where id = '10417000-0000-4000-8000-000000000001';
  if exists (select 1 from public.device_accounts) then
    raise exception 'FAIL (R10417004): a deleted profile leaves its key';
  end if;
  raise notice 'OK (R10417000, R10417004): named, hashed, server-only and gone with its profile';
end $$;
rollback;
