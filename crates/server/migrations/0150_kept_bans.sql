-- R10222009 (issue #10222): the ban of a player who deleted their account, for the day the same person comes back
-- through the Jlore Studios login. Each row is a fingerprint (HMAC-SHA-256 under ENGINE_SECRET_KEY) of their Jlore
-- ID or of their address; neither is kept. Server-only.

create table if not exists public.kept_bans (
  mark  text primary key check (mark ~ '^[0-9a-f]{64}$'),
  ban   text not null,
  until timestamptz not null
);

create index if not exists kept_bans_ban_idx on public.kept_bans (ban);

alter table public.kept_bans enable row level security;
revoke all on public.kept_bans from public, anon, authenticated;
grant select, insert, update, delete on public.kept_bans to service_role;

comment on table public.kept_bans is
  $$R10222009: fingerprints of banned players who deleted their account, so that the ban finds them again. Server-only.$$;
comment on column public.kept_bans.ban is
  $$R10222009: the same for every fingerprint of one person, whose rows go together.$$;
