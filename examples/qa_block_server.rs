//! Minimal server used by the headless-browser E2E tests (tests/e2e).
//!
//! It runs ONLY the real WebSocket server plus the real blocking state,
//! with no X11 / root dependency, so a CI box can drive it from Chromium.
//!
//! Blocklist is read from env vars:
//!   QA_BLOCK_DOMAINS   comma-separated domains to block (default: facebook.com)
//!   QA_REDIRECT_URL    redirect target                  (default: https://example.com/blocked)
//!   QA_PORT_FILE       optional path to write the chosen port to
//!
//! The chosen port is also printed as: `QA_PORT=<port>`.

use std::time::Duration;

use os_monitor::blocking_state::set_blocking_state;
use os_monitor::browser::start_websocket_server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let domains: Vec<String> = std::env::var("QA_BLOCK_DOMAINS")
        .unwrap_or_else(|_| "facebook.com".to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let redirect = std::env::var("QA_REDIRECT_URL")
        .unwrap_or_else(|_| "https://example.com/blocked".to_string());

    set_blocking_state(domains.clone(), vec![], redirect.clone(), true);

    let port = start_websocket_server().await?;
    println!("QA_PORT={}", port);

    if let Ok(path) = std::env::var("QA_PORT_FILE") {
        std::fs::write(path, port.to_string())?;
    }

    println!(
        "QA block server ready: blocking {:?} -> {}",
        domains, redirect
    );

    // Keep running until killed by the test harness.
    loop {
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}
