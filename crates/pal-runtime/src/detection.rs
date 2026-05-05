use std::collections::BTreeMap;
use std::env;

use pal_core::{CapabilityTierName, Settings};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub type CapabilityTier = CapabilityTierName;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TerminalKind {
    Kitty,
    Konsole,
    WezTerm,
    Alacritty,
    Foot,
    Vte,
    Tmux,
    LinuxConsole,
    UnknownAnsi,
    Plain,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TerminalProfile {
    pub kind: TerminalKind,
    pub supports_color: bool,
    pub truecolor: bool,
    pub cursor_control: bool,
    pub tmux_layer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SessionIdentity {
    pub terminal_kind: TerminalKind,
    pub term: Option<String>,
    pub tmux_layer: bool,
    pub tty: Option<String>,
    pub shell_pid: u32,
}

impl SessionIdentity {
    pub fn from_current_env() -> Self {
        let env_map = collect_env_map();
        Self::from_env_map(&env_map)
    }

    pub fn from_env_map(env_map: &BTreeMap<String, String>) -> Self {
        Self {
            terminal_kind: detect_terminal_kind(env_map),
            term: env_map.get("TERM").cloned(),
            tmux_layer: env_map.contains_key("TMUX"),
            tty: env_map.get("TTY").cloned(),
            shell_pid: std::process::id(),
        }
    }
}

pub fn collect_env_map() -> BTreeMap<String, String> {
    env::vars().collect()
}

pub fn detect_terminal_profile(
    env_map: &BTreeMap<String, String>,
    probe_cursor_control: bool,
) -> TerminalProfile {
    let kind = detect_terminal_kind(env_map);
    let term = env_map.get("TERM").map(String::as_str).unwrap_or_default();
    let colorterm = env_map
        .get("COLORTERM")
        .map(String::as_str)
        .unwrap_or_default();
    let supports_color = !matches!(kind, TerminalKind::Plain) && term != "dumb";
    let truecolor = colorterm.eq_ignore_ascii_case("truecolor")
        || matches!(
            kind,
            TerminalKind::Kitty | TerminalKind::WezTerm | TerminalKind::Alacritty
        );

    TerminalProfile {
        kind,
        supports_color,
        truecolor,
        cursor_control: probe_cursor_control && !matches!(kind, TerminalKind::Plain),
        tmux_layer: env_map.contains_key("TMUX"),
    }
}

pub fn select_capability_tier(settings: &Settings, profile: &TerminalProfile) -> CapabilityTier {
    if let Some(force_tier) = settings.force_tier {
        return force_tier;
    }

    if !profile.supports_color {
        return CapabilityTier::Plain;
    }

    if !settings.animation_enabled {
        return CapabilityTier::Static;
    }

    if profile.truecolor && profile.cursor_control {
        CapabilityTier::Full
    } else {
        CapabilityTier::Safe
    }
}

pub fn detect_terminal_kind(env_map: &BTreeMap<String, String>) -> TerminalKind {
    if env_map
        .get("TERM")
        .is_some_and(|value| value.eq_ignore_ascii_case("dumb"))
    {
        return TerminalKind::Plain;
    }
    if env_map.contains_key("TMUX") {
        return TerminalKind::Tmux;
    }
    if env_map.contains_key("KITTY_WINDOW_ID") {
        return TerminalKind::Kitty;
    }
    if env_map.contains_key("KONSOLE_VERSION") {
        return TerminalKind::Konsole;
    }
    if env_map.contains_key("WEZTERM_EXECUTABLE") {
        return TerminalKind::WezTerm;
    }
    if env_map.contains_key("ALACRITTY_WINDOW_ID") {
        return TerminalKind::Alacritty;
    }
    if env_map.contains_key("FOOT_VERSION") {
        return TerminalKind::Foot;
    }
    if env_map.contains_key("VTE_VERSION") {
        return TerminalKind::Vte;
    }
    if env_map
        .get("TERM")
        .is_some_and(|value| value.eq_ignore_ascii_case("linux"))
    {
        return TerminalKind::LinuxConsole;
    }
    if env_map.contains_key("TERM") {
        return TerminalKind::UnknownAnsi;
    }
    TerminalKind::Plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn detects_terminal_kind_from_env_hints() {
        let env_map = env_map(&[("KITTY_WINDOW_ID", "12"), ("COLORTERM", "truecolor")]);

        assert_eq!(detect_terminal_kind(&env_map), TerminalKind::Kitty);
    }

    #[test]
    fn tmux_is_treated_as_own_layer() {
        let env_map = env_map(&[("TMUX", "/tmp/socket"), ("TERM", "xterm-256color")]);

        assert_eq!(detect_terminal_kind(&env_map), TerminalKind::Tmux);
    }

    #[test]
    fn forced_tier_wins_over_detected_profile() {
        let settings = Settings {
            force_tier: Some(CapabilityTier::Plain),
            ..Settings::default()
        };
        let profile = TerminalProfile {
            kind: TerminalKind::Kitty,
            supports_color: true,
            truecolor: true,
            cursor_control: true,
            tmux_layer: false,
        };

        assert_eq!(
            select_capability_tier(&settings, &profile),
            CapabilityTier::Plain
        );
    }

    #[test]
    fn session_identity_uses_env_map() {
        let identity = SessionIdentity::from_env_map(&env_map(&[("TERM", "linux")]));

        assert_eq!(identity.terminal_kind, TerminalKind::LinuxConsole);
        assert_eq!(identity.term.as_deref(), Some("linux"));
    }
}
