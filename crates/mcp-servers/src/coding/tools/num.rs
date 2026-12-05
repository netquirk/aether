//! Numeric coding-tool arguments.
//!
//! Providers do not agree on how a number is encoded in a tool call: `MiniMax`
//! sends `"limit": "230"` where the schema says integer. Rejecting that costs
//! a turn, and for `read_file` it leaves the file unread, so the following
//! edit is refused by the read-before-edit gate. Accept either a JSON number
//! or a numeric string for every optional numeric argument.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

macro_rules! optional_number {
    ($name:ident, $ty:ty) => {
        pub fn $name<'de, D>(deserializer: D) -> Result<Option<$ty>, D::Error>
        where
            D: Deserializer<'de>,
        {
            let value = Option::<serde_json::Value>::deserialize(deserializer)?;
            match value {
                None | Some(serde_json::Value::Null) => Ok(None),
                Some(serde_json::Value::Number(number)) => number
                    .as_u64()
                    .and_then(|number| <$ty>::try_from(number).ok())
                    .map(Some)
                    .ok_or_else(|| D::Error::custom(concat!(stringify!($ty), " must be a non-negative integer"))),
                Some(serde_json::Value::String(text)) => text.trim().parse::<$ty>().map(Some).map_err(|_| {
                    D::Error::custom(concat!(stringify!($ty), " must be a non-negative integer or a numeric string"))
                }),
                Some(_) => Err(D::Error::custom(concat!(
                    stringify!($ty),
                    " must be a non-negative integer or a numeric string"
                ))),
            }
        }
    };
}

optional_number!(optional_usize, usize);
optional_number!(optional_u64, u64);
optional_number!(optional_u32, u32);

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    struct Args {
        #[serde(default, deserialize_with = "super::optional_usize")]
        offset: Option<usize>,
        #[serde(default, deserialize_with = "super::optional_u64")]
        timeout: Option<u64>,
        #[serde(default, deserialize_with = "super::optional_u32")]
        count: Option<u32>,
    }

    #[test]
    fn accepts_numbers_strings_and_absence() {
        let numeric: Args = serde_json::from_str(r#"{"offset":3,"timeout":600000,"count":5}"#).unwrap();
        assert_eq!((numeric.offset, numeric.timeout, numeric.count), (Some(3), Some(600_000), Some(5)));
        let strings: Args = serde_json::from_str(r#"{"offset":"3","timeout":"600000","count":"5"}"#).unwrap();
        assert_eq!((strings.offset, strings.timeout, strings.count), (Some(3), Some(600_000), Some(5)));
        let absent: Args = serde_json::from_str("{}").unwrap();
        assert_eq!((absent.offset, absent.timeout, absent.count), (None, None, None));
        assert!(serde_json::from_str::<Args>(r#"{"offset":"nope"}"#).is_err());
        assert!(serde_json::from_str::<Args>(r#"{"offset":-1}"#).is_err());
    }
}
