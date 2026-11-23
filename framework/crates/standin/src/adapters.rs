use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Cache, Clock, Disk, Error, ErrorResponse, Event, Events, ExceptionRenderer, Gate, Job,
    Listener, Principal, Queue, Report, Reporter, Result,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub struct MonotonicClock(Instant);

impl Default for MonotonicClock {
    fn default() -> Self {
        Self(Instant::now())
    }
}

impl Clock for MonotonicClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

pub struct MemoryCache {
    clock: Arc<dyn Clock>,
    entries: Mutex<HashMap<String, (Duration, Value)>>,
}

impl Default for MemoryCache {
    fn default() -> Self {
        Self::new(Arc::new(MonotonicClock::default()))
    }
}

impl MemoryCache {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            entries: Mutex::default(),
        }
    }
}

impl Cache for MemoryCache {
    fn get(&self, key: &str) -> Result<Option<Value>> {
        let mut entries = self
            .entries
            .lock()
            .map_err(|error| Error::Backend(error.to_string()))?;
        if entries
            .get(key)
            .is_some_and(|(deadline, _)| *deadline <= self.clock.now())
        {
            entries.remove(key);
        }
        Ok(entries.get(key).map(|(_, value)| value.clone()))
    }

    fn put(&self, key: &str, value: Value, ttl: Duration) -> Result<()> {
        let deadline = self
            .clock
            .now()
            .checked_add(ttl)
            .ok_or_else(|| Error::Invalid("TTL overflow".into()))?;
        self.entries
            .lock()
            .map_err(|error| Error::Backend(error.to_string()))?
            .insert(key.into(), (deadline, value));
        Ok(())
    }

    fn forget(&self, key: &str) -> Result<()> {
        self.entries
            .lock()
            .map_err(|error| Error::Backend(error.to_string()))?
            .remove(key);
        Ok(())
    }
}

#[derive(Default)]
pub struct LocalEvents {
    listeners: HashMap<String, Vec<Listener>>,
}

impl Events for LocalEvents {
    fn listen(&mut self, name: &str, listener: Listener) {
        self.listeners
            .entry(name.into())
            .or_default()
            .push(listener);
    }

    fn dispatch(&self, event: &Event) -> Result<()> {
        if let Some(listeners) = self.listeners.get(&event.name) {
            for listener in listeners {
                listener(event)?;
            }
        }
        Ok(())
    }
}

pub type Policy = Box<dyn Fn(&Principal, &Value) -> Result<bool> + Send + Sync>;

#[derive(Default)]
pub struct LocalGate {
    policies: HashMap<String, Policy>,
}

impl LocalGate {
    pub fn define(&mut self, ability: &str, policy: Policy) -> Result<()> {
        if self.policies.contains_key(ability) {
            return Err(Error::Duplicate(ability.into()));
        }
        self.policies.insert(ability.into(), policy);
        Ok(())
    }
}

impl Gate for LocalGate {
    fn allows(&self, principal: &Principal, ability: &str, resource: &Value) -> Result<bool> {
        match self.policies.get(ability) {
            Some(policy) => policy(principal, resource),
            None => Ok(false),
        }
    }
}

#[derive(Default)]
pub struct MemoryDisk {
    files: HashMap<String, Vec<u8>>,
}

fn disk_key(path: &str) -> Result<&str> {
    if path.is_empty()
        || path.contains(['\\', ':', '\0'])
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::Invalid(format!(
            "disk paths must be relative: {path}"
        )));
    }
    Ok(path)
}

impl Disk for MemoryDisk {
    fn put(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.files.insert(disk_key(path)?.into(), bytes.to_vec());
        Ok(())
    }

    fn get(&self, path: &str) -> Result<Vec<u8>> {
        self.files
            .get(disk_key(path)?)
            .cloned()
            .ok_or_else(|| Error::NotFound(path.into()))
    }

    fn delete(&mut self, path: &str) -> Result<()> {
        self.files.remove(disk_key(path)?);
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryQueue {
    queues: HashMap<String, VecDeque<Job>>,
}

impl Queue for MemoryQueue {
    fn push(&mut self, queue: &str, job: Job) -> Result<()> {
        self.queues.entry(queue.into()).or_default().push_back(job);
        Ok(())
    }

    fn pop(&mut self, queue: &str) -> Result<Option<Job>> {
        Ok(self.queues.get_mut(queue).and_then(VecDeque::pop_front))
    }
}

#[derive(Default)]
pub struct MemoryReporter {
    reports: Vec<Report>,
}

impl MemoryReporter {
    pub fn reports(&self) -> &[Report] {
        &self.reports
    }
}

impl Reporter for MemoryReporter {
    fn report(&mut self, report: Report) -> Result<()> {
        self.reports.push(report);
        Ok(())
    }
}

pub struct FileReporter {
    pub path: std::path::PathBuf,
}
impl Reporter for FileReporter {
    fn report(&mut self, report: Report) -> Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| Error::Backend(e.to_string()))?;
        let mut line =
            serde_json::to_vec(&json!({"message": report.message, "context": report.context}))?;
        line.push(b'\n');
        file.write_all(&line)
            .map_err(|e| Error::Backend(e.to_string()))
    }
}

pub struct JsonExceptionRenderer;

impl ExceptionRenderer for JsonExceptionRenderer {
    fn render(&self, error: &dyn std::error::Error, debug: bool) -> ErrorResponse {
        ErrorResponse {
            status: 500,
            body: json!({"message": if debug { error.to_string() } else { "Server error".into() }}),
        }
    }
}
