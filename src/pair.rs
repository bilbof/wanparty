//! Invites: the inviter's public key and a random secret. Each works once.
use anyhow::{Context, Result, ensure};
use data_encoding::BASE32_NOPAD;
use iroh::EndpointId;

const PREFIX: &str = "wanparty1";
pub type Secret = [u8; 16];

pub fn encode(id: EndpointId, secret: &Secret) -> String {
    let mut raw = id.as_bytes().to_vec();
    raw.extend_from_slice(secret);
    format!("{PREFIX}{}", BASE32_NOPAD.encode(&raw).to_lowercase())
}

pub fn is_code(s: &str) -> bool { s.trim().starts_with(PREFIX) && s.trim().len() > 30 }

/// The code inside a wanparty:// link or a whole pasted message.
pub fn find(s: &str) -> &str {
    let Some(i) = s.find(PREFIX) else { return s };
    let end = s[i..].find(|c: char| !c.is_ascii_alphanumeric()).map_or(s.len(), |n| i + n);
    if end - i > 30 { &s[i..end] } else { s }
}

pub fn decode(code: &str) -> Result<(EndpointId, Secret)> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let body = code.strip_prefix(PREFIX).context("that is not a WAN Party invite")?;
    let raw = BASE32_NOPAD.decode(body.to_uppercase().as_bytes()).ok().context("the invite is incomplete or mistyped")?;
    ensure!(raw.len() == 48, "the invite is incomplete");
    Ok((EndpointId::from_bytes(raw[..32].try_into()?)?, raw[32..].try_into()?))
}

/// Compares without revealing, through timing, how much of a guess was right.
pub fn same(a: &Secret, b: &Secret) -> bool { a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invite_round_trip_and_rejects_damage() {
        let id = iroh::SecretKey::generate().public();
        let code = encode(id, &[7; 16]);
        assert!(is_code(&code) && !is_code("will"));
        assert_eq!(decode(&code).unwrap(), (id, [7; 16]));
        assert_eq!(decode(&format!(" {}\n{} ", &code[..30], &code[30..])).unwrap().0, id);
        assert!(decode(&code[..code.len() - 4]).is_err());
        for text in [format!("https://wanparty.bilbof.com/join#{code}"), format!("wanparty://join/{code}"), format!("Join us!\n\nwanparty://join/{code}\n\nSee you there."), format!("wanparty join {code}"), code.clone()] { assert_eq!(find(&text), code); }
        assert_eq!((find("friday"), find("wanparty1"), find("")), ("friday", "wanparty1", ""));
        assert!(decode("hello").is_err());
        assert!(same(&[7; 16], &[7; 16]) && !same(&[7; 16], &[8; 16]));
    }
}
