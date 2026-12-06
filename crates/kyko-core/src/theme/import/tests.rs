use super::*;

const ANSI16: [u32; 16] = [
    0x000000, 0x110000, 0x001100, 0x111100, 0x000011, 0x110011, 0x001111, 0xcccccc, 0x555555,
    0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff, 0xffffff,
];

fn check(t: &Imported, format: &str) {
    assert_eq!(t.format, format);
    assert_eq!(t.background, Some(0x1d1f21), "{t:?}");
    assert_eq!(t.foreground, Some(0xc5c8c6), "{t:?}");
    for (i, c) in ANSI16.iter().enumerate() {
        assert_eq!(t.ansi[i], Some(*c), "{format} colour {i}");
    }
}

#[test]
fn colours_in_every_spelling() {
    assert_eq!(colour("#1d1f21"), Some(0x1d1f21));
    assert_eq!(colour("1d1f21"), Some(0x1d1f21));
    assert_eq!(colour(" '0x1D1F21' "), Some(0x1d1f21));
    assert_eq!(colour("#fff"), Some(0xffffff));
    assert_eq!(colour("blue"), None);
}

#[test]
fn kitty_files() {
    let mut s =
        String::from("# a comment\nforeground #c5c8c6\nbackground #1d1f21\ncursor #aaaaaa\n");
    for (i, c) in ANSI16.iter().enumerate() {
        s.push_str(&format!("color{i} #{c:06x}\n"));
    }
    let t = import("Tomorrow.conf", &s).unwrap();
    check(&t, "kitty");
    assert_eq!(t.cursor, Some(0xaaaaaa));
}

#[test]
fn ghostty_files() {
    let mut s =
        String::from("background = 1d1f21\nforeground = c5c8c6\nselection-background = 373b41\n");
    for (i, c) in ANSI16.iter().enumerate() {
        s.push_str(&format!("palette = {i}=#{c:06x}\n"));
    }
    let t = import("tomorrow", &s).unwrap();
    check(&t, "ghostty");
    assert_eq!(t.selection, Some(0x373b41));
}

#[test]
fn alacritty_files() {
    let names = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    let mut s = String::from(
        "[colors.primary]\nbackground = '#1d1f21'\nforeground = '0xc5c8c6'\n[colors.normal]\n",
    );
    for (i, n) in names.iter().enumerate() {
        s.push_str(&format!("{n} = '#{:06x}'\n", ANSI16[i]));
    }
    s.push_str("[colors.bright]\n");
    for (i, n) in names.iter().enumerate() {
        s.push_str(&format!("{n} = '#{:06x}'\n", ANSI16[i + 8]));
    }
    check(&import("t.toml", &s).unwrap(), "alacritty");
}

#[test]
fn windows_terminal_schemes() {
    let names = [
        "black", "red", "green", "yellow", "blue", "purple", "cyan", "white",
    ];
    let mut m = serde_json::Map::new();
    m.insert("background".into(), "#1D1F21".into());
    m.insert("foreground".into(), "#C5C8C6".into());
    for (i, n) in names.iter().enumerate() {
        m.insert((*n).into(), format!("#{:06x}", ANSI16[i]).into());
        let b = format!("bright{}{}", n[..1].to_uppercase(), &n[1..]);
        m.insert(b, format!("#{:06x}", ANSI16[i + 8]).into());
    }
    let s = serde_json::Value::Object(m).to_string();
    check(&import("t.json", &s).unwrap(), "windows-terminal");
}

#[test]
fn iterm_plists() {
    let entry = |name: &str, c: u32| {
        let f = |v: u32| v as f64 / 255.0;
        format!(
            "<key>{name}</key>\n<dict>\n<key>Blue Component</key>\n<real>{}</real>\n\
             <key>Green Component</key>\n<real>{}</real>\n<key>Red Component</key>\n<real>{}</real>\n</dict>\n",
            f(c & 0xff),
            f(c >> 8 & 0xff),
            f(c >> 16)
        )
    };
    let mut s = String::from("<?xml version=\"1.0\"?>\n<plist><dict>\n");
    s.push_str(&entry("Background Color", 0x1d1f21));
    s.push_str(&entry("Foreground Color", 0xc5c8c6));
    for (i, c) in ANSI16.iter().enumerate() {
        s.push_str(&entry(&format!("Ansi {i} Color"), *c));
    }
    s.push_str("</dict></plist>\n");
    check(&import("t.itermcolors", &s).unwrap(), "iterm2");
}

#[test]
fn base16_schemes_map_like_base16_shell() {
    let s = "scheme: \"x\"\nbase00: \"1d1f21\" # bg\nbase01: \"282a2e\"\nbase02: \"373b41\"\n\
             base03: \"969896\"\nbase04: \"b4b7b4\"\nbase05: \"c5c8c6\"\nbase06: \"e0e0e0\"\n\
             base07: \"ffffff\"\nbase08: \"cc6666\"\nbase09: \"de935f\"\nbase0A: \"f0c674\"\n\
             base0B: \"b5bd68\"\nbase0C: \"8abeb7\"\nbase0D: \"81a2be\"\nbase0E: \"b294bb\"\nbase0F: \"a3685a\"\n";
    let t = import("tomorrow.yaml", s).unwrap();
    assert_eq!(t.format, "base16");
    assert_eq!(
        (t.background, t.foreground),
        (Some(0x1d1f21), Some(0xc5c8c6))
    );
    assert_eq!(t.ansi[1], Some(0xcc6666));
    assert_eq!(t.ansi[4], Some(0x81a2be));
    assert_eq!(t.ansi[8], Some(0x969896));
    assert_eq!(t.ansi[15], Some(0xffffff));
}

#[test]
fn xresources_files() {
    let mut s = String::from("! comment\n*.foreground: #c5c8c6\n*.background: #1d1f21\n");
    for (i, c) in ANSI16.iter().enumerate() {
        s.push_str(&format!("*.color{i}: #{c:06x}\n"));
    }
    check(&import(".Xresources", &s).unwrap(), "xresources");
}

#[test]
fn files_with_too_few_colours_are_refused() {
    assert_eq!(import("x.conf", "foreground #ffffff\n"), None);
    assert_eq!(import("x.json", "not json"), None);
    assert_eq!(import("x", ""), None);
}

#[test]
fn an_import_becomes_the_custom_theme() {
    let mut s = String::from("foreground #c5c8c6\nbackground #1d1f21\n");
    for (i, c) in ANSI16.iter().enumerate().take(8) {
        s.push_str(&format!("color{i} #{c:06x}\n"));
    }
    let t = import("x.conf", &s).unwrap();
    let before = "# mine\n[window]\nheight_pct = 50\n[theme.custom]\ncursor = \"#123456\"\n";
    let out = apply(before, &t, base_for(0x1d1f21)).unwrap();
    assert!(
        out.contains("# mine") && out.contains("height_pct = 50"),
        "{out}"
    );
    let c = crate::config::Config::parse(&out).unwrap().config;
    assert_eq!(c.theme, crate::theme::ThemeSource::Custom);
    assert_eq!(c.custom.base, "gruvbox-dark");
    assert_eq!(c.custom.background, Some(0x1d1f21));
    assert_eq!(c.custom.cursor, None, "the old cursor colour went");
    // Bright colours the file left out take their normal ones.
    assert_eq!(c.custom.ansi[9], Some(0x110000));
    assert_eq!(base_for(0xfafafa), "gruvbox-light");
}
