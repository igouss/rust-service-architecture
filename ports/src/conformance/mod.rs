mod contacts;
mod store;

pub use contacts::*;
pub use store::*;

#[macro_export]
macro_rules! store_conformance {
    ($make:expr) => {
        $crate::store_conformance!(@clauses $make;
            load_of_absent_stream_is_none,
            first_commit_stores_version_one_and_its_state,
            commit_at_stored_version_stores_next_version,
            commit_at_stale_version_conflicts_and_writes_nothing,
            commit_ahead_of_stored_version_conflicts,
            concurrent_commits_from_one_version_apply_once,
            held_claim_answers_taken_with_its_index,
            taken_commit_writes_nothing,
            claim_is_held_per_space,
            held_claim_stays_held_for_every_other_stream,
            committed_key_answers_its_version,
            repeated_key_answers_repeated_and_writes_nothing,
            unknown_key_is_none,
            states_of_no_stream_are_empty,
            states_of_one_stream,
            states_of_many_streams,
            claim_of_no_matching_entry_is_empty,
            claim_returns_only_its_lifecycle_and_kind,
            claim_returns_entries_in_commit_order,
            claim_returns_at_most_its_limit,
            claimed_entry_is_hidden_while_leased,
            claimed_entry_is_claimed_again_when_lease_ends,
            done_entry_is_never_claimed_again,
            parked_entry_is_never_claimed_again,
            failed_entry_is_hidden_until_again,
            failed_entry_is_claimed_again_with_one_more_attempt,
        );
    };
    (@clauses $make:expr; $($clause:ident),* $(,)?) => {
        $(
            #[::tokio::test]
            async fn $clause() {
                $crate::conformance::$clause($make).await;
            }
        )*
    };
}

#[macro_export]
macro_rules! contacts_conformance {
    ($make:expr) => {
        $crate::store_conformance!(@clauses $make;
            contact_created_is_read_at_version_one,
            contact_create_under_existing_id_is_id_taken,
            contact_create_with_held_email_is_email_taken,
            contact_renamed_at_current_version_has_next_version,
            contact_renamed_at_stale_version_is_conflict,
            contact_rename_of_absent_is_not_found,
            contact_delete_of_absent_is_not_found,
            contact_deleted_at_stale_version_is_conflict,
            contact_deleted_is_none,
            contact_deleted_frees_its_email,
            contacts_of_none_are_empty,
            contacts_of_one,
            contacts_of_many_are_ordered_by_id,
        );
    };
}
