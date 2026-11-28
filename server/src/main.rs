use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::num::NonZeroU32;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adapter_sqlite::Sqlite;
use app::shipping::ShipWhenCharged;
use app::{Application, Retry};
use axum::Router;
use domain::payment::{ChargeReply, Payment, PaymentRequest, Settle};
use ports::store::Store;
use ports::{EntryId, Gateway, GatewayError, Moment};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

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

async fn passes<K: Store>(application: Application<K>, stop: CancellationToken) {
    let gateway: AlwaysCharged = AlwaysCharged;
    let consumer: ShipWhenCharged<K> = ShipWhenCharged {
        application: application.clone(),
    };
    loop {
        let now: Moment = moment(SystemTime::now());
        if let Err(error) = application.relay::<Settle, _>(&gateway, BATCH, &RETRY, now).await {
            tracing::error!(?error, "the relay could not reach the store");
        }
        if let Err(error) = application.consume::<Payment, _>(&consumer, BATCH, &RETRY, now).await {
            tracing::error!(?error, "the consumer could not reach the store");
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(PASS_EVERY) => (),
        }
    }
}

async fn interrupted(stop: CancellationToken) {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "cannot wait for ctrl-c, stopping");
    }
    stop.cancel();
}

async fn served() -> Result<(), String> {
    let application: Application<Sqlite> =
        Application::new(Sqlite::open(DATABASE).map_err(|error: ports::StoreError| format!("cannot open {DATABASE}: {error:?}"))?);
    let listener: TcpListener = TcpListener::bind(LISTEN)
        .await
        .map_err(|error: std::io::Error| format!("cannot listen on {LISTEN}: {error}"))?;
    let routes: Router = adapter_http::router(application.clone());
    let stop: CancellationToken = CancellationToken::new();
    let mut background: JoinSet<()> = JoinSet::new();
    background.spawn(passes(application, stop.clone()));
    let serving: Result<(), String> = axum::serve(listener, routes)
        .with_graceful_shutdown(interrupted(stop.clone()))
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
