//! Authenticator apps on Amplify (R9324002): the server keeps each account's secret, sealed, and checks the
//! codes itself, because Amplify asks for one after a password alone. The codes are RFC 6238's, as every
//! authenticator app makes them: SHA-1, six digits, thirty seconds.

use qrcodegen::{QrCode, QrCodeEcc};
use ring::hmac;
use ring::rand::{SecureRandom as _, SystemRandom};
use subtle::ConstantTimeEq as _;

use super::amplify::AmplifyAuth;
use super::{AuthError, AuthUser};
use crate::config::{
    MS_PER_SECOND, SECOND_FACTOR_CODE_DIGITS, SECOND_FACTOR_CODE_SECONDS, SECOND_FACTOR_ISSUER,
    SECOND_FACTOR_SECRET_BYTES,
};
use crate::seal::SECOND_FACTOR_SECRET;

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const BASE32_BITS: u32 = 5;
/// The blank modules a scanner needs around a QR code (ISO/IEC 18004).
const QR_QUIET_MODULES: i32 = 4;

/// Whether an account has an app on, and whether this session has proved a code from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FactorState {
    pub on: bool,
    pub proved: bool,
}

/// What the account screen shows once: the secret to type, and the same as the link a QR code holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Enrolment {
    pub secret: String,
    pub uri: String,
    /// `uri` as an SVG image.
    pub qr: String,
}

/// Holds a secret, so it names nothing.
impl std::fmt::Debug for Enrolment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrolment").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactorError {
    /// About the session, not the app.
    Session(AuthError),
    /// An app is on already: it goes off before another comes.
    AlreadyOn,
    /// There is no app to prove or to remove.
    NoApp,
    /// Not this app's code now, or one used already.
    WrongCode,
    /// Too many tries, and how long to wait (ms).
    TooMany(i64),
}

impl From<AuthError> for FactorError {
    fn from(error: AuthError) -> Self {
        FactorError::Session(error)
    }
}

fn base32(bytes: &[u8]) -> String {
    let (mut out, mut held, mut bits) = (String::new(), 0u32, 0);
    for byte in bytes {
        held = held << 8 | u32::from(*byte);
        bits += 8;
        while bits >= BASE32_BITS {
            bits -= BASE32_BITS;
            out.push(char::from(BASE32[(held >> bits & 31) as usize]));
        }
    }
    if bits > 0 {
        out.push(char::from(BASE32[(held << (BASE32_BITS - bits) & 31) as usize]));
    }
    out
}

fn step_at(now: i64) -> i64 {
    now / (SECOND_FACTOR_CODE_SECONDS * MS_PER_SECOND)
}

fn code_at(secret: &[u8], step: i64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = hmac::sign(&key, &step.to_be_bytes());
    let tag = tag.as_ref();
    let at = usize::from(tag[tag.len() - 1] & 0xf);
    let word = u32::from_be_bytes([tag[at] & 0x7f, tag[at + 1], tag[at + 2], tag[at + 3]]);
    let width = SECOND_FACTOR_CODE_DIGITS;
    format!("{:0width$}", word % 10u32.pow(width as u32))
}

/// The step `code` belongs to: the one now, or one either side for a clock that is a little off.
fn step_of(secret: &[u8], code: &str, now: i64) -> Option<i64> {
    let step = step_at(now);
    (step - 1..=step + 1).find(|step| bool::from(code_at(secret, *step).as_bytes().ct_eq(code.as_bytes())))
}

/// Digits alone; people type the space their app shows.
fn cleaned(code: &str) -> Option<String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    (code.len() == SECOND_FACTOR_CODE_DIGITS && code.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some(code)
}

fn enrolment(secret: &[u8], user: &AuthUser) -> Enrolment {
    let secret = base32(secret);
    let label = user.email.as_deref().unwrap_or(&user.user_id);
    let mut uri = reqwest::Url::parse("otpauth://totp/").expect("a constant address");
    uri.set_path(&format!("/{SECOND_FACTOR_ISSUER}:{label}"));
    uri.query_pairs_mut()
        .append_pair("secret", &secret)
        .append_pair("issuer", SECOND_FACTOR_ISSUER);
    let uri = String::from(uri);
    let qr = qr_svg(&uri);
    Enrolment { secret, uri, qr }
}

/// `text` as a QR code, one SVG path on white. Empty for a text too long for one, which leaves the secret to type.
fn qr_svg(text: &str) -> String {
    let Ok(code) = QrCode::encode_text(text, QrCodeEcc::Medium) else {
        return String::new();
    };
    let side = code.size() + 2 * QR_QUIET_MODULES;
    let mut dark = String::new();
    for y in 0..code.size() {
        for x in (0..code.size()).filter(|x| code.get_module(*x, y)) {
            let (left, top) = (x + QR_QUIET_MODULES, y + QR_QUIET_MODULES);
            dark.push_str(&format!("M{left} {top}h1v1h-1z"));
        }
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" shape-rendering="crispEdges"><path fill="#fff" d="M0 0h{side}v{side}H0z"/><path d="{dark}"/></svg>"##
    )
}

fn unavailable(event: &'static str, reason: impl std::fmt::Display) -> FactorError {
    tracing::error!(event = event, %reason);
    FactorError::Session(super::amplify::unavailable())
}

impl AmplifyAuth {
    /// Asked without the app's code, since it is what a page asks to learn that one is owed.
    pub async fn factor_state(&self, token: &str) -> Result<FactorState, FactorError> {
        Ok(self.factor_session(token).await?.1)
    }

    async fn factor_session(&self, token: &str) -> Result<(AuthUser, FactorState), FactorError> {
        let user = self.account(token).await?;
        let state = self
            .accounts
            .factor_state(&user.user_id, &Self::session_key(token), self.now())
            .await
            .map_err(|error| unavailable("auth.second_factor.unread", error))?;
        Ok((user, state))
    }

    /// A new secret, in place of any never confirmed. It counts for nothing until a code from it is proved.
    pub async fn start_factor(&self, token: &str) -> Result<Enrolment, FactorError> {
        let (user, state) = self.factor_session(token).await?;
        if state.on {
            return Err(FactorError::AlreadyOn);
        }
        let mut secret = [0u8; SECOND_FACTOR_SECRET_BYTES];
        SystemRandom::new()
            .fill(&mut secret)
            .map_err(|_| unavailable("auth.second_factor.random", "no randomness"))?;
        let sealed = self
            .keys
            .seal(SECOND_FACTOR_SECRET, &user.user_id, &secret)
            .map_err(|error| unavailable("auth.second_factor.unsealed", error))?;
        let started = self
            .accounts
            .start_factor(&user.user_id, &sealed)
            .await
            .map_err(|error| unavailable("auth.second_factor.unwritten", error))?;
        // Another tab confirmed one meanwhile.
        started
            .then(|| enrolment(&secret, &user))
            .ok_or(FactorError::AlreadyOn)
    }

    /// Proves this session, and turns the app on if it was not. Every try counts, right or wrong.
    pub async fn prove_factor(&self, token: &str, code: &str) -> Result<(), FactorError> {
        let user_id = self.account(token).await?.user_id;
        let now = self.now();
        if !self.factor_tries.allow(&user_id, now) {
            return Err(FactorError::TooMany(
                self.factor_tries.retry_after_ms(&user_id, now),
            ));
        }
        let sealed = self
            .accounts
            .factor_secret(&user_id)
            .await
            .map_err(|error| unavailable("auth.second_factor.unread", error))?
            .ok_or(FactorError::NoApp)?;
        let secret = self
            .keys
            .open(SECOND_FACTOR_SECRET, &user_id, &sealed)
            .map_err(|error| unavailable("auth.second_factor.unopened", error))?;
        let step = cleaned(code)
            .and_then(|code| step_of(&secret, &code, now))
            .ok_or(FactorError::WrongCode)?;
        let proved = self
            .accounts
            .prove_factor(&user_id, &sealed, step, &Self::session_key(token), now)
            .await
            .map_err(|error| unavailable("auth.second_factor.unwritten", error))?;
        if !proved {
            return Err(FactorError::WrongCode);
        }
        self.forget_sessions(&user_id);
        Ok(())
    }

    /// Turns the app off, which takes a session that has proved it.
    pub async fn remove_factor(&self, token: &str) -> Result<(), FactorError> {
        let (user, state) = self.factor_session(token).await?;
        if !state.on {
            return Err(FactorError::NoApp);
        }
        if !state.proved {
            return Err(AuthError::Invalid.into());
        }
        self.accounts
            .remove_factor(&user.user_id)
            .await
            .map_err(|error| unavailable("auth.second_factor.unwritten", error))?;
        self.forget_sessions(&user.user_id);
        Ok(())
    }
}

/// For tests: the code an app that holds `secret` (base32) shows at `now`.
pub fn code_for(secret: &str, now: i64) -> String {
    let (mut bytes, mut held, mut bits) = (Vec::new(), 0u32, 0);
    for letter in secret.bytes() {
        let value = BASE32.iter().position(|held| *held == letter).expect("base32");
        held = held << BASE32_BITS | value as u32;
        bits += BASE32_BITS;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits & 0xff) as u8);
        }
    }
    code_at(&bytes, step_at(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 6238's test secret and its SHA-1 codes, whose last six digits are what an app shows.
    const RFC_SECRET: &[u8] = b"12345678901234567890";

    #[test]
    fn r9324002_the_codes_are_rfc_6238s() {
        for (seconds, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(code_at(RFC_SECRET, step_at(seconds * 1000)), code, "{seconds}");
        }
    }

    #[test]
    fn r9324002_a_code_is_good_one_step_either_side_and_no_further() {
        let now = 1_111_111_109_000;
        let step = step_at(now);
        for off in -1..=1 {
            assert_eq!(
                step_of(RFC_SECRET, &code_at(RFC_SECRET, step + off), now),
                Some(step + off)
            );
        }
        for off in [-2, 2] {
            assert_eq!(
                step_of(RFC_SECRET, &code_at(RFC_SECRET, step + off), now),
                None,
                "{off}"
            );
        }
    }

    #[test]
    fn a_secret_reads_back_as_the_app_types_it() {
        assert_eq!(base32(RFC_SECRET), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32(b"f"), "MY");
        assert_eq!(code_for(&base32(RFC_SECRET), 59_000), "287082");
        assert_eq!(cleaned(" 287 082"), Some("287082".to_string()));
        for bad in ["28708", "2870820", "28708x", "", "２８７０８２"] {
            assert_eq!(cleaned(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_apps_link_names_the_site_and_the_account_and_debug_names_no_secret() {
        let user = AuthUser {
            user_id: "u1".to_string(),
            email: Some("a&b?c@example.test".to_string()),
            email_verified: true,
            app_metadata: Default::default(),
            second_factor: false,
        };
        let made = enrolment(RFC_SECRET, &user);
        assert_eq!(
            made.uri,
            "otpauth://totp/JackiOh:a&b%3Fc@example.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=JackiOh"
        );
        assert!(!format!("{made:?}").contains("GEZD"));
    }

    #[test]
    fn the_qr_code_is_drawn_module_by_module_with_its_quiet_edge() {
        let text = "otpauth://totp/JackiOh:a@example.test?secret=GEZDGNBV&issuer=JackiOh";
        let code = QrCode::encode_text(text, QrCodeEcc::Medium).expect("short enough");
        let svg = qr_svg(text);
        let side = code.size() + 2 * QR_QUIET_MODULES;
        assert!(svg.starts_with("<svg ") && svg.contains(&format!("viewBox=\"0 0 {side} {side}\"")));
        let dark: usize = (0..code.size())
            .map(|y| (0..code.size()).filter(|x| code.get_module(*x, y)).count())
            .sum();
        assert_eq!(svg.matches("h1v1h-1z").count(), dark);
        // The finder pattern's first module, inside the quiet edge.
        assert!(svg.contains(&format!("M{QR_QUIET_MODULES} {QR_QUIET_MODULES}h1")));
        assert!(!svg.contains("otpauth"));
        assert_eq!(qr_svg(&"x".repeat(5_000)), "");
    }
}
