//! The Jlore Studios login (issue #10222): one account for JackiOh and the studio's other sites, kept by a
//! server of its own. Amplify still holds the session. The login says who the person is, and tells us when
//! that changes (`notice`). Off until `JLORE_LOGIN_URL` names it
//! (R10222000).
//!
//! Every message either way is signed with one key as <https://www.standardwebhooks.com> says.

pub mod moving;
pub mod notice;

use std::time::Duration;

use axum::http::HeaderMap;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit as _, Mac as _};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::auth::trim_trailing_slash;
use crate::config::{
    JLORE_MESSAGE_KEY_MIN_BYTES, JLORE_SIGNATURE_AGE_SECONDS, JLORE_TIMEOUT_SECONDS, MS_PER_SECOND,
};

/// The login's address, such as `https://account.jlorestudios.com`.
pub const JLORE_LOGIN_URL: &str = "JLORE_LOGIN_URL";
/// The domain of the stand-in addresses the login signs people in with.
pub const JLORE_ID_DOMAIN: &str = "JLORE_ID_DOMAIN";
/// `whsec_` and base64: the key the login and this server sign their messages with. Secret.
pub const JLORE_MESSAGE_KEY: &str = "JLORE_MESSAGE_KEY";

/// Our name at the login.
const SITE: &str = "jackioh";
const KEY_PREFIX: &str = "whsec_";
const SIGNATURE_PREFIX: &str = "v1,";
/// The login's messages and ours start differently, so neither can be sent back to who wrote it.
const THEIRS: &str = "msg_";
const OURS: &str = "req_";
/// The login's word for a player whose ways to sign in belong to two people there.
const TWO_ACCOUNTS: &str = "two_accounts";
/// And for one whose address it cannot read.
const NO_WAY_IN: &str = "no_way_to_sign_in";
const ID_LENGTH: usize = 26;
const SECONDS_DIGITS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    /// Shut by the login while somebody wins the account back.
    Locked,
    /// The person asked for the account to be deleted, and may still change their mind.
    Closed,
    Banned,
    Deleted,
}

impl Standing {
    pub fn as_str(self) -> &'static str {
        match self {
            Standing::Active => "active",
            Standing::Locked => "locked",
            Standing::Closed => "closed",
            Standing::Banned => "banned",
            Standing::Deleted => "deleted",
        }
    }

    pub fn parse(text: &str) -> Option<Standing> {
        [
            Standing::Active,
            Standing::Locked,
            Standing::Closed,
            Standing::Banned,
            Standing::Deleted,
        ]
        .into_iter()
        .find(|standing| standing.as_str() == text)
    }
}

/// Somebody as the login describes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub jlore_id: String,
    pub standing: Standing,
    /// Goes up with every change, so an old message cannot undo a newer one.
    pub version: i64,
    /// Empty for a deleted person.
    pub handle: String,
    pub display_name: String,
    /// A session that began before this has been signed out (epoch ms).
    pub signed_out_at: i64,
}

impl Person {
    pub fn parse(person: &Value) -> Option<Person> {
        let standing = Standing::parse(person["status"].as_str()?)?;
        let jlore_id = person["sub"].as_str().filter(|id| is_id(id))?.to_string();
        let version = person["version"].as_i64().filter(|version| *version > 0)?;
        let text = |name: &str| person[name].as_str().map(str::to_string);
        let (handle, display_name, signed_out_at) = match standing {
            Standing::Deleted => (String::new(), String::new(), 0),
            _ => (
                text("handle")?,
                text("display_name")?,
                person["signed_out_at"].as_i64()?,
            ),
        };
        Some(Person {
            jlore_id,
            standing,
            version,
            handle,
            display_name,
            signed_out_at,
        })
    }
}

fn is_id(id: &str) -> bool {
    id.len() == ID_LENGTH
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte))
}

/// A player to bring over, with the ways to sign in we vouch for.
pub struct Import<'a> {
    pub email: Option<&'a str>,
    /// Their id at Roblox, and their name there.
    pub roblox: Option<&'a str>,
    pub roblox_name: Option<&'a str>,
    /// Wishes: the login gives another where it cannot take one.
    pub handle: Option<&'a str>,
    pub display_name: &'a str,
    pub age_passed: bool,
}

/// Whose account an import would open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    Nobody,
    One(String),
    /// Two people's, or nobody's we may have.
    Two,
    /// The login takes none of what they sign in with here.
    NoWayIn,
}

/// Whether `address` is of the stand-ins' `domain`, which is empty where none is set.
pub fn is_of(address: &str, domain: &str) -> bool {
    !domain.is_empty()
        && address
            .rsplit_once('@')
            .is_some_and(|(_, of)| of.eq_ignore_ascii_case(domain))
}

fn whose(answer: &Value) -> Result<Whose, Silent> {
    match (answer["error"].as_str(), answer.get("sub")) {
        (Some(TWO_ACCOUNTS), _) => Ok(Whose::Two),
        (Some(NO_WAY_IN), _) => Ok(Whose::NoWayIn),
        (None, Some(Value::Null)) => Ok(Whose::Nobody),
        (None, Some(Value::String(id))) if is_id(id) => Ok(Whose::One(id.clone())),
        _ => Err(Silent),
    }
}

/// The login did not answer, or not with what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Silent;

pub struct Login {
    http: reqwest::Client,
    url: String,
    domain: String,
    key: Vec<u8>,
}

/// Names no key.
impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Login")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl Login {
    pub fn new(url: &str, domain: &str, key: Vec<u8>) -> Login {
        Login {
            http: crate::auth::amplify::http_client(),
            url: trim_trailing_slash(url),
            domain: domain.to_ascii_lowercase(),
            key,
        }
    }

    /// From the environment: `None` with no address set, so the key can be put in place first, and otherwise
    /// every problem at once.
    pub fn from_env(read: impl Fn(&str) -> Option<String>) -> Result<Option<Login>, Vec<String>> {
        let read = |name: &str| read(name).unwrap_or_default().trim().to_string();
        let (url, domain, key) = (
            read(JLORE_LOGIN_URL),
            read(JLORE_ID_DOMAIN),
            read(JLORE_MESSAGE_KEY),
        );
        if url.is_empty() {
            return Ok(None);
        }
        let mut problems = Vec::new();
        if !reqwest::Url::parse(&url).is_ok_and(|url| url.scheme() == "https" && url.path() == "/") {
            problems.push(format!(
                "{JLORE_LOGIN_URL}: the Jlore Studios login's https address and no path (got {url:?})."
            ));
        }
        if !domain.contains('.') || domain.contains(['@', '/', ' ']) {
            problems.push(format!(
                "{JLORE_ID_DOMAIN}: the domain of the login's stand-in addresses, such as id.jlorestudios.com (got {domain:?})."
            ));
        }
        let key = key
            .strip_prefix(KEY_PREFIX)
            .and_then(|key| STANDARD.decode(key).ok())
            .filter(|key| key.len() >= JLORE_MESSAGE_KEY_MIN_BYTES);
        match key {
            Some(key) if problems.is_empty() => Ok(Some(Login::new(&url, &domain, key))),
            Some(_) => Err(problems),
            None => {
                // Never says what it got: it is a secret.
                problems.push(format!(
                    "{JLORE_MESSAGE_KEY}: {KEY_PREFIX} and at least {JLORE_MESSAGE_KEY_MIN_BYTES} bytes in base64, the same value the login holds for JackiOh."
                ));
                Err(problems)
            }
        }
    }

    /// Whose stand-in address `address` is.
    pub fn id_of<'a>(&self, address: &'a str) -> Option<&'a str> {
        let (id, domain) = address.rsplit_once('@')?;
        (domain.eq_ignore_ascii_case(&self.domain) && is_id(id)).then_some(id)
    }

    /// Whether `address` is in the stand-ins' domain at all, which no person's own address is.
    pub fn is_stand_in(&self, address: &str) -> bool {
        is_of(address, &self.domain)
    }

    /// The address the login signs this person in with.
    pub fn stand_in(&self, jlore_id: &str) -> String {
        format!("{jlore_id}@{}", self.domain)
    }

    fn mac(&self, id: &str, time: &str, body: &str) -> Hmac<Sha256> {
        let mut mac = <Hmac<Sha256>>::new_from_slice(&self.key).expect("HMAC takes a key of any length");
        mac.update(format!("{id}.{time}.{body}").as_bytes());
        mac
    }

    fn headers(&self, id: &str, now: i64, body: &str) -> [(&'static str, String); 3] {
        let time = (now / MS_PER_SECOND).to_string();
        let signature = STANDARD.encode(self.mac(id, &time, body).finalize().into_bytes());
        [
            ("webhook-id", id.to_string()),
            ("webhook-timestamp", time),
            ("webhook-signature", format!("{SIGNATURE_PREFIX}{signature}")),
        ]
    }

    /// Whether the login wrote `body` just now. The header may hold several signatures, while a key changes.
    pub fn wrote(&self, headers: &HeaderMap, body: &str, now: i64) -> bool {
        let text = |name: &str| {
            headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
        };
        let (id, time) = (text("webhook-id"), text("webhook-timestamp"));
        let recent = time.len() == SECONDS_DIGITS
            && time.bytes().all(|byte| byte.is_ascii_digit())
            && time
                .parse::<i64>()
                .is_ok_and(|at| (now / MS_PER_SECOND - at).abs() <= JLORE_SIGNATURE_AGE_SECONDS);
        id.starts_with(THEIRS)
            && recent
            && text("webhook-signature").split(' ').any(|signature| {
                signature
                    .strip_prefix(SIGNATURE_PREFIX)
                    .and_then(|signature| STANDARD.decode(signature).ok())
                    .is_some_and(|signature| self.mac(id, time, body).verify_slice(&signature).is_ok())
            })
    }

    async fn ask(&self, action: &str, jlore_id: &str) -> Result<Value, Silent> {
        self.send(action, json!({ "action": action, "sub": jlore_id }))
            .await
    }

    async fn send(&self, action: &str, body: Value) -> Result<Value, Silent> {
        let body = body.to_string();
        let id = format!("{OURS}{}", uuid::Uuid::new_v4().simple());
        let mut request = self
            .http
            .post(format!("{}/api/site/{SITE}", self.url))
            .header("content-type", "application/json")
            .timeout(Duration::from_secs(JLORE_TIMEOUT_SECONDS));
        for (name, value) in self.headers(&id, crate::app::now_ms(), &body) {
            request = request.header(name, value);
        }
        let answer = match request.body(body).send().await {
            Ok(answer) => answer,
            Err(error) => {
                tracing::warn!(event = "jlore.silent", action, error = %error.without_url());
                return Err(Silent);
            }
        };
        let status = answer.status().as_u16();
        let body = answer.json::<Value>().await.unwrap_or(Value::Null);
        // A question about somebody the login does not know is answered too, and so is a player it cannot take.
        let refusal = body["error"].as_str().unwrap_or_default();
        let answered = matches!(
            (status, refusal),
            (200, _) | (404, "unknown_person") | (409, TWO_ACCOUNTS) | (400, NO_WAY_IN)
        );
        if answered {
            return Ok(body);
        }
        tracing::error!(event = "jlore.refused", alert = status == 401, action, status);
        Err(Silent)
    }

    pub async fn person(&self, jlore_id: &str) -> Result<Person, Silent> {
        let answer = self.ask("person.get", jlore_id).await?;
        Person::parse(&answer["person"])
            .filter(|person| person.jlore_id == jlore_id)
            .ok_or(Silent)
    }

    /// The person's own address, for a mail we send, or `None` when they gave none.
    pub async fn address(&self, jlore_id: &str) -> Result<Option<String>, Silent> {
        let answer = self.ask("person.mail", jlore_id).await?;
        Ok(answer["address"].as_str().map(str::to_string))
    }

    /// Brings a player over and answers their Jlore ID, the same one every time, unless they have to stay.
    pub async fn import(&self, player: &Import<'_>) -> Result<Whose, Silent> {
        let asked = json!({
            "action": "person.import",
            "email": player.email,
            "roblox": player.roblox,
            "roblox_name": player.roblox_name,
            "handle": player.handle,
            "display_name": player.display_name,
            "age_passed": player.age_passed,
        });
        match self
            .send("person.import", asked)
            .await
            .and_then(|answer| whose(&answer))?
        {
            Whose::Nobody => Err(Silent),
            brought => Ok(brought),
        }
    }

    /// What `import` would find for these ways to sign in. It makes nobody.
    pub async fn find(&self, email: Option<&str>, roblox: Option<&str>) -> Result<Whose, Silent> {
        let asked = json!({ "action": "person.find", "email": email, "roblox": roblox });
        whose(&self.send("person.find", asked).await?)
    }

    /// Tells the login that this person deleted their JackiOh account.
    pub async fn left(&self, jlore_id: &str) -> Result<(), Silent> {
        self.ask("site.left", jlore_id).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghijklmnopqrstuvwx27";
    const NOW: i64 = 1_800_000_000_000;

    fn login() -> Login {
        Login::new("https://login.example.test/", "id.example.test", vec![7; 32])
    }

    fn signed(login: &Login, id: &str, at: i64, body: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in login.headers(id, at, body) {
            headers.insert(name, value.parse().expect("a header"));
        }
        headers
    }

    /// The example of the Standard Webhooks text, so both ends mean the same thing by a signature.
    #[test]
    fn a_signature_is_the_one_the_standard_gives() {
        let key = STANDARD
            .decode("MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw")
            .expect("base64");
        let login = Login::new("https://login.example.test", "id.example.test", key);
        let [.., (_, signature)] = login.headers(
            "msg_p5jXN8AQM9LWM0D4loKWxJek",
            1_614_265_330_000,
            r#"{"test": 2432232314}"#,
        );
        assert_eq!(signature, "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=");
    }

    #[test]
    fn r10222002_only_what_the_login_signed_just_now_and_for_us_is_its_word() {
        let (login, body) = (login(), r#"{"type":"changed"}"#);
        let good = signed(&login, "msg_1", NOW, body);
        assert!(login.wrote(&good, body, NOW));
        assert!(!login.wrote(&good, r#"{"type":"deleted"}"#, NOW), "another body");
        let age = JLORE_SIGNATURE_AGE_SECONDS * MS_PER_SECOND;
        assert!(login.wrote(&good, body, NOW + age));
        assert!(!login.wrote(&good, body, NOW + age + MS_PER_SECOND), "too old");
        assert!(!login.wrote(&good, body, NOW - age - MS_PER_SECOND), "from later");
        assert!(
            !login.wrote(&signed(&login, "req_1", NOW, body), body, NOW),
            "our own question"
        );
        let other = Login::new("https://login.example.test", "id.example.test", vec![8; 32]);
        assert!(
            !login.wrote(&signed(&other, "msg_1", NOW, body), body, NOW),
            "another key"
        );
        assert!(!login.wrote(&HeaderMap::new(), body, NOW));

        let mut two = good.clone();
        let both = format!("v1,AAAA {}", good["webhook-signature"].to_str().expect("text"));
        two.insert("webhook-signature", both.parse().expect("a header"));
        assert!(login.wrote(&two, body, NOW), "one of two is enough");
    }

    #[test]
    fn a_stand_in_address_names_one_person_and_no_other_address_does() {
        let login = login();
        assert_eq!(login.id_of(&format!("{ID}@ID.example.test")), Some(ID));
        for not in [
            format!("{ID}@example.test"),
            format!("{ID}@x.id.example.test"),
            format!("{}@id.example.test", ID.to_uppercase()),
            "max@id.example.test".to_string(),
            ID.to_string(),
        ] {
            assert_eq!(login.id_of(&not), None, "{not}");
        }
        assert!(login.is_stand_in("max@id.example.test"));
        assert!(!login.is_stand_in("max@example.test"));
    }

    #[test]
    fn r10222000_the_login_is_off_without_an_address_and_refused_with_only_that() {
        let key = format!("whsec_{}", STANDARD.encode([7; 32]));
        let read = |url: &str, domain: &str, key: &str| {
            let held = [
                (JLORE_LOGIN_URL, url),
                (JLORE_ID_DOMAIN, domain),
                (JLORE_MESSAGE_KEY, key),
            ]
            .map(|(name, value)| (name, value.to_string()));
            Login::from_env(move |name| {
                held.iter()
                    .find(|(held, _)| *held == name)
                    .map(|(_, value)| value.clone())
            })
        };
        assert!(matches!(read("", "", ""), Ok(None)));
        assert!(
            matches!(read("", "", &key), Ok(None)),
            "the key is put in place first"
        );
        let (url, domain) = ("https://login.example.test", "id.example.test");
        assert!(matches!(read(url, domain, &key), Ok(Some(_))));
        for (problems, url, domain, held) in [
            (2, url, "", ""),
            (1, "http://login.example.test", domain, key.as_str()),
            (1, "https://login.example.test/x", domain, key.as_str()),
            (1, url, "id", key.as_str()),
            (1, url, domain, "whsec_c2hvcnQ="),
            (1, url, domain, key.trim_start_matches("whsec_")),
        ] {
            let told = read(url, domain, held).expect_err("refused");
            assert_eq!(told.len(), problems, "{told:?}");
            assert!(
                held.is_empty() || !told.concat().contains(held),
                "the key is never repeated"
            );
        }
    }

    #[test]
    fn a_person_is_read_whole_or_not_at_all() {
        let person = json!({
            "sub": ID, "address": format!("{ID}@id.example.test"), "status": "active", "handle": "max",
            "display_name": "Max", "premium": false, "signed_out_at": 5, "version": 3,
        });
        let read = Person::parse(&person).expect("a person");
        assert_eq!(
            (read.standing, read.version, read.signed_out_at),
            (Standing::Active, 3, 5)
        );
        for (name, value) in [
            ("sub", json!("max")),
            ("status", json!("asleep")),
            ("version", json!(0)),
            ("handle", Value::Null),
            ("signed_out_at", json!("5")),
        ] {
            let mut wrong = person.clone();
            wrong[name] = value;
            assert_eq!(Person::parse(&wrong), None, "{name}");
        }
        // What the login says of a deleted person: the highest version there is, and no names.
        let gone = json!({ "sub": ID, "status": "deleted", "version": 9_007_199_254_740_991_i64 });
        assert_eq!(
            Person::parse(&gone).expect("a person").standing,
            Standing::Deleted
        );
    }
}
