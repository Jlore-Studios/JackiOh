//! Authenticator apps on Amplify (R9324002): `/api/auth/second-factor`. Each route takes a session that may
//! still owe its code, which no other route honors, so each checks the token itself. A Supabase session's
//! app is Supabase's (R665), and these answer 503 for it.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bearer_token, json, rate_limited};
use crate::app::App;
use crate::auth::amplify::AmplifyAuth;
use crate::auth::second_factor::FactorError;
use crate::auth::{Auth, AuthError};
use crate::social::no_content;

const NOT_HERE_MESSAGE: &str = "this site's sign-in service keeps authenticator apps itself";
const ALREADY_ON_MESSAGE: &str = "this account has an authenticator app already; remove it first";
const NO_APP_MESSAGE: &str = "this account has no authenticator app";
const WRONG_CODE_MESSAGE: &str = "that code didn't work; type the newest one your app shows";
const TOO_MANY_MESSAGE: &str = "too many codes tried; wait, then try again";

fn refusal(error: FactorError) -> ApiError {
    match error {
        FactorError::Session(AuthError::Unavailable(message)) => {
            ApiError::new(ApiErrorCode::Unavailable, message)
        }
        FactorError::Session(_) => ApiError::new(ApiErrorCode::Unauthorized, "sign in first"),
        FactorError::AlreadyOn => ApiError::new(ApiErrorCode::Conflict, ALREADY_ON_MESSAGE),
        FactorError::NoApp => ApiError::new(ApiErrorCode::NotFound, NO_APP_MESSAGE),
        FactorError::WrongCode => {
            tracing::warn!(event = "auth.second_factor.wrong_code");
            ApiError::new(ApiErrorCode::InvalidCode, WRONG_CODE_MESSAGE)
        }
        FactorError::TooMany(wait) => rate_limited(TOO_MANY_MESSAGE, wait),
    }
}

fn asked<'a>(app: &'a App, req: &Req) -> Result<(&'a AmplifyAuth, String), ApiError> {
    let Auth::Amplify(auth) = &app.auth else {
        return Err(ApiError::new(ApiErrorCode::Unavailable, NOT_HERE_MESSAGE));
    };
    let token = bearer_token(&req.headers).ok_or(AuthError::Invalid);
    Ok((auth, token.map_err(|error| refusal(error.into()))?))
}

/// `GET /api/auth/second-factor`: whether the account has an app on, and whether this session has proved it.
pub async fn get_state(app: &Arc<App>, req: Req) -> ApiResult {
    let (auth, token) = asked(app, &req)?;
    let state = auth.factor_state(&token).await.map_err(refusal)?;
    Ok(json(200, json!({ "on": state.on, "proved": state.proved })))
}

/// `POST /api/auth/second-factor`: a new secret, shown this once, which a proved code turns on.
pub async fn post_start(app: &Arc<App>, req: Req) -> ApiResult {
    let (auth, token) = asked(app, &req)?;
    let made = auth.start_factor(&token).await.map_err(refusal)?;
    Ok(json(
        201,
        json!({ "secret": made.secret, "uri": made.uri, "qr": made.qr }),
    ))
}

/// `POST /api/auth/second-factor/prove` `{ code }`.
pub async fn post_prove(app: &Arc<App>, req: Req) -> ApiResult {
    let (auth, token) = asked(app, &req)?;
    let Some(Value::String(code)) = req.body.get("code") else {
        return Err(ApiError::new(
            ApiErrorCode::BadRequest,
            "\"code\" must be a string",
        ));
    };
    auth.prove_factor(&token, code).await.map_err(refusal)?;
    Ok(no_content())
}

/// `DELETE /api/auth/second-factor`: off, from a session that has proved it.
pub async fn delete_factor(app: &Arc<App>, req: Req) -> ApiResult {
    let (auth, token) = asked(app, &req)?;
    auth.remove_factor(&token).await.map_err(refusal)?;
    Ok(no_content())
}
