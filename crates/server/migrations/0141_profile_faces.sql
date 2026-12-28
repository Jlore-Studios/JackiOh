-- R10039001 (issue #10039): the profile picture and the frame around it that an account picked, each a cosmetics
-- registry id (SPEC §14.2), null until it picks one. The server writes them (`PUT /api/profile/face`, which checks
-- ownership) and a ladder bot's (the pool's refresh), and answers them beside the username. No client role is
-- granted the columns (0022 grants `authenticated` its columns by name).

alter table public.profiles add column if not exists picture text;
alter table public.profiles add column if not exists frame text;

comment on column public.profiles.picture is
  $$R10039001: the account's profile picture, a picture's or an owned hero portrait's registry id; null, never picked. Server-only.$$;
comment on column public.profiles.frame is
  $$R10039001: the frame around the account's profile picture, by registry id; null, never picked. Server-only.$$;
