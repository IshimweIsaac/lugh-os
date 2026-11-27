//! Reading NetworkManager property values and building profile settings.

use std::collections::HashMap;

use zbus::zvariant::Value;

use super::{Props, SEC_WIFI, SEC_WIFI_SECURITY, Settings};
use crate::services::network::model::{RawAp, Security};

pub(super) fn as_u32(v: &Value<'_>) -> Option<u32> {
    match v {
        Value::U32(n) => Some(*n),
        _ => None,
    }
}
pub(super) fn as_u8(v: &Value<'_>) -> Option<u8> {
    match v {
        Value::U8(n) => Some(*n),
        _ => None,
    }
}
pub(super) fn as_bool(v: &Value<'_>) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}
pub(super) fn as_i64(v: &Value<'_>) -> Option<i64> {
    match v {
        Value::I64(n) => Some(*n),
        _ => None,
    }
}
pub(super) fn as_string(v: &Value<'_>) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.as_str().to_owned()),
        Value::ObjectPath(p) => Some(p.as_str().to_owned()),
        _ => None,
    }
}
pub(super) fn as_bytes(v: &Value<'_>) -> Option<Vec<u8>> {
    match v {
        Value::Array(a) => a.iter().map(as_u8).collect(),
        _ => None,
    }
}
pub(super) fn as_paths(v: &Value<'_>) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(as_string).collect(),
        _ => Vec::new(),
    }
}
/// An object path property, with NetworkManager's "/" (none) as `None`.
pub(super) fn as_object(v: &Value<'_>) -> Option<String> {
    as_string(v).filter(|p| p != "/")
}

pub(super) fn prop<T>(props: &Props, key: &str, f: impl Fn(&Value<'_>) -> Option<T>) -> Option<T> {
    props.get(key).and_then(|v| f(v))
}

pub(super) fn ap_from(props: &Props) -> RawAp {
    RawAp {
        ssid: prop(props, "Ssid", as_bytes)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default(),
        strength: prop(props, "Strength", as_u8).unwrap_or(0),
        flags: prop(props, "Flags", as_u32).unwrap_or(0),
        wpa: prop(props, "WpaFlags", as_u32).unwrap_or(0),
        rsn: prop(props, "RsnFlags", as_u32).unwrap_or(0),
    }
}

/// SSID of a saved profile, when it is a Wi-Fi profile.
pub(super) fn profile_ssid(settings: &Settings) -> Option<String> {
    let kind = settings.get("connection")?.get("type")?;
    if as_string(kind)? != SEC_WIFI {
        return None;
    }
    let ssid = as_bytes(settings.get(SEC_WIFI)?.get("ssid")?)?;
    Some(String::from_utf8_lossy(&ssid).into_owned()).filter(|s| !s.is_empty())
}

/// Settings for `AddAndActivateConnection`. NetworkManager completes the rest
/// (mode, ciphers, …) from the access point it is given.
pub(super) fn new_profile<'a>(
    ssid: &'a str,
    security: Security,
    psk: &'a str,
) -> HashMap<&'static str, HashMap<&'static str, Value<'a>>> {
    let mut all = HashMap::new();
    let mut connection = HashMap::new();
    connection.insert("type", Value::from(SEC_WIFI));
    connection.insert("id", Value::from(ssid));
    all.insert("connection", connection);
    // A lossily decoded SSID would not match the AP: leave it to
    // NetworkManager then.
    if !ssid.contains(char::REPLACEMENT_CHARACTER) {
        let mut wifi = HashMap::new();
        wifi.insert("ssid", Value::from(ssid.as_bytes().to_vec()));
        all.insert(SEC_WIFI, wifi);
    }
    let key_mgmt = match security {
        Security::Psk => Some("wpa-psk"),
        Security::Sae => Some("sae"),
        Security::Owe => Some("owe"),
        Security::Open | Security::Wep | Security::Enterprise => None,
    };
    if let Some(key_mgmt) = key_mgmt {
        let mut sec = HashMap::new();
        sec.insert("key-mgmt", Value::from(key_mgmt));
        if matches!(security, Security::Psk | Security::Sae) {
            sec.insert("psk", Value::from(psk));
        }
        all.insert(SEC_WIFI_SECURITY, sec);
    }
    all
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::{ObjectPath, OwnedValue};

    use super::*;

    fn owned(v: Value<'_>) -> OwnedValue {
        OwnedValue::try_from(v).unwrap_or_else(|_| OwnedValue::from(0u8))
    }

    #[test]
    fn access_point_from_properties() {
        let props: Props = HashMap::from([
            (
                "Ssid".to_owned(),
                owned(Value::from(b"Caf\xc3\xa9".to_vec())),
            ),
            ("Strength".to_owned(), owned(Value::from(61u8))),
            ("Flags".to_owned(), owned(Value::from(1u32))),
            ("WpaFlags".to_owned(), owned(Value::from(0u32))),
            ("RsnFlags".to_owned(), owned(Value::from(0x188u32))),
        ]);
        assert_eq!(
            ap_from(&props),
            RawAp {
                ssid: "Café".to_owned(),
                strength: 61,
                flags: 1,
                wpa: 0,
                rsn: 0x188,
            }
        );
        assert_eq!(ap_from(&Props::new()), RawAp::default());
    }

    #[test]
    fn object_paths_and_none() {
        let p = |s: &str| ObjectPath::try_from(s.to_owned()).map(Value::from);
        assert_eq!(p("/").ok().as_ref().and_then(as_object), None);
        assert_eq!(
            p("/a/b").ok().as_ref().and_then(as_object),
            Some("/a/b".to_owned())
        );
    }

    #[test]
    fn saved_profile_ssid() {
        let section = |pairs: Vec<(&str, Value<'_>)>| -> Props {
            pairs
                .into_iter()
                .map(|(k, v)| (k.to_owned(), owned(v)))
                .collect()
        };
        let wifi: Settings = HashMap::from([
            (
                "connection".to_owned(),
                section(vec![("type", Value::from(SEC_WIFI))]),
            ),
            (
                SEC_WIFI.to_owned(),
                section(vec![("ssid", Value::from(b"Home".to_vec()))]),
            ),
        ]);
        assert_eq!(profile_ssid(&wifi), Some("Home".to_owned()));
        let wired: Settings = HashMap::from([(
            "connection".to_owned(),
            section(vec![("type", Value::from("802-3-ethernet"))]),
        )]);
        assert_eq!(profile_ssid(&wired), None);
    }

    #[test]
    fn new_profile_settings() {
        let p = new_profile("Office", Security::Psk, "s3cret");
        assert_eq!(p["connection"]["type"], Value::from(SEC_WIFI));
        assert_eq!(p[SEC_WIFI]["ssid"], Value::from(b"Office".to_vec()));
        assert_eq!(p[SEC_WIFI_SECURITY]["key-mgmt"], Value::from("wpa-psk"));
        assert_eq!(p[SEC_WIFI_SECURITY]["psk"], Value::from("s3cret"));

        let p = new_profile("Office", Security::Sae, "s3cret");
        assert_eq!(p[SEC_WIFI_SECURITY]["key-mgmt"], Value::from("sae"));

        let p = new_profile("Cafe", Security::Open, "");
        assert!(!p.contains_key(SEC_WIFI_SECURITY));

        let p = new_profile("Cafe", Security::Owe, "");
        assert_eq!(p[SEC_WIFI_SECURITY]["key-mgmt"], Value::from("owe"));
        assert!(!p[SEC_WIFI_SECURITY].contains_key("psk"));

        let p = new_profile("bad\u{fffd}", Security::Open, "");
        assert!(!p.contains_key(SEC_WIFI), "undecodable SSID is left to NM");
    }
}
