use gpui_kit::{
    App, Hsla,
    component::{ActiveTheme, Theme, ThemeMode},
    rgb,
};
use serde_json::{Value, json};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy)]
struct Colors {
    bg: u32,
    panel: u32,
    text: u32,
    muted: u32,
    line: u32,
    hover: u32,
    selected: u32,
    focus: u32,
}

const DARK: Colors = Colors {
    bg: 0x191a1d,
    panel: 0x151619,
    text: 0xf2f2f3,
    muted: 0xb1b3bb,
    line: 0x383a40,
    hover: 0x24262b,
    selected: 0x303238,
    focus: 0xc3ceeb,
};
const LIGHT: Colors = Colors {
    bg: 0xffffff,
    panel: 0xf7f8fa,
    text: 0x191b21,
    muted: 0x555c69,
    line: 0xdcdfe5,
    hover: 0xf1f3f6,
    selected: 0xe6e9ef,
    focus: 0x33476f,
};

pub(super) fn color(value: u32) -> Hsla {
    rgb(value).into()
}

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) bg: Hsla,
    pub(super) panel: Hsla,
    pub(super) text: Hsla,
    pub(super) tab_text: Hsla,
    pub(super) muted: Hsla,
    pub(super) line: Hsla,
    pub(super) hover: Hsla,
    pub(super) selected: Hsla,
    pub(super) focus: Hsla,
    pub(super) blue: Hsla,
    pub(super) purple: Hsla,
    pub(super) green: Hsla,
    pub(super) orange: Hsla,
    pub(super) red: Hsla,
}

impl Palette {
    pub(super) fn current(cx: &App) -> Self {
        let theme = cx.theme();
        let appearance = Appearance {
            interface: usize::from(theme.mode == ThemeMode::Light),
            ..Default::default()
        };
        Self {
            blue: Tint::Blue.color(appearance),
            purple: Tint::Purple.color(appearance),
            green: Tint::Green.color(appearance),
            orange: Tint::Orange.color(appearance),
            red: color(CODE[appearance.interface].del),
            bg: theme.background,
            panel: theme.sidebar,
            text: theme.foreground,
            tab_text: theme.tab_foreground,
            muted: theme.muted_foreground,
            line: theme.border,
            hover: theme.accent,
            selected: theme.list_active,
            focus: theme.ring,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Code {
    pub(super) bg: u32,
    pub(super) text: u32,
    pub(super) muted: u32,
    pub(super) header: u32,
    pub(super) add: u32,
    pub(super) add_bg: u32,
    pub(super) del: u32,
    pub(super) del_bg: u32,
}

pub(super) const CODE: [Code; 3] = [
    Code {
        bg: 0x16171a,
        text: 0xe2e4e9,
        muted: 0xa2a6b0,
        header: 0x222429,
        add: 0xb5e8c5,
        add_bg: 0x183428,
        del: 0xffc4c6,
        del_bg: 0x402428,
    },
    Code {
        bg: 0xffffff,
        text: 0x20232b,
        muted: 0x586170,
        header: 0xf0f2f5,
        add: 0x14552f,
        add_bg: 0xe1f6e8,
        del: 0x87232e,
        del_bg: 0xffe6e8,
    },
    Code {
        bg: 0x0d1527,
        text: 0xe1eaff,
        muted: 0xa2b4d1,
        header: 0x18263f,
        add: 0x8ff1d7,
        add_bg: 0x10363d,
        del: 0xffbecd,
        del_bg: 0x432337,
    },
];

pub(super) const MODES: [&str; 2] = ["Sombre", "Clair"];
pub(super) const SCHEMES: [&str; 3] = ["Sombre", "Clair", "Minuit"];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Appearance {
    pub(super) interface: usize,
    pub(super) code: usize,
}

pub(super) fn path() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .map(|dir| dir.join("agent-replay/appearance.json"))
}

impl Appearance {
    pub(super) fn apply(&self, cx: &mut App) {
        let (mode, palette) = if self.interface == 0 {
            (ThemeMode::Dark, DARK)
        } else {
            (ThemeMode::Light, LIGHT)
        };
        Theme::change(mode, None, cx);
        Theme::update(cx, |theme| {
            theme.font_family = "Inter".into();
            theme.mono_font_family = "JetBrains Mono".into();
            // Les listes défilantes doivent conserver le contour du focus à l’intérieur.
            theme.focus_ring = false;
            let colors = &mut theme.colors;
            colors.background = color(palette.bg);
            colors.foreground = color(palette.text);
            colors.sidebar = color(palette.panel);
            colors.border = color(palette.line);
            colors.muted_foreground = color(palette.muted);
            colors.accent = color(palette.hover);
            colors.accent_foreground = colors.foreground;
            colors.list_active = color(palette.selected);
            colors.ring = color(palette.focus);
            colors.tab_active = colors.list_active;
            colors.tab_active_foreground = colors.foreground;
            colors.tab_foreground = colors.muted_foreground;
            if mode == ThemeMode::Dark {
                // GPUI peint le segment actif avec background, quel que soit tab_active.
                colors.tab_bar_segmented = colors.list_active;
                colors.tab_foreground = colors
                    .muted_foreground
                    .blend(colors.foreground.opacity(0.65));
            }
        });
    }

    pub(super) fn load(path: Option<&std::path::Path>) -> (Self, Indicators) {
        let raw = path
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();
        let v = serde_json::from_str::<Value>(&raw).unwrap_or_default();
        (
            Self::parse(&raw),
            serde_json::from_value(v["indicators"].clone()).unwrap_or_default(),
        )
    }

    fn parse(raw: &str) -> Self {
        let v = serde_json::from_str::<Value>(raw).unwrap_or_default();
        Self {
            interface: MODES
                .iter()
                .position(|name| v["interface"] == *name)
                .unwrap_or(0),
            code: SCHEMES
                .iter()
                .position(|name| v["code"] == *name)
                .unwrap_or(0),
        }
    }

    pub(super) fn save(&self, path: &std::path::Path, indicators: &Indicators) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        let data = json!({"interface": MODES[self.interface], "code": SCHEMES[self.code], "indicators": indicators});
        fs::write(path, data.to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Indicators {
    pub(super) detailed: bool,
    pub(super) colors: std::collections::BTreeMap<String, Tint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Tint {
    Blue,
    Purple,
    Green,
    Orange,
}

impl Tint {
    pub(super) fn color(self, appearance: Appearance) -> Hsla {
        let [dark, light] = match self {
            Self::Blue => [0x93c5fd, 0x184f9d],
            Self::Purple => [0xd8b4fe, 0x6b21a8],
            Self::Green => [0x86efac, 0x16603b],
            Self::Orange => [0xfdba74, 0x94380e],
        };
        color(if appearance.interface == 0 {
            dark
        } else {
            light
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(color: u32) -> f64 {
        let channel = |shift: u32| {
            let c = ((color >> shift) & 255) as f64 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    fn check(a: u32, b: u32) {
        assert!(contrast(a, b) >= 4.5);
    }

    #[gpui_kit::test]
    fn menu_contrast_in_both_themes(cx: &mut gpui_kit::TestAppContext) {
        let rgb = |c: Hsla| u32::from(c.to_rgb()) >> 8;
        cx.update(gpui_kit::init);
        for interface in 0..MODES.len() {
            cx.update(|cx| {
                Appearance { interface, code: 0 }.apply(cx);
                let t = cx.theme();
                // GPUI dessine le segment actif avec le fond de la fenêtre.
                let bar = rgb(t.tab_bar_segmented);
                let active = rgb(t.background);
                for bg in [
                    bar,
                    active,
                    rgb(t.sidebar),
                    rgb(t.accent),
                    rgb(t.list_active),
                ] {
                    check(rgb(t.tab_foreground), bg);
                    check(rgb(t.tab_active_foreground), bg);
                    check(rgb(t.ring), bg);
                    let p = Palette::current(cx);
                    for signal in [p.blue, p.purple, p.green, p.orange, p.red] {
                        check(rgb(signal), bg);
                    }
                    for tint in [Tint::Blue, Tint::Purple, Tint::Green, Tint::Orange] {
                        check(rgb(tint.color(Appearance { interface, code: 0 })), bg);
                    }
                }
                check(
                    rgb(t.button_foreground),
                    rgb(t.sidebar.blend(t.input_background())),
                );
                check(
                    rgb(t.button_foreground),
                    rgb(t.background.blend(t.button_hover)),
                );
                check(rgb(t.primary_foreground), rgb(t.primary));
                if t.is_dark() {
                    // L’ancien fond des segments se confondait avec la sélection (1,03:1).
                    assert!(contrast(bar, active) >= 1.3);
                    assert!(contrast(rgb(t.tab_foreground), bar) >= 9.);
                }
            });
        }
    }

    #[test]
    fn text_keeps_contrast_in_all_states_and_schemes() {
        for p in [DARK, LIGHT] {
            for bg in [p.bg, p.panel, p.hover, p.selected] {
                for fg in [p.text, p.muted, p.focus] {
                    check(fg, bg);
                }
            }
        }
        for c in CODE {
            for bg in [c.bg, c.header] {
                check(c.text, bg);
                check(c.muted, bg);
            }
            check(c.add, c.add_bg);
            check(c.del, c.del_bg);
            check(c.add, c.header);
            check(c.del, c.header);
        }
    }

    #[test]
    fn independent_settings_and_invalid_preferences() {
        assert_eq!(
            Appearance::parse(r#"{"interface":"Clair","code":"Minuit"}"#),
            Appearance {
                interface: 1,
                code: 2
            }
        );
        assert_eq!(
            Appearance::parse(r#"{"interface":"inconnu","code":"Clair"}"#),
            Appearance {
                interface: 0,
                code: 1
            }
        );
        assert_eq!(Appearance::parse("!"), Appearance::default());
    }
}
