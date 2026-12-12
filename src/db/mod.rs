//! Database module

pub mod pool;
pub mod migrations;

pub use pool::create_pool;
pub use deadpool_postgres::Pool;
pub use tokio_postgres::Client;

/// Wrapper for postgres client
pub struct PoolClient(pub Client);

impl std::ops::Deref for PoolClient {
    type Target = Client;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for PoolClient {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl PoolClient {
    pub fn into_inner(self) -> Client {
        self.0
    }
}
