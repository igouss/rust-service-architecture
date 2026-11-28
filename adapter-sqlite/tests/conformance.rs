#![allow(clippy::expect_used)]

ports::store_conformance!(adapter_sqlite::Sqlite::in_memory().expect("open"));
ports::contacts_conformance!(adapter_sqlite::Sqlite::in_memory().expect("open"));
