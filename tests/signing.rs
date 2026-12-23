//! Signatures against the examples that the vendor publishes, and the promise that no key
//! material is printed.
//!
//! The HMAC-SHA256 examples are in the vendor's REST API documentation, with their key and their
//! signatures. The HMAC-SHA512 expectation is test case 2 of RFC 4231, which no venue owns. The
//! Ed25519 example is the vendor's FIX logon example, with its example key and signature: the
//! REST documentation prints no Ed25519 key that can be checked. The RSA
//! example key is the sample key from the vendor's SDK documentation, and it has 1024 bits. The
//! vendor publishes no RSA signature that matches a published key. So the RSA expectation was
//! computed with `openssl dgst -sha256 -sign`, an implementation that does not share code with
//! this crate, over a 2048-bit key that `openssl genpkey` made for this test. That key signs
//! for no account.

#![cfg(any(feature = "hmac", feature = "rsa", feature = "ed25519"))]

use hfat_core::Credentials;

#[cfg(feature = "hmac")]
const HMAC_SECRET_KEY: &str = "NhqPtmdSJYdKjVHjA7PZj4Mge3R5YNiP1e3UZjInClVN65XAbvqqM6A7H5fATj0j";

#[cfg(feature = "rsa")]
const RSA_PEM: &str = r"-----BEGIN PRIVATE KEY-----
MIIEuwIBADANBgkqhkiG9w0BAQEFAASCBKUwggShAgEAAoIBAQCRT5P7mRzkkADC
d/8JfvBHagp4/RpyPcEUhMRdH3kiXRtwLPJvBOwVZVqvHOpxd2g6/L7+Syn+D8pe
mbVUIFFHqK8SggERe3DCmeoDqv9U45EKP/KDKO3Om1oR0eazF2EA4WhCwBItlC0Y
FSN4PmFcaHXlAiWnxW0CSNU/T7fHFZo8vZC9s7a0E7rLrMPlhBUI3TVA6e6mJmn1
MWCMk3PlXeJ1dPCeU9bFbs6WDw6p1+JTb7KbEzOkB0b0JAQ2BSiO4cbccheTTyE0
EO6EjZB7TT7koGtnHG4mLOEikEOWTsPGnzmj9g5SBh8metiiTdk0dg8O/uh5cQfJ
xkwp4xi7AgMBAAECggEACVYGOVFfvIT5XNqTgECvn2b+FUKYbblEq9TRPkpvYKMq
yCJF0UGNCYg23gQK7A9dRazyIynLy479fuZ78qkWOncUCH8Md9sT0Oz3+WmweKZx
Ayo99+oBSBejHydP8zcP/HEptGAyysriZXxg3bDkVdOVqjO2ck5fmpijWtX8W3C8
Y6LYyCJDtegTfNCzzLZDQtbrKkeTGHrJCkE3XJu4XA+L423ei5HixUoF3W6qlkhe
TibeFDJSeOcv+bbpgl3d0ULajLDxPgPrx3462Y0S6Szzzz8Yf/qieAUBCMO9O2MX
VsThX/ysCdiD5nb5FnTX4FUa3jFFPeNCqkr+uXVVgQKBgQDLhLRPthEdkloIb4H3
OhDxwTJ5XEBGE/QUV9YeCFcrhl3rQJJBCslUplqwzN1Tx38xUOLQNA/F+A/oTj7w
wLX+RaG8nRFelKLJFrsqtT4tpM2ak2N0QBE114g8TVlswkKEOoqbyYLXqTVlW+zR
J8+ZMF5Jo3oLWKnM3zTq1cqGswKBgQC2yEueuH5fPd4XOwAfWZyk6k+TxlciAGkK
kTjKWZISElGuZHG5im+IqBwH7ohOHqP20J/rnplQx21Ybq1FJ10Y1FCrbi7AMRr3
7WKXuW1ux5dVbhUY7m7HoQlC4ZHqLLZRGyUlGKnuHcHI7l9dE4FujmjNfPB4Vez4
6rXMD+rp2QKBgQC/sWoo3oO2h+AXq/gNhnrpSyEgoFzF5Qt0kdtTBGYez/vslzBq
5R8HhX1MpFogDHtoVxicJT1qKaHKHNE58To6mxmhT4xJutStdaSrsHU1htJGM2ds
2t+bCD0BF5YQU9VVONLPs/ly6qUpqHEh/E6UqrNUxw8wWr3tA5yTSPXu8wJ/IY6k
U3+Ls/Cn1Zv/acIKAD0EXx0K4jMxFb+TrZLEPo0eceX++xFvaKd0fgBNBgqaD7Y9
pgR4IVx7tsCbDxcrAGP6a37PFnnteZcbgr+IV85M+mI7fVhI/l2SVbUUFOogjsNt
DmJ40D6mVT1uRKhQGvwKQa+udmlQGGL+/XfuqQKBgHp7vbKm4k5tlVVy/yFa6vm6
UODpm2MJYS8BFjRwhR/ekflldY1Boyj5Mxf5OrbNEXcFpa2FQqEfy6uTu4xATCAm
tBoqkpEbzj96bfkeK3zgsKsGT8nZqgitSroH4jGyGjA7C7sdqc0Uwu6ccSTjSgbt
YqvWZNhYWNCn+c6Qp75i
-----END PRIVATE KEY-----
";

#[cfg(feature = "rsa")]
const VENDOR_SAMPLE_RSA_PEM_1024_BITS: &str = r"-----BEGIN PRIVATE KEY-----
MIICdwIBADANBgkqhkiG9w0BAQEFAASCAmEwggJdAgEAAoGBANAAMnEOR1NIBIbw
nDwHu19L/Jv0s4eEDHEjQ24OHjkHQ3CHWj4Ik4iFZyX9MvQsmZEzkDx8mJkkgAmI
GjYkkZhEny1z6GPW55+ruo4dLYIRurESYRufZxI49BtIeLOOwL9ZFOnVfxBh8T7x
yCvMmMcF93Suv6RcbTWXk8EC0pkXAgMBAAECgYA2cXbChNxCfj1BHMWoKNXwkbEj
GR/MvtGK45IIwoVCpBYQ5DzIs/H58AEZvnaR1wKzMO32Bx7iJt2koQ1LUrMQ0UB9
ydxhP2BogHvt9ZDI49+UPkTS92HMgPixi6O1HE6nOOu4rHR+6j7pdGcB+dneTwgP
ngWdk71VsbX8ZzPZsQJBAOGPmztuIpgXCxPlyLWCuEa9zTKc9lHiBe65ZN1jvUq1
GCLClVcx/oEtEb9CCo7u1vacr/1sGFPxgBdvzv2y8HMCQQDsEfGEhp/79keDnjvJ
Z+TLfP4r+u1Gw0gAuj4Cay316K3f3q2OEqNm9lMNzg5dVYb78sVRd+guZ88u9etR
BX/NAkAheIrjdcNiaED3keiHrr8jmDSj5xDSM8UHmLEz/QHw3RCYz+ETUFLg3kw8
4lLoxN5XOAcRhwHRKwwD7k577RqrAkEAhBiGTOIII7Vrzvp7+fdoz3ThxTpkC3S6
la2hhTj0PuY0ZVD1TMqhJLwxPUhQQWnaXqE6SJwQD+eGx4BUbMHnAQJBAKomO+rK
7ycU9OSRpEbPt2yQskwCcY2fiLgDy0Sy1hWmp/e5Cowt2Uyzp6uk/4QwMkfFApYz
WtvjrnRkru19rMw=
-----END PRIVATE KEY-----
";

#[cfg(feature = "ed25519")]
const ED25519_PEM: &str = r"-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEIIJEYWtGBrhACmb9Dvy+qa8WEf0lQOl1s4CLIAB9m89u
-----END PRIVATE KEY-----
";

#[cfg(feature = "hmac")]
#[test]
fn hmac_sha256_matches_the_published_signature_of_an_ascii_symbol() {
    let credentials = Credentials::hmac_sha256("api-key", HMAC_SECRET_KEY);

    let signature = credentials
        .sign(
            b"symbol=LTCBTC&side=BUY&type=LIMIT&timeInForce=GTC&quantity=1&price=0.1&recvWindow=5000&timestamp=1499827319559",
        )
        .unwrap();

    assert_eq!(
        signature.to_hex(),
        "c8db56825ae71d6d79447849e617115f4a920fa2acdcab2b053c4b2838bd6b71"
    );
}

#[cfg(feature = "hmac")]
#[test]
fn hmac_sha256_signs_the_percent_encoded_bytes_it_is_given() {
    let credentials = Credentials::hmac_sha256("api-key", HMAC_SECRET_KEY);

    let signature = credentials
        .sign(
            b"symbol=%EF%BC%91%EF%BC%92%EF%BC%93%EF%BC%94%EF%BC%95%EF%BC%96&side=BUY&type=LIMIT&timeInForce=GTC&quantity=1&price=0.1&recvWindow=5000&timestamp=1499827319559",
        )
        .unwrap();

    assert_eq!(
        signature.to_hex(),
        "e1353ec6b14d888f1164ae9af8228a3dbd508bc82eb867db8ab6046442f33ef3"
    );
}

#[cfg(feature = "hmac")]
#[test]
fn hmac_with_sha512_matches_the_published_test_vector() {
    let credentials = Credentials::hmac_sha512("api-key", "Jefe");

    let signature = credentials.sign(b"what do ya want for nothing?").unwrap();

    assert_eq!(credentials.key_kind(), hfat_core::KeyKind::HmacSha512);
    assert_eq!(
        signature.to_hex(),
        "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea250554\
         9758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"
    );
}

#[cfg(feature = "ed25519")]
#[test]
fn ed25519_matches_the_published_signature() {
    let credentials = Credentials::ed25519_from_pkcs8_pem("api-key", ED25519_PEM).unwrap();

    let signature = credentials
        .sign("A\u{1}EXAMPLE\u{1}SPOT\u{1}1\u{1}20240627-11:17:25.223".as_bytes())
        .unwrap();

    assert_eq!(
        signature.to_base64(),
        "4MHXelVVcpkdwuLbl6n73HQUXUf1dse2PCgT1DYqW9w8AVZ1RACFGM+5UdlGPrQHrgtS3CvsRURC1oj73j8gCA=="
    );
}

#[cfg(feature = "rsa")]
#[test]
fn rsa_matches_the_signature_that_openssl_computes() {
    let credentials = Credentials::rsa_from_pkcs8_pem("api-key", RSA_PEM).unwrap();

    let signature = credentials
        .sign(
            b"symbol=BTCUSDT&side=SELL&type=LIMIT&timeInForce=GTC&quantity=1&price=0.2&timestamp=1668481559918&recvWindow=5000",
        )
        .unwrap();

    assert_eq!(
        signature.to_base64(),
        "cYyRzQb07qPW74ZJ5BesCglUeoEqQtNqK23cAbTrV7d31HqiFBCF0VDDe/72yd6HBivuKQPZNx6ctFrKc7XzLvsIVBffsu2X71f7pxqiSKyD+za/VwOL+9um9zv8ScpWmdzzzHMwSdZd7DWraogR1K9nYFL4xKMgSuHDGKqsgY1mrfNYE38AsKaUYBs1iy3dtGuixm4/sFBGi1UNHpYANSt1/sNZSxhVkpYvDbcYvrfXPP3Yl+eOynS3IF7IYup4YYSeL/bL3HiqkW/th9eByIY/LbgiLpj2yNxqAPc8xb8/57m8g7Vwj4JZCUDnGIkE5xSmTns//ONnMRzDhQUzbw=="
    );
}

#[cfg(feature = "rsa")]
#[test]
fn a_text_that_is_not_an_rsa_key_is_refused() {
    let error = Credentials::rsa_from_pkcs8_pem("api-key", "not a key").unwrap_err();

    assert!(
        error
            .to_string()
            .starts_with("the private key could not be read as an RSA key"),
        "{error}"
    );
}

#[cfg(feature = "rsa")]
#[test]
fn an_rsa_key_of_1024_bits_is_refused() {
    let error =
        Credentials::rsa_from_pkcs8_pem("api-key", VENDOR_SAMPLE_RSA_PEM_1024_BITS).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the private key could not be read as an RSA key in PKCS#8 PEM form: TooSmall"
    );
}

#[cfg(feature = "rsa")]
#[test]
fn a_pkcs1_key_is_refused_with_its_label_named() {
    let pkcs1_label = RSA_PEM
        .replace("BEGIN PRIVATE KEY", "BEGIN RSA PRIVATE KEY")
        .replace("END PRIVATE KEY", "END RSA PRIVATE KEY");

    let error = Credentials::rsa_from_pkcs8_pem("api-key", &pkcs1_label).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the private key could not be read as an RSA key in PKCS#8 PEM form: the PEM label is \"RSA PRIVATE KEY\", which marks a PKCS#1 key"
    );
}

#[cfg(all(feature = "rsa", feature = "ed25519"))]
#[test]
fn a_key_of_the_other_type_is_refused() {
    let rsa_as_ed25519 = Credentials::ed25519_from_pkcs8_pem("api-key", RSA_PEM).unwrap_err();
    let ed25519_as_rsa = Credentials::rsa_from_pkcs8_pem("api-key", ED25519_PEM).unwrap_err();

    assert!(
        rsa_as_ed25519
            .to_string()
            .starts_with("the private key could not be read as an Ed25519 key"),
        "{rsa_as_ed25519}"
    );
    assert!(
        ed25519_as_rsa
            .to_string()
            .starts_with("the private key could not be read as an RSA key"),
        "{ed25519_as_rsa}"
    );
}

#[test]
fn the_debug_output_holds_no_key_material() {
    let mut printed = Vec::new();
    #[cfg(feature = "hmac")]
    printed.push(format!(
        "{:?}",
        Credentials::hmac_sha256("api-key-marker-7731", HMAC_SECRET_KEY)
    ));
    #[cfg(feature = "hmac")]
    printed.push(format!(
        "{:?}",
        Credentials::hmac_sha512("api-key-marker-7731", HMAC_SECRET_KEY)
    ));
    #[cfg(feature = "rsa")]
    printed.push(format!(
        "{:?}",
        Credentials::rsa_from_pkcs8_pem("api-key-marker-7731", RSA_PEM).unwrap()
    ));
    #[cfg(feature = "ed25519")]
    printed.push(format!(
        "{:?}",
        Credentials::ed25519_from_pkcs8_pem("api-key-marker-7731", ED25519_PEM).unwrap()
    ));

    for text in printed {
        assert!(!text.contains("api-key-marker-7731"), "{text}");
        assert!(!text.contains("NhqPtm"), "{text}");
        assert!(!text.contains("MC4CAQAw"), "{text}");
        assert!(!text.contains("MIIEuwIB"), "{text}");
        assert!(text.starts_with("Credentials { key_kind: "), "{text}");
    }
}
