-- Minimal stand-in for the parts of an Amplify backend's database the migrations depend on (#9323), as
-- 00_supabase_stub.sql is for Supabase's. Applied by a superuser; the migrations then run as
-- `amplify_admin`, which can do here what it can do there and no more. Not shipped; validation only.
--
-- Read from a real backend on 2026-12-25: the roles and what `amplify_admin` is a member of (nothing), the
-- columns it may read, the schemas it may create in, and row-level security turned on by itself.

do $$
declare
  r text;
begin
  foreach r in array array['anon', 'authenticated'] loop
    if not exists (select 1 from pg_roles where rolname = r) then
      execute format('create role %I nologin', r);
    end if;
  end loop;
  if not exists (select 1 from pg_roles where rolname = 'service_role') then
    create role service_role nologin bypassrls;
  end if;
  if not exists (select 1 from pg_roles where rolname = 'amplify_admin') then
    -- No CREATEROLE and no membership: it can make no login and become no other role.
    create role amplify_admin login password 'amplify' bypassrls;
  end if;
end $$;

-- What the backend sets on the database itself, not on anything in it. `create database … template` copies
-- neither, so tests/db/run.sh calls this again in each copy it makes.
create schema if not exists stub;
create or replace procedure stub.set_up_database()
language plpgsql
as $$
begin
  execute format('grant create on database %I to amplify_admin', current_database());
  execute format('alter database %I set search_path = public, extensions', current_database());
end $$;
call stub.set_up_database();

grant usage, create on schema public to amplify_admin;
grant usage on schema public to anon, authenticated, service_role;

create schema if not exists extensions;
grant usage on schema extensions to amplify_admin, anon, authenticated, service_role;

create schema if not exists auth;
create table auth."user" (
  id              text primary key,
  name            text not null,
  email           text not null unique,
  "emailVerified" boolean not null default false,
  "createdAt"     timestamptz not null default now()
);

-- Text, where Supabase's is a uuid, and read from the token's claims as JSON: a real backend's own body.
create or replace function auth.uid()
returns text
language sql
stable
as $$
  select nullif(current_setting('request.jwt.claims', true), '')::jsonb ->> 'sub';
$$;

grant usage on schema auth to anon, authenticated, service_role, amplify_admin;
grant execute on function auth.uid() to public;
grant select (id, name, email, "emailVerified", "createdAt"), references (id) on auth."user" to amplify_admin;

create or replace function stub.enable_rls()
returns event_trigger
language plpgsql
as $$
declare
  made record;
begin
  for made in
    select object_identity from pg_event_trigger_ddl_commands()
    where command_tag in ('CREATE TABLE', 'CREATE TABLE AS') and object_type = 'table'
      and schema_name in ('public', 'app')
  loop
    execute format('alter table %s enable row level security', made.object_identity);
  end loop;
end $$;
create event trigger amplify_auto_enable_rls on ddl_command_end
  when tag in ('CREATE TABLE', 'CREATE TABLE AS')
  execute function stub.enable_rls();
