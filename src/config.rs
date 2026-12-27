use std::{env, ffi::CString, fs, io, path::PathBuf, time::Duration};

use serde::Deserialize;
use xkbcommon_dl::{keysyms, xkb_keysym_flags::XKB_KEYSYM_NO_FLAGS, xkbcommon_option};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Config {
    pub keysym: u32,
    pub double_press: Duration,
    pub diameter: u32,
    pub apps: Apps,
}

#[derive(Clone, Copy)]
pub(crate) enum AppKind {
    FileExplorer,
    Browser,
    Calculator,
    Editor,
    Spotify,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Apps {
    pub file_explorer: Option<String>,
    pub browser: Option<String>,
    pub calculator: Option<String>,
    pub editor: Option<String>,
    pub spotify: Option<String>,
}

impl Apps {
    pub fn desktop_id(&self, app: AppKind) -> Option<&str> {
        self.entry(app).1
    }

    pub fn is_configured(&self) -> bool {
        self.entries().any(|(_, id)| id.is_some())
    }

    fn entry(&self, app: AppKind) -> (&'static str, Option<&str>) {
        let (name, id) = match app {
            AppKind::FileExplorer => ("file_explorer", &self.file_explorer),
            AppKind::Browser => ("browser", &self.browser),
            AppKind::Calculator => ("calculator", &self.calculator),
            AppKind::Editor => ("editor", &self.editor),
            AppKind::Spotify => ("spotify", &self.spotify),
        };
        (name, id.as_deref())
    }

    fn entries(&self) -> impl Iterator<Item = (&'static str, Option<&str>)> {
        use AppKind::*;
        [FileExplorer, Browser, Calculator, Editor, Spotify]
            .into_iter()
            .map(|app| self.entry(app))
    }

    fn validate(&self) -> Result<(), String> {
        for (name, id) in self.entries() {
            if let Some(id) = id
                && !id.strip_suffix(".desktop").is_some_and(|stem| {
                    !stem.is_empty()
                        && !stem.starts_with('-')
                        && !stem.contains(['/', '\\'])
                        && !stem.chars().any(|ch| ch.is_whitespace() || ch.is_control())
                })
            {
                return Err(format!(
                    "apps.{name} must be a desktop entry ID such as firefox.desktop, not a path or command"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileConfig {
    activation_key: String,
    double_press_ms: u32,
    circle_size: u32,
    apps: Apps,
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            activation_key: "Super_L".into(),
            double_press_ms: 500,
            circle_size: 480,
            apps: Apps::default(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let path = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .ok_or("cannot locate circl.conf: set HOME or XDG_CONFIG_HOME")?
            .join("circl.conf");

        let result = match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::parse(""),
            Err(error) => Err(error.to_string()),
        };
        result.map_err(|error| format!("{}: {error}", path.display()))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let file: FileConfig = toml::from_str(text).map_err(|error| error.to_string())?;
        let keysym = parse_keysym(&file.activation_key)?;
        if file.double_press_ms == 0 {
            return Err("double_press_ms must be greater than zero".into());
        }
        if !(1..=2048).contains(&file.circle_size) {
            return Err("circle_size must be between 1 and 2048 logical pixels".into());
        }
        file.apps.validate()?;
        Ok(Self {
            keysym,
            double_press: Duration::from_millis(file.double_press_ms.into()),
            diameter: file.circle_size,
            apps: file.apps,
        })
    }
}

fn parse_keysym(name: &str) -> Result<u32, String> {
    // Keep existing Left/Right Super configs working without consulting XKB.
    match name {
        "Super_L" | "KEY_LEFTMETA" => return Ok(keysyms::Super_L),
        "Super_R" | "KEY_RIGHTMETA" => return Ok(keysyms::Super_R),
        _ => {}
    }
    let bad_name = || {
        format!("unknown activation_key {name:?}; use an unshifted XKB keysym name such as Super_L")
    };
    let name = CString::new(name).map_err(|_| bad_name())?;
    let xkb =
        xkbcommon_option().ok_or("libxkbcommon is required to resolve this activation_key")?;
    // The function reads a valid NUL-terminated name and does not retain it.
    let keysym = unsafe { (xkb.xkb_keysym_from_name)(name.as_ptr(), XKB_KEYSYM_NO_FLAGS) };
    if keysym == keysyms::NoSymbol {
        Err(bad_name())
    } else {
        Ok(keysym)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_and_partial_overrides() {
        let default = Config::parse("").unwrap();
        assert_eq!(default.keysym, keysyms::Super_L);
        assert_eq!(parse_keysym("KEY_LEFTMETA"), Ok(keysyms::Super_L));
        assert_eq!(parse_keysym("Super_R"), Ok(keysyms::Super_R));
        assert_eq!(default.double_press, Duration::from_millis(500));
        assert_eq!(default.diameter, 480);
        assert_eq!(default.apps, Apps::default());
        assert_eq!(
            Config::parse("activation_key = 'KEY_RIGHTMETA'").unwrap(),
            Config {
                keysym: keysyms::Super_R,
                ..default
            }
        );
    }

    #[test]
    fn loads_arch_desktop_entry_examples_and_allows_omissions() {
        let sample = Config::parse(include_str!("../circl.conf.example")).unwrap();
        assert_eq!(sample.apps.file_explorer.as_deref(), Some("thunar.desktop"));
        assert_eq!(sample.apps.browser.as_deref(), Some("firefox.desktop"));
        assert_eq!(
            sample.apps.calculator.as_deref(),
            Some("org.kde.kcalc.desktop")
        );
        assert_eq!(sample.apps.editor.as_deref(), Some("code-oss.desktop"));
        assert_eq!(sample.apps.spotify.as_deref(), Some("spotify.desktop"));
        let partial = Config::parse("[apps]\neditor = 'code.desktop'").unwrap();
        assert_eq!(partial.apps.editor.as_deref(), Some("code.desktop"));
        assert_eq!(partial.apps.browser, None);
    }

    #[test]
    fn rejects_invalid_and_unknown_settings() {
        for input in [
            "double_press_ms = 0",
            "circle_size = 0",
            "circle_size = 2049",
            "activation_key = 'NO_SUCH_KEY'",
            "circle_szie = 500",
            "[apps]\nbrowesr = 'firefox.desktop'",
            "[apps]\nbrowser = '/usr/share/applications/firefox.desktop'",
            "[apps]\nbrowser = 'firefox --new-window'",
            "[apps]\nbrowser = '-bad.desktop'",
            "[apps]\nbrowser = '.desktop'",
        ] {
            assert!(Config::parse(input).is_err(), "accepted {input}");
        }
    }
}
