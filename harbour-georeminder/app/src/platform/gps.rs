use std::process::Command;

use georeminder_core::{
    traits::GpsState,
    Result,
    CoreError,
};

/// `dbus-send` on SFOS 5.1 accepts only `--dest=NAME`; the two-argument form
/// `--dest NAME` prints usage and fails, which used to make GPS look disabled.
const CONNMAN_DEST_ARG: &str = "--dest=net.connman";
const GPS_TECHNOLOGY: &str = "/net/connman/technology/gps";

/// On SFOS 5.1 the GPS radio is a ConnMan technology with a `Powered`
/// property, readable and writable with `dbus-send` (verified on device).
pub struct ConnmanGps;

/// Parsed from `net.connman.Technology.GetProperties` output.
fn powered_from_properties(output: &str) -> Option<bool> {
    let start = output.find("\"Powered\"")?;
    let tail = &output[start..];
    if tail.contains("boolean true") {
        Some(true)
    } else if tail.contains("boolean false") {
        Some(false)
    } else {
        None
    }
}

impl ConnmanGps {
    pub fn state(&self) -> GpsState {
        let output = Command::new("dbus-send")
            .args([
                "--system",
                "--print-reply",
                CONNMAN_DEST_ARG,
                GPS_TECHNOLOGY,
                "net.connman.Technology.GetProperties",
            ])
            .output();
        match output {
            Ok(result) if result.status.success() => {
                let text = String::from_utf8_lossy(&result.stdout);
                match powered_from_properties(&text) {
                    Some(true) => GpsState::On,
                    Some(false) => GpsState::Off,
                    None => GpsState::Off,
                }
            }
            _ => GpsState::Off,
        }
    }

    pub fn set_powered(&self, powered: bool) -> Result<()> {
        let value = if powered { "true" } else { "false" };
        let variant = format!("variant:boolean:{value}");
        let status = Command::new("dbus-send")
            .args([
                "--system",
                "--print-reply",
                CONNMAN_DEST_ARG,
                GPS_TECHNOLOGY,
                "net.connman.Technology.SetProperty",
                "string:Powered",
                &variant,
            ])
            .status()
            .map_err(|error| CoreError::new(format!("cannot run dbus-send: {error}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(CoreError::new(format!(
                "connman rejected GPS Powered={value}"
            )))
        }
    }

    /// QML opens this URL with `Qt.openUrlExternally` if one-click enable fails.
    pub fn settings_url() -> &'static str {
        "settings:///system/gps"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> &'static str {
        "method return time=1700000000.0 sender=:1.2 -> destination=:1.3 serial=4 \
         reply_serial=2\n   array [\n      dict entry(\n         string \"Powered\"\n         \
         variant       boolean true\n      )\n   ]\n"
    }

    #[test]
    fn parses_powered_true() {
        assert_eq!(powered_from_properties(sample()), Some(true));
    }

    #[test]
    fn parses_powered_false() {
        let output = sample().replace("boolean true", "boolean false");
        assert_eq!(powered_from_properties(&output), Some(false));
    }

    #[test]
    fn absent_property_is_not_guessed() {
        assert_eq!(powered_from_properties("array []"), None);
    }

    #[test]
    fn settings_url_is_stable() {
        assert_eq!(ConnmanGps::settings_url(), "settings:///system/gps");
    }
}
