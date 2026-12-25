-- #9323: Amplify alone. An account whose id is no uuid gets a uuid of ours, a profile, and nothing left when
-- it is deleted; the server and a client each see the right profile; and no client role reads the accounts. On Supabase there is no such table and nothing runs.
\set ON_ERROR_STOP on
select to_regclass('app.auth_users') is not null as amplify \gset
\if :amplify
begin;

insert into auth."user" (id, name, email) values
  ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', 'new', 'new@example.com'),
  ('5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', 'imported', 'imported@example.com');
insert into app.auth_users (auth_id, email, email_confirmed_at)
  values ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', 'new@example.com', now());
insert into app.auth_users (id, auth_id, email, email_confirmed_at)
  values ('5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', 'imported@example.com', now());

\echo '=== CHECK 1: each account has a pending profile under our uuid, an imported one under the id it had ==='
do $$
begin
  if (select count(*) from public.profiles p join app.auth_users u on u.id = p.id
       where u.email in ('new@example.com', 'imported@example.com') and p.status = 'pending') <> 2 then
    raise exception 'FAIL (77 CHECK 1): an account has no pending profile';
  end if;
  if not exists (select 1 from public.profiles where id = '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323') then
    raise exception 'FAIL (77 CHECK 1): the imported account lost its id';
  end if;
end $$;

\echo '=== CHECK 2: a signed-in client is its own profile and no other, whatever shape its id has ==='
select set_config('request.jwt.claim.sub', 'q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', true);
set local role authenticated;
do $$
declare
  seen int;
begin
  select count(*) into seen from public.profiles;
  if seen <> 1 then
    raise exception 'FAIL (77 CHECK 2): a client sees % profiles, not its own one', seen;
  end if;
end $$;

\echo '=== CHECK 2b: a client that sets the server''s own setting is still known by Amplify''s id alone ==='
select set_config('app.profile_id', '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', true);
do $$
begin
  if app.auth_uid() is not distinct from '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323'::uuid
     or exists (select 1 from public.profiles where id = '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323') then
    raise exception 'FAIL (77 CHECK 2b): a client became another profile through app.profile_id';
  end if;
end $$;

\echo '=== CHECK 2c: no session, or one whose account is unknown, is nobody, and asking makes no account ==='
do $$
declare
  claim text;
begin
  foreach claim in array array['', 'zUnknownAccount00000000000000000', '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c0000'] loop
    perform set_config('request.jwt.claim.sub', claim, true);
    if app.auth_uid() is not null or exists (select 1 from public.profiles) then
      raise exception 'FAIL (77 CHECK 2c): claim "%" is somebody', claim;
    end if;
  end loop;
end $$;
reset role;
do $$
begin
  if (select count(*) from app.auth_users where auth_id like 'zUnknown%' or id::text like '%1c0000') <> 0 then
    raise exception 'FAIL (77 CHECK 2c): asking who is signed in made an account';
  end if;
end $$;

\echo '=== CHECK 2d: a server call sees the profile it names, a new player''s included, and nobody when it names none ==='
set session authorization amplify_admin;
do $$
declare
  profile uuid;
begin
  for profile in select id from app.auth_users where email in ('new@example.com', 'imported@example.com') loop
    perform set_config('app.profile_id', profile::text, true);
    if app.auth_uid() is distinct from profile or app.current_profile_id() is distinct from profile then
      raise exception 'FAIL (77 CHECK 2d): a server call for % sees %', profile, app.auth_uid();
    end if;
  end loop;
  perform set_config('app.profile_id', '', true);
  if app.auth_uid() is not null then
    raise exception 'FAIL (77 CHECK 2d): a server call for nobody sees %', app.auth_uid();
  end if;
end $$;
reset session authorization;
set local role authenticated;

\echo '=== CHECK 3: no client role reads the accounts ==='
do $$
begin
  perform 1 from app.auth_users;
  raise exception 'FAIL (77 CHECK 3): authenticated read app.auth_users';
exception
  when insufficient_privilege then null;
end $$;
set local role anon;
do $$
begin
  perform 1 from app.auth_users;
  raise exception 'FAIL (77 CHECK 3): anon read app.auth_users';
exception
  when insufficient_privilege then null;
end $$;
reset role;

\echo '=== CHECK 4: deleting the account in Amplify deletes the row and the profile, and its uuid is never given out again ==='
create temp table gone on commit drop as
  select id from app.auth_users where email in ('new@example.com', 'imported@example.com');
delete from auth."user" where email in ('new@example.com', 'imported@example.com');
do $$
begin
  if exists (select 1 from app.auth_users where email in ('new@example.com', 'imported@example.com'))
     or exists (select 1 from public.profiles where id = '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323') then
    raise exception 'FAIL (77 CHECK 4): a deleted account left something behind';
  end if;
end $$;
-- The same person signing up again, even under the very id Amplify had, is a new player.
insert into auth."user" (id, name, email) values ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', 'again', 'new@example.com');
insert into app.auth_users (auth_id, email) values ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', 'new@example.com');
do $$
begin
  if exists (select 1 from app.auth_users u join gone g on g.id = u.id) then
    raise exception 'FAIL (77 CHECK 4): a deleted player''s uuid was given to someone else';
  end if;
end $$;

\echo '=== CHECK 5: one account has one row, whoever writes it second ==='
do $$
begin
  insert into app.auth_users (auth_id) values ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu');
  raise exception 'FAIL (77 CHECK 5): an account has two rows';
exception
  when unique_violation then null;
end $$;

rollback;
\echo 'OK (77): Amplify accounts'
\endif
