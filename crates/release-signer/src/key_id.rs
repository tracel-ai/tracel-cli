use std::str::FromStr;

const LENGTH_BYTES: usize = 8;
const HEX_RADIX: u32 = 16;
const BITS_PER_HEX_DIGIT: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyId([u8; LENGTH_BYTES]);

impl KeyId {
    pub fn as_bytes(&self) -> &[u8; LENGTH_BYTES] {
        &self.0
    }
}

#[derive(Debug, thiserror::Error)]
#[error("`{0}` is not a key id of 16 hexadecimal digits")]
pub struct InvalidKeyId(String);

impl FromStr for KeyId {
    type Err = InvalidKeyId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_hexadecimal(text)
            .map(Self)
            .ok_or_else(|| InvalidKeyId(text.to_owned()))
    }
}

fn parse_hexadecimal(text: &str) -> Option<[u8; LENGTH_BYTES]> {
    let digits = text.as_bytes();
    if digits.len() != 2 * LENGTH_BYTES {
        return None;
    }

    let (pairs, _) = digits.as_chunks::<2>();
    let mut bytes = [0; LENGTH_BYTES];
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = hexadecimal_value(*high)? << BITS_PER_HEX_DIGIT | hexadecimal_value(*low)?;
    }

    Some(bytes)
}

fn hexadecimal_value(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(HEX_RADIX)
        .and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn given_sixteen_hexadecimal_digits_when_parsed_then_the_bytes_are_in_order() {
        let key_id: KeyId = "9f170167D4108713".parse().unwrap();

        assert_eq!(
            key_id.as_bytes(),
            &[0x9f, 0x17, 0x01, 0x67, 0xd4, 0x10, 0x87, 0x13]
        );
    }

    #[rstest]
    #[case::too_short("9f1701")]
    #[case::too_long("9f170167d41087130")]
    #[case::not_hexadecimal("9f170167d410871g")]
    #[case::not_ascii("9f170167d41087é")]
    fn given_text_that_is_not_a_key_id_when_parsed_then_it_is_refused(#[case] text: &str) {
        let key_id = text.parse::<KeyId>();

        assert!(key_id.is_err());
    }
}
