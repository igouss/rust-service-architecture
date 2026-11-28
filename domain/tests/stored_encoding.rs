#![allow(clippy::expect_used)]

use std::fmt::Debug;

use domain::contact::{Contact, ContactId, Email, Name};
use domain::payment::{Amount, Failure, Payment, PaymentEvent, PaymentRequest};
use domain::shipment::{Shipment, ShipmentEvent};
use domain::task::{Task, TaskEvent, Title};
use domain::Id;
use serde::de::DeserializeOwned;
use serde::Serialize;

fn stored<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("encodes")
}

fn loaded<T: DeserializeOwned>(text: &str) -> T {
    serde_json::from_str(text).expect("decodes")
}

fn refused<T: DeserializeOwned>(text: &str) -> bool {
    serde_json::from_str::<T>(text).is_err()
}

#[track_caller]
fn pinned<T: Serialize + DeserializeOwned + PartialEq + Debug + Clone>(value: &T, form: fn(&T) -> &'static str) {
    assert_eq!((stored(value), loaded::<T>(form(value))), (form(value).to_string(), value.clone()));
}

fn title() -> Title {
    Title::new("t").expect("a title")
}

fn cents() -> Amount {
    Amount::new(500).expect("positive")
}

fn name() -> Name {
    Name::new("Ada").expect("a name")
}

fn email() -> Email {
    Email::new("ada@example.com").expect("an email")
}

fn title_form(_title: &Title) -> &'static str {
    r#""t""#
}

fn amount_form(_amount: &Amount) -> &'static str {
    "500"
}

fn name_form(_name: &Name) -> &'static str {
    r#""Ada""#
}

fn email_form(_email: &Email) -> &'static str {
    r#""ada@example.com""#
}

fn contact_form(_contact: &Contact) -> &'static str {
    r#"{"name":"Ada","email":"ada@example.com"}"#
}

fn id_form(_id: &ContactId) -> &'static str {
    r#""c-1""#
}

fn task_form(state: &Task) -> &'static str {
    match state {
        Task::Absent => r#""Absent""#,
        Task::Open { .. } => r#"{"Open":{"title":"t"}}"#,
        Task::Done { .. } => r#"{"Done":{"title":"t"}}"#,
    }
}

fn task_event_form(event: &TaskEvent) -> &'static str {
    match event {
        TaskEvent::Added { .. } => r#"{"Added":{"title":"t"}}"#,
        TaskEvent::Completed => r#""Completed""#,
    }
}

fn failure_form(failure: &Failure) -> &'static str {
    match failure {
        Failure::Declined => r#""Declined""#,
        Failure::Undeliverable => r#""Undeliverable""#,
    }
}

fn payment_form(state: &Payment) -> &'static str {
    match state {
        Payment::Absent => r#""Absent""#,
        Payment::Authorized { .. } => r#"{"Authorized":{"amount":500}}"#,
        Payment::Charging { .. } => r#"{"Charging":{"amount":500}}"#,
        Payment::Charged { .. } => r#"{"Charged":{"amount":500}}"#,
        Payment::Failed { .. } => r#"{"Failed":{"amount":500,"failure":"Declined"}}"#,
    }
}

fn payment_event_form(event: &PaymentEvent) -> &'static str {
    match event {
        PaymentEvent::Authorized { .. } => r#"{"Authorized":{"amount":500}}"#,
        PaymentEvent::ChargeRequested { .. } => r#"{"ChargeRequested":{"amount":500}}"#,
        PaymentEvent::Charged => r#""Charged""#,
        PaymentEvent::Failed { .. } => r#"{"Failed":{"failure":"Declined"}}"#,
    }
}

fn payment_request_form(request: &PaymentRequest) -> &'static str {
    match request {
        PaymentRequest::Charge { .. } => r#"{"Charge":{"amount":500}}"#,
    }
}

fn shipment_form(state: &Shipment) -> &'static str {
    match state {
        Shipment::Absent => r#""Absent""#,
        Shipment::Shipped => r#""Shipped""#,
    }
}

fn shipment_event_form(event: &ShipmentEvent) -> &'static str {
    match event {
        ShipmentEvent::Shipped => r#""Shipped""#,
    }
}

#[test]
fn title_keeps_its_encoding() {
    pinned(&title(), title_form);
}

#[test]
fn amount_keeps_its_encoding() {
    pinned(&cents(), amount_form);
}

#[test]
fn name_keeps_its_encoding() {
    pinned(&name(), name_form);
}

#[test]
fn email_keeps_its_encoding() {
    pinned(&email(), email_form);
}

#[test]
fn contact_keeps_its_encoding() {
    pinned(&Contact { name: name(), email: email() }, contact_form);
}

#[test]
fn id_keeps_its_encoding() {
    pinned(&Id::<Contact>::new("c-1"), id_form);
}

#[test]
fn task_absent_keeps_its_encoding() {
    pinned(&Task::Absent, task_form);
}

#[test]
fn task_open_keeps_its_encoding() {
    pinned(&Task::Open { title: title() }, task_form);
}

#[test]
fn task_done_keeps_its_encoding() {
    pinned(&Task::Done { title: title() }, task_form);
}

#[test]
fn task_event_added_keeps_its_encoding() {
    pinned(&TaskEvent::Added { title: title() }, task_event_form);
}

#[test]
fn task_event_completed_keeps_its_encoding() {
    pinned(&TaskEvent::Completed, task_event_form);
}

#[test]
fn failure_declined_keeps_its_encoding() {
    pinned(&Failure::Declined, failure_form);
}

#[test]
fn failure_undeliverable_keeps_its_encoding() {
    pinned(&Failure::Undeliverable, failure_form);
}

#[test]
fn payment_absent_keeps_its_encoding() {
    pinned(&Payment::Absent, payment_form);
}

#[test]
fn payment_authorized_keeps_its_encoding() {
    pinned(&Payment::Authorized { amount: cents() }, payment_form);
}

#[test]
fn payment_charging_keeps_its_encoding() {
    pinned(&Payment::Charging { amount: cents() }, payment_form);
}

#[test]
fn payment_charged_keeps_its_encoding() {
    pinned(&Payment::Charged { amount: cents() }, payment_form);
}

#[test]
fn payment_failed_keeps_its_encoding() {
    pinned(
        &Payment::Failed {
            amount: cents(),
            failure: Failure::Declined,
        },
        payment_form,
    );
}

#[test]
fn payment_event_authorized_keeps_its_encoding() {
    pinned(&PaymentEvent::Authorized { amount: cents() }, payment_event_form);
}

#[test]
fn payment_event_charge_requested_keeps_its_encoding() {
    pinned(&PaymentEvent::ChargeRequested { amount: cents() }, payment_event_form);
}

#[test]
fn payment_event_charged_keeps_its_encoding() {
    pinned(&PaymentEvent::Charged, payment_event_form);
}

#[test]
fn payment_event_failed_keeps_its_encoding() {
    pinned(&PaymentEvent::Failed { failure: Failure::Declined }, payment_event_form);
}

#[test]
fn payment_request_charge_keeps_its_encoding() {
    pinned(&PaymentRequest::Charge { amount: cents() }, payment_request_form);
}

#[test]
fn shipment_absent_keeps_its_encoding() {
    pinned(&Shipment::Absent, shipment_form);
}

#[test]
fn shipment_shipped_keeps_its_encoding() {
    pinned(&Shipment::Shipped, shipment_form);
}

#[test]
fn shipment_event_shipped_keeps_its_encoding() {
    pinned(&ShipmentEvent::Shipped, shipment_event_form);
}

#[test]
fn stored_title_refuses_empty_text() {
    assert!(refused::<Title>(r#""""#));
}

#[test]
fn stored_title_refuses_text_over_its_limit() {
    assert!(refused::<Title>(&stored(&"a".repeat(201))));
}

#[test]
fn stored_title_keeps_text_at_its_limit() {
    assert!(!refused::<Title>(&stored(&"a".repeat(200))));
}

#[test]
fn stored_name_refuses_empty_text() {
    assert!(refused::<Name>(r#""""#));
}

#[test]
fn stored_name_refuses_text_over_its_limit() {
    assert!(refused::<Name>(&stored(&"a".repeat(101))));
}

#[test]
fn stored_name_keeps_text_at_its_limit() {
    assert!(!refused::<Name>(&stored(&"a".repeat(100))));
}

#[test]
fn stored_email_refuses_text_with_no_at() {
    assert!(refused::<Email>(r#""ada.example.com""#));
}

#[test]
fn stored_amount_refuses_zero() {
    assert!(refused::<Amount>("0"));
}
