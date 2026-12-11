//! What a Monitor can be asked to report or change.
//!
//! This is the list of everything SammyDeck knows how to ask for. Which of these
//! a particular Monitor has is found out by asking it (see
//! `docs/adr/0003-capabilities-are-probed-values-are-learned.md`).

use std::fmt;

use serde_json::{Map, Value as Json};

use crate::rpc;

/// A single thing a Monitor can be asked to report or change.
#[derive(Debug, PartialEq, Eq)]
pub struct Capability {
    /// What it is called on the command line and in files: `picture-mode`.
    pub key: &'static str,
    /// What the Monitor's English on-screen menu calls it: `Picture Mode`.
    pub name: &'static str,
    /// What its values look like.
    pub kind: Kind,
    /// The IP Control method that reports and changes it.
    pub(crate) method: &'static str,
    /// The field of that method's answer that carries the value.
    pub(crate) field: &'static str,
}

/// What the values of a [`Capability`] look like, which decides how it is shown
/// and what it accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A whole number between two ends, on the Monitor's own scale.
    Range {
        /// The lowest value.
        min: i64,
        /// The highest value.
        max: i64,
    },
    /// On or off.
    Switch {
        /// What the Monitor calls on.
        on: &'static str,
        /// What the Monitor calls off.
        off: &'static str,
    },
    /// One of a set of words. The Monitor will not say which words it accepts,
    /// so these are only the ones SammyDeck ships with; more are learned.
    Choice {
        /// Values to offer before anything has been learned from the Monitor.
        candidates: &'static [&'static str],
    },
}

/// A value of a [`Capability`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// The value of a range.
    Number(i64),
    /// The value of a switch: whether it is on.
    Switch(bool),
    /// The value of a choice, in the Monitor's own words.
    Choice(String),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(f, "{number}"),
            Self::Switch(true) => f.write_str("On"),
            Self::Switch(false) => f.write_str("Off"),
            Self::Choice(word) => f.write_str(word),
        }
    }
}

/// What to do to a [`Capability`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Set it to this value.
    To(Value),
    /// Move a range by this many steps from wherever it is, stopping at either end.
    By(i64),
}

/// What a Monitor answered when asked for a [`Capability`] it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Its current value.
    Value(Value),
    /// The Monitor has it but will not report it right now. Some are only
    /// available in certain picture modes or with certain Inputs.
    Unavailable,
}

const fn range(
    key: &'static str,
    name: &'static str,
    method: &'static str,
    field: &'static str,
    min: i64,
    max: i64,
) -> Capability {
    Capability {
        key,
        name,
        kind: Kind::Range { min, max },
        method,
        field,
    }
}

const fn choice(
    key: &'static str,
    name: &'static str,
    method: &'static str,
    field: &'static str,
    candidates: &'static [&'static str],
) -> Capability {
    Capability {
        key,
        name,
        kind: Kind::Choice { candidates },
        method,
        field,
    }
}

const fn switch(
    key: &'static str,
    name: &'static str,
    method: &'static str,
    field: &'static str,
    on: &'static str,
    off: &'static str,
) -> Capability {
    Capability {
        key,
        name,
        kind: Kind::Switch { on, off },
        method,
        field,
    }
}

/// Everything SammyDeck knows how to ask a Monitor for, in the order it is shown.
///
/// The methods and the values in the comments were observed on a ViewFinity S9
/// (LS27C902). Only Brightness has been written to on a real Monitor. The other
/// ranges are the ones Samsung's menus use for these settings, and the candidates
/// beyond the observed value are the words those menus use; neither has been
/// confirmed against the protocol.
static ALL: [Capability; 26] = [
    range(
        "brightness",
        "Brightness",
        "backlightControl",
        "backlight",
        0,
        50,
    ),
    range("contrast", "Contrast", "contrastControl", "contrast", 0, 50),
    // The protocol calls this one `brightness`. Samsung's menus renamed the old
    // Brightness to Shadow Detail when Backlight became Brightness.
    range(
        "shadow-detail",
        "Shadow Detail",
        "brightnessControl",
        "brightness",
        -5,
        5,
    ),
    range(
        "sharpness",
        "Sharpness",
        "sharpnessControl",
        "sharpness",
        0,
        20,
    ),
    range("color", "Color", "colorControl", "color", 0, 50),
    range("tint", "Tint (G/R)", "tintControl", "tint", -15, 15),
    // Observed: "Gen_327714". Nothing readable to ship.
    choice(
        "picture-mode",
        "Picture Mode",
        "pictureModeControl",
        "pictureMode",
        &[],
    ),
    choice(
        "picture-size",
        "Picture Size",
        "pictureSizeControl",
        "pictureSize",
        &["16:9"],
    ),
    choice(
        "game-mode",
        "Game Mode",
        "gameModeControl",
        "gameMode",
        &["Off", "On", "Auto"],
    ),
    choice(
        "contrast-enhancer",
        "Contrast Enhancer",
        "contrastEnhancerControl",
        "contrastEnhancer",
        &["Off", "Low", "High"],
    ),
    choice(
        "auto-motion-plus",
        "Auto Motion Plus",
        "autoMotionPlusControl",
        "autoMotionPlus",
        &["Off"],
    ),
    choice(
        "digital-clean-view",
        "Digital Clean View",
        "digitalCleanViewControl",
        "digitalCleanView",
        &["Off"],
    ),
    choice(
        "brightness-optimization",
        "Brightness Optimization",
        "brightnessOptimizationControl",
        "brightnessOptimization",
        &["Off", "On"],
    ),
    choice(
        "motion-lighting",
        "Motion Lighting",
        "motionLightingControl",
        "motionLighting",
        &["Off", "On"],
    ),
    choice(
        "auto-power-off",
        "Auto Power Off",
        "autoPowerOffControl",
        "autoPowerOff",
        &["Off", "4H", "6H", "8H"],
    ),
    // These five answered with a server error when read on the S9.
    choice(
        "color-tone",
        "Color Tone",
        "colorToneControl",
        "colorTone",
        &[],
    ),
    choice(
        "color-space",
        "Color Space Settings",
        "colorSpaceControl",
        "colorSpace",
        &[],
    ),
    choice(
        "local-dimming",
        "Local Dimming",
        "localDimmingControl",
        "localDimming",
        &[],
    ),
    choice(
        "peak-brightness",
        "Peak Brightness",
        "peakBrightnessControl",
        "peakBrightness",
        &[],
    ),
    choice("film-mode", "Film Mode", "filmModeControl", "filmMode", &[]),
    range("volume", "Volume", "directVolumeControl", "volume", 0, 100),
    switch("mute", "Mute", "muteControl", "mute", "muteOn", "muteOff"),
    choice(
        "sound-mode",
        "Sound Mode",
        "soundModeControl",
        "soundMode",
        &["Standard"],
    ),
    choice(
        "sound-output",
        "Sound Output",
        "speakerSelectControl",
        "speakerSelect",
        &["Internal"],
    ),
    choice(
        "input",
        "Input",
        "inputSourceControl",
        "inputSource",
        &["Display Port"],
    ),
    switch(
        "power",
        "Power",
        "powerControl",
        "power",
        "powerOn",
        "powerOff",
    ),
];

impl Capability {
    /// Everything SammyDeck knows how to ask a Monitor for, in the order it is
    /// shown. A particular Monitor has some of these.
    pub fn all() -> &'static [Self] {
        &ALL
    }

    /// The Capability with this key, such as `picture-mode`.
    pub fn named(key: &str) -> Option<&'static Self> {
        ALL.iter().find(|capability| capability.key == key)
    }

    /// Brightness: the light output of the panel.
    pub fn brightness() -> &'static Self {
        &ALL[0]
    }

    /// Understands what somebody typed as a change to this Capability.
    ///
    /// A range takes a number to set (`20`) or a signed number of steps to move
    /// (`+5`, `-5`). Since a leading sign means steps, a negative value is set
    /// with an equals sign (`=-5`). A switch takes `on` or `off`. A choice takes
    /// any word; whether the Monitor accepts it is for the Monitor to say.
    pub fn change_from(&self, text: &str) -> Result<Change, String> {
        match self.kind {
            Kind::Range { min, max } => {
                let (number, is_step) = match text.strip_prefix('=') {
                    Some(number) => (number, false),
                    None => (text, text.starts_with(['+', '-'])),
                };
                let number: i64 = number.parse().map_err(|_| {
                    if min < 0 {
                        "expected a number such as 2, =-2, +1 or -1".to_owned()
                    } else {
                        "expected a number such as 20, +5 or -5".to_owned()
                    }
                })?;
                if is_step {
                    Ok(Change::By(number))
                } else if (min..=max).contains(&number) {
                    Ok(Change::To(Value::Number(number)))
                } else {
                    Err(self.out_of_range(number))
                }
            }
            Kind::Switch { .. } => match text.to_lowercase().as_str() {
                "on" => Ok(Change::To(Value::Switch(true))),
                "off" => Ok(Change::To(Value::Switch(false))),
                _ => Err("expected on or off".to_owned()),
            },
            Kind::Choice { .. } if text.trim().is_empty() => Err("expected a value".to_owned()),
            Kind::Choice { .. } => Ok(Change::To(Value::Choice(text.to_owned()))),
        }
    }

    /// Why `number` cannot be a value of this range.
    pub(crate) fn out_of_range(&self, number: i64) -> String {
        match self.kind {
            Kind::Range { min, max } => format!(
                "{} must be between {min} and {max}, got {number}",
                self.name
            ),
            _ => format!("{} does not take a number", self.name),
        }
    }

    /// The value in a Monitor's answer, if it is one this Capability can have.
    pub(crate) fn value_in(&self, reply: &Map<String, Json>) -> Option<Value> {
        let reported = reply.get(self.field)?;
        match self.kind {
            Kind::Range { .. } => rpc::integer(reported).map(Value::Number),
            Kind::Switch { on, off } => {
                let word = reported.as_str()?;
                if word.eq_ignore_ascii_case(on) {
                    Some(Value::Switch(true))
                } else if word.eq_ignore_ascii_case(off) {
                    Some(Value::Switch(false))
                } else {
                    None
                }
            }
            Kind::Choice { .. } => reported.as_str().map(|word| Value::Choice(word.to_owned())),
        }
    }

    /// `value` as it is sent to a Monitor, if it is one this Capability can be
    /// set to.
    pub(crate) fn on_the_wire(&self, value: &Value) -> Option<Json> {
        match (self.kind, value) {
            (Kind::Range { min, max }, Value::Number(number)) if (min..=max).contains(number) => {
                Some(Json::from(*number))
            }
            (Kind::Switch { on, .. }, Value::Switch(true)) => Some(Json::from(on)),
            (Kind::Switch { off, .. }, Value::Switch(false)) => Some(Json::from(off)),
            (Kind::Choice { .. }, Value::Choice(word)) => Some(Json::from(word.as_str())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capability(key: &str) -> &'static Capability {
        Capability::named(key).unwrap()
    }

    #[test]
    fn every_capability_has_a_key_of_its_own() {
        let mut keys: Vec<&str> = ALL.iter().map(|capability| capability.key).collect();
        keys.sort_unstable();
        keys.dedup();

        assert_eq!(keys.len(), ALL.len());
    }

    #[test]
    fn brightness_is_the_capability_the_protocol_calls_backlight() {
        assert_eq!(
            (Capability::brightness().key, Capability::brightness().field),
            ("brightness", "backlight")
        );
    }

    #[test]
    fn a_bare_number_sets_a_range() {
        assert_eq!(
            capability("brightness").change_from("20"),
            Ok(Change::To(Value::Number(20)))
        );
    }

    #[test]
    fn a_signed_number_steps_a_range() {
        assert_eq!(
            (
                capability("brightness").change_from("+5"),
                capability("brightness").change_from("-5")
            ),
            (Ok(Change::By(5)), Ok(Change::By(-5)))
        );
    }

    #[test]
    fn an_equals_sign_sets_a_negative_value() {
        assert_eq!(
            capability("tint").change_from("=-5"),
            Ok(Change::To(Value::Number(-5)))
        );
    }

    #[test]
    fn a_value_above_a_range_is_refused_before_reaching_the_monitor() {
        assert_eq!(
            capability("brightness").change_from("51"),
            Err("Brightness must be between 0 and 50, got 51".to_owned())
        );
    }

    #[test]
    fn a_value_below_a_range_is_refused_before_reaching_the_monitor() {
        assert_eq!(
            capability("tint").change_from("=-16"),
            Err("Tint (G/R) must be between -15 and 15, got -16".to_owned())
        );
    }

    #[test]
    fn something_that_is_not_a_number_is_not_a_change_to_a_range() {
        assert!(capability("brightness").change_from("bright").is_err());
    }

    #[test]
    fn a_switch_takes_on_or_off_in_any_case() {
        assert_eq!(
            (
                capability("mute").change_from("ON"),
                capability("mute").change_from("off")
            ),
            (
                Ok(Change::To(Value::Switch(true))),
                Ok(Change::To(Value::Switch(false)))
            )
        );
    }

    #[test]
    fn a_switch_takes_nothing_else() {
        assert_eq!(
            capability("mute").change_from("loud"),
            Err("expected on or off".to_owned())
        );
    }

    #[test]
    fn a_choice_takes_any_word() {
        assert_eq!(
            capability("picture-mode").change_from("Movie"),
            Ok(Change::To(Value::Choice("Movie".to_owned())))
        );
    }

    #[test]
    fn a_switch_is_shown_as_on_or_off() {
        assert_eq!(
            (
                Value::Switch(true).to_string(),
                Value::Switch(false).to_string()
            ),
            ("On".to_owned(), "Off".to_owned())
        );
    }

    #[test]
    fn a_number_out_of_range_is_not_sent() {
        assert_eq!(
            capability("sharpness").on_the_wire(&Value::Number(21)),
            None
        );
    }

    #[test]
    fn a_value_of_another_kind_is_not_sent() {
        assert_eq!(capability("mute").on_the_wire(&Value::Number(1)), None);
    }

    #[test]
    fn a_switch_word_the_monitor_does_not_use_is_not_a_value() {
        let reply = serde_json::from_str(r#"{"mute": "muteMaybe"}"#).unwrap();

        assert_eq!(capability("mute").value_in(&reply), None);
    }
}
