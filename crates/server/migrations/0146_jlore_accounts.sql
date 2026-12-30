-- R10222001 (issue #10222): the players who came from the Jlore Studios login, one account for JackiOh and the
-- studio's other sites. The login decides who may play and what they are called, and tells us of each change;
-- this is what it last said. Server-only.
--
-- The key is the sign-in's row rather than the profile's: a deletion takes the profile first, and a retry of
-- one that stopped halfway still has to find the account.

create table if not exists public.jlore_accounts (
  user_id       uuid primary key references auth.users(id) on delete cascade,
  jlore_id      text not null unique check (jlore_id ~ '^[a-z2-7]{26}$'),
  standing      text not null default 'locked' check (standing in ('active', 'locked', 'closed', 'banned')),
  handle        text not null default '',
  display_name  text not null default '',
  signed_out_ms bigint not null default 0,
  has_address   boolean not null default false,
  version       bigint not null default 0
);

alter table public.jlore_accounts enable row level security;
revoke all on public.jlore_accounts from public, anon, authenticated;
grant select, insert, update, delete on public.jlore_accounts to service_role;

comment on table public.jlore_accounts is
  $$R10222001: each player who came from the Jlore Studios login, as it last described them. Server-only.$$;
comment on column public.jlore_accounts.version is
  $$R10222002: goes up with every change at the login, and an older one writes nothing; 0 until it first answered.$$;
comment on column public.jlore_accounts.signed_out_ms is
  $$R10222002: a session that began before this moment (epoch ms) was signed out everywhere.$$;
comment on column public.jlore_accounts.has_address is
  $$R10222003: the login holds an address of theirs, which stays there.$$;

alter table public.profiles add column if not exists away boolean not null default false;

comment on column public.profiles.away is
  $$R10222002: the login says the person left or was banned, so no board and no search shows them. Server-only.$$;
