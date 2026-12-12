//! Database connection pool

use deadpool_postgres::{Manager, Pool, Config};
use tokio_postgres::{NoTls, Config as PgConfig};

pub use deadpool_postgres::Pool as PoolType;
pub use tokio_postgres::Client as PoolClient;

/// Create a PostgreSQL connection pool
pub fn create_pool(database_url: &str, max_size: u16) -> Result<PoolType, String> {
    let pg_config: PgConfig = database_url
        .parse()
        .map_err(|e| format!("Invalid database URL: {}", e))?;

    let manager = Manager::new(pg_config, NoTls);
    
    Pool::builder(manager)
        .max_size(max_size as usize)
        .build()
        .map_err(|e| format!("Failed to create pool: {}", e))
}
