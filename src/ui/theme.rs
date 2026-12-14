use serde_json::{Value, json};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub panel: u32,
    pub text: u32,
    pub muted: u32,
    pub line: u32,
    pub hover: u32,
    pub selected: u32,
    pub focus: u32,
}

pub const DARK: Palette = Palette {
    bg: 0x191a1d,
    panel: 0x151619,
    text: 0xf2f2f3,
    muted: 0xb1b3bb,
    line: 0x383a40,
    hover: 0x24262b,
    selected: 0x303238,
    focus: 0xc3ceeb,
};
pub const LIGHT: Palette = Palette {
    bg: 0xffffff,
    panel: 0xf7f8fa,
    text: 0x191b21,
    muted: 0x555c69,
    line: 0xdcdfe5,
    hover: 0xf1f3f6,
    selected: 0xe6e9ef,
    focus: 0x33476f,
};

#[derive(Clone, Copy)]
pub struct Code {
    pub bg: u32,
    pub text: u32,
    pub muted: u32,
    pub header: u32,
    pub add: u32,
    pub add_bg: u32,
    pub del: u32,
    pub del_bg: u32,
}

pub const CODE: [Code; 3] = [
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

pub const MODES: [&str; 2] = ["Sombre", "Clair"];
pub const SCHEMES: [&str; 3] = ["Sombre", "Clair", "Minuit"];

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub interface: usize,
    pub code: usize,
}

fn path() -> Option<PathBuf> {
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
    pub fn palette(&self) -> Palette {
        [DARK, LIGHT][self.interface]
    }

    pub fn load() -> Self {
        path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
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

    pub fn save(&self) -> io::Result<()> {
        let path =
            path().ok_or_else(|| io::Error::other("Dossier de configuration introuvable"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        let data = json!({"interface": MODES[self.interface], "code": SCHEMES[self.code]});
        fs::write(path, data.to_string())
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
    fn check(a: u32, b: u32) {
        let (a, b) = (luminance(a), luminance(b));
        assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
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
