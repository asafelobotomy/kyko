//! Terminal colour themes from other terminals, turned into kyko's `[theme.custom]`: kitty,
//! Ghostty, Alacritty, Windows Terminal, iTerm2, base16 and Xresources files. Only colours are
//! read; nothing in the file runs.

use super::{Rgb, parse_rgb};

/// The colours a theme file gave. What it left out keeps the base theme's colour.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// The format it was read as: `kitty`, `ghostty`…
    pub format: &'static str,
    pub foreground: Option<Rgb>,
    pub background: Option<Rgb>,
    pub cursor: Option<Rgb>,
    pub selection: Option<Rgb>,
    pub selection_text: Option<Rgb>,
    pub ansi: [Option<Rgb>; 16],
}

impl Imported {
    /// Enough to be a theme: a background, a foreground and at least the 8 normal colours.
    pub fn usable(&self) -> bool {
        self.foreground.is_some()
            && self.background.is_some()
            && self.ansi[..8].iter().all(Option::is_some)
    }
}

/// `text` (kyko's config) set to use `t`: `theme.source = "custom"` and `[theme.custom]` holding
/// its colours over `base`. Whatever `[theme.custom]` held before is replaced.
pub fn apply(text: &str, t: &Imported, base: &str) -> Result<String, String> {
    use crate::configedit::{Value, set};
    let hex = |c: Rgb| format!("#{c:06x}");
    let mut out = text.to_string();
    for key in [
        "foreground",
        "background",
        "cursor",
        "selection",
        "selection_text",
    ] {
        out = set(&out, &format!("theme.custom.{key}"), None)?;
    }
    out = set(&out, "theme.source", Some(Value::Str("custom".into())))?;
    out = set(&out, "theme.custom.base", Some(Value::Str(base.into())))?;
    for (key, c) in [
        ("foreground", t.foreground),
        ("background", t.background),
        ("cursor", t.cursor),
        ("selection", t.selection),
        ("selection_text", t.selection_text),
    ] {
        if let Some(c) = c {
            out = set(
                &out,
                &format!("theme.custom.{key}"),
                Some(Value::Str(hex(c))),
            )?;
        }
    }
    // The ansi list is all or nothing: a missing bright colour takes its normal one.
    let ansi: Vec<String> = (0..16)
        .map(|i| {
            t.ansi[i]
                .or(t.ansi[i % 8])
                .map(hex)
                .unwrap_or_else(|| "#000000".into())
        })
        .collect();
    out = set(&out, "theme.custom.ansi", Some(Value::StrList(ansi)))?;
    crate::config::Config::parse(&out).map_err(|e| e.message)?;
    Ok(out)
}

/// The built-in a theme with `background` should sit on: dark or light by its brightness.
pub fn base_for(background: Rgb) -> &'static str {
    let (r, g, b) = (
        background >> 16 & 0xff,
        background >> 8 & 0xff,
        background & 0xff,
    );
    if r * 299 + g * 587 + b * 114 > 128_000 {
        "gruvbox-light"
    } else {
        "gruvbox-dark"
    }
}

/// `#rrggbb`, `rrggbb`, `0xrrggbb` or `#rgb`, quotes and spaces around them ignored.
pub fn colour(text: &str) -> Option<Rgb> {
    let t = text.trim().trim_matches(['"', '\'']).trim();
    let hex = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix('#'))
        .unwrap_or(t);
    match hex.len() {
        6 if hex.chars().all(|c| c.is_ascii_hexdigit()) => u32::from_str_radix(hex, 16).ok(),
        3 if hex.chars().all(|c| c.is_ascii_hexdigit()) => {
            let d: Vec<u32> = hex.chars().filter_map(|c| c.to_digit(16)).collect();
            Some(((d[0] * 17) << 16) | ((d[1] * 17) << 8) | (d[2] * 17))
        }
        _ => parse_rgb(t),
    }
}

const NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

/// Reads `text` (the file named `name`) in whichever format it is in. `None` when it is none
/// of them, or gives too few colours to be a theme.
pub fn import(name: &str, text: &str) -> Option<Imported> {
    let lower = name.to_ascii_lowercase();
    let t = text.trim_start();
    let got = if lower.ends_with(".itermcolors") || t.starts_with("<?xml") {
        iterm(text)
    } else if lower.ends_with(".json") || t.starts_with('{') {
        windows_terminal(text)
    } else if lower.ends_with(".toml") || text.contains("[colors.") {
        alacritty(text)
    } else if text.contains("base00") {
        base16(text)
    } else if text.contains("*.color") || text.contains("*color0") {
        xresources(text)
    } else if text.contains("palette") && text.contains('=') {
        ghostty(text)
    } else {
        kitty(text)
    };
    got.filter(Imported::usable)
}

/// kitty: `foreground #c0c0c0`, `color0 #000000`, `selection_background …`.
pub fn kitty(text: &str) -> Option<Imported> {
    let mut t = Imported {
        format: "kitty",
        ..Imported::default()
    };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(key), Some(v)) = (parts.next(), parts.next()) else {
            continue;
        };
        let c = colour(v);
        match key {
            "foreground" => t.foreground = c,
            "background" => t.background = c,
            "cursor" => t.cursor = c,
            "selection_background" => t.selection = c,
            "selection_foreground" => t.selection_text = c,
            k => {
                if let Some(n) = k
                    .strip_prefix("color")
                    .and_then(|n| n.parse::<usize>().ok())
                    && n < 16
                {
                    t.ansi[n] = c;
                }
            }
        }
    }
    Some(t)
}

/// Ghostty: `palette = 0=#1d1f21`, `background = 1d1f21`, `cursor-color = …`.
pub fn ghostty(text: &str) -> Option<Imported> {
    let mut t = Imported {
        format: "ghostty",
        ..Imported::default()
    };
    for line in text.lines() {
        let Some((key, v)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "foreground" => t.foreground = colour(v),
            "background" => t.background = colour(v),
            "cursor-color" => t.cursor = colour(v),
            "selection-background" => t.selection = colour(v),
            "selection-foreground" => t.selection_text = colour(v),
            "palette" => {
                if let Some((n, c)) = v.split_once('=')
                    && let Ok(n) = n.trim().parse::<usize>()
                    && n < 16
                {
                    t.ansi[n] = colour(c);
                }
            }
            _ => {}
        }
    }
    Some(t)
}

/// Alacritty's TOML: `[colors.primary]`, `[colors.normal]`, `[colors.bright]`, `[colors.cursor]`,
/// `[colors.selection]`.
pub fn alacritty(text: &str) -> Option<Imported> {
    let doc: toml::Table = text.parse().ok()?;
    let colors = doc.get("colors")?.as_table()?;
    let get = |table: &str, key: &str| {
        colors
            .get(table)?
            .as_table()?
            .get(key)?
            .as_str()
            .and_then(colour)
    };
    let mut t = Imported {
        format: "alacritty",
        ..Imported::default()
    };
    t.foreground = get("primary", "foreground");
    t.background = get("primary", "background");
    t.cursor = get("cursor", "cursor");
    t.selection = get("selection", "background");
    t.selection_text = get("selection", "text");
    for (i, n) in NAMES.iter().enumerate() {
        t.ansi[i] = get("normal", n);
        t.ansi[i + 8] = get("bright", n);
    }
    Some(t)
}

/// A Windows Terminal colour scheme: `{"background": "#…", "black": "#…", "brightBlack": …}`.
pub fn windows_terminal(text: &str) -> Option<Imported> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    // A whole settings file: its first scheme.
    let v = v.get("schemes").and_then(|s| s.get(0)).unwrap_or(&v);
    let get = |k: &str| v.get(k)?.as_str().and_then(colour);
    let mut t = Imported {
        format: "windows-terminal",
        ..Imported::default()
    };
    t.foreground = get("foreground");
    t.background = get("background");
    t.cursor = get("cursorColor");
    t.selection = get("selectionBackground");
    let names = [
        "black", "red", "green", "yellow", "blue", "purple", "cyan", "white",
    ];
    for (i, n) in names.iter().enumerate() {
        t.ansi[i] = get(n);
        let mut bright = String::from("bright");
        bright.push_str(&n[..1].to_ascii_uppercase());
        bright.push_str(&n[1..]);
        t.ansi[i + 8] = get(&bright);
    }
    Some(t)
}

/// iTerm2's `.itermcolors`: a plist of `<key>Ansi 0 Color</key><dict>` with red, green and blue
/// components from 0 to 1.
pub fn iterm(text: &str) -> Option<Imported> {
    let mut t = Imported {
        format: "iterm2",
        ..Imported::default()
    };
    let mut rest = text;
    while let Some(k) = rest.find("<key>") {
        rest = &rest[k + 5..];
        let end = rest.find("</key>")?;
        let name = rest[..end].trim().to_string();
        rest = &rest[end..];
        if !name.ends_with("Color") {
            continue;
        }
        let Some(dict_end) = rest.find("</dict>") else {
            break;
        };
        let dict = &rest[..dict_end];
        let part = |which: &str| -> Option<u32> {
            let at = dict.find(&format!("{which} Component</key>"))?;
            let after = &dict[at..];
            let s = after.find("<real>")? + 6;
            let e = after.find("</real>")?;
            let f: f64 = after[s..e].trim().parse().ok()?;
            Some((f.clamp(0.0, 1.0) * 255.0).round() as u32)
        };
        let rgb = match (part("Red"), part("Green"), part("Blue")) {
            (Some(r), Some(g), Some(b)) => Some(r << 16 | g << 8 | b),
            _ => None,
        };
        match name.as_str() {
            "Foreground Color" => t.foreground = rgb,
            "Background Color" => t.background = rgb,
            "Cursor Color" => t.cursor = rgb,
            "Selection Color" => t.selection = rgb,
            "Selected Text Color" => t.selection_text = rgb,
            n => {
                if let Some(i) = n
                    .strip_prefix("Ansi ")
                    .and_then(|x| x.strip_suffix(" Color"))
                    .and_then(|x| x.parse::<usize>().ok())
                    && i < 16
                {
                    t.ansi[i] = rgb;
                }
            }
        }
        rest = &rest[dict_end..];
    }
    Some(t)
}

/// A base16 scheme (`base00: "282828"`), mapped the way base16-shell does.
pub fn base16(text: &str) -> Option<Imported> {
    let mut b = [None; 16];
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        if let Some(n) = k.trim().strip_prefix("base0")
            && let Ok(i) = usize::from_str_radix(n, 16)
            && i < 16
        {
            // A comment may follow: `base00: "282828" # Black`.
            let v = v.trim();
            let v = match v.find(" #") {
                Some(at) => &v[..at],
                None => v,
            };
            b[i] = colour(v);
        }
    }
    let order = [
        0x0, 0x8, 0xB, 0xA, 0xD, 0xE, 0xC, 0x5, 0x3, 0x8, 0xB, 0xA, 0xD, 0xE, 0xC, 0x7,
    ];
    let mut t = Imported {
        format: "base16",
        ..Imported::default()
    };
    for (i, &k) in order.iter().enumerate() {
        t.ansi[i] = b[k];
    }
    t.background = b[0x0];
    t.foreground = b[0x5];
    t.cursor = b[0x5];
    t.selection = b[0x2];
    Some(t)
}

/// Xresources: `*.foreground: #…`, `*.color0: #…`, `URxvt*cursorColor: …`.
pub fn xresources(text: &str) -> Option<Imported> {
    let mut t = Imported {
        format: "xresources",
        ..Imported::default()
    };
    for line in text.lines() {
        if line.trim_start().starts_with('!') {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.rsplit(['*', '.']).next().unwrap_or(k).trim();
        let c = colour(v);
        match key {
            "foreground" => t.foreground = c,
            "background" => t.background = c,
            "cursorColor" => t.cursor = c,
            k => {
                if let Some(n) = k
                    .strip_prefix("color")
                    .and_then(|n| n.parse::<usize>().ok())
                    && n < 16
                {
                    t.ansi[n] = c;
                }
            }
        }
    }
    Some(t)
}

#[cfg(test)]
mod tests;
