# Supabase: Authentication's Site URL, Redirect URLs, leaked-password check, manual identity
# linking (R3025000), password, email-change and refresh-token settings of each site's project,
# and nothing else.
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
# `auth` names only these keys, and the provider then reads and writes only them. An import
# reads every setting into state, so the first apply narrows the state to these keys and sends
# Supabase their values (README.md, The first import).
resource "supabase_settings" "production" {
  project_ref = local.supabase_production_ref

  auth = jsonencode({
    site_url              = "https://jackioh.com"
    uri_allow_list        = "https://jackioh.com/login"
    password_hibp_enabled = true
    # R3025000: /account links and unlinks a provider for a signed-in player.
    security_manual_linking_enabled = true
    # #2629, above.
    password_min_length                = 12
    mailer_secure_email_change_enabled = true
    refresh_token_rotation_enabled     = true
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
