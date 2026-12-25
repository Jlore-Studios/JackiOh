//! Store integration-test binary (SURFACE §1, §11.2). Runs against in-memory fake and Postgres.

mod store;

mod support {
    pub mod solved_puzzle;
    pub mod test_app;
}
