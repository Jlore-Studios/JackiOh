-- R9898000 (issue #9898): the staff's mark on an account made for testing, by a script or an agent rather
-- than a person. No client role is granted the column (0022 grants `authenticated` its columns by name), and
-- no route a player calls answers it.

alter table public.profiles add column if not exists synthetic boolean not null default false;

comment on column public.profiles.synthetic is
  $$R9898000: made for testing, by a script or an agent. A dev account sets it (`POST /api/dev/synthetic`), and so does `seed-accounts`; server-only, never shown to a player.$$;
