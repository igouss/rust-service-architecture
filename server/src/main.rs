use std::env::{self, VarError};
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adapter_sqlite::{Durability, Sqlite};
use app::shipping::ShipWhenCharged;
use app::{Application, Retry};
use axum::Router;
use domain::payment::{ChargeReply, Payment, PaymentRequest, Settle};
use ports::store::Store;
use ports::{EntryId, Gateway, GatewayError, Moment};
use tokio::net::TcpListener;
use tokio::task::{JoinError, JoinSet};
use tokio_util::sync::CancellationToken;

const DATABASE: &str = "TASKS_DATABASE";
const LISTEN: &str = "TASKS_LISTEN";
const DURABILITY: &str = "TASKS_DURABILITY";
const ATTEMPTS: &str = "TASKS_RELAY_ATTEMPTS";

const DEFAULT_DATABASE: &str = "tasks.db";
const DEFAULT_LISTEN: SocketAddr = SocketAddr::V4(std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 3000));
const DEFAULT_ATTEMPTS: NonZeroU32 = match NonZeroU32::new(5) {
    Some(attempts) => attempts,
    None => NonZeroU32::MIN,
};

const BATCH: usize = 16;
const PASS_EVERY: Duration = Duration::from_millis(500);
const FIRST_WAIT_MS: u64 = 500;
const LONGEST_WAIT_MS: u64 = 30_000;
const LEASE_MS: u64 = 10_000;

/// When the setting is absent, `database_of` shall return `tasks.db`.
/// When the setting names a path, `database_of` shall return it.
/// If the setting is empty, then `database_of` shall refuse with a message naming `TASKS_DATABASE`.
fn database_of(setting: Option<&str>) -> Result<String, String> {
    match setting {
        None => Ok(DEFAULT_DATABASE.to_string()),
        Some("") => Err(format!("{DATABASE} is empty; it is the path of the database file")),
        Some(path) => Ok(path.to_string()),
    }
}

/// When the setting is absent, `listen_of` shall return `127.0.0.1:3000`.
/// When the setting is an address and port, `listen_of` shall return it.
/// If the setting is not an address and port, then `listen_of` shall refuse with a message naming `TASKS_LISTEN`.
fn listen_of(setting: Option<&str>) -> Result<SocketAddr, String> {
    match setting {
        None => Ok(DEFAULT_LISTEN),
        Some(text) => text
            .parse::<SocketAddr>()
            .map_err(|_unreadable: std::net::AddrParseError| format!("{LISTEN} is {text:?}; it is an address and port such as 127.0.0.1:3000")),
    }
}

/// When the setting is absent, `durability_of` shall return `Full`.
/// When the setting is `full`, `durability_of` shall return `Full`.
/// When the setting is `normal`, `durability_of` shall return `Normal`.
/// If the setting is anything else, then `durability_of` shall refuse with a message naming `TASKS_DURABILITY`.
fn durability_of(setting: Option<&str>) -> Result<Durability, String> {
    match setting {
        None | Some("full") => Ok(Durability::Full),
        Some("normal") => Ok(Durability::Normal),
        Some(unknown) => Err(format!("{DURABILITY} is {unknown:?}; it is full or normal")),
    }
}

/// When the setting is absent, `attempts_of` shall return 5.
/// When the setting is a whole number of at least 1, `attempts_of` shall return it.
/// If the setting is 0 or not a whole number, then `attempts_of` shall refuse with a message naming `TASKS_RELAY_ATTEMPTS`.
fn attempts_of(setting: Option<&str>) -> Result<NonZeroU32, String> {
    match setting {
        None => Ok(DEFAULT_ATTEMPTS),
        Some(text) => text
            .parse::<NonZeroU32>()
            .map_err(|_unreadable: std::num::ParseIntError| format!("{ATTEMPTS} is {text:?}; it is a whole number of at least 1")),
    }
}

fn setting(name: &str) -> Result<Option<String>, String> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_raw)) => Err(format!("{name} is not valid UTF-8")),
    }
}

/// When asked, `retry` shall wait 500 ms after the first failure, twice as long after each further one, never longer than 30 s, and lease a claimed entry for 10 s.
fn retry(attempts: NonZeroU32) -> Retry {
    Retry {
        attempts,
        first: FIRST_WAIT_MS,
        longest: LONGEST_WAIT_MS,
        lease: LEASE_MS,
    }
}

/// When given a time, `moment` shall return the milliseconds since the Unix epoch.
/// If the time is before the epoch, then `moment` shall return `Moment::ZERO`.
fn moment(at: SystemTime) -> Moment {
    let since: Duration = at.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    Moment::new(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

struct AlwaysCharged;

impl Gateway<PaymentRequest> for AlwaysCharged {
    type Reply = ChargeReply;

    /// When asked to perform a charge, `AlwaysCharged` shall answer `Charged`.
    async fn perform(&self, _entry: EntryId, _stream: &str, _request: &PaymentRequest) -> Result<ChargeReply, GatewayError> {
        Ok(ChargeReply::Charged)
    }
}

async fn passes<K: Store>(application: Application<K>, retry: Retry, stop: CancellationToken) {
    let gateway: AlwaysCharged = AlwaysCharged;
    let consumer: ShipWhenCharged<K> = ShipWhenCharged {
        application: application.clone(),
    };
    loop {
        let now: Moment = moment(SystemTime::now());
        match application.relay::<Settle, _>(&gateway, BATCH, &retry, now).await {
            Ok(performed) => tracing::debug!(performed, "relayed"),
            Err(error) => tracing::error!(?error, "the relay could not reach the store"),
        }
        match application.consume::<Payment, _>(&consumer, BATCH, &retry, now).await {
            Ok(consumed) => tracing::debug!(consumed, "consumed"),
            Err(error) => tracing::error!(?error, "the consumer could not reach the store"),
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(PASS_EVERY) => (),
        }
    }
}

async fn interrupted(stop: CancellationToken) {
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "cannot wait for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    tokio::select! {
        caught = tokio::signal::ctrl_c() => match caught {
            Ok(()) => tracing::info!("stopping on ctrl-c"),
            Err(error) => tracing::error!(%error, "cannot wait for ctrl-c, stopping"),
        },
        () = terminate => tracing::info!("stopping on SIGTERM"),
    }
    stop.cancel();
}

struct Settings {
    database: String,
    listen: SocketAddr,
    durability: Durability,
    attempts: NonZeroU32,
}

fn settings() -> Result<Settings, String> {
    Ok(Settings {
        database: database_of(setting(DATABASE)?.as_deref())?,
        listen: listen_of(setting(LISTEN)?.as_deref())?,
        durability: durability_of(setting(DURABILITY)?.as_deref())?,
        attempts: attempts_of(setting(ATTEMPTS)?.as_deref())?,
    })
}

async fn served(settings: Settings) -> Result<(), String> {
    let application: Application<Sqlite> = Application::new(
        Sqlite::open(&settings.database, settings.durability)
            .map_err(|error: ports::StoreError| format!("cannot open the database {:?}: {error:?}", settings.database))?,
    );
    let listener: TcpListener = TcpListener::bind(settings.listen)
        .await
        .map_err(|error: std::io::Error| format!("cannot listen on {}: {error}", settings.listen))?;
    tracing::info!(address = %settings.listen, "listening");
    let routes: Router = adapter_http::router(application.clone());
    let stop: CancellationToken = CancellationToken::new();
    let mut background: JoinSet<()> = JoinSet::new();
    background.spawn(passes(application, retry(settings.attempts), stop.clone()));
    let serving: Result<(), String> = axum::serve(listener, routes)
        .with_graceful_shutdown(interrupted(stop.clone()))
        .await
        .map_err(|error: std::io::Error| format!("stopped serving: {error}"));
    stop.cancel();
    let mut joined: Result<(), String> = Ok(());
    loop {
        let ended: Option<Result<(), JoinError>> = background.join_next().await;
        match ended {
            None => return serving.and(joined),
            Some(Ok(())) => (),
            Some(Err(error)) => joined = Err(format!("a background task ended abnormally: {error}")),
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt().with_writer(std::io::stderr).init();
    let outcome: Result<(), String> = match settings() {
        Ok(settings) => served(settings).await,
        Err(message) => Err(message),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tries(bound: u32) -> NonZeroU32 {
        NonZeroU32::new(bound).expect("at least one attempt")
    }

    #[test]
    fn the_database_defaults_to_tasks_db() {
        assert_eq!(database_of(None), Ok("tasks.db".to_string()));
    }

    #[test]
    fn a_named_database_is_used() {
        assert_eq!(database_of(Some("/var/lib/tasks/store.db")), Ok("/var/lib/tasks/store.db".to_string()));
    }

    #[test]
    fn an_empty_database_stops_the_start_and_names_the_setting() {
        assert_eq!(
            database_of(Some("")),
            Err("TASKS_DATABASE is empty; it is the path of the database file".to_string())
        );
    }

    #[test]
    fn the_server_listens_on_localhost_3000_by_default() {
        assert_eq!(listen_of(None), Ok(SocketAddr::from(([127, 0, 0, 1], 3000))));
    }

    #[test]
    fn a_named_address_is_listened_on() {
        assert_eq!(listen_of(Some("0.0.0.0:8080")), Ok(SocketAddr::from(([0, 0, 0, 0], 8080))));
    }

    #[test]
    fn an_address_without_a_port_stops_the_start_and_names_the_setting() {
        assert_eq!(
            listen_of(Some("127.0.0.1")),
            Err("TASKS_LISTEN is \"127.0.0.1\"; it is an address and port such as 127.0.0.1:3000".to_string())
        );
    }

    #[test]
    fn durability_defaults_to_full() {
        assert_eq!(durability_of(None), Ok(Durability::Full));
    }

    #[test]
    fn full_is_named() {
        assert_eq!(durability_of(Some("full")), Ok(Durability::Full));
    }

    #[test]
    fn normal_is_named() {
        assert_eq!(durability_of(Some("normal")), Ok(Durability::Normal));
    }

    #[test]
    fn an_unknown_durability_stops_the_start_and_names_the_setting() {
        assert_eq!(
            durability_of(Some("fast")),
            Err("TASKS_DURABILITY is \"fast\"; it is full or normal".to_string())
        );
    }

    #[test]
    fn the_relay_gives_a_request_five_attempts_by_default() {
        assert_eq!(attempts_of(None), Ok(tries(5)));
    }

    #[test]
    fn one_attempt_is_named() {
        assert_eq!(attempts_of(Some("1")), Ok(tries(1)));
    }

    #[test]
    fn many_attempts_are_named() {
        assert_eq!(attempts_of(Some("12")), Ok(tries(12)));
    }

    #[test]
    fn no_attempt_at_all_stops_the_start_and_names_the_setting() {
        assert_eq!(
            attempts_of(Some("0")),
            Err("TASKS_RELAY_ATTEMPTS is \"0\"; it is a whole number of at least 1".to_string())
        );
    }

    #[test]
    fn attempts_that_are_not_a_number_stop_the_start() {
        assert_eq!(
            attempts_of(Some("many")),
            Err("TASKS_RELAY_ATTEMPTS is \"many\"; it is a whole number of at least 1".to_string())
        );
    }

    #[test]
    fn a_failing_request_waits_half_a_second_then_twice_as_long_up_to_thirty_seconds() {
        let waits: Retry = retry(tries(5));
        assert_eq!(
            (waits.again(Moment::ZERO, 1), waits.again(Moment::ZERO, 2), waits.again(Moment::ZERO, 20)),
            (Moment::new(500), Moment::new(1_000), Moment::new(30_000))
        );
    }

    #[test]
    fn a_claimed_entry_is_leased_for_ten_seconds() {
        assert_eq!(retry(tries(5)).until(Moment::new(1)), Moment::new(10_001));
    }

    #[test]
    fn a_moment_counts_milliseconds_since_the_epoch() {
        assert_eq!(moment(UNIX_EPOCH + Duration::from_millis(1_500)), Moment::new(1_500));
    }

    #[test]
    fn a_time_before_the_epoch_is_the_zero_moment() {
        assert_eq!(moment(UNIX_EPOCH - Duration::from_secs(1)), Moment::ZERO);
    }

    #[tokio::test]
    async fn the_fake_gateway_charges_every_request() {
        let request: PaymentRequest = PaymentRequest::Charge {
            amount: domain::payment::Amount::new(500).expect("positive"),
        };
        assert_eq!(AlwaysCharged.perform(EntryId::new(1), "p-1", &request).await, Ok(ChargeReply::Charged));
    }
}
