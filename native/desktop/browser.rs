use super::transport::{Outcome, Session};
use super::{complete, validate, DEFAULT_ORIGIN, ENDPOINT, FAILURE, MISSING};
use serde_json::{json, Value};
use std::time::Duration;

fn opaque(value: &Value) -> Outcome<&str> {
    Ok(value
        .as_str()
        .filter(|v| {
            (32..=256).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or("invalid session")?)
}

fn origin(value: &str) -> Outcome<String> {
    let raw = value
        .strip_prefix("https://")
        .ok_or("expected HTTPS origin")?;
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    if raw.is_empty()
        || raw.len() > 259
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b))
    {
        return Err("expected HTTPS origin".into());
    }
    let url = url::Url::parse(value).map_err(|_| "expected HTTPS origin")?;
    let host = url.host_str().ok_or("expected HTTPS origin")?;
    if host.len() > 253
        || !host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
        || url.port() == Some(0)
    {
        return Err("expected HTTPS origin".into());
    }
    let normalized = url.origin().ascii_serialization();
    let entered = format!("https://{}", raw.to_ascii_lowercase());
    if entered != normalized && entered != format!("https://{host}:443") {
        return Err("expected canonical HTTPS origin".into());
    }
    Ok(normalized)
}

pub(super) fn perform(op: &str, p: &Value, session: &Session) -> Outcome {
    validate(op, p)?;
    let compiled = DEFAULT_ORIGIN.map(origin).transpose()?;
    let configured = session.config["origin"].as_str().map(origin).transpose()?;
    if compiled.is_some() && configured.is_some() && compiled != configured {
        return Err("origin conflicts with compiled setting".into());
    }
    let base = configured.or(compiled).ok_or(MISSING)?;
    let endpoint = format!("{base}/surface/{ENDPOINT}");
    let start = session.post(
        &format!("{endpoint}/start"),
        &json!({"operation":op,"arguments":p}),
        None,
    )?;
    let launch = opaque(&start["launch"])?;
    let poll = opaque(&start["poll"])?;
    if launch == poll {
        return Err("session secrets must differ".into());
    }
    session.remaining()?;
    open::that_detached(format!("{endpoint}/open/{launch}")).map_err(|_| "browser unavailable")?;
    loop {
        std::thread::park_timeout(Duration::from_secs(2).min(session.remaining()?));
        let reply = session
            .post(&format!("{endpoint}/status"), &json!({}), Some(poll))
            .map_err(|_| "status_unknown")?;
        match reply["state"].as_str() {
            Some("pending") => continue,
            Some("cancelled") => return Err("cancelled".into()),
            Some("completed") => return complete(op, &reply),
            Some("failed") => return Err(FAILURE.into()),
            _ => return Err("status_unknown".into()),
        }
    }
}

#[test]
fn pinned_host() {
    for bad in [
        "https://example.com@other.com",
        "http://example.com",
        "https://host/../",
        "https://a?b",
        "https://a#",
        "https://host:0",
        "https://127.1",
        "https://a:01",
        "https://a..b",
        "https://host\\@other.com",
        "https://user:pass@a",
        "https://@a",
    ] {
        assert!(origin(bad).is_err(), "{bad}");
    }
    assert!(opaque(&json!("../test")).is_err());
    assert_eq!(
        origin("https://example.com/").unwrap(),
        "https://example.com"
    );
    assert_eq!(
        origin("https://127.0.0.1:8443").unwrap(),
        "https://127.0.0.1:8443"
    );
}
