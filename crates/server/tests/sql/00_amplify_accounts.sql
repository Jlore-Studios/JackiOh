-- For the tests alone (#9323): lets a test write `auth.users (id, email, email_confirmed_at)` for both
-- databases. On Amplify the name reaches it as `app.auth_users`, whose `auth_id` names an account the test
-- did not make, so this makes one, as a new player's is: 32 characters that are no uuid. A test of an
-- imported player names its `auth_id` itself, the uuid it had. Applied after 0000_auth_users.sql, by the
-- superuser. It gives the tests' login no right the real one lacks.
create or replace function stub.make_account()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
begin
  if new.auth_id is null then
    -- `z` is no hex digit, so no uuid cast ever takes it.
    new.auth_id := 'z' || substr(md5(new.id::text), 1, 31);
    insert into auth."user" (id, name, email, "emailVerified")
    values (new.auth_id, 'test', new.auth_id || '@test.invalid', new.email_confirmed_at is not null)
    on conflict (id) do nothing;
  end if;
  return new;
end $$;
create trigger stub_make_account before insert on app.auth_users
  for each row execute function stub.make_account();

-- The SQL suites sign a client in as a profile by its uuid, in the setting Supabase's auth.uid() reads here.
-- Amplify's data API names the account by its own id, among the token's claims, so run.sh has each write
-- `request.jwt.claims` with this: the account's id for one of our uuids, anything else as given.
create or replace function stub.signed_in_as(who text)
returns text
language sql
stable
security definer
set search_path = ''
as $$
  select case when who = '' then '' else jsonb_build_object('sub',
    coalesce((select u.auth_id from app.auth_users u where u.id::text = who), who))::text end;
$$;
grant usage on schema stub to public;
grant execute on function stub.signed_in_as(text) to public;
