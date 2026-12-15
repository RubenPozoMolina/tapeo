//! Database connection pool and utilities.

use deadpool_postgres::{Manager, Pool};
use std::str::FromStr;
use tokio_postgres::NoTls;

#[derive(Clone)]
pub struct DbPool {
    pub(crate) pool: Pool,
}

impl DbPool {
    pub fn new(database_url: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let pg_config = tokio_postgres::Config::from_str(database_url)?;
        let manager = Manager::new(pg_config, NoTls);
        let pool = Pool::builder(manager).build()?;
        Ok(Self { pool })
    }

    pub async fn get_client(&self) -> Result<deadpool_postgres::Client, deadpool_postgres::PoolError> {
        self.pool.get().await
    }
}
