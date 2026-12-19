use hmac::{Hmac, KeyInit, Mac};
use qrcode::QrCode;
use qrcode::render::svg;
use sha1::Sha1;

const STEP: u64 = 30;
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn new_secret() -> String {
    base32(&crate::auth::random_bytes::<20>())
}

pub fn uri(secret: &str, username: &str) -> String {
    format!("otpauth://totp/Blocky:{username}?secret={secret}&issuer=Blocky")
}

pub fn qr_svg(uri: &str) -> String {
    QrCode::new(uri.as_bytes())
        .expect("an otpauth link fits in a QR code")
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .build()
}

pub fn code(secret: &str, unix_seconds: u64) -> Option<String> {
    Some(code_at(&unbase32(secret)?, unix_seconds / STEP))
}

pub fn accepts(secret: &str, typed: &str) -> bool {
    matched_step(secret, typed).is_some()
}

pub fn matched_step(secret: &str, typed: &str) -> Option<u64> {
    let key = unbase32(secret)?;
    let step = blocky_core::db::now() as u64 / STEP;
    [step - 1, step, step + 1]
        .into_iter()
        .find(|at| crate::auth::same_code(typed, &code_at(&key, *at)))
}

fn code_at(key: &[u8], counter: u64) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(key).expect("HMAC takes keys of any length");
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = (hash[hash.len() - 1] & 0x0f) as usize;
    let value = u32::from_be_bytes([
        hash[offset],
        hash[offset + 1],
        hash[offset + 2],
        hash[offset + 3],
    ]) & 0x7fff_ffff;
    format!("{:06}", value % 1_000_000)
}

fn base32(bytes: &[u8]) -> String {
    let mut text = String::new();
    for chunk in bytes.chunks(5) {
        let mut block = [0u8; 5];
        block[..chunk.len()].copy_from_slice(chunk);
        let bits = block.iter().fold(0u64, |all, byte| all << 8 | *byte as u64);
        let letters = (chunk.len() * 8).div_ceil(5);
        for index in 0..letters {
            text.push(ALPHABET[(bits >> (35 - index * 5)) as usize & 31] as char);
        }
    }
    text
}

fn unbase32(text: &str) -> Option<Vec<u8>> {
    let mut bits = 0u64;
    let mut count = 0;
    let mut bytes = Vec::new();
    for letter in text.bytes().filter(|letter| *letter != b'=') {
        let value = ALPHABET
            .iter()
            .position(|known| *known == letter.to_ascii_uppercase())?;
        bits = bits << 5 | value as u64;
        count += 5;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_rfc_6238_sha1_vectors() {
        let secret = base32(b"12345678901234567890");
        assert_eq!(secret, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(code(&secret, 59).unwrap(), "287082");
        assert_eq!(code(&secret, 1_111_111_109).unwrap(), "081804");
        assert_eq!(code(&secret, 2_000_000_000).unwrap(), "279037");
    }

    #[test]
    fn base32_round_trips() {
        let bytes = crate::auth::random_bytes::<20>();
        assert_eq!(unbase32(&base32(&bytes)).unwrap(), bytes);
        assert!(unbase32("not base32!").is_none());
    }
}
