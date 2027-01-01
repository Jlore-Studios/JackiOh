//! AWS Signature Version 4, for the two calls a server on Amplify signs with its AWS key: its database's
//! password (`db::token`) and the deletion of a sign-in user (`auth::amplify`).

use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::{Digest as _, Sha256};

pub const AWS_ACCESS_KEY_ID: &str = "AWS_ACCESS_KEY_ID";
pub const AWS_SECRET_ACCESS_KEY: &str = "AWS_SECRET_ACCESS_KEY";
/// Only a borrowed key has one; the server's own does not.
pub const AWS_SESSION_TOKEN: &str = "AWS_SESSION_TOKEN";
pub const AWS_REGION: &str = "AWS_REGION";

#[derive(Clone)]
pub struct AwsKey {
    pub id: String,
    pub secret: String,
    pub session: Option<String>,
}

/// No `Debug`: it holds the key's secret half.
#[derive(Clone)]
pub struct Signer {
    region: String,
    key: AwsKey,
}

/// A POST of JSON, or a GET with no body, and the AWS service it is signed for.
pub struct Call<'a> {
    pub method: &'static str,
    pub service: &'a str,
    pub host: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub body: &'a str,
    /// Whether the body's hash is a header too, as AWS's own client sends it to a backend.
    pub names_hash: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn mac(key: &[u8], text: &str) -> Vec<u8> {
    let mut mac = <Hmac<Sha256>>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// `YYYYMMDDTHHMMSSZ`.
fn amz_date(at: time::OffsetDateTime) -> String {
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

impl Signer {
    pub fn new(region: &str, key: AwsKey) -> Self {
        Self {
            region: region.to_string(),
            key,
        }
    }

    /// From the environment; every missing name comes back at once.
    pub fn from_env(read: impl Fn(&str) -> Option<String>) -> Result<Self, Vec<String>> {
        let read = |name: &str| read(name).filter(|value| !value.is_empty());
        let missing: Vec<String> = [AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY, AWS_REGION]
            .into_iter()
            .filter(|name| read(name).is_none())
            .map(|name| format!("{name}: required when DATABASE_KIND is amplify, whose database password is a token this key asks for."))
            .collect();
        match (
            read(AWS_ACCESS_KEY_ID),
            read(AWS_SECRET_ACCESS_KEY),
            read(AWS_REGION),
        ) {
            (Some(id), Some(secret), Some(region)) => Ok(Self::new(
                &region,
                AwsKey {
                    id,
                    secret,
                    session: read(AWS_SESSION_TOKEN),
                },
            )),
            _ => Err(missing),
        }
    }

    pub fn region(&self) -> &str {
        &self.region
    }

    /// The headers that sign `call`, sent beside its `host`.
    pub fn headers(&self, call: &Call<'_>) -> Vec<(&'static str, String)> {
        self.headers_at(call, &amz_date(time::OffsetDateTime::now_utc()))
    }

    fn headers_at(&self, call: &Call<'_>, at: &str) -> Vec<(&'static str, String)> {
        let body = hex(&Sha256::digest(call.body));
        // In the order AWS signs them: by name.
        let mut signed = Vec::new();
        if !call.body.is_empty() {
            signed.push(("content-type", "application/json".to_string()));
        }
        signed.push(("host", call.host.to_string()));
        if call.names_hash {
            signed.push(("x-amz-content-sha256", body.clone()));
        }
        signed.push(("x-amz-date", at.to_string()));
        if let Some(session) = &self.key.session {
            signed.push(("x-amz-security-token", session.clone()));
        }
        let lines: String = signed
            .iter()
            .map(|(name, value)| format!("{name}:{value}\n"))
            .collect();
        let names = signed.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(";");
        let request = format!(
            "{}\n{}\n{}\n{lines}\n{names}\n{body}",
            call.method, call.path, call.query
        );
        let day = &at[..8];
        let scope = format!("{day}/{}/{}/aws4_request", self.region, call.service);
        let text = format!(
            "AWS4-HMAC-SHA256\n{at}\n{scope}\n{}",
            hex(&Sha256::digest(request))
        );
        let signing = [self.region.as_str(), call.service, "aws4_request"].iter().fold(
            mac(format!("AWS4{}", self.key.secret).as_bytes(), day),
            |held, part| mac(&held, part),
        );
        let signature = hex(&mac(&signing, &text));
        signed.retain(|(name, _)| *name != "host");
        signed.push((
            "authorization",
            format!(
                "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={names}, Signature={signature}",
                self.key.id
            ),
        ));
        signed
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn signer(session: Option<&str>) -> Signer {
        Signer::new(
            "us-east-2",
            AwsKey {
                id: "AKIDEXAMPLE".to_string(),
                secret: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string(),
                session: session.map(str::to_string),
            },
        )
    }

    /// Signed by botocore, AWS's own library, for the same requests and AWS's published example key.
    #[test]
    fn the_signature_is_the_one_awss_library_makes() {
        let password = Call {
            method: "POST",
            service: "signin",
            host: "us-east-2.oauth.signin.aws",
            path: "/v1/token",
            query: "x-amz-client-auth-method=iam",
            body: r#"{"grant_type":"client_credentials","resource":"amplifygen3.amazonaws.com"}"#,
            names_hash: false,
        };
        let deletion = Call {
            method: "POST",
            service: "amplifygen3",
            host: "x.backend.amplify.app",
            path: "/auth/admin/remove-user",
            query: "",
            body: r#"{"userId":"q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu"}"#,
            names_hash: true,
        };
        let count = Call {
            method: "GET",
            service: "amplifygen3",
            host: "x.backend.amplify.app",
            path: "/auth/admin/list-user-sessions",
            query: "userId=q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu",
            body: "",
            names_hash: true,
        };
        let borrowed = Some("SESSIONTOKENEXAMPLE");
        for (call, session, names, signature) in [
            (
                &password,
                None,
                "content-type;host;x-amz-date",
                "3d7b82b3d8150a91757b2e93c459d38ff3bb841b459739bd19c5a807a2ef0606",
            ),
            (
                &password,
                borrowed,
                "content-type;host;x-amz-date;x-amz-security-token",
                "9f2101d95c9ce9fd49e6ba341edd33b771c9ba5a2bf4837101bab5604ea7049a",
            ),
            (
                &deletion,
                None,
                "content-type;host;x-amz-content-sha256;x-amz-date",
                "2d82203a5a94ec35b1dbc909f9261b8a50ab2d4e269d97007f628c28198d64dc",
            ),
            (
                &deletion,
                borrowed,
                "content-type;host;x-amz-content-sha256;x-amz-date;x-amz-security-token",
                "62597269c113e04cc36ed74999c410e5741b90c43b317eec6a1cef2d1d949ab6",
            ),
            (
                &count,
                None,
                "host;x-amz-content-sha256;x-amz-date",
                "f230a1a6b6344ad50f8f1a50e1b78b89b8228697b29404e236ed9617992395c2",
            ),
            (
                &count,
                borrowed,
                "host;x-amz-content-sha256;x-amz-date;x-amz-security-token",
                "42dfed420a49458c992ff559e854ae336542ffe7b821aa82a73552ceedf2ed31",
            ),
        ] {
            let headers = signer(session).headers_at(call, "20261225T120000Z");
            let service = call.service;
            assert_eq!(
                headers.last(),
                Some(&(
                    "authorization",
                    format!(
                        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261225/us-east-2/{service}/aws4_request, \
                         SignedHeaders={names}, Signature={signature}"
                    )
                ))
            );
            assert_eq!(
                headers.len(),
                names.split(';').count(),
                "every signed header but host is sent"
            );
        }
    }

    #[test]
    fn every_missing_name_is_reported_at_once_and_an_empty_one_is_missing() {
        let Err(missing) = Signer::from_env(|name| (name == AWS_REGION).then(String::new)) else {
            panic!("no key is no signer");
        };
        assert_eq!(missing.len(), 3, "{missing:?}");
    }
}
