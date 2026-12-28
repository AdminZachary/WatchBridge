use base64::{Engine, prelude::BASE64_STANDARD};
/// Extracts the resync SIM (base64 `X-Apple-I-MD-DATA`) from a GSA response that
/// demands an anisette resync (`Status.hsc == 434`); `None` otherwise.
pub(super) fn challenge(resp: &plist::Dictionary) -> Option<String> {
    let status = resp.get("Status")?.as_dictionary()?;
    if status.get("hsc").and_then(plist::Value::as_signed_integer) != Some(434) {
        return None;
    }
    match status.get("X-Apple-I-MD-DATA")? {
        plist::Value::Data(d) if !d.is_empty() => Some(BASE64_STANDARD.encode(d)),
        plist::Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        _ => None,
    }
}

#[test]
fn requires_explicit_sync_and_nonempty_data() {
    use plist::{Dictionary, Value};
    for (hsc, data, expected) in [
        (434, Value::Data(vec![1]), Some("AQ==")),
        (434, Value::String("AQ==".into()), Some("AQ==")),
        (434, Value::String(String::new()), None),
        (434, Value::Data(vec![]), None),
        (200, Value::Data(vec![1]), None),
    ] {
        let mut status = Dictionary::new();
        status.insert("ec".into(), Value::Integer((-29004).into()));
        status.insert("hsc".into(), Value::Integer(hsc.into()));
        let mut response = Dictionary::new();
        response.insert("Status".into(), Value::Dictionary(status.clone()));
        assert!(challenge(&response).is_none());
        status.insert("X-Apple-I-MD-DATA".into(), data);
        response.insert("Status".into(), Value::Dictionary(status));
        assert_eq!(challenge(&response).as_deref(), expected);
    }
}
