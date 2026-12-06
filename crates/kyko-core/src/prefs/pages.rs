//! The Preferences pages and their settings, in the order the window shows them.

use super::*;

pub const PAGES: &[Page] = &[
    Page {
        id: "window",
        title: "Window",
        items: &[
            Item {
                key: "window.shape",
                label: "Shape",
                help: "Island floats with a gap; sheet spans the screen's edge.",
                kind: Kind::Choice(&["island", "sheet"]),
            },
            Item {
                key: "window.position",
                label: "Position",
                help: "Where the drop-down comes from: an edge of the screen, below uQ's bar at the top, or the middle.",
                kind: Kind::Choice(&Position::NAMES),
            },
            Item {
                key: "window.tabs",
                label: "Tab bar",
                help: "Where the tabs sit.",
                kind: Kind::Choice(&["top", "bottom"]),
            },
            Item {
                key: "window.height_pct",
                label: "Height at the top or bottom (%)",
                help: "Of the screen. Drag the drop-down's edge to change it.",
                kind: Kind::Int(20, 100),
            },
            Item {
                key: "window.width_pct",
                label: "Width at the top or bottom (%)",
                help: "Of the screen; the island shape only.",
                kind: Kind::Int(20, 100),
            },
            Item {
                key: "window.side_width_pct",
                label: "Width at the left or right (%)",
                help: "Of the screen. Drag the drop-down's edge to change it.",
                kind: Kind::Int(20, 100),
            },
            Item {
                key: "window.side_height_pct",
                label: "Height at the left or right (%)",
                help: "Of the screen; the island shape only.",
                kind: Kind::Int(20, 100),
            },
            Item {
                key: "window.center_width_pct",
                label: "Width in the middle (%)",
                help: "Of the screen.",
                kind: Kind::Int(20, 100),
            },
            Item {
                key: "window.center_height_pct",
                label: "Height in the middle (%)",
                help: "Of the screen.",
                kind: Kind::Int(20, 100),
            },
            Item {
                key: "window.dim_pct",
                label: "Dim the screen behind (%)",
                help: "How much the rest of the screen darkens while the drop-down shows; 0 is off. A click on the dimmed part hides it.",
                kind: Kind::Int(0, 80),
            },
            Item {
                key: "window.opacity_pct",
                label: "Background opacity (%)",
                help: "Below 100 the desktop, and its blur, shows through the background.",
                kind: Kind::Int(30, 100),
            },
            Item {
                key: "window.background_image",
                label: "Background picture",
                help: "A picture file behind the text, such as ~/Pictures/sea.jpg; empty for none.",
                kind: Kind::Text,
            },
            Item {
                key: "window.background_image_pct",
                label: "Picture strength (%)",
                help: "How much of the picture shows through the background colour.",
                kind: Kind::Int(5, 100),
            },
            Item {
                key: "window.above_fullscreen",
                label: "Show over full-screen windows",
                help: "",
                kind: Kind::Bool,
            },
            Item {
                key: "window.hide_on_focus_loss",
                label: "Hide when it loses focus",
                help: "",
                kind: Kind::Bool,
            },
            Item {
                key: "window.animations",
                label: "Slide in and out",
                help: "",
                kind: Kind::Bool,
            },
        ],
    },
    Page {
        id: "terminal",
        title: "Terminal",
        items: &[
            Item {
                key: "terminal.font",
                label: "Font",
                help: "A font family; empty follows the theme.",
                kind: Kind::Text,
            },
            Item {
                key: "terminal.font_size",
                label: "Font size",
                help: "In points; 0 follows the theme.",
                kind: Kind::OptInt(6, 48),
            },
            Item {
                key: "terminal.scrollback",
                label: "Scrollback (lines)",
                help: "",
                kind: Kind::Int(0, 100_000),
            },
            Item {
                key: "terminal.new_tab_dir",
                label: "New tabs start in",
                help: "home: the home folder. current: the folder of the focused pane.",
                kind: Kind::Choice(&["home", "current"]),
            },
            Item {
                key: "terminal.bell",
                label: "Bell",
                help: "What a program's bell does: flash the pane, or play the desktop's bell sound.",
                kind: Kind::Choice(&["none", "visual", "sound"]),
            },
            Item {
                key: "terminal.notify_on_finish",
                label: "Notify when a command finishes",
                help: "A desktop notification when a long command ends; unfocused: only while you are looking elsewhere.",
                kind: Kind::Choice(&["never", "unfocused", "always"]),
            },
            Item {
                key: "terminal.notify_after",
                label: "Long command, in seconds",
                help: "How long a command must run before its end notifies.",
                kind: Kind::Int(0, 86_400),
            },
            Item {
                key: "terminal.copy_on_select",
                label: "Copy on select",
                help: "Selecting text also copies it to the clipboard.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.smart_copy_paste",
                label: "Ctrl+C copies, Ctrl+V pastes",
                help: "Ctrl+C copies while text is selected and stops a command when nothing is. Ctrl+V pastes, except in full-screen programs such as editors.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.edit_buttons",
                label: "Edit buttons",
                help: "Cut, Copy, Paste, Copy all and Export on the tab bar. Right-click shows them too.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.suggestions",
                label: "Suggest commands as you type",
                help: "The rest of a past command, file, program or option in grey; Right or End takes it. Off where the shell suggests already.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.highlight",
                label: "Colour the command line",
                help: "While you type: the command green if it can run, red if not, options and quotes coloured, files that exist underlined.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.failed_tint",
                label: "Shade failed commands",
                help: "A faint red background behind a command that failed and its output.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.cursor_trail",
                label: "Cursor trail",
                help: "A short fading streak where the cursor jumps from, so it is easy to follow.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.ligatures",
                label: "Ligatures",
                help: "Draw sequences such as => and != as one sign when the font has them. Never under the cursor.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.shell_integration",
                label: "Shell integration",
                help: "The same prompt marks, folder tracking and prompt in bash, zsh and fish. Your own prompt is kept. Applies to new tabs.",
                kind: Kind::Bool,
            },
            Item {
                key: "terminal.shell_extras",
                label: "Shell extras",
                help: "With shell integration: saved history, a completion menu, suggestions as you type, Up and Down searching history, and a hint naming the package of a missing command. Only where your own shell files set none. Applies to new tabs.",
                kind: Kind::Bool,
            },
        ],
    },
    Page {
        id: "appearance",
        title: "Appearance",
        items: &[Item {
            key: "theme.source",
            label: "Colours",
            help: "Auto follows uQ when it is running.",
            kind: Kind::Theme,
        }],
    },
    prompt::PROMPT,
    keys::KEYS,
    Page {
        id: "advanced",
        title: "Advanced",
        items: &[
            Item {
                key: "advanced.programs_write_clipboard",
                label: "Programs may set the clipboard",
                help: "A program in the terminal can copy to your clipboard.",
                kind: Kind::Bool,
            },
            Item {
                key: "advanced.allow_run",
                label: "Other apps may run commands in kyko",
                help: "Turning this off disables Run in kyko.",
                kind: Kind::Bool,
            },
        ],
    },
];
