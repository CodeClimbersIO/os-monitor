//! End-to-end integration test for the browser-blocking pipeline.
//!
//! Instead of driving a real browser, this test connects to the actual
//! WebSocket server as a *simulated extension* using a real WebSocket
//! client. It exercises the full path:
//!
//!   extension -> url_change -> server -> blocking_state -> redirect_tab -> extension
//!
//! This is deterministic and fast (no browser, no X11), yet covers the
//! same server + blocklist logic the real extension relies on.
//!
//! All sub-cases run inside a single `#[tokio::test]` because the server
//! relies on process-global state (connection map, blocking state), which
//! would race if tests ran in parallel.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::time::timeout;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use os_monitor::blocking_state::{clear_blocking_state, set_blocking_state};
use os_monitor::browser::websocket_server::start_websocket_server;

/// Read messages until one with the given `type` arrives, or time out.
async fn wait_for_type(
    ws: &mut (impl StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
              + Unpin),
    msg_type: &str,
    dur: Duration,
) -> Option<Value> {
    let deadline = timeout(dur, async {
        while let Some(Ok(msg)) = ws.next().await {
            if let Message::Text(txt) = msg {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    if v.get("type").and_then(|t| t.as_str()) == Some(msg_type) {
                        return Some(v);
                    }
                }
            }
        }
        None
    });
    deadline.await.ok().flatten()
}

/// Assert that NO message of the given type arrives within `dur`.
async fn expect_no_type(
    ws: &mut (impl StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
              + Unpin),
    msg_type: &str,
    dur: Duration,
) -> bool {
    timeout(dur, async {
        while let Some(Ok(msg)) = ws.next().await {
            if let Message::Text(txt) = msg {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    if v.get("type").and_then(|t| t.as_str()) == Some(msg_type) {
                        return false; // unexpected message seen
                    }
                }
            }
        }
        true
    })
    .await
    .unwrap_or(true) // timeout == no message == good
}

#[tokio::test]
async fn browser_blocking_end_to_end() {
    let port = start_websocket_server()
        .await
        .expect("websocket server should start");

    let url = format!("ws://127.0.0.1:{}", port);
    let (mut ws, _resp) = connect_async(&url)
        .await
        .expect("extension should connect to server");

    // Server greets every new connection with a connection_ack.
    let ack = wait_for_type(&mut ws, "connection_ack", Duration::from_secs(2)).await;
    assert!(ack.is_some(), "expected connection_ack on connect");

    ws.send(Message::Text(
        json!({ "type": "connection_init" }).to_string(),
    ))
    .await
    .expect("send connection_init");

    // --- Case 1: blocked domain should trigger a redirect_tab ---
    set_blocking_state(
        vec!["facebook.com".to_string()],
        vec![],
        "https://ebb.cool/vibes".to_string(),
        true, // blocklist mode
    );

    ws.send(Message::Text(
        json!({
            "type": "url_change",
            "url": "https://www.facebook.com/feed",
            "title": "Facebook",
            "tabId": 42,
            "timestamp": 1_700_000_000_000u64
        })
        .to_string(),
    ))
    .await
    .expect("send blocked url_change");

    let redirect = wait_for_type(&mut ws, "redirect_tab", Duration::from_secs(3)).await;
    let redirect = redirect.expect("blocked domain must produce a redirect_tab message");
    assert_eq!(redirect["tabId"], 42, "redirect should target the reporting tab");
    assert_eq!(
        redirect["redirectTo"], "https://ebb.cool/vibes",
        "redirect should use the configured redirect url"
    );

    // --- Case 2: allowed domain should NOT trigger a redirect ---
    ws.send(Message::Text(
        json!({
            "type": "url_change",
            "url": "https://www.wikipedia.org/",
            "title": "Wikipedia",
            "tabId": 43,
            "timestamp": 1_700_000_000_001u64
        })
        .to_string(),
    ))
    .await
    .expect("send allowed url_change");

    assert!(
        expect_no_type(&mut ws, "redirect_tab", Duration::from_millis(800)).await,
        "allowed domain must not produce a redirect_tab message"
    );

    // --- Case 3: with blocking inactive, even blocked domains pass through ---
    clear_blocking_state();

    ws.send(Message::Text(
        json!({
            "type": "url_change",
            "url": "https://www.facebook.com/again",
            "title": "Facebook",
            "tabId": 44,
            "timestamp": 1_700_000_000_002u64
        })
        .to_string(),
    ))
    .await
    .expect("send url_change while inactive");

    assert!(
        expect_no_type(&mut ws, "redirect_tab", Duration::from_millis(800)).await,
        "inactive blocking must not redirect any domain"
    );

    let _ = ws.close(None).await;
}
