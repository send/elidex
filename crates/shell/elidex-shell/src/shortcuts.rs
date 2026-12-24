//! The keyboard shortcuts that the browser reserves.

use crate::ipc::ModifierState;

/// What a reserved shortcut asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrowserShortcut {
    NewTab,
    CloseTab,
    /// The tab at this index, counted from 0.
    NthTab(usize),
    LastTab,
    NextTab,
    PreviousTab,
    Back,
    Forward,
}

impl BrowserShortcut {
    /// Whether app inline mode reserves this shortcut too: it has a session history, but
    /// no tabs.
    pub(crate) fn is_history(self) -> bool {
        matches!(self, Self::Back | Self::Forward)
    }
}

/// The shortcut that a press of `key` (a DOM `key` value) with `mods` stands for, whether
/// or not it has an effect now.
pub(crate) fn browser_shortcut(key: &str, mods: ModifierState) -> Option<BrowserShortcut> {
    // Cmd (macOS) or Ctrl (other) as the primary modifier.
    let cmd_or_ctrl = if cfg!(target_os = "macos") {
        mods.meta
    } else {
        mods.ctrl
    };

    if cmd_or_ctrl {
        match key.as_bytes() {
            b"t" => return Some(BrowserShortcut::NewTab),
            b"w" => return Some(BrowserShortcut::CloseTab),
            // Ctrl/Cmd+1-8: switch to nth tab. Ctrl/Cmd+9: last tab
            // (Chrome/Firefox convention). [evidence]
            [digit @ b'1'..=b'8'] => {
                return Some(BrowserShortcut::NthTab(usize::from(digit - b'1')));
            }
            b"9" => return Some(BrowserShortcut::LastTab),
            _ => {}
        }
    }

    // Ctrl+Tab / Ctrl+Shift+Tab: cycle tabs.
    // NOTE: macOS HIG uses Cmd+Shift+]/[ for tab cycling, but Chrome/Firefox [evidence]
    // use Ctrl+Tab on all platforms. We follow the Chrome/Firefox convention. [evidence]
    if mods.ctrl && key == "Tab" {
        return Some(if mods.shift {
            BrowserShortcut::PreviousTab
        } else {
            BrowserShortcut::NextTab
        });
    }

    // Alt+Left/Right: back/forward navigation.
    match key {
        "ArrowLeft" if mods.alt => Some(BrowserShortcut::Back),
        "ArrowRight" if mods.alt => Some(BrowserShortcut::Forward),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::BrowserShortcut as S;
    use super::*;

    const NONE: ModifierState = ModifierState {
        alt: false,
        ctrl: false,
        meta: false,
        shift: false,
    };
    const ALT: ModifierState = ModifierState { alt: true, ..NONE };
    const CTRL: ModifierState = ModifierState { ctrl: true, ..NONE };
    const META: ModifierState = ModifierState { meta: true, ..NONE };
    const CTRL_SHIFT: ModifierState = ModifierState {
        shift: true,
        ..CTRL
    };

    /// The primary modifier of this platform, then the other one.
    const fn primary() -> (ModifierState, ModifierState) {
        if cfg!(target_os = "macos") {
            (META, CTRL)
        } else {
            (CTRL, META)
        }
    }

    #[test]
    fn the_reserved_shortcuts() {
        let (cmd, other) = primary();
        for (key, mods, expected) in [
            ("t", cmd, Some(S::NewTab)),
            ("w", cmd, Some(S::CloseTab)),
            ("1", cmd, Some(S::NthTab(0))),
            ("5", cmd, Some(S::NthTab(4))),
            ("8", cmd, Some(S::NthTab(7))),
            ("9", cmd, Some(S::LastTab)),
            ("0", cmd, None),
            ("T", cmd, None),
            ("a", cmd, None),
            ("t", other, None),
            ("5", other, None),
            ("t", NONE, None),
            ("5", NONE, None),
            ("Tab", CTRL, Some(S::NextTab)),
            ("Tab", CTRL_SHIFT, Some(S::PreviousTab)),
            ("Tab", META, None),
            ("Tab", NONE, None),
            ("ArrowLeft", ALT, Some(S::Back)),
            ("ArrowRight", ALT, Some(S::Forward)),
            ("ArrowUp", ALT, None),
            ("ArrowLeft", NONE, None),
            ("ArrowLeft", CTRL, None),
            ("Escape", NONE, None),
        ] {
            assert_eq!(browser_shortcut(key, mods), expected, "{key} {mods:?}");
        }
    }

    #[test]
    fn inline_mode_reserves_the_history_shortcuts_only() {
        for (shortcut, expected) in [
            (S::Back, true),
            (S::Forward, true),
            (S::NewTab, false),
            (S::CloseTab, false),
            (S::NthTab(0), false),
            (S::LastTab, false),
            (S::NextTab, false),
            (S::PreviousTab, false),
        ] {
            assert_eq!(shortcut.is_history(), expected, "{shortcut:?}");
        }
    }
}
