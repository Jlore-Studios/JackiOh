-- R10043000 (issue #10043): the heroes, playmats, backdrops and card backs an account marked as favorites, one of
-- each kind drawn for every match. Beside the settings groups, not in one: a group's size is capped and an older
-- tab writes the `cosmetics` group whole. The server alone writes it (`PUT /api/cosmetics/favorites`, which checks
-- ownership); app.merge_player_settings updates `groups` alone, so a settings save keeps it. 0018's grants stand:
-- a client role may read its own row and write nothing.

alter table public.player_settings add column if not exists favorites jsonb not null default '{}'::jsonb;

alter table public.player_settings drop constraint if exists player_settings_favorites_object_check;
alter table public.player_settings add constraint player_settings_favorites_object_check
  check (jsonb_typeof(favorites) = 'object');

comment on column public.player_settings.favorites is
  $$R10043000: { portrait | table | field | cardBack: [cosmetics registry id] }, each id owned when it was saved. A
  kind's list counts only while the `cosmetics` group's pick of that kind is on it. Server-written.$$;
