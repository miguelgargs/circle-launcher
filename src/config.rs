use std::{env, ffi::CString, fs, io, path::PathBuf, time::Duration};

use serde::Deserialize;
use xkbcommon_dl::{keysyms, xkb_keysym_flags::XKB_KEYSYM_NO_FLAGS, xkbcommon_option};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Config {
    pub keysym: u32,
    pub double_press: Duration,
    pub diameter: u32,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileConfig {
    activation_key: String,
    double_press_ms: u32,
    circle_size: u32,
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            activation_key: "Super_L".into(),
            double_press_ms: 500,
            circle_size: 480,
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
        Ok(Self {
            keysym,
            double_press: Duration::from_millis(file.double_press_ms.into()),
            diameter: file.circle_size,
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
        assert_eq!(
            Config::parse("activation_key = 'KEY_RIGHTMETA'").unwrap(),
            Config {
                keysym: keysyms::Super_R,
                ..default
            }
        );
        assert_eq!(
            Config::parse(include_str!("../circl.conf.example")).unwrap(),
            default
        );
    }

    #[test]
    fn rejects_invalid_and_unknown_settings() {
        for input in [
            "double_press_ms = 0",
            "circle_size = 0",
            "circle_size = 2049",
            "activation_key = 'NO_SUCH_KEY'",
            "circle_szie = 500",
        ] {
            assert!(Config::parse(input).is_err(), "accepted {input}");
        }
    }
}
