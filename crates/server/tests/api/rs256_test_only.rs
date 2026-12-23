//! Test-only RS256 key pair (§9.2): a project whose published signing key is RSA.

use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde_json::{Value, json};

const TEST_ONLY_RS256_KID: &str = "rs256-test-only";

const TEST_ONLY_RS256_JWK_N: &str = "\
3-1D4xMvEw772NcEsnCZ13xh0vS8YDpaIJvf8oQDiTlmjg4ToxPXePJtxsRmJNbdmt1qNsQy6ri3CgbnK71wyoey\
g4Bi0_56grt8hfRTmOgKWqN-svbRd8X1uHvaFMUbqebjMTzoKRVCyxBlCWSESYtyXjgx3pzHjZ3dT8jPxSjWd0Tb\
XQzAVv1S9le1lkMnEGZv4Ib4hZiB9Fft5dICZ1SwKE4O8vbkfn6tlNkZV0P5bQNCtVlzW2XByX1nrtfVM5d76zcQ\
P8yFnhsVYELq3cxWYR5cMYY_A-XK_OM_0JTMsGr8jdfJF8A5c70noJKVDBUgicDqkCAzXV1Sf2u8uQ";

const TEST_ONLY_RS256_PRIVATE_PEM: &str = "\
-----BEGIN PRIVATE KEY-----\n\
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDf7UPjEy8TDvvY\n\
1wSycJnXfGHS9LxgOlogm9/yhAOJOWaODhOjE9d48m3GxGYk1t2a3Wo2xDLquLcK\n\
BucrvXDKh7KDgGLT/nqCu3yF9FOY6Apao36y9tF3xfW4e9oUxRup5uMxPOgpFULL\n\
EGUJZIRJi3JeODHenMeNnd1PyM/FKNZ3RNtdDMBW/VL2V7WWQycQZm/ghviFmIH0\n\
V+3l0gJnVLAoTg7y9uR+fq2U2RlXQ/ltA0K1WXNbZcHJfWeu19Uzl3vrNxA/zIWe\n\
GxVgQurdzFZhHlwxhj8D5cr84z/QlMywavyN18kXwDlzvSegkpUMFSCJwOqQIDNd\n\
XVJ/a7y5AgMBAAECggEAAV7uEXYzZyx3G9OFJddNBpkUu215uCUWgPVmhsRXUszu\n\
wcpFEhrm/ZVbJeJbgoVsnRJ9IF5Ngxfwyh25gJA/IB5G8eMkhIod4EfOWIuV9dOs\n\
OVqfrFZlrEc79kGPCwPoSj8tmN/3xxI1DHhkBfPlk2wVHfQkg5zC4/nZbWM1uM4N\n\
dr9luWKXahpbhfWdYge5W896h9TV5uNJhh9W0cu7sn7sSAZzhY2kwFoAqImmrnSc\n\
6+YJKYsfJ3cRH1A1N+A0xJErWCW0Hg6L1PW5yzpf4rgBRPYHd1O+0ZgrC18k8HjS\n\
riBnZAmqR09Ly1+S8pNJI8wXoS075hvixxa6zlHlYQKBgQDyUj886ncuC9GzW4y/\n\
X4iCycSnbHSfhKYcCDyqaU49oJD8gnpw79zAR0dEOzzuVBnvaFa5sH/NpCRdTe+g\n\
G/2scssfFT62hJWyws9NbJ1rxR+4G0AwYOmlSpxx6Fi5zoN2VTzcU13g71OQ4w/k\n\
UzHbUBeNUXyGjVGs0hSXuy0Z3QKBgQDskTPFQR9l80KT6rh+eu+cJnLbhpkGvVEV\n\
Im5hIpMmo+l9suL3FgL52ZMpc7OjKODt3w3eR8usvkLN6DNXukUzvsvooTvRls17\n\
oF0qoRksNptFFxjbklPEAONbam9FKw6Pbug+kyJqNz6Frm6GlryJUIQxrR+3YaLT\n\
QhdIAdGWjQKBgQDAMsYfveSrrAo21X1saQywl/KXzOkvgRnzkAD2NTIupUV6Us9k\n\
9otEIwT+tHGeoywy/LIU9E5aQD/rlZ5jgvAQsLg1PjeQsta9g9DDG0w9J4wCDfM6\n\
rBOF3Aj8PArrzUXuPKtaIfGLMKg6ei6nrekUh5E2sJQxcLOAfNyCgJ7ELQKBgQCC\n\
4/A2EssxmH/c4cEE0jZjOm7Qgc+HiBYl0HAsNHogpg6ZqvGjbr1kynp/M/JPs12I\n\
n6LHuwe5Y2gJD5Hg10JU2Btwck1rsLmuzlLeNFZ+PRR6DMaHLpZEW41wVhqMtb8P\n\
o3jCrpwbEsf4JUQoGZzliPQrnDNxPoddxjKld8QkPQKBgG5KVDtwsF+t4IRx3rDS\n\
hskNXd/+PHaYCEoTb6s4KmfQK3yYK6J80Vk74mM8yo0YpdMjdR67Fy37D9jntcJ0\n\
NFuyAj9emqDagp0PiKzggfQrG6CcZGtXBjW4IoGX00I07f8OPYPTMEGe3D6/P+Ot\n\
Yz6NtvaJnpBoPJmPGp50aIdN\n\
-----END PRIVATE KEY-----\n";

/// The scripted JWKS body serving the test-only key.
pub(crate) fn jwks_body() -> Value {
    json!({ "keys": [{
        "kty": "RSA",
        "n": TEST_ONLY_RS256_JWK_N,
        "e": "AQAB",
        "kid": TEST_ONLY_RS256_KID,
        "alg": "RS256",
        "use": "sig",
    }] })
}

/// An RS256 token over `claims` as they stand, signed by the test-only key.
pub(crate) fn sign(claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(TEST_ONLY_RS256_KID.to_string());
    let key = EncodingKey::from_rsa_pem(TEST_ONLY_RS256_PRIVATE_PEM.as_bytes())
        .expect("the test-only private key parses");
    jsonwebtoken::encode(&header, claims, &key).expect("a test-only RS256 token")
}
