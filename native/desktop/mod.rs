mod abi;
mod browser;
mod settings;
mod transport;

use browser::perform;
use serde_json::{json, Value};
use transport::{dispatch, Outcome};

const PLUGIN: &str = "stripe";
const ENDPOINT: &str = "stripe";
const DEFAULT_ORIGIN: Option<&str> = option_env!("SURFACE_STRIPE_ORIGIN");
const MISSING: &str = "build the app with SURFACE_STRIPE_ORIGIN";
const FAILURE: &str = "payment_failed";

#[no_mangle]
pub extern "C" fn surface_plugin_shutdown() {
    transport::shutdown();
}

fn identifier(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn validate(op: &str, p: &Value) -> Outcome<()> {
    if !p["appleMerchantId"].is_null() {
        return Err("native wallet unsupported".into());
    }
    let key = p["publishableKey"].as_str().unwrap_or("");
    let intent = p["clientSecret"]
        .as_str()
        .and_then(|s| s.strip_prefix("pi_"))
        .and_then(|s| s.split_once("_secret_"));
    if op != "present"
        || !key
            .strip_prefix("pk_test_")
            .or_else(|| key.strip_prefix("pk_live_"))
            .is_some_and(identifier)
        || !intent.is_some_and(|(id, secret)| {
            identifier(id)
                && !secret.is_empty()
                && secret
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        || !p["merchant"].as_str().is_some_and(|s| {
            !s.trim().is_empty() && s.len() <= 200 && !s.chars().any(char::is_control)
        })
        || !p.as_object().is_some_and(|fields| {
            fields.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "publishableKey" | "clientSecret" | "merchant" | "country"
                )
            })
        })
        || p.get("country").is_some_and(|country| {
            !country
                .as_str()
                .is_some_and(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()))
        })
    {
        return Err("invalid payment".into());
    }
    Ok(())
}

fn complete(op: &str, reply: &Value) -> Outcome {
    if op != "present" || reply["state"] != "completed" {
        return Err("status_unknown".into());
    }
    Ok(json!("completed"))
}

#[test]
fn payment() {
    let mut p = json!({"publishableKey":"pk_test_demo","clientSecret":"pi_demo_secret_mock","merchant":"Demo"});
    assert!(validate("present", &p).is_ok());
    p["publishableKey"] = json!("sk_test_notallowed");
    assert!(validate("present", &p).is_err());
    assert!(complete("present", &Value::Null).is_err());
    assert_eq!(
        complete("present", &json!({"state":"completed"})).unwrap(),
        "completed"
    );
}
