use std::num::NonZeroU32;

use app::Retry;
use ports::Moment;

const RETRY: Retry = Retry {
    attempts: NonZeroU32::MIN,
    first: 10,
    longest: 100,
    lease: 30,
};

#[test]
fn no_failure_waits_the_first_wait() {
    assert_eq!(RETRY.again(Moment::new(1000), 0), Moment::new(1010));
}

#[test]
fn first_failure_waits_the_first_wait() {
    assert_eq!(RETRY.again(Moment::new(1000), 1), Moment::new(1010));
}

#[test]
fn second_failure_waits_double() {
    assert_eq!(RETRY.again(Moment::new(1000), 2), Moment::new(1020));
}

#[test]
fn third_failure_waits_double_again() {
    assert_eq!(RETRY.again(Moment::new(1000), 3), Moment::new(1040));
}

#[test]
fn wait_is_capped_at_the_longest() {
    assert_eq!(RETRY.again(Moment::new(1000), 5), Moment::new(1100));
}

#[test]
fn wait_past_the_width_of_the_shift_is_capped_at_the_longest() {
    assert_eq!(RETRY.again(Moment::new(1000), 70), Moment::new(1100));
}

#[test]
fn wait_saturates_at_the_end_of_time() {
    assert_eq!(RETRY.again(Moment::new(u64::MAX), 1), Moment::new(u64::MAX));
}

#[test]
fn lease_ends_a_lease_after_now() {
    assert_eq!(RETRY.until(Moment::new(1000)), Moment::new(1030));
}
