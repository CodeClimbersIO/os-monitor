//! App and website blocking implementation for Linux
//!
//! Mirrors the macOS blocking.rs structure: stores blocking state, provides
//! system/browser exceptions, and handles app termination with event callbacks.

use crate::blocking_state::{set_blocking_state, clear_blocking_state, BLOCKING_STATE};
use crate::{BlockableItem, BlockedApp, BlockedAppEvent};
use super::monitoring::MONITOR;
use sysinfo::{System, Signal};
use std::path::PathBuf;

/// Check if any blocked apps contain websites (for browser exception logic)
fn has_website_url(blocked_apps: &Vec<BlockableItem>) -> bool {
    blocked_apps.iter().any(|app| app.is_browser)
}

/// System apps that should never be blocked (Linux equivalents of macOS exceptions)
fn get_system_exceptions() -> Vec<BlockableItem> {
    vec![
        // File managers - GNOME
        BlockableItem::new("nautilus".to_string(), false),
        BlockableItem::new("org.gnome.Nautilus".to_string(), false),
        // File managers - KDE
        BlockableItem::new("dolphin".to_string(), false),
        BlockableItem::new("org.kde.dolphin".to_string(), false),
        // File managers - XFCE/other
        BlockableItem::new("thunar".to_string(), false),
        BlockableItem::new("nemo".to_string(), false),
        BlockableItem::new("pcmanfm".to_string(), false),
        BlockableItem::new("pcmanfm-qt".to_string(), false),
        BlockableItem::new("caja".to_string(), false),
        // Terminals - GNOME
        BlockableItem::new("gnome-terminal".to_string(), false),
        BlockableItem::new("org.gnome.Terminal".to_string(), false),
        BlockableItem::new("gnome-console".to_string(), false),
        BlockableItem::new("org.gnome.Console".to_string(), false),
        // Terminals - KDE
        BlockableItem::new("konsole".to_string(), false),
        BlockableItem::new("org.kde.konsole".to_string(), false),
        // Terminals - other
        BlockableItem::new("xterm".to_string(), false),
        BlockableItem::new("alacritty".to_string(), false),
        BlockableItem::new("kitty".to_string(), false),
        BlockableItem::new("foot".to_string(), false),
        BlockableItem::new("wezterm".to_string(), false),
        BlockableItem::new("tilix".to_string(), false),
        BlockableItem::new("terminator".to_string(), false),
        BlockableItem::new("urxvt".to_string(), false),
        BlockableItem::new("st".to_string(), false),
        // System settings - GNOME
        BlockableItem::new("gnome-control-center".to_string(), false),
        BlockableItem::new("org.gnome.Settings".to_string(), false),
        BlockableItem::new("gnome-system-monitor".to_string(), false),
        BlockableItem::new("org.gnome.SystemMonitor".to_string(), false),
        // System settings - KDE
        BlockableItem::new("systemsettings".to_string(), false),
        BlockableItem::new("systemsettings5".to_string(), false),
        BlockableItem::new("org.kde.systemsettings".to_string(), false),
        BlockableItem::new("ksysguard".to_string(), false),
        BlockableItem::new("plasma-systemmonitor".to_string(), false),
        BlockableItem::new("org.kde.plasma-systemmonitor".to_string(), false),
        // System settings - XFCE
        BlockableItem::new("xfce4-settings-manager".to_string(), false),
        BlockableItem::new("xfce4-taskmanager".to_string(), false),
        // Launchers/runners
        BlockableItem::new("rofi".to_string(), false),
        BlockableItem::new("wofi".to_string(), false),
        BlockableItem::new("dmenu".to_string(), false),
        BlockableItem::new("krunner".to_string(), false),
        // Ebb itself
        BlockableItem::new("ebb".to_string(), false),
        BlockableItem::new("ebb.cool".to_string(), true),
    ]
}

/// Browsers that should be allowed when website blocking is active
/// (we block websites via extension, not by killing the browser)
fn get_browser_exceptions() -> Vec<BlockableItem> {
    vec![
        // Chrome variants
        BlockableItem::new("google-chrome".to_string(), false),
        BlockableItem::new("google-chrome-stable".to_string(), false),
        BlockableItem::new("chrome".to_string(), false),
        BlockableItem::new("chromium".to_string(), false),
        BlockableItem::new("chromium-browser".to_string(), false),
        // Firefox
        BlockableItem::new("firefox".to_string(), false),
        BlockableItem::new("firefox-esr".to_string(), false),
        BlockableItem::new("librewolf".to_string(), false),
        // Other Chromium-based
        BlockableItem::new("brave".to_string(), false),
        BlockableItem::new("brave-browser".to_string(), false),
        BlockableItem::new("vivaldi".to_string(), false),
        BlockableItem::new("vivaldi-stable".to_string(), false),
        BlockableItem::new("opera".to_string(), false),
        BlockableItem::new("microsoft-edge".to_string(), false),
        BlockableItem::new("microsoft-edge-stable".to_string(), false),
        // GNOME/GTK browsers
        BlockableItem::new("epiphany".to_string(), false),
        BlockableItem::new("org.gnome.Epiphany".to_string(), false),
        // KDE browser
        BlockableItem::new("falkon".to_string(), false),
        BlockableItem::new("org.kde.falkon".to_string(), false),
    ]
}

/// Get exceptions based on blocking mode and whether websites are being blocked
fn get_exceptions(has_website_url: bool, blocklist_mode: bool) -> Vec<BlockableItem> {
    let mut exceptions = Vec::new();
    if blocklist_mode {
        return exceptions;
    }
    if has_website_url {
        exceptions.extend(get_browser_exceptions());
    }
    exceptions.extend(get_system_exceptions());
    exceptions
}

/// Check if a process name should be blocked based on current blocking state
fn should_block_process(process_name: &str) -> bool {
    let state = match BLOCKING_STATE.lock() {
        Ok(s) => s,
        Err(_) => return false,
    };

    if !state.active || state.blocked_apps.is_empty() {
        return false;
    }

    let name_lower = process_name.to_lowercase();

    // Case-insensitive exact match
    let in_list = state.blocked_apps.iter().any(|blocked| {
        blocked.to_lowercase() == name_lower
    });

    if state.blocklist_mode {
        in_list // Block if in blocklist
    } else {
        !in_list // Block if NOT in allowlist
    }
}

/// Scan all running processes and kill any that are blocked.
/// Called every polling cycle - works universally across all display servers.
pub fn kill_blocked_processes() {
    let state = match BLOCKING_STATE.lock() {
        Ok(s) => s,
        Err(_) => return,
    };

    if !state.active || state.blocked_apps.is_empty() {
        return;
    }
    drop(state); // Release lock before potentially slow process enumeration

    let mut system = System::new_all();
    system.refresh_processes();

    let mut killed_apps: Vec<BlockedApp> = Vec::new();

    for (pid, process) in system.processes() {
        let process_name = process.name().to_string();

        // Try to get full executable path for better matching
        let exe_name = process.exe()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or(&process_name);

        // Clean up wrapper prefixes and suffixes
        // e.g., ".mousepad-wrapped" -> "mousepad"
        let mut clean_name = exe_name.trim_start_matches('.');

        // Remove -wrapp* suffix (handles -wrapped, -wrapp, etc.)
        if let Some(pos) = clean_name.find("-wrapp") {
            clean_name = &clean_name[..pos];
        }

        if should_block_process(clean_name) {
            log::info!("Terminating blocked application: {} (PID {})", process_name, pid);

            if process.kill_with(Signal::Term).unwrap_or(false) {
                killed_apps.push(BlockedApp {
                    app_name: process_name.clone(),
                    app_external_id: process_name.clone(),
                    is_site: false,
                });
                log::info!("Successfully terminated: {}", process_name);
            } else {
                log::warn!("Failed to terminate: {} (PID {})", process_name, pid);
            }
        }
    }

    // Send BlockedAppEvent for all killed apps (batched like macOS)
    if !killed_apps.is_empty() {
        if let Ok(monitor_guard) = MONITOR.lock() {
            if let Some(monitor) = monitor_guard.as_ref() {
                monitor.send_app_blocked_event(BlockedAppEvent {
                    blocked_apps: killed_apps,
                });
            }
        }
    }
}

pub fn platform_start_blocking(
    blocked_apps: &Vec<BlockableItem>,
    redirect_url: &str,
    blocklist_mode: bool,
) -> bool {
    let mut all_items = blocked_apps.to_vec();

    let has_website_url = has_website_url(blocked_apps);
    let exceptions = get_exceptions(has_website_url, blocklist_mode);
    all_items.extend(exceptions);

    let websites: Vec<String> = all_items
        .iter()
        .filter(|app| app.is_browser)
        .map(|app| app.app_external_id.clone())
        .collect();

    let apps: Vec<String> = all_items
        .iter()
        .filter(|app| !app.is_browser)
        .map(|app| app.app_external_id.clone())
        .collect();

    // Store blocking config in shared state for other modules to check against
    set_blocking_state(
        websites.clone(),
        apps.clone(),
        redirect_url.to_string(),
        blocklist_mode,
    );

    log::info!("Linux blocking started:");
    log::info!("  Websites: {:?}", websites);
    log::info!("  Apps: {:?}", apps);
    log::info!("  Redirect URL: {}", redirect_url);
    log::info!("  Mode: {}", if blocklist_mode { "blocklist" } else { "allowlist" });

    // Website blocking happens reactively in browser/mod.rs when URLs are reported
    // via WebSocket from the browser extension. handle_url_change() checks against
    // the blocking state.

    // App blocking happens in monitoring.rs when focus changes - it calls
    // is_blocked() and close_app() from this module.

    true
}

pub fn platform_stop_blocking() {
    log::info!("Linux blocking stopped");
    clear_blocking_state();
}

pub fn platform_get_application_icon_data(app_name: &str) -> Option<String> {
    use std::fs;
    use std::path::PathBuf;

    // Common .desktop file locations
    let search_paths = vec![
        "/usr/share/applications",
        "/usr/local/share/applications",
        "~/.local/share/applications",
    ];

    // Expand ~ to home directory
    let home = std::env::var("HOME").ok()?;
    let search_paths: Vec<String> = search_paths
        .iter()
        .map(|p| p.replace("~", &home))
        .collect();

    // Search for .desktop file matching app_name
    for dir in search_paths {
        let dir_path = PathBuf::from(&dir);
        if !dir_path.exists() {
            continue;
        }

        // Try exact match first: app_name.desktop
        let desktop_file = dir_path.join(format!("{}.desktop", app_name));
        if let Some(icon_data) = try_extract_icon_from_desktop(&desktop_file) {
            return Some(icon_data);
        }

        // Try case-insensitive search
        if let Ok(entries) = fs::read_dir(&dir_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(filename) = path.file_stem() {
                    if filename.to_string_lossy().to_lowercase() == app_name.to_lowercase() {
                        if let Some(icon_data) = try_extract_icon_from_desktop(&path) {
                            return Some(icon_data);
                        }
                    }
                }
            }
        }
    }

    log::debug!("No icon found for application: {}", app_name);
    None
}

fn try_extract_icon_from_desktop(desktop_file: &PathBuf) -> Option<String> {
    use std::fs;

    if !desktop_file.exists() {
        return None;
    }

    let content = fs::read_to_string(desktop_file).ok()?;

    // Parse Icon= line from .desktop file
    for line in content.lines() {
        if line.starts_with("Icon=") {
            let icon_name = line.strip_prefix("Icon=")?.trim();
            return find_and_encode_icon(icon_name);
        }
    }

    None
}

fn find_and_encode_icon(icon_name: &str) -> Option<String> {
    use std::fs;
    use std::path::PathBuf;

    // If it's an absolute path, use it directly
    if icon_name.starts_with('/') {
        return encode_image_file(&PathBuf::from(icon_name));
    }

    // Common icon theme directories
    let icon_paths = vec![
        "/usr/share/icons/hicolor",
        "/usr/share/pixmaps",
        "~/.local/share/icons",
    ];

    let home = std::env::var("HOME").ok()?;
    let icon_paths: Vec<String> = icon_paths
        .iter()
        .map(|p| p.replace("~", &home))
        .collect();

    // Try common sizes and formats
    let sizes = vec!["256x256", "128x128", "64x64", "48x48", "scalable"];
    let extensions = vec!["png", "svg", "xpm"];

    for base_path in &icon_paths {
        for size in &sizes {
            for ext in &extensions {
                let icon_path = PathBuf::from(base_path)
                    .join("apps")
                    .join(size)
                    .join(format!("{}.{}", icon_name, ext));

                if let Some(data) = encode_image_file(&icon_path) {
                    return Some(data);
                }
            }
        }

        // Also try direct match in pixmaps
        let pixmap_path = PathBuf::from(base_path).join(format!("{}.png", icon_name));
        if let Some(data) = encode_image_file(&pixmap_path) {
            return Some(data);
        }
    }

    None
}

fn encode_image_file(path: &PathBuf) -> Option<String> {
    use std::fs;

    if !path.exists() {
        return None;
    }

    let image_data = fs::read(path).ok()?;
    Some(base64::encode(&image_data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_website_url() {
        let blocked_apps = vec![
            BlockableItem::new("com.example.app".to_string(), false),
            BlockableItem::new("google.com".to_string(), true),
        ];
        assert!(has_website_url(&blocked_apps));
    }

    #[test]
    fn test_has_website_url_false() {
        let blocked_apps = vec![
            BlockableItem::new("com.example.app".to_string(), false),
            BlockableItem::new("google.com".to_string(), false),
        ];
        assert!(!has_website_url(&blocked_apps));
    }

    #[test]
    fn test_get_browser_exceptions() {
        let exceptions = get_browser_exceptions();
        let contains_chrome = exceptions
            .iter()
            .any(|app| app.app_external_id == "google-chrome");
        assert!(contains_chrome);
    }

    #[test]
    fn test_get_system_exceptions() {
        let exceptions = get_system_exceptions();
        let contains_nautilus = exceptions
            .iter()
            .any(|app| app.app_external_id == "nautilus");
        assert!(contains_nautilus);
    }

    #[test]
    fn test_get_exceptions_allowlist_mode_with_browser() {
        let exceptions = get_exceptions(true, false);
        let contains_chrome = exceptions
            .iter()
            .any(|app| app.app_external_id == "google-chrome");
        let contains_nautilus = exceptions
            .iter()
            .any(|app| app.app_external_id == "nautilus");
        assert!(contains_chrome);
        assert!(contains_nautilus);
    }

    #[test]
    fn test_get_exceptions_blocklist_mode() {
        let exceptions = get_exceptions(true, true);
        assert!(exceptions.is_empty());
    }
}
