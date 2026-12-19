# Supabase: Authentication's Site URL, Redirect URLs, leaked-password check, manual identity
# linking (R3025000), password, email-change and refresh-token settings of each site's project, and
# the rest of Auth's security settings (sign-up, providers, factors, CAPTCHA, rate limits, token and
# session lifetimes, SMTP but its password; #2629), and nothing else.
# The schema belongs to the migrations, which `jackioh-server release` applies, and the keys are
# secrets (the Workers' `wrangler secret put` values, apps/edge/README.md).
#
# The token is SUPABASE_ACCESS_TOKEN (README.md, Tokens). Both projects are in one organization
# (jlore-studios), so one member's token reaches both.
provider "supabase" {}

locals {
  # Each site's own project (docs/deploy-cloudflare.md section 8): the VITE_SUPABASE_URL of
  # apps/web/.env.production and .env.staging, and each Worker's SUPABASE_URL in wrangler.jsonc.
  # Staging's is the original project, which production used until it got JackiOh-Production.
  supabase_production_ref = "fuzpvmjdejvbjcarypyi"
  supabase_staging_ref    = "exmjdaswedxhnzmpzqrq"
}

# Emailed links (sign-up confirmation, password reset) and OAuth sign-ins (R666) come back to the
# page's own origin's login path (`authRedirectUrl` in apps/web/src/net/auth.ts), and Supabase
# quietly swaps any `redirect_to` missing from `uri_allow_list` for `site_url`. Each project serves
# one site, so each lists that site's `/login` alone and its `site_url` is that site: no link sends a
# player to the other site, where the account does not exist (and an OAuth sign-in there would fail
# anyway, its PKCE verifier being in the storage of the origin that started it).
# Production's list also holds `https://jlorestudios.com/admin/`, the studio site's staff page, added in
# the dashboard and found there on 2026-12-18. It is written here so an apply keeps it; whether it
# stays is the owner's call (#2629).
#
# Leaked-password protection (`password_hibp_enabled`, Pro plan): a sign-up or a new password is
# checked against HaveIBeenPwned's list of breached passwords and refused when it is on it. Only the
# first five characters of the password's SHA-1 hash leave Supabase (k-anonymity). The client says
# why (`weakPasswordPwned` in apps/web/src/net/auth.ts). An existing password is never checked.
#
# #2629: a new password is at least AUTH_PASSWORD_MIN_LENGTH (crates/server/src/config.rs) long, as
# the client already asks (crates/server/tests/export_config.rs holds the two equal); an address change is confirmed from both the old and the new address; a
# refresh token is good for one use, so a stolen one dies at the player's next refresh. These three
# are Supabase's defaults or tighter, written here so the dashboard cannot loosen them unseen.
#
# #2629 §2: the rest of Auth's security settings, read from both projects' live configuration on
# 2026-12-18 (the Management API's /config/auth) and written here as they were, so a plan shows no
# change for them and the dashboard cannot change one unseen. The two projects are set alike. By group:
#   - Sign-up and sign-in: email and password sign-up open, an address confirmed before it signs in,
#     Google (R666; its client secret is Supabase's alone, never here), no phone, anonymous or
#     magic-link-free sign-in. Emailed codes are 8 digits and last an hour; one address is sent at most
#     one email a minute.
#   - Authenticator-app codes (R665) on; phone and passkey factors off.
#   - CAPTCHA off: none of the client's sign-in forms sends a token. It is carried to Better Auth's
#     sign-in (#8149 part 4), which replaces Supabase's.
#   - Auth's own rate limits, reviewed 2026-12-18 and kept (the dashboard's Authentication -> Rate
#     Limits): 30 emails an hour for the whole project (cutover.yml's EMAIL_PER_HOUR, through Resend);
#     per address, 30 sign-ups and sign-ins (`rate_limit_otp`), 30 code and link checks
#     (`rate_limit_verify`) and 150 token refreshes in five minutes.
#   - Tokens: an access token lasts an hour (Auth::verify checks `exp` with no leeway); a refresh
#     token is good for one use (above) and reusing one after its 10-second grace revokes the session.
#     No session timebox and no inactivity timeout: carried to #8149 part 4 with the CAPTCHA.
#   - The mail goes through Resend's SMTP from no-reply@jackioh.com. The password is a secret
#     (cutover.yml's smtp step writes it, with the four keys here) and stays out of this file.
#
# `auth` names only these keys, and the provider then reads and writes only them. An import
# reads every setting into state, so the first apply narrows the state to these keys and sends
# Supabase their values (README.md, The first import).
resource "supabase_settings" "production" {
  project_ref = local.supabase_production_ref

  auth = jsonencode({
    site_url              = "https://jackioh.com"
    uri_allow_list        = "https://jackioh.com/login,https://jlorestudios.com/admin/"
    password_hibp_enabled = true
    # R3025000: /account links and unlinks a provider for a signed-in player.
    security_manual_linking_enabled = true
    # #2629, above.
    password_min_length                = 12
    mailer_secure_email_change_enabled = true
    refresh_token_rotation_enabled     = true

    # #2629 §2, read from the project on 2026-12-18 (above).
    disable_signup                         = false
    external_email_enabled                 = true
    mailer_autoconfirm                     = false
    mailer_allow_unverified_email_sign_ins = false
    external_email_magic_link_disabled     = false
    external_phone_enabled                 = false
    external_anonymous_users_enabled       = false
    external_google_enabled                = true
    external_google_client_id              = "93902541672-9ucch37f5sil9sjvd0im3uff6hcb77u1.apps.googleusercontent.com"
    external_google_skip_nonce_check       = false
    mailer_otp_exp                         = 3600
    mailer_otp_length                      = 8
    smtp_max_frequency                     = 60

    mfa_totp_enroll_enabled      = true
    mfa_totp_verify_enabled      = true
    mfa_phone_enroll_enabled     = false
    mfa_phone_verify_enabled     = false
    mfa_web_authn_enroll_enabled = false
    mfa_web_authn_verify_enabled = false
    mfa_max_enrolled_factors     = 10
    passkey_enabled              = false

    security_captcha_enabled = false

    rate_limit_email_sent    = 30
    rate_limit_otp           = 30
    rate_limit_verify        = 30
    rate_limit_token_refresh = 150

    jwt_exp                                           = 3600
    security_refresh_token_reuse_interval             = 10
    sessions_timebox                                  = 0
    sessions_inactivity_timeout                       = 0
    sessions_single_per_user                          = false
    security_update_password_require_reauthentication = false

    smtp_host        = "smtp.resend.com"
    smtp_port        = "465"
    smtp_user        = "resend"
    smtp_admin_email = "no-reply@jackioh.com"
    smtp_sender_name = "JackiOh"
  })
}

resource "supabase_settings" "staging" {
  project_ref = local.supabase_staging_ref

  auth = jsonencode({
    site_url              = "https://staging.jackioh.com"
    uri_allow_list        = "https://staging.jackioh.com/login"
    password_hibp_enabled = true
    # R3025000: /account links and unlinks a provider for a signed-in player.
    security_manual_linking_enabled = true
    # #2629, above.
    password_min_length                = 12
    mailer_secure_email_change_enabled = true
    refresh_token_rotation_enabled     = true

    # #2629 §2, read from the project on 2026-12-18 (above).
    disable_signup                         = false
    external_email_enabled                 = true
    mailer_autoconfirm                     = false
    mailer_allow_unverified_email_sign_ins = false
    external_email_magic_link_disabled     = false
    external_phone_enabled                 = false
    external_anonymous_users_enabled       = false
    external_google_enabled                = true
    external_google_client_id              = "93902541672-9ucch37f5sil9sjvd0im3uff6hcb77u1.apps.googleusercontent.com"
    external_google_skip_nonce_check       = false
    mailer_otp_exp                         = 3600
    mailer_otp_length                      = 8
    smtp_max_frequency                     = 60

    mfa_totp_enroll_enabled      = true
    mfa_totp_verify_enabled      = true
    mfa_phone_enroll_enabled     = false
    mfa_phone_verify_enabled     = false
    mfa_web_authn_enroll_enabled = false
    mfa_web_authn_verify_enabled = false
    mfa_max_enrolled_factors     = 10
    passkey_enabled              = false

    security_captcha_enabled = false

    rate_limit_email_sent    = 30
    rate_limit_otp           = 30
    rate_limit_verify        = 30
    rate_limit_token_refresh = 150

    jwt_exp                                           = 3600
    security_refresh_token_reuse_interval             = 10
    sessions_timebox                                  = 0
    sessions_inactivity_timeout                       = 0
    sessions_single_per_user                          = false
    security_update_password_require_reauthentication = false

    smtp_host        = "smtp.resend.com"
    smtp_port        = "465"
    smtp_user        = "resend"
    smtp_admin_email = "no-reply@jackioh.com"
    smtp_sender_name = "JackiOh"
  })
}

import {
  to = supabase_settings.production
  id = local.supabase_production_ref
}

import {
  to = supabase_settings.staging
  id = local.supabase_staging_ref
}

# The one project's resource was `supabase_settings.auth`, at the project that is now staging's. A
# state that already holds it carries it over; with none, this does nothing.
moved {
  from = supabase_settings.auth
  to   = supabase_settings.staging
}
