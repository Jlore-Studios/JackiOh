//! The move of everybody already here to the Jlore Studios login (R10222007).
//!
//! `release` runs it before the server serves anyone while `JLORE_MOVE_PLAYERS` is `yes`, on the day the site's
//! own sign-in goes. A player signed in through the login before they were moved would get a second, empty
//! account, so a login or an Amplify that does not answer stops the start, and the next start goes on from
//! where this one stopped.

use anyhow::{anyhow, bail, ensure};
use indexmap::IndexMap;
use sqlx::PgPool;

use crate::auth::amplify::{Admin, Backend, Unsure, roblox_id_of};
use crate::aws::Signer;
use crate::db::amplify::{Accounts, SeenAccount};
use crate::db::jlore::{Holder, Player};
use crate::db::kind::{self, DatabaseKind};
use crate::env::{ENGINE_SECRET_KEY, ENGINE_SECRET_KEYS_OLD};
use crate::jlore::{Import, JLORE_LOGIN_URL, Login, Whose};
use crate::username::is_named_by_login;

/// `yes` moves every player not moved yet at each start. `list` only prints who could not be moved. On a site that
/// does not use the login yet, `list https://…` names the one to ask. Anything else does neither.
pub const JLORE_MOVE_PLAYERS: &str = "JLORE_MOVE_PLAYERS";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub moved: usize,
    /// Players with no confirmed address the login can read and no Roblox account: nothing would let them in there.
    pub no_way_in: Vec<String>,
    /// Players whose ways to sign in belong to two people at the login, or whose person has another player here.
    pub two_accounts: Vec<String>,
    /// Players who moved in this start or who stay, and whose old sessions Amplify did not end, or does not say it
    /// did.
    pub still_signed_in: Vec<String>,
}

/// R10222008: refuses to go on while Amplify has another way in, or is up and takes no question. One that does not
/// say stops the move, but no other start: whoever is signed in can play on.
pub async fn only_way_in(backend: &Backend, moving: bool) -> anyhow::Result<()> {
    match backend.other_ways_in().await {
        Ok(open) => ensure!(
            open.is_empty(),
            "{JLORE_LOGIN_URL} is set, and Amplify still signs in by {}: deploy infra/amplify/amplify.jsonc first",
            open.join(", ")
        ),
        Err(Unsure::TooMany) => {
            bail!("{JLORE_LOGIN_URL} is set, and Amplify is asked too often to say how it signs in")
        }
        Err(Unsure::Silent(problem)) if moving => bail!("{JLORE_MOVE_PLAYERS}: {problem}"),
        // Printed, since the log starts with `serve`.
        Err(Unsure::Silent(problem)) => {
            println!("jlore: not known whether the login is the only way in: {problem}");
        }
    }
    Ok(())
}

fn read(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|held| !held.trim().is_empty())
}

fn problems(held: Vec<String>) -> anyhow::Error {
    anyhow!(held.join("\n"))
}

async fn connect() -> anyhow::Result<PgPool> {
    let options = crate::db::token::connect_options(&kind::database_url_from_env()).await?;
    Ok(sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?)
}

/// The keys a made-up Roblox address may be made with, joined by commas.
fn held_keys() -> String {
    let held = [ENGINE_SECRET_KEY, ENGINE_SECRET_KEYS_OLD].map(|name| read(name).unwrap_or_default());
    held.join(",")
}

fn each(keys: &str) -> Vec<&str> {
    keys.split(',')
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .collect()
}

/// `release`'s step. `None` when nobody was to be moved.
pub async fn run() -> anyhow::Result<Option<Moved>> {
    let asked = read(JLORE_MOVE_PLAYERS).unwrap_or_default();
    if let Some(address) = listed_at(&asked) {
        let address = address.to_string();
        // Beside the start, since it only informs: nothing in it keeps the site down.
        tokio::spawn(async move {
            if let Err(problem) = list(&address).await {
                println!("jlore: the list stopped: {problem:#}");
            }
        });
    }
    let moving = asked.trim() == "yes";
    if kind::current() == DatabaseKind::Supabase {
        ensure!(
            !moving,
            "{JLORE_MOVE_PLAYERS}: the server is not on Amplify, which the login needs"
        );
        return Ok(None);
    }
    let Some(login) = Login::from_env(read).map_err(problems)? else {
        ensure!(!moving, "{JLORE_MOVE_PLAYERS} needs {JLORE_LOGIN_URL}");
        return Ok(None);
    };
    let backend = Backend::from_env(read).map_err(problems)?;
    only_way_in(&backend, moving).await?;
    if !moving {
        return Ok(None);
    }
    let admin = Admin::new(&backend.url, Signer::from_env(read).map_err(problems)?);
    let pool = connect().await?;
    let moved = move_players(&pool, &login, &admin, &each(&held_keys())).await;
    pool.close().await;
    let moved = moved?;
    println!(
        "jlore: the move is done: {} players moved, {} players perhaps still signed in from before; these stay: no way in at the login {:?}, two accounts there {:?}",
        moved.moved,
        moved.still_signed_in.len(),
        moved.no_way_in,
        moved.two_accounts
    );
    Ok(Some(moved))
}

/// The login's address after `list`, empty when it gives none.
fn listed_at(asked: &str) -> Option<&str> {
    let rest = asked.trim().strip_prefix("list")?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim())
}

async fn list(address: &str) -> anyhow::Result<()> {
    ensure!(
        kind::current() != DatabaseKind::Supabase,
        "the server is not on Amplify"
    );
    let login = Login::from_env(|name| match name {
        JLORE_LOGIN_URL if !address.is_empty() => Some(address.to_string()),
        _ => read(name),
    })
    .map_err(problems)?;
    let (pool, held) = (connect().await?, held_keys());
    let keys = each(&held);
    let nowhere = no_way_in(&pool, login.as_ref(), &keys).await?;
    println!("jlore: nobody moved; no way in at the login: {nowhere:?}");
    if let Some(login) = login {
        // Each as it is found: a quiet site's container can stop before the end.
        let say = |player: &str, why: &str| println!("jlore: player {player} would stay: {why}");
        let asked = ask_login(&pool, &login, &keys, say).await?;
        println!("jlore: the list is done: asked about {asked} players");
    }
    pool.close().await;
    Ok(())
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

/// Asks the login, which has to be open for the import, about every player `no_way_in` does not name, and tells
/// `stays` of each one `move_players` would leave behind, and why. Answers how many it asked about.
pub async fn ask_login(
    pool: &PgPool,
    login: &Login,
    keys: &[&str],
    mut stays: impl FnMut(&str, &str),
) -> anyhow::Result<usize> {
    let accounts = Accounts::Pg(pool.clone());
    let mut whose: IndexMap<String, String> = IndexMap::new();
    let mut asked = 0;
    for player in Player::all(pool).await? {
        let (email, roblox) = way_in(&player, keys);
        if login.is_stand_in(&player.email) || (email, roblox) == (None, None) {
            continue;
        }
        let user_id = player.user_id.as_str();
        let found = login
            .find(email, roblox)
            .await
            .map_err(|_| anyhow!("the login did not say whose player {user_id} is, after {asked} players"))?;
        asked += 1;
        match found {
            Whose::Nobody => {}
            Whose::NoWayIn => stays(user_id, "no way in at the login"),
            Whose::Two => stays(user_id, "two accounts at the login"),
            Whose::One(id) => {
                let holder = Holder::of(pool, &login.stand_in(&id), &player.auth_id).await?;
                let first = match accounts.player_of(&id).await? {
                    Some(player) => player,
                    None => whose.entry(id).or_insert_with(|| user_id.to_string()).clone(),
                };
                if first != user_id || holder.is_some_and(|holder| holder.known) {
                    stays(user_id, "two accounts at the login");
                }
            }
        }
    }
    Ok(asked)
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
    let mut behind: Vec<Player> = Vec::new();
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
            behind.push(player);
            continue;
        }
        let brought = login.import(&import).await;
        let jlore_id = match brought.map_err(|_| stopped("the login did not take them"))? {
            Whose::One(jlore_id) => jlore_id,
            Whose::NoWayIn => {
                done.no_way_in.push(user_id.clone());
                behind.push(player);
                continue;
            }
            Whose::Two | Whose::Nobody => {
                done.two_accounts.push(user_id.clone());
                behind.push(player);
                continue;
            }
        };
        // Somebody who signed in through the login before they were moved has an account there that holds their
        // stand-in address. Amplify gives an address to nobody else while one does.
        let stand_in = login.stand_in(&jlore_id);
        let holder = Holder::of(pool, &stand_in, &player.auth_id).await?;
        if holder.is_some_and(|holder| holder.known) {
            done.two_accounts.push(user_id.clone());
            behind.push(player);
            continue;
        }
        accounts.link(user_id, &jlore_id).await?;
        if accounts.jlore_id_of(user_id).await?.as_deref() != Some(jlore_id.as_str()) {
            done.two_accounts.push(user_id.clone());
            behind.push(player);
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
        // No reason to stop: the login shuts out an old session as it does any other (R10222008).
        let sessions = admin.end_sessions(&player.auth_id).await;
        // Last, so that a player this stops at is found again.
        // Twice, for somebody who signs in just before the first.
        let mut given = Err(String::new());
        for _ in 0..2 {
            if given.is_ok() {
                break;
            }
            let holder = Holder::of(pool, &stand_in, &player.auth_id).await?;
            if let Some(empty) = holder.filter(|holder| !holder.known) {
                let removed = admin.remove_user(&empty.auth_id).await;
                removed.map_err(|problem| stopped(&problem))?;
            }
            given = admin.set_address(&player.auth_id, &stand_in).await;
        }
        given.map_err(|problem| stopped(&problem))?;
        accounts
            .seen(&SeenAccount {
                auth_id: player.auth_id,
                email: Some(stand_in),
                email_verified: true,
            })
            .await?;
        done.moved += 1;
        // Now, since a start that stops at a later player finds this one moved and would not say it again.
        println!("jlore: player {user_id} moved; {}", left_of(&sessions));
        if sessions != Ok(0) {
            done.still_signed_in.push(user_id.clone());
        }
    }
    // They cannot sign in here any more, and the login was asked nothing about an old session of theirs.
    for player in behind {
        let sessions = admin.end_sessions(&player.auth_id).await;
        println!("jlore: player {} stays; {}", player.user_id, left_of(&sessions));
        if sessions != Ok(0) {
            done.still_signed_in.push(player.user_id);
        }
    }
    Ok(done)
}

fn left_of(sessions: &Result<usize, String>) -> String {
    let left = match sessions {
        Ok(left) => left.to_string(),
        Err(problem) => format!("unknown ({problem})"),
    };
    format!("sessions left from before: {left}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r10222007_a_list_may_name_the_login_to_ask() {
        let address = "https://login.example.test";
        for (asked, listed) in [
            ("list", Some("")),
            (" list ", Some("")),
            ("list https://login.example.test ", Some(address)),
            ("listed", None),
            ("yes", None),
            ("", None),
        ] {
            assert_eq!(listed_at(asked), listed, "{asked:?}");
        }
    }
}
