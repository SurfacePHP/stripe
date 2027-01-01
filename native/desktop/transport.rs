use super::{perform, settings, PLUGIN};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc, Mutex, OnceLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use ureq::tls::{Certificate, RootCerts, TlsConfig};

pub(super) type Outcome<T = Value> = Result<T, Box<dyn std::error::Error>>;
type Reply = Result<Value, String>;

pub(super) struct Session {
    pub config: Value,
    control: Arc<Control>,
    deadline: Instant,
}

#[derive(Default)]
struct Control {
    stop: AtomicBool,
    agent: OnceLock<ureq::Agent>,
}

struct Job {
    id: String,
    deadline: Instant,
    rx: Receiver<Reply>,
    control: Arc<Control>,
    handle: JoinHandle<()>,
}

static JOB: Mutex<Option<Job>> = Mutex::new(None);

impl Job {
    fn cancel(&self) {
        self.control.stop.store(true, Ordering::Release);
        self.handle.thread().unpark();
        if let Some(agent) = self.control.agent.get() {
            agent.clone().shutdown();
        }
    }
}

pub(super) fn shutdown() {
    let job = JOB.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(job) = job {
        job.cancel();
        let start = Instant::now();
        while !job.handle.is_finished() && start.elapsed() < Duration::from_secs(1) {
            thread::sleep(Duration::from_millis(10));
        }
        if job.handle.is_finished() {
            let _ = job.handle.join();
        }
    }
}

pub(super) fn dispatch(op: &str, p: &Value) -> Reply {
    let mut slot = JOB.lock().map_err(|_| "worker unavailable")?;
    if op == "poll" {
        let job = slot
            .as_ref()
            .filter(|j| p["request"] == j.id)
            .ok_or("unknown request")?;
        let result = match job.rx.try_recv() {
            Ok(v) => v.map(|v| json!({"done":true,"value":v})),
            Err(TryRecvError::Empty) if Instant::now() < job.deadline => {
                return Ok(json!({"done":false}))
            }
            _ => {
                job.cancel();
                Err("worker interrupted or timed out".into())
            }
        };
        *slot = None;
        return result;
    }
    if let Some(job) = slot.as_ref() {
        if Instant::now() < job.deadline {
            return Err("busy".into());
        }
        job.cancel();
        if !job.handle.is_finished() {
            return Err("busy".into());
        }
    }
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
    let (tx, rx) = mpsc::channel();
    let op = op.to_owned();
    let p = p.clone();
    let control = Arc::new(Control::default());
    let task = control.clone();
    let deadline = Instant::now() + Duration::from_secs(300);
    let handle = thread::Builder::new()
        .spawn(move || {
            let result = settings::read(PLUGIN)
                .map_err(str::to_owned)
                .and_then(|config| {
                    let session = Session {
                        config,
                        control: task,
                        deadline,
                    };
                    perform(&op, &p, &session).map_err(|e| e.to_string())
                });
            let _ = tx.send(result);
        })
        .map_err(|_| "cannot spawn worker")?;
    *slot = Some(Job {
        id: id.clone(),
        rx,
        deadline: deadline + Duration::from_secs(1),
        control,
        handle,
    });
    Ok(json!({"request":id}))
}

impl Session {
    pub fn remaining(&self) -> Outcome<Duration> {
        if self.control.stop.load(Ordering::Acquire) {
            return Err("cancelled".into());
        }
        self.deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| "status_unknown".into())
    }

    fn client(&self) -> Outcome<&ureq::Agent> {
        if let Some(agent) = self.control.agent.get() {
            return Ok(agent);
        }
        let tls = TlsConfig::builder();
        #[cfg(target_os = "macos")]
        let tls = tls.provider(ureq::tls::TlsProvider::NativeTls);
        let tls = match self.config["ca"].as_str() {
            None => tls,
            Some(pem) => {
                let cert = Certificate::from_pem(pem.as_bytes()).map_err(|_| "invalid CA")?;
                tls.root_certs(RootCerts::new_with_certs(&[cert]))
            }
        };
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .tls_config(tls.build())
            .timeout_resolve(Some(Duration::from_secs(3)))
            .timeout_connect(Some(Duration::from_secs(5)))
            .build();
        Ok(self.control.agent.get_or_init(|| agent.into()))
    }

    pub fn post(&self, url: &str, payload: &Value, bearer: Option<&str>) -> Outcome {
        let agent = self.client()?;
        let mut request = agent
            .post(url)
            .config()
            .timeout_global(Some(self.remaining()?.min(Duration::from_secs(15))))
            .build()
            .header("Content-Type", "application/json");
        if let Some(secret) = bearer {
            request = request.header("Authorization", format!("Bearer {secret}"));
        }
        // Do not pass provider response text, credentials or URLs into a PHP error.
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
        self.remaining()?;
        Ok(serde_json::from_slice(&data).map_err(|_| "invalid response")?)
    }
}
