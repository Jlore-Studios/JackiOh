-- R9962000 (issue #9962): what a Battlegrounds seat wears, frozen as its game starts, so a restart shows the lobby
-- the same looks. Null wears the defaults: a bot with no wardrobe, a game started before this column, and every
-- seat of a game that is over. Server-only, as the rest of the table is (0132).

alter table public.battlegrounds_seats add column if not exists loadout jsonb;

comment on column public.battlegrounds_seats.loadout is
  $$R9962000: the seat's cosmetics (jackioh_shared::loadout::Loadout), frozen as its game starts and cleared as it
  ends; null wears the defaults. Server-only.$$;
