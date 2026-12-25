//! The words of Settings: a page's description, a number as the page writes it, what a reset puts back.

use log_core::prefs::{Def, Kind, MCP_PORT, SetPage};

/// What a page says it is about, under its title; empty where the title and
/// the rows say it.
pub fn about(page: SetPage) -> &'static str {
    match page {
        SetPage::Appearance | SetPage::LogView | SetPage::Files | SetPage::Devices => "",
        SetPage::Agents => "Let an AI agent (Claude Code or another MCP client) see and read what this app has open, on this computer only. Off unless you turn it on.",
        SetPage::Keymap => "Click a command, then press its new shortcut. Terminal Commands keep theirs in commands.toml.",
        SetPage::Formats => "Templates that turn a line into columns, and the Highlight Templates kept under each format.",
        SetPage::Plugins => "Reader Plugins read a Log Format's lines as OpenTelemetry.",
    }
}

/// A number as Settings writes it: grouped (`100,000`), but a port as it is typed.
pub fn shown(key: &str, n: u64) -> String {
    if key == MCP_PORT { n.to_string() } else { crate::kit::grouped(n) }
}

/// What a reset puts back, as the ↺ tooltip says it.
pub fn default_text(d: &Def) -> String {
    match d.kind {
        Kind::Switch(b) => format!("Reset to {}", if b { "on" } else { "off" }),
        Kind::Number { def, unit } => format!("Reset to {} {unit}", shown(d.key, def)).trim_end().to_string(),
        Kind::Choice { def, opts } => format!("Reset to {}", opts.iter().find(|o| o.0 == def).map_or(def, |o| o.1)),
        Kind::Theme => format!("Reset to {}", log_core::zed_theme::DEFAULT_THEME),
        Kind::Text { default } | Kind::Folder { default } | Kind::Path { default } | Kind::Command { default } => format!("Reset to {default}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_shows_as_typed_and_its_reset_says_the_default() {
        assert_eq!(shown(MCP_PORT, 47821), "47821");
        assert_eq!(default_text(log_core::prefs::def_of(MCP_PORT).unwrap()), "Reset to 47821");
        assert_eq!(crate::kit::grouped(2_000_000), "2,000,000");
    }
}
