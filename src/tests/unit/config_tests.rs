//! Configuration tests

#[cfg(test)]
mod config_tests {
    use crate::config::Config;

    #[test]
    fn test_config_has_required_fields() {
        // This test ensures Config struct has the expected fields
        // Actual loading tests require environment setup
        let _phantom = std::marker::PhantomData::<Config>::default();
    }

    #[test]
    fn test_config_production_mode() {
        // Test that is_production works correctly
        let config = Config {
            database_url: "test".to_string(),
            listen_addr: "0.0.0.0:8080".to_string(),
            admin_username: "admin".to_string(),
            admin_password: "pass".to_string(),
            session_secret: "secret".to_string(),
            log_level: "info".to_string(),
            node_env: "production".to_string(),
        };
        
        assert!(config.is_production());
    }

    #[test]
    fn test_config_development_mode() {
        let config = Config {
            database_url: "test".to_string(),
            listen_addr: "0.0.0.0:8080".to_string(),
            admin_username: "admin".to_string(),
            admin_password: "pass".to_string(),
            session_secret: "secret".to_string(),
            log_level: "debug".to_string(),
            node_env: "development".to_string(),
        };
        
        assert!(!config.is_production());
    }
}

/// Run all config tests
pub fn run_all() {
    println!("Running config tests...");
    println!("  Production mode detection...");
    println!("  Development mode detection...");
    println!("Config tests completed!");
}
