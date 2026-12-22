//! What the window asks about its look and behaviour, one value at a time.

use super::*;

/// A setting as a number (a switch as 0 or 1), by name.
pub(crate) fn kyko_setting(name: &str) -> i32 {
    let l = look();
    let b = |v: bool| i32::from(v);
    let n = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    match name {
        "accent" => n(l.accent),
        "background" => n(l.colors.bg),
        "foreground" => n(l.colors.fg),
        "radius" => n(l.radius),
        "gap_out" => n(l.gap_out),
        "border_width" => n(l.border_width),
        "sheet" => b(l.sheet),
        "height_pct" => n(l.height_pct),
        "opacity_pct" => n(l.opacity_pct),
        "width_pct" => n(l.width_pct),
        "position" => i32::from(l.position),
        "dim_pct" => n(l.dim_pct),
        "highlight_changed" => b(l.highlight_changed),
        "scroll_size" => n(l.scroll_bar.0),
        "scroll_hide" => b(l.scroll_bar.1),
        "motion_fast" => n(l.motion.0),
        "motion_base" => n(l.motion.1),
        "motion_slow" => n(l.motion.2),
        "above_fullscreen" => b(l.above_fullscreen),
        "hide_on_focus_loss" => b(l.hide_on_focus_loss),
        // Focus changes to stderr, for scripts/prompt-live.sh.
        "debug_focus" => b(std::env::var_os("KYKO_DEBUG_FOCUS").is_some()),
        "animations" => b(l.animations),
        "tabs_bottom" => b(l.tabs_bottom),
        "ligatures" => b(l.ligatures),
        "line_height_pct" => n(l.line_height_pct),
        "padding" => n(l.padding),
        "cursor" => i32::from(l.cursor),
        "cursor_blink" => b(l.cursor_blink),
        "edit_buttons" => b(l.edit_buttons),
        "failed_tint" => b(l.failed_tint),
        "cursor_trail" => b(l.cursor_trail),
        "background_image" => b(!l.background_image.is_empty()),
        "background_image_pct" => n(l.background_image_pct),
        _ => 0,
    }
}
