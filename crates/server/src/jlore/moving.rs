//! The move of everybody already here to the Jlore Studios login (R10222007).
//!
//! `release` runs it before the server serves anyone while `JLORE_MOVE_PLAYERS` is `yes`, on the day the site's
//! own sign-in goes. A player signed in through the login before they were moved would get a second, empty
//! account, so a login or an Amplify that does not answer stops the start, and the next start goes on from
//! where this one stopped.

use anyhow::{Context as _, anyhow, bail, ensure};
use sqlx::PgPool;

use crate::auth::amplify::{Admin, Backend, roblox_id_of};
use crate::aws::Signer;
use crate::db::amplify::{Accounts, SeenAccount};
use crate::db::jlore::Player;
use crate::db::kind::{self, DatabaseKind};
use crate::env::{ENGINE_SECRET_KEY, ENGINE_SECRET_KEYS_OLD};
use crate::jlore::{Import, JLORE_LOGIN_URL, Login};
use crate::username::is_named_by_login;

/// `yes` moves every player not moved yet at each start. `list` only prints who has no way in at the login.
/// Anything else does neither.
pub const JLORE_MOVE_PLAYERS: &str = "JLORE_MOVE_PLAYERS";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub moved: usize,
    /// Players with no confirmed address and no Roblox account: nothing would let them in at the login.
    pub no_way_in: Vec<String>,
    /// Players whose ways to sign in belong to two people at the login, or whose person has another player here.
    pub two_accounts: Vec<String>,
}

/// R10222008: refuses to go on while Amplify has another way in. One that does not say stops the move, but no
/// other start: whoever is signed in can play on.
pub async fn only_way_in(backend: &Backend, moving: bool) -> anyhow::Result<()> {
    match backend.other_ways_in().await {
        Ok(open) => ensure!(
            open.is_empty(),
            "{JLORE_LOGIN_URL} is set, and Amplify still signs in by {}: deploy infra/amplify/amplify.jsonc first",
            open.join(", ")
        ),
        Err(problem) if moving => bail!("{JLORE_MOVE_PLAYERS}: {problem}"),
        // Printed, since the log starts with `serve`.
        Err(problem) => println!("jlore: not known whether the login is the only way in: {problem}"),
    }
    Ok(())
}

/// `release`'s step. `None` when nobody was to be moved.
pub async fn run() -> anyhow::Result<Option<Moved>> {
    let read = |name: &str| std::env::var(name).ok().filter(|held| !held.trim().is_empty());
    let asked = read(JLORE_MOVE_PLAYERS);
    let (moving, listing) = match asked.as_deref().map(str::trim) {
        Some("yes") => (true, false),
        Some("list") => (false, true),
        _ => (false, false),
    };
    if kind::current() == DatabaseKind::Supabase {
        ensure!(
            !moving && !listing,
            "{JLORE_MOVE_PLAYERS}: the server is not on Amplify, which the login needs"
        );
        return Ok(None);
    }
    let problems = |held: Vec<String>| anyhow!(held.join("\n"));
    let login = Login::from_env(read).map_err(problems)?;
    if login.is_none() && !listing {
        ensure!(!moving, "{JLORE_MOVE_PLAYERS} needs {JLORE_LOGIN_URL}");
        return Ok(None);
    }
    let backend = Backend::from_env(read).map_err(problems)?;
    if login.is_some() {
        only_way_in(&backend, moving).await?;
    }
    if !moving && !listing {
        return Ok(None);
    }
    let old_keys = read(ENGINE_SECRET_KEYS_OLD).unwrap_or_default();
    let current = read(ENGINE_SECRET_KEY);
    let keys: Vec<&str> = current
        .iter()
        .map(String::as_str)
        .chain(old_keys.split(',').map(str::trim))
        .filter(|key| !key.is_empty())
        .collect();
    let options = crate::db::token::connect_options(&kind::database_url_from_env()).await?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    if listing {
        let stay = no_way_in(&pool, login.as_ref(), &keys).await;
        pool.close().await;
        println!("jlore: nobody moved; no way in at the login: {:?}", stay?);
        return Ok(None);
    }
    let login = login.context("a move has the login's address")?;
    let admin = Admin::new(&backend.url, Signer::from_env(read).map_err(problems)?);
    let moved = move_players(&pool, &login, &admin, &keys).await;
    pool.close().await;
    let moved = moved?;
    println!(
        "jlore: {} players moved; these stay: no way in at the login {:?}, two accounts there {:?}",
        moved.moved, moved.no_way_in, moved.two_accounts
    );
    Ok(Some(moved))
}

/// The confirmed address or the Roblox id a player signs in with. Anyone can type an address that is not theirs,
/// so an unconfirmed one is no way in.
fn way_in<'a>(player: &'a Player, keys: &[&str]) -> (Option<&'a str>, Option<&'a str>) {
    let roblox = roblox_id_of(&player.email, keys);
    (
        (player.verified && roblox.is_none()).then_some(player.email.as_str()),
        roblox,
    )
}

/// Whom `move_players` would leave with no way in, asked of nobody but the database.
pub async fn no_way_in(pool: &PgPool, login: Option<&Login>, keys: &[&str]) -> anyhow::Result<Vec<String>> {
    let players = Player::all(pool).await?.into_iter();
    Ok(players
        .filter(|player| !login.is_some_and(|login| login.is_stand_in(&player.email)))
        .filter(|player| way_in(player, keys) == (None, None))
        .map(|player| player.user_id)
        .collect())
}

/// Safe to run again: the login answers the same person for the same ways to sign in, and a player whose
/// address is the login's stand-in is done.
pub async fn move_players(
    pool: &PgPool,
    login: &Login,
    admin: &Admin,
    keys: &[&str],
) -> anyhow::Result<Moved> {
    let accounts = Accounts::Pg(pool.clone());
    let mut done = Moved::default();
    for player in Player::all(pool).await? {
        if login.is_stand_in(&player.email) {
            continue;
        }
        let user_id = &player.user_id;
        let stopped = |what: &str| anyhow!("{JLORE_MOVE_PLAYERS}: stopped at player {user_id}: {what}");
        let (email, roblox) = way_in(&player, keys);
        let import = Import {
            email,
            roblox,
            roblox_name: roblox.map(|_| player.provider_name.as_str()),
            // R1434: with a tag, somebody else has the bare name.
            handle: (player.username_tag.is_none() && !is_named_by_login(&player.username_key))
                .then_some(player.username_base.as_str()),
            display_name: &player.username_base,
            age_passed: player.age_passed,
        };
        if import.email.is_none() && import.roblox.is_none() {
            done.no_way_in.push(user_id.clone());
            continue;
        }
        let Some(jlore_id) = login
            .import(&import)
            .await
            .map_err(|_| stopped("the login did not take them"))?
        else {
            done.two_accounts.push(user_id.clone());
            continue;
        };
        accounts.link(user_id, &jlore_id).await?;
        if accounts.jlore_id_of(user_id).await?.as_deref() != Some(jlore_id.as_str()) {
            done.two_accounts.push(user_id.clone());
            continue;
        }
        let person = login
            .person(&jlore_id)
            .await
            .map_err(|_| stopped("the login did not say who they are"))?;
        accounts.heard(&person).await?;
        if import.email.is_some() {
            accounts.has_address(&jlore_id).await?;
        }
        admin
            .scrap_password(&player.auth_id)
            .await
            .map_err(|problem| stopped(&problem))?;
        // Last, so that a player this stops at is found again.
        let stand_in = login.stand_in(&jlore_id);
        admin
            .set_address(&player.auth_id, &stand_in)
            .await
            .map_err(|problem| stopped(&problem))?;
        accounts
            .seen(&SeenAccount {
                auth_id: player.auth_id,
                email: Some(stand_in),
                email_verified: true,
            })
            .await?;
        done.moved += 1;
    }
    Ok(done)
}
