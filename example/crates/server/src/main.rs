use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::num::NonZeroU32;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use app::{Application, Retry};
use axum::Router;
use contacts_sqlite::SqliteContacts;
use payments_domain::{ChargeReply, PaymentRequest};
use ports::store::Store;
use ports::{EntryId, Gateway, GatewayError, Moment, StoreError};
use sqlite_kit::Sqlite;
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio_util::sync::{CancellationToken, DropGuard};

const DATABASE: &str = "service.db";
const LISTEN: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3000));
const BATCH: usize = 16;
const PASS_EVERY: Duration = Duration::from_millis(500);
const RETRY: Retry = Retry {
    attempts: match NonZeroU32::new(5) {
        Some(attempts) => attempts,
        None => NonZeroU32::MIN,
    },
    first: 500,
    longest: 30_000,
    lease: 10_000,
};

fn moment(at: SystemTime) -> Moment {
    let since: Duration = at.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    Moment::new(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

struct AlwaysCharged;

impl Gateway<PaymentRequest> for AlwaysCharged {
    type Reply = ChargeReply;

    async fn perform(&self, _entry: EntryId, _stream: &str, _request: &PaymentRequest) -> Result<ChargeReply, GatewayError> {
        Ok(ChargeReply::Charged)
    }
}

async fn passes<K: Store>(payments: payments_app::UseCase<K>, shipping: shipping_app::UseCase<K>, stop: CancellationToken) {
    let _stop_when_ended: DropGuard = stop.clone().drop_guard();
    let gateway: AlwaysCharged = AlwaysCharged;
    loop {
        let now: Moment = moment(SystemTime::now());
        if let Err(error) = payments.relay_charges(&gateway, BATCH, &RETRY, now).await {
            tracing::error!(?error, "the relay could not reach the store");
        }
        if let Err(error) = shipping.ship_charged(BATCH, &RETRY, now).await {
            tracing::error!(?error, "the consumer could not reach the store");
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(PASS_EVERY) => (),
        }
    }
}

async fn stopped(stop: CancellationToken) {
    tokio::select! {
        () = stop.cancelled() => (),
        interrupted = tokio::signal::ctrl_c() => if let Err(error) = interrupted {
            tracing::error!(%error, "cannot wait for ctrl-c, stopping");
        },
    }
}

async fn served() -> Result<(), String> {
    let sqlite: Sqlite = Sqlite::open(DATABASE).map_err(|error: StoreError| format!("cannot open {DATABASE}: {error:?}"))?;
    let contacts: SqliteContacts =
        SqliteContacts::open(sqlite.clone()).map_err(|error: StoreError| format!("cannot open the contacts in {DATABASE}: {error:?}"))?;
    let application: Application<Sqlite> = Application::new(sqlite);
    let payments: payments_app::UseCase<Sqlite> = payments_app::UseCase::new(application.clone());
    let shipping: shipping_app::UseCase<Sqlite> = shipping_app::UseCase::new(application.clone());
    let listener: TcpListener = TcpListener::bind(LISTEN)
        .await
        .map_err(|error: std::io::Error| format!("cannot listen on {LISTEN}: {error}"))?;
    let routes: Router = http_kit::service(
        Router::new()
            .merge(contacts_http::routes(contacts_app::UseCase::new(contacts)))
            .merge(tasks_http::routes(tasks_app::UseCase::new(application)))
            .merge(payments_http::routes(payments.clone()))
            .merge(shipping_http::routes(shipping.clone())),
    );
    let stop: CancellationToken = CancellationToken::new();
    let mut background: JoinSet<()> = JoinSet::new();
    background.spawn(passes(payments, shipping, stop.clone()));
    let serving: Result<(), String> = axum::serve(listener, routes)
        .with_graceful_shutdown(stopped(stop.clone()))
        .await
        .map_err(|error: std::io::Error| format!("stopped serving: {error}"));
    stop.cancel();
    let mut joined: Result<(), String> = Ok(());
    while let Some(ended) = background.join_next().await {
        if let Err(error) = ended {
            joined = Err(format!("a background task ended abnormally: {error}"));
        }
    }
    serving.and(joined)
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt().with_writer(std::io::stderr).init();
    match served().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}
