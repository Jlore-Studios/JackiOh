-- Amplify only (#9323): what stands in for Supabase's `auth.users` and `auth.uid()`. The migration runner
-- applies it before 0001 when DATABASE_KIND is `amplify`, and never on Supabase.
--
-- Amplify keeps its users in `auth."user"`, whose ids are text: an imported player's is the uuid they had,
-- a new player's is 32 characters that are no uuid. It lets us add no trigger there. So each account has a
-- row here that pairs Amplify's id with a uuid of ours, and every table, key, trigger and function the
-- migrations make for `auth.users` is made for this table instead (`db::kind`).
--
-- The server writes a row the first time it sees a signed-in account, and 0001's trigger then makes the
-- profile. Deleting the account in Amplify deletes the row through the key below, and 0032's trigger then
-- deletes the profile.

create schema if not exists app;

create table app.auth_users (
  id                 uuid primary key default gen_random_uuid(),
  auth_id            text not null unique references auth."user"(id) on delete cascade,
  email              text,
  email_confirmed_at timestamptz
);

comment on table app.auth_users is
  'Amplify only (#9323): one row per account, pairing Amplify''s text id (auth_id) with the uuid every other table uses.';

-- RLS on and no policy: only the owner, which bypasses it, and roles that do may read an address.
alter table app.auth_users enable row level security;

-- Whose call this is, as our uuid, for both kinds of caller:
--   * the server signs in as `amplify_admin` and names the profile it acts for in `app.profile_id`, which is
--     already our uuid (`pg::begin`, `pg::run_as`);
--   * a client reaches the database only through Amplify's data API, whose own login says who is signed in
--     by Amplify's id, and only the table above turns that into ours.
-- `session_user` tells them apart: `set role` and SECURITY DEFINER leave it alone, so a client that managed
-- to set `app.profile_id` would still be known by Amplify's id and nothing else.
--
-- SECURITY DEFINER: a policy runs it as `authenticated`, which may not read app.auth_users.
create function app.auth_uid()
returns uuid
language sql
stable
security definer
set search_path = ''
as $$
  select case
    when session_user = 'amplify_admin' then nullif(current_setting('app.profile_id', true), '')::uuid
    else (select u.id from app.auth_users u where u.auth_id = auth.uid())
  end;
$$;

revoke all on function app.auth_uid() from public;
grant execute on function app.auth_uid() to authenticated, service_role;
