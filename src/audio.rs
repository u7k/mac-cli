use crate::error::{Error, Result};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Id(u32),
    Name(String),
}

pub fn parse_target(raw: &str) -> std::result::Result<Target, String> {
    if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        return raw
            .parse::<u32>()
            .ok()
            .filter(|id| *id > 0)
            .map(Target::Id)
            .ok_or_else(|| "Expected a positive audio device ID.".into());
    }
    let name = raw.strip_prefix("name:").unwrap_or(raw);
    if name.trim().is_empty() || name.contains('\0') {
        return Err("Provide an audio device name.".into());
    }
    Ok(Target::Name(name.to_owned()))
}

pub fn select(
    input: bool,
    target: &Target,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Value> {
    #[derive(serde::Deserialize)]
    struct Device {
        id: std::num::NonZeroU32,
        name: String,
    }
    let args = match target {
        Target::Id(id) => json!({"input":input,"id":id}),
        Target::Name(name) => {
            let devices: Vec<Device> =
                serde_json::from_value(call("audio.list", json!({"input":input}))?)?;
            let mut ids: Vec<_> = devices
                .into_iter()
                .filter(|d| d.name == *name && d.name != "Unknown device")
                .map(|d| d.id)
                .collect();
            ids.sort_unstable();
            match ids.as_slice() {
                [] => {
                    return Err(Error::new(
                        "device_not_found",
                        "No matching device. Check the exact name or use its ID.",
                    ))
                }
                [id] => json!({"input":input,"id":id,"expected_name":name}),
                _ => {
                    return Err(Error::new(
                        "ambiguous_device",
                        format!(
                            "Multiple devices match. Select by ID: {}",
                            ids.iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    ))
                }
            }
        }
    };
    call("audio.select", args)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_targets() {
        assert_eq!(parse_target("42").unwrap(), Target::Id(42));
        assert_eq!(parse_target("name:42").unwrap(), Target::Name("42".into()));
        assert_eq!(
            parse_target("name:name:x").unwrap(),
            Target::Name("name:x".into())
        );
        for raw in ["", "  ", "name:", "0", "4294967296", "a\u{0}b"] {
            assert!(parse_target(raw).is_err());
        }
    }
    #[test]
    fn audio_input_exact_match() {
        let mut calls = vec![];
        let t = parse_target("İş Mic ").unwrap();
        select(true, &t, |op, a| {
            calls.push((op.to_owned(), a));
            Ok(json!([{"id":4,"name":"İş Mic"},{"id":7,"name":"İş Mic "}]))
        })
        .unwrap();
        assert_eq!(
            calls,
            vec![
                ("audio.list".into(), json!({"input":true})),
                (
                    "audio.select".into(),
                    json!({"input":true,"id":7,"expected_name":"İş Mic "})
                )
            ]
        );
    }
    #[test]
    fn audio_rejects_unsafe_matches() {
        for (raw, code) in [
            ("USB", "ambiguous_device"),
            ("usb", "device_not_found"),
            ("US", "device_not_found"),
            ("Unknown device", "device_not_found"),
        ] {
            let err = select(false, &parse_target(raw).unwrap(), |op, a| {
                assert_eq!((op, a), ("audio.list", json!({"input":false})));
                Ok(json!([{"id":3,"name":"USB"},{"id":9,"name":"USB"},
                      {"id":5,"name":"Unknown device"}]))
            })
            .unwrap_err();
            assert_eq!(err.code, code);
            if raw == "USB" {
                assert!(err.message.contains("3, 9"));
            }
        }
    }
    #[test]
    fn audio_numeric_id_bypasses_lookup() {
        let reply = select(false, &Target::Id(42), |op, a| {
            assert_eq!((op, a), ("audio.select", json!({"input":false,"id":42})));
            Ok(json!({"verified":true}))
        })
        .unwrap();
        assert_eq!(reply["verified"], true);
    }
}
