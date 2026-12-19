mod abi;

use serde_json::{json, Value};
use std::{
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Mutex,
    },
    time::Instant,
};
type Reply = Result<Value, String>;
struct Job {
    id: String,
    start: Instant,
    rx: Receiver<Reply>,
}
static JOB: Mutex<Option<Job>> = Mutex::new(None);
fn dispatch(op: &str, p: &Value) -> Reply {
    let mut slot = JOB.lock().map_err(|_| "worker unavailable")?;
    if op == "poll" {
        let job = slot
            .as_ref()
            .filter(|j| p["request"] == j.id)
            .ok_or("unknown request")?;
        let result = match job.rx.try_recv() {
            Ok(v) => v.map(|v| json!({"done":true,"value":v})),
            Err(TryRecvError::Empty) if job.start.elapsed().as_secs() < 600 => {
                return Ok(json!({"done":false}))
            }
            _ => Err("worker interrupted or timed out".into()),
        };
        *slot = None;
        return result;
    }
    if slot
        .as_ref()
        .is_some_and(|j| j.start.elapsed().as_secs() < 600)
    {
        return Err("busy".into());
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .to_string();
    let (tx, rx) = mpsc::channel();
    let op = op.to_owned();
    let p = p.clone();
    std::thread::Builder::new()
        .spawn(move || {
            let _ = tx.send(perform(&op, &p).map_err(|e| e.to_string()));
        })
        .map_err(|_| "cannot spawn worker")?;
    *slot = Some(Job {
        id: id.clone(),
        rx,
        start: Instant::now(),
    });
    Ok(json!({"request":id}))
}
type Outcome<T = Value> = Result<T, Box<dyn std::error::Error>>;

fn post(url: &str, payload: &Value, auth: Option<&str>) -> Outcome {
    let builder = ureq::Agent::config_builder();
    #[cfg(target_os = "macos")]
    let builder = builder.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .build(),
    );
    let agent: ureq::Agent = builder
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build()
        .into();
    let mut request = agent.post(url).header("Content-Type", "application/json");
    if let Some(secret) = auth {
        request = request.header("Authorization", format!("Bearer {secret}"));
    }
    let mut response = request
        .send(serde_json::to_vec(payload)?)
        .map_err(|_| "service unavailable")?;
    if !response.status().is_success() {
        return Err("unexpected service response".into());
    }
    let data = response
        .body_mut()
        .with_config()
        .limit(65536)
        .read_to_vec()
        .map_err(|_| "invalid response")?;
    Ok(serde_json::from_slice(&data).map_err(|_| "invalid response")?)
}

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
    let url = url::Url::parse(value)?;
    if url.scheme() != "https"
        || url.host().is_none()
        || url.port().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("expected merchant HTTPS origin".into());
    }
    Ok(url.origin().ascii_serialization())
}
fn perform(op: &str, p: &Value) -> Outcome {
    validate(op, p)?;
    let origin =
        origin(option_env!("SURFACE_STRIPE_ORIGIN").ok_or("rebuild with SURFACE_STRIPE_ORIGIN")?)?;
    let endpoint = format!("{origin}/surface/stripe");
    let start = post(
        &format!("{endpoint}/start"),
        &json!({"operation":op,"arguments":p}),
        None,
    )?;
    let launch = opaque(&start["launch"])?;
    let poll = opaque(&start["poll"])?;
    if launch == poll {
        return Err("session secrets must differ".into());
    }
    open::that(format!("{endpoint}/open/{launch}")).map_err(|_| "browser unavailable")?;
    let started = Instant::now();
    while started.elapsed().as_secs() < 300 {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let reply = post(&format!("{endpoint}/status"), &json!({}), Some(poll))
            .map_err(|_| "status_unknown")?;
        match reply["state"].as_str() {
            Some("pending") => continue,
            Some("cancelled") => return Err("cancelled".into()),
            Some("completed") => return complete(op, &reply),
            Some("failed") => return Err("payment_failed".into()),
            _ => return Err("status_unknown".into()),
        }
    }
    Err("status_unknown".into())
}
#[test]
fn pinned_host() {
    assert!(origin("https://example.com@other.com").is_err());
    assert!(origin("http://example.com").is_err());
    assert!(opaque(&json!("../test")).is_err());
    assert_eq!(
        origin("https://example.com/").unwrap(),
        "https://example.com"
    );
}

fn validate(op: &str, p: &Value) -> Outcome<()> {
    if op != "present"
        || !p["publishableKey"]
            .as_str()
            .is_some_and(|s| s.starts_with("pk_"))
        || !p["clientSecret"]
            .as_str()
            .is_some_and(|s| s.starts_with("pi_") && s.contains("_secret_"))
        || !p["merchant"].is_string()
    {
        return Err("invalid payment".into());
    }
    if !p["appleMerchantId"].is_null() {
        return Err("native wallet unsupported".into());
    }
    Ok(())
}
fn complete(_: &str, _: &Value) -> Outcome {
    Ok(json!("completed"))
}
#[test]
fn payment() {
    assert!(validate("present", &json!({"publishableKey":"sk_live_x"})).is_err());
    assert_eq!(complete("present", &Value::Null).unwrap(), "completed");
}
