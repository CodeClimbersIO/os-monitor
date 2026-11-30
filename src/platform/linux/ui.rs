//! Typewriter mode UI stubs
//!
//! Typewriter mode is a macOS-specific feature that creates an overlay window.
//! On Linux, these are no-ops since the feature is not supported/needed.

/// Creates typewriter overlay window (no-op on Linux)
pub fn platform_create_typewriter_window(_opacity: f64) {
    // No-op: typewriter mode is macOS-specific
}

/// Syncs typewriter window z-order (no-op on Linux)
pub fn platform_sync_typewriter_window_order() {
    // No-op: typewriter mode is macOS-specific
}

/// Removes typewriter overlay window (no-op on Linux)
pub fn platform_remove_typewriter_window() {
    // No-op: typewriter mode is macOS-specific
}
