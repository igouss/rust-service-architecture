use std::cell::RefCell;
use std::io;
use std::sync::Once;

use adapter_http::{router, IDEMPOTENCY_KEY};
use adapter_sqlite::Sqlite;
use app::Application;
use axum::body::Body;
use axum::http::request::Builder;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use domain::contact::{Contact, ContactId, Name};
use http_body_util::BodyExt;
use ports::store::{Entry, EntryKind, RawCommit, RawCommitted, Store, StoredState};
use ports::{ContactError, ContactView, Contacts, EntryId, Moment, StoreError, Version};
use serde_json::{json, Value};
use tower::ServiceExt;
use tracing_subscriber::fmt::format::FmtSpan;

pub const KEY: &str = IDEMPOTENCY_KEY;
pub const A: &str = "00000000-0000-4000-8000-00000000000a";
pub const B: &str = "00000000-0000-4000-8000-00000000000b";
pub const C: &str = "00000000-0000-4000-8000-00000000000c";

pub struct Service {
    pub store: Sqlite,
    pub application: Application<Sqlite>,
    pub router: Router,
}

pub fn service() -> Service {
    let store: Sqlite = Sqlite::in_memory().expect("open an in-memory database");
    let application: Application<Sqlite> = Application::new(store.clone());
    let router: Router = router(application.clone());
    Service { store, application, router }
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

pub async fn send(router: &Router, method: Method, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> Reply {
    LOGGING.call_once(log_to_the_calling_thread);
    let request: Builder = headers
        .iter()
        .fold(Request::builder().method(method).uri(path), |request: Builder, (name, value): &(&str, &str)| {
            request.header(*name, *value)
        });
    let request: Request<Body> = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("request"),
        None => request.body(Body::empty()).expect("request"),
    };
    let response: Response = router.clone().oneshot(request).await.expect("answered");
    let status: StatusCode = response.status();
    let headers: HeaderMap = response.headers().clone();
    let bytes: Vec<u8> = response.into_body().collect().await.expect("body").to_bytes().to_vec();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply { status, headers, body }
}

pub async fn raw(router: &Router, method: Method, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    LOGGING.call_once(log_to_the_calling_thread);
    let request: Request<Body> = headers
        .iter()
        .fold(Request::builder().method(method).uri(path), |request: Builder, (name, value): &(&str, &str)| {
            request.header(*name, *value)
        })
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("request");
    let response: Response = router.clone().oneshot(request).await.expect("answered");
    let status: StatusCode = response.status();
    let headers: HeaderMap = response.headers().clone();
    Reply {
        status,
        headers,
        body: Value::Null,
    }
}

pub async fn create_contact(router: &Router, key: &str, name: &str, email: &str) -> Reply {
    send(router, Method::POST, "/contacts", &[(KEY, key)], Some(json!({ "name": name, "email": email }))).await
}

pub async fn add_task(router: &Router, key: &str, title: &str) -> Reply {
    send(router, Method::POST, "/tasks", &[(KEY, key)], Some(json!({ "title": title }))).await
}

pub async fn complete_task(router: &Router, id: &str, headers: &[(&str, &str)]) -> Reply {
    send(router, Method::POST, &format!("/tasks/{id}/complete"), headers, None).await
}

pub async fn authorize(router: &Router, key: &str, cents: u64) -> Reply {
    send(router, Method::POST, "/payments", &[(KEY, key)], Some(json!({ "amount_cents": cents }))).await
}

pub async fn capture(router: &Router, id: &str, cents: u64) -> Reply {
    send(
        router,
        Method::POST,
        &format!("/payments/{id}/capture"),
        &[],
        Some(json!({ "amount_cents": cents })),
    )
    .await
}

pub async fn get(router: &Router, path: &str) -> Reply {
    send(router, Method::GET, path, &[], None).await
}

thread_local! {
    static LOG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

static LOGGING: Once = Once::new();

struct ThreadLog;

impl io::Write for ThreadLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOG.with_borrow_mut(|log: &mut Vec<u8>| log.extend_from_slice(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn log_to_the_calling_thread() {
    tracing_subscriber::fmt()
        .with_writer(|| ThreadLog)
        .with_ansi(false)
        .without_time()
        .with_span_events(FmtSpan::CLOSE)
        .init();
}

pub fn logged() -> String {
    LOG.with_borrow(|log: &Vec<u8>| String::from_utf8(log.clone()).expect("utf-8"))
}

pub fn served<K: Store + Contacts + 'static>(store: K) -> Router {
    router(Application::new(store))
}

pub struct Failing(pub StoreError);

impl Store for Failing {
    async fn load(&self, _lifecycle: &'static str, _stream: &str) -> Result<Option<StoredState>, StoreError> {
        Err(self.0.clone())
    }

    async fn states(&self, _lifecycle: &'static str) -> Result<Vec<(String, StoredState)>, StoreError> {
        Err(self.0.clone())
    }

    async fn repeated(&self, _key: &str) -> Result<Option<Version>, StoreError> {
        Err(self.0.clone())
    }

    async fn commit(&self, _commit: RawCommit) -> Result<RawCommitted, StoreError> {
        Err(self.0.clone())
    }

    async fn claim(&self, _lifecycle: &'static str, _kind: EntryKind, _limit: usize, _now: Moment, _until: Moment) -> Result<Vec<Entry>, StoreError> {
        Err(self.0.clone())
    }

    async fn done(&self, _entry: EntryId) -> Result<(), StoreError> {
        Err(self.0.clone())
    }

    async fn failed(&self, _entry: EntryId, _again: Moment) -> Result<(), StoreError> {
        Err(self.0.clone())
    }

    async fn park(&self, _entry: EntryId, _cause: &str) -> Result<(), StoreError> {
        Err(self.0.clone())
    }
}

impl Contacts for Failing {
    async fn create_contact(&self, _id: &ContactId, _contact: &Contact) -> Result<Version, ContactError> {
        Err(ContactError::Store(self.0.clone()))
    }

    async fn rename_contact(&self, _id: &ContactId, _read: Version, _name: &Name) -> Result<Version, ContactError> {
        Err(ContactError::Store(self.0.clone()))
    }

    async fn delete_contact(&self, _id: &ContactId, _read: Version) -> Result<(), ContactError> {
        Err(ContactError::Store(self.0.clone()))
    }

    async fn contact(&self, _id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        Err(self.0.clone())
    }

    async fn contacts(&self) -> Result<Vec<ContactView>, StoreError> {
        Err(self.0.clone())
    }
}

pub struct Contending;

impl Store for Contending {
    async fn load(&self, _lifecycle: &'static str, _stream: &str) -> Result<Option<StoredState>, StoreError> {
        Ok(None)
    }

    async fn states(&self, _lifecycle: &'static str) -> Result<Vec<(String, StoredState)>, StoreError> {
        Ok(Vec::new())
    }

    async fn repeated(&self, _key: &str) -> Result<Option<Version>, StoreError> {
        Ok(None)
    }

    async fn commit(&self, _commit: RawCommit) -> Result<RawCommitted, StoreError> {
        Ok(RawCommitted::Conflict)
    }

    async fn claim(&self, _lifecycle: &'static str, _kind: EntryKind, _limit: usize, _now: Moment, _until: Moment) -> Result<Vec<Entry>, StoreError> {
        Ok(Vec::new())
    }

    async fn done(&self, _entry: EntryId) -> Result<(), StoreError> {
        Ok(())
    }

    async fn failed(&self, _entry: EntryId, _again: Moment) -> Result<(), StoreError> {
        Ok(())
    }

    async fn park(&self, _entry: EntryId, _cause: &str) -> Result<(), StoreError> {
        Ok(())
    }
}

impl Contacts for Contending {
    async fn create_contact(&self, _id: &ContactId, _contact: &Contact) -> Result<Version, ContactError> {
        Err(ContactError::Conflict)
    }

    async fn rename_contact(&self, _id: &ContactId, _read: Version, _name: &Name) -> Result<Version, ContactError> {
        Err(ContactError::Conflict)
    }

    async fn delete_contact(&self, _id: &ContactId, _read: Version) -> Result<(), ContactError> {
        Err(ContactError::Conflict)
    }

    async fn contact(&self, _id: &ContactId) -> Result<Option<ContactView>, StoreError> {
        Ok(None)
    }

    async fn contacts(&self) -> Result<Vec<ContactView>, StoreError> {
        Ok(Vec::new())
    }
}
