use crate::store::{Entry, EntryKind, NewEntry, RawCommit, RawCommitted, Store, StoredState};
use crate::{EntryId, Moment, StoreError, Version};

const LIFECYCLE: &str = "conformance-subject";
const OTHER: &str = "conformance-other";
const SPACE: &str = "conformance-email";
const OTHER_SPACE: &str = "conformance-handle";
const LEASE: u64 = 10;
const RETRY: u64 = 20;
const LATER: u64 = 100;

type Seen = (String, String, u32);

fn commit(lifecycle: &'static str, stream: &str, read: u64, state: &str) -> RawCommit {
    RawCommit {
        lifecycle,
        stream: stream.to_string(),
        read: Version::new(read),
        state: state.to_string(),
        entries: Vec::new(),
        claims: Vec::new(),
        key: None,
    }
}

fn event(body: &str) -> NewEntry {
    NewEntry {
        kind: EntryKind::Event,
        body: body.to_string(),
    }
}

fn request(body: &str) -> NewEntry {
    NewEntry {
        kind: EntryKind::Request,
        body: body.to_string(),
    }
}

fn claim(space: &'static str, value: &str) -> (&'static str, String) {
    (space, value.to_string())
}

fn stored(version: u64, state: &str) -> Option<StoredState> {
    Some(StoredState {
        version: Version::new(version),
        state: state.to_string(),
    })
}

fn stream(name: &str, version: u64, state: &str) -> (String, StoredState) {
    (
        name.to_string(),
        StoredState {
            version: Version::new(version),
            state: state.to_string(),
        },
    )
}

fn seen(stream: &str, body: &str, attempts: u32) -> Seen {
    (stream.to_string(), body.to_string(), attempts)
}

fn seen_of(claimed: &Result<Vec<Entry>, StoreError>) -> Result<Vec<Seen>, StoreError> {
    claimed
        .clone()
        .map(|entries: Vec<Entry>| entries.into_iter().map(|entry: Entry| (entry.stream, entry.body, entry.attempts)).collect())
}

fn first_id(claimed: &Result<Vec<Entry>, StoreError>) -> EntryId {
    claimed.iter().flatten().map(|entry: &Entry| entry.id).next().unwrap_or(EntryId::ZERO)
}

fn sorted(states: Result<Vec<(String, StoredState)>, StoreError>) -> Result<Vec<(String, StoredState)>, StoreError> {
    states.map(|mut states: Vec<(String, StoredState)>| {
        states.sort_by(|left: &(String, StoredState), right: &(String, StoredState)| left.0.cmp(&right.0));
        states
    })
}

async fn claimed_events<K: Store>(store: &K, now: u64) -> Result<Vec<Entry>, StoreError> {
    store
        .claim(LIFECYCLE, EntryKind::Event, LATER as usize, Moment::new(now), Moment::new(now + LEASE))
        .await
}

/// When a stream was never committed, `load` shall return `None`.
pub async fn load_of_absent_stream_is_none<K: Store>(store: K) {
    assert_eq!(store.load(LIFECYCLE, "s").await, Ok(None));
}

/// When a commit reads `Version::ZERO` on an absent stream, the store shall answer `Done` and `load` shall return version 1 with the committed state.
pub async fn first_commit_stores_version_one_and_its_state<K: Store>(store: K) {
    assert_eq!(store.commit(commit(LIFECYCLE, "s", 0, "one")).await, Ok(RawCommitted::Done));
    assert_eq!(store.load(LIFECYCLE, "s").await, Ok(stored(1, "one")));
}

/// When a commit reads the stored version, the store shall answer `Done` and store the next version with the new state.
pub async fn commit_at_stored_version_stores_next_version<K: Store>(store: K) {
    assert_eq!(store.commit(commit(LIFECYCLE, "s", 0, "one")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(commit(LIFECYCLE, "s", 1, "two")).await, Ok(RawCommitted::Done));
    assert_eq!(store.load(LIFECYCLE, "s").await, Ok(stored(2, "two")));
}

/// If a commit reads a version older than the stored one, then the store shall answer `Conflict` and write neither its state, its entries, nor its key.
pub async fn commit_at_stale_version_conflicts_and_writes_nothing<K: Store>(store: K) {
    let stale: RawCommit = RawCommit {
        entries: vec![event("lost")],
        key: Some("stale-key".to_string()),
        ..commit(LIFECYCLE, "s", 0, "two")
    };
    assert_eq!(store.commit(commit(LIFECYCLE, "s", 0, "one")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(stale).await, Ok(RawCommitted::Conflict));
    assert_eq!(store.load(LIFECYCLE, "s").await, Ok(stored(1, "one")));
    assert_eq!(store.repeated("stale-key").await, Ok(None));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![]));
}

/// If a commit reads a version newer than the stored one, then the store shall answer `Conflict` and write nothing.
pub async fn commit_ahead_of_stored_version_conflicts<K: Store>(store: K) {
    assert_eq!(store.commit(commit(LIFECYCLE, "s", 1, "one")).await, Ok(RawCommitted::Conflict));
    assert_eq!(store.load(LIFECYCLE, "s").await, Ok(None));
}

/// When two commits read the same version of one stream at once, the store shall answer `Done` to exactly one and `Conflict` to the other, and keep only the winner's entries.
pub async fn concurrent_commits_from_one_version_apply_once<K: Store>(store: K) {
    let left: RawCommit = RawCommit {
        entries: vec![event("left")],
        ..commit(LIFECYCLE, "s", 0, "left")
    };
    let right: RawCommit = RawCommit {
        entries: vec![event("right")],
        ..commit(LIFECYCLE, "s", 0, "right")
    };
    let (first, second): (Result<RawCommitted, StoreError>, Result<RawCommitted, StoreError>) = tokio::join!(store.commit(left), store.commit(right));
    let outcomes: [Result<RawCommitted, StoreError>; 2] = [first, second];
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome: &&Result<RawCommitted, StoreError>| **outcome == Ok(RawCommitted::Done))
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome: &&Result<RawCommitted, StoreError>| **outcome == Ok(RawCommitted::Conflict))
            .count(),
        1
    );
    assert_eq!(
        store
            .load(LIFECYCLE, "s")
            .await
            .map(|state: Option<StoredState>| state.map(|state: StoredState| state.version)),
        Ok(Some(Version::new(1)))
    );
    assert_eq!(claimed_events(&store, 0).await.map(|entries: Vec<Entry>| entries.len()), Ok(1));
}

/// If a commit claims a value another commit holds in the same space, then the store shall answer `Taken` with the index of the first held claim.
pub async fn held_claim_answers_taken_with_its_index<K: Store>(store: K) {
    let holder: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "held@x.org"), claim(SPACE, "later@x.org")],
        ..commit(LIFECYCLE, "holder", 0, "holder")
    };
    let taker: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "free@x.org"), claim(SPACE, "held@x.org"), claim(SPACE, "later@x.org")],
        ..commit(LIFECYCLE, "taker", 0, "taker")
    };
    assert_eq!(store.commit(holder).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(taker).await, Ok(RawCommitted::Taken(1)));
}

/// If a commit answers `Taken`, then the store shall write none of its state, entries, key, or other claims.
pub async fn taken_commit_writes_nothing<K: Store>(store: K) {
    let holder: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "held@x.org")],
        ..commit(LIFECYCLE, "holder", 0, "holder")
    };
    let taker: RawCommit = RawCommit {
        entries: vec![event("lost")],
        claims: vec![claim(SPACE, "free@x.org"), claim(SPACE, "held@x.org")],
        key: Some("taker-key".to_string()),
        ..commit(LIFECYCLE, "taker", 0, "taker")
    };
    let free: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "free@x.org")],
        ..commit(LIFECYCLE, "free", 0, "free")
    };
    assert_eq!(store.commit(holder).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(taker).await, Ok(RawCommitted::Taken(1)));
    assert_eq!(store.load(LIFECYCLE, "taker").await, Ok(None));
    assert_eq!(store.repeated("taker-key").await, Ok(None));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![]));
    assert_eq!(store.commit(free).await, Ok(RawCommitted::Done));
}

/// When a commit claims a value held only in another space, the store shall answer `Done`.
pub async fn claim_is_held_per_space<K: Store>(store: K) {
    let holder: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "same")],
        ..commit(LIFECYCLE, "holder", 0, "holder")
    };
    let elsewhere: RawCommit = RawCommit {
        claims: vec![claim(OTHER_SPACE, "same")],
        ..commit(LIFECYCLE, "elsewhere", 0, "elsewhere")
    };
    assert_eq!(store.commit(holder).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(elsewhere).await, Ok(RawCommitted::Done));
}

/// While a commit holds a claim, the store shall answer `Taken` to every other stream's commit that claims it.
pub async fn held_claim_stays_held_for_every_other_stream<K: Store>(store: K) {
    let holder: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "held@x.org")],
        ..commit(LIFECYCLE, "holder", 0, "holder")
    };
    let first: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "held@x.org")],
        ..commit(LIFECYCLE, "first", 0, "first")
    };
    let second: RawCommit = RawCommit {
        claims: vec![claim(SPACE, "held@x.org")],
        ..commit(OTHER, "second", 0, "second")
    };
    assert_eq!(store.commit(holder).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(first).await, Ok(RawCommitted::Taken(0)));
    assert_eq!(store.commit(second).await, Ok(RawCommitted::Taken(0)));
}

/// When a commit with a key answers `Done`, `repeated` of that key shall return the version it committed.
pub async fn committed_key_answers_its_version<K: Store>(store: K) {
    let keyed: RawCommit = RawCommit {
        key: Some("key".to_string()),
        ..commit(LIFECYCLE, "s", 1, "two")
    };
    assert_eq!(store.commit(commit(LIFECYCLE, "s", 0, "one")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(keyed).await, Ok(RawCommitted::Done));
    assert_eq!(store.repeated("key").await, Ok(Some(Version::new(2))));
}

/// If a commit carries a key an earlier commit stored, then the store shall answer `Repeated` with that commit's version and write nothing.
pub async fn repeated_key_answers_repeated_and_writes_nothing<K: Store>(store: K) {
    let original: RawCommit = RawCommit {
        key: Some("key".to_string()),
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    let repeat: RawCommit = RawCommit {
        entries: vec![event("lost")],
        key: Some("key".to_string()),
        ..commit(LIFECYCLE, "s", 1, "two")
    };
    assert_eq!(store.commit(original).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(repeat).await, Ok(RawCommitted::Repeated(Version::new(1))));
    assert_eq!(store.load(LIFECYCLE, "s").await, Ok(stored(1, "one")));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![]));
}

/// When no commit stored a key, `repeated` of it shall return `None`.
pub async fn unknown_key_is_none<K: Store>(store: K) {
    assert_eq!(store.repeated("unknown").await, Ok(None));
}

/// When no stream of a lifecycle was committed, `states` of it shall return nothing, whatever other lifecycles hold.
pub async fn states_of_no_stream_are_empty<K: Store>(store: K) {
    assert_eq!(store.commit(commit(OTHER, "o", 0, "other")).await, Ok(RawCommitted::Done));
    assert_eq!(store.states(LIFECYCLE).await, Ok(vec![]));
}

/// When one stream of a lifecycle was committed, `states` of it shall return that stream at its version, and no stream of another lifecycle.
pub async fn states_of_one_stream<K: Store>(store: K) {
    assert_eq!(store.commit(commit(OTHER, "o", 0, "other")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(commit(LIFECYCLE, "a", 0, "one")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(commit(LIFECYCLE, "a", 1, "two")).await, Ok(RawCommitted::Done));
    assert_eq!(store.states(LIFECYCLE).await, Ok(vec![stream("a", 2, "two")]));
}

/// When several streams of a lifecycle were committed, `states` of it shall return each of them once, and no stream of another lifecycle.
pub async fn states_of_many_streams<K: Store>(store: K) {
    assert_eq!(store.commit(commit(LIFECYCLE, "b", 0, "bee")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(commit(OTHER, "o", 0, "other")).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(commit(LIFECYCLE, "a", 0, "ay")).await, Ok(RawCommitted::Done));
    assert_eq!(sorted(store.states(LIFECYCLE).await), Ok(vec![stream("a", 1, "ay"), stream("b", 1, "bee")]));
}

/// When no committed entry has the lifecycle and kind asked for, `claim` shall return nothing.
pub async fn claim_of_no_matching_entry_is_empty<K: Store>(store: K) {
    let others: RawCommit = RawCommit {
        entries: vec![event("other")],
        ..commit(OTHER, "o", 0, "other")
    };
    let requests: RawCommit = RawCommit {
        entries: vec![request("request")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(others).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(requests).await, Ok(RawCommitted::Done));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![]));
}

/// When `claim` is asked for a lifecycle and kind, it shall return only the committed entries of that lifecycle and kind, with no attempts.
pub async fn claim_returns_only_its_lifecycle_and_kind<K: Store>(store: K) {
    let others: RawCommit = RawCommit {
        entries: vec![event("other")],
        ..commit(OTHER, "o", 0, "other")
    };
    let mixed: RawCommit = RawCommit {
        entries: vec![request("request"), event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(others).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(mixed).await, Ok(RawCommitted::Done));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(
        seen_of(&store.claim(LIFECYCLE, EntryKind::Request, 10, Moment::new(0), Moment::new(LEASE)).await),
        Ok(vec![seen("s", "request", 0)])
    );
}

/// When several entries match, `claim` shall return them in commit order, and within a commit in the order given.
pub async fn claim_returns_entries_in_commit_order<K: Store>(store: K) {
    let earlier: RawCommit = RawCommit {
        entries: vec![event("first"), event("second")],
        ..commit(LIFECYCLE, "b", 0, "bee")
    };
    let later: RawCommit = RawCommit {
        entries: vec![event("third")],
        ..commit(LIFECYCLE, "a", 0, "ay")
    };
    assert_eq!(store.commit(earlier).await, Ok(RawCommitted::Done));
    assert_eq!(store.commit(later).await, Ok(RawCommitted::Done));
    assert_eq!(
        seen_of(&claimed_events(&store, 0).await),
        Ok(vec![seen("b", "first", 0), seen("b", "second", 0), seen("a", "third", 0)])
    );
}

/// When more entries match than the limit, `claim` shall return the first `limit` of them and leave the rest to the next claim.
pub async fn claim_returns_at_most_its_limit<K: Store>(store: K) {
    let three: RawCommit = RawCommit {
        entries: vec![event("first"), event("second"), event("third")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(three).await, Ok(RawCommitted::Done));
    assert_eq!(
        seen_of(&store.claim(LIFECYCLE, EntryKind::Event, 2, Moment::new(0), Moment::new(LEASE)).await),
        Ok(vec![seen("s", "first", 0), seen("s", "second", 0)])
    );
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![seen("s", "third", 0)]));
}

/// While the lease of a claimed entry runs, `claim` shall not return it.
pub async fn claimed_entry_is_hidden_while_leased<K: Store>(store: K) {
    let one: RawCommit = RawCommit {
        entries: vec![event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(one).await, Ok(RawCommitted::Done));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(seen_of(&claimed_events(&store, LEASE - 1).await), Ok(vec![]));
}

/// When the lease of a claimed entry has ended, `claim` shall return it again.
pub async fn claimed_entry_is_claimed_again_when_lease_ends<K: Store>(store: K) {
    let one: RawCommit = RawCommit {
        entries: vec![event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(one).await, Ok(RawCommitted::Done));
    assert_eq!(seen_of(&claimed_events(&store, 0).await), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(seen_of(&claimed_events(&store, LEASE).await).map(|seen: Vec<Seen>| seen.len()), Ok(1));
}

/// When an entry is marked done, `claim` shall never return it again.
pub async fn done_entry_is_never_claimed_again<K: Store>(store: K) {
    let one: RawCommit = RawCommit {
        entries: vec![event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(one).await, Ok(RawCommitted::Done));
    let claimed: Result<Vec<Entry>, StoreError> = claimed_events(&store, 0).await;
    assert_eq!(seen_of(&claimed), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(store.done(first_id(&claimed)).await, Ok(()));
    assert_eq!(seen_of(&claimed_events(&store, LATER).await), Ok(vec![]));
}

/// When an entry is parked, `claim` shall never return it again.
pub async fn parked_entry_is_never_claimed_again<K: Store>(store: K) {
    let one: RawCommit = RawCommit {
        entries: vec![event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(one).await, Ok(RawCommitted::Done));
    let claimed: Result<Vec<Entry>, StoreError> = claimed_events(&store, 0).await;
    assert_eq!(seen_of(&claimed), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(store.park(first_id(&claimed), "conformance").await, Ok(()));
    assert_eq!(seen_of(&claimed_events(&store, LATER).await), Ok(vec![]));
}

/// When an entry is marked failed with a moment `again` later than its lease, `claim` shall not return it before `again`.
pub async fn failed_entry_is_hidden_until_again<K: Store>(store: K) {
    let one: RawCommit = RawCommit {
        entries: vec![event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(one).await, Ok(RawCommitted::Done));
    let claimed: Result<Vec<Entry>, StoreError> = claimed_events(&store, 0).await;
    assert_eq!(seen_of(&claimed), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(store.failed(first_id(&claimed), Moment::new(RETRY)).await, Ok(()));
    assert_eq!(seen_of(&claimed_events(&store, RETRY - 1).await), Ok(vec![]));
}

/// When a failed entry's moment `again` has come, `claim` shall return it with one more attempt.
pub async fn failed_entry_is_claimed_again_with_one_more_attempt<K: Store>(store: K) {
    let one: RawCommit = RawCommit {
        entries: vec![event("event")],
        ..commit(LIFECYCLE, "s", 0, "one")
    };
    assert_eq!(store.commit(one).await, Ok(RawCommitted::Done));
    let claimed: Result<Vec<Entry>, StoreError> = claimed_events(&store, 0).await;
    assert_eq!(seen_of(&claimed), Ok(vec![seen("s", "event", 0)]));
    assert_eq!(store.failed(first_id(&claimed), Moment::new(RETRY)).await, Ok(()));
    assert_eq!(seen_of(&claimed_events(&store, RETRY).await), Ok(vec![seen("s", "event", 1)]));
}
