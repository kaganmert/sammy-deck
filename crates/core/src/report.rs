//! The anonymous probe report: what a Monitor answers, with nothing in it that
//! says whose Monitor it is.
//!
//! SammyDeck has been run against few models. A report lets the owner of
//! another one tell the project what theirs answers. SammyDeck sends it nowhere
//! (see `docs/adr/0001-local-network-only.md`); sharing it is the owner's act.
//!
//! What keeps a report anonymous is that it holds **no value a Monitor answered
//! with**: only the model code, the names of methods, the shape of their answers
//! (the names of the fields, and whether each holds a number, a string and so
//! on), and error codes. A value can identify its owner even where that is not
//! expected: an Input can be renamed, and a method nobody has documented can
//! answer with anything.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Value as Json, json};

use crate::capability::Capability;
use crate::error::{Error, Result};
use crate::rpc;
use crate::store::PairedClient;

/// Method names to try when exploring: ones a Monitor may have that are not
/// Capabilities yet.
///
/// The first three exist on a ViewFinity S9 (LS27C902); the third was found by
/// exploring with this list. The rest are guesses, made from what Samsung's
/// menus offer and from how the known methods are named.
///
/// Every method here is called with the access token and nothing else. On the
/// known methods that reads a value. Nothing says an unknown method behaves the
/// same, so **only add names of things a Monitor has or is, never of things it
/// does**: no reset, restart, update or launch. That is why three methods the S9
/// is known to have are not here: `remoteKeyControl`, `volumeUpDnControl` and
/// `channelUpDnControl` press a key or move a value. The S9 refuses them without
/// a parameter; another model may not.
const UNEXPLORED: &[&str] = &[
    "artModeControl",
    "directChannelControl",
    "colorBoosterControl",
    // Picture
    "adaptivePictureControl",
    "aspectRatioControl",
    "blackEqualizerControl",
    "blackLevelControl",
    "colorTemperatureControl",
    "dynamicContrastControl",
    "eyeCareControl",
    "eyeSaverModeControl",
    "fitToScreenControl",
    "gammaControl",
    "hdmiBlackLevelControl",
    "hdrModeControl",
    "hdrToneMappingControl",
    "judderReductionControl",
    "blurReductionControl",
    "ledClearMotionControl",
    "noiseReductionControl",
    "pictureClarityControl",
    "shadowDetailControl",
    "whiteBalanceControl",
    // Gaming
    "adaptiveSyncControl",
    "freeSyncControl",
    "refreshRateControl",
    "responseTimeControl",
    "ultrawideGameViewControl",
    "virtualAimPointControl",
    "vrrControl",
    // Sound
    "adaptiveSoundControl",
    "autoVolumeControl",
    "balanceControl",
    "equalizerControl",
    // Power and sensors
    "brightnessReductionControl",
    "ecoSensorControl",
    "energySavingControl",
    "lightSensorControl",
    "offTimerControl",
    "powerSavingControl",
    "sleepTimerControl",
    // Inputs and screen
    "ambientModeControl",
    "autoSourceSwitchControl",
    "kvmSwitchControl",
    "multiViewControl",
    "networkStatusControl",
    "pipControl",
    "pixelShiftControl",
    "screenSaverControl",
    "usbSourceControl",
];

/// What a Monitor answered to everything it was asked, with nothing identifying.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeReport {
    /// The model code, such as `LS27C902PAUXUF`. It names the product and the
    /// region it was sold in, not the unit. If the Monitor gave something that
    /// does not look like a model code, a stand-in.
    pub model: String,
    /// The method of every Capability SammyDeck knows, with what it answered.
    pub known: Vec<MethodReport>,
    /// What exploring found, if the Monitor was explored.
    pub explored: Option<Explored>,
}

/// What trying method names that are not Capabilities yet turned up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explored {
    /// How many method names were tried.
    pub tried: usize,
    /// The ones the Monitor has, with what they answered.
    pub found: Vec<MethodReport>,
}

/// What a Monitor answered to one method.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodReport {
    /// The IP Control method.
    pub method: &'static str,
    /// What came back.
    pub answer: Answer,
}

/// What came back from a method called with the access token and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The Monitor has no such method.
    Missing,
    /// The Monitor has it and answered with something of this shape.
    Shape(Shape),
    /// The Monitor has it and answered with this JSON-RPC error code: it will
    /// not report it right now, or it needs a parameter.
    Error(i64),
    /// The Monitor answered the way it answers an access token it does not
    /// know, though it accepts the token on other methods. Most likely the
    /// method wants a parameter.
    Rejected,
    /// The Monitor answered with something that is not an IP Control result,
    /// so there is no shape to give. What it was is not kept.
    Unreadable,
}

/// The shape of something a Monitor answered with: which fields it has and
/// whether each holds a number, a string and so on, without the values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A number.
    Number,
    /// A string.
    Text,
    /// True or false.
    Flag,
    /// Null.
    Nothing,
    /// A list, with each different shape found in it.
    List(Vec<Shape>),
    /// An object, with the shape of each field by the field's name. Fields
    /// whose names do not look like field names share one stand-in name, and
    /// only the shape of the last of them is kept.
    Fields(BTreeMap<String, Shape>),
}

/// Stands in for a field name that does not look like one.
const UNNAMED_FIELD: &str = "<field>";
/// Stands in for a model code that does not look like one.
const UNREADABLE_MODEL: &str = "<unreadable>";

impl Shape {
    /// The shape of `answer`.
    pub fn of(answer: &Json) -> Self {
        match answer {
            Json::Null => Self::Nothing,
            Json::Bool(_) => Self::Flag,
            Json::Number(_) => Self::Number,
            Json::String(_) => Self::Text,
            Json::Array(items) => {
                let mut shapes = Vec::new();
                for shape in items.iter().map(Self::of) {
                    if !shapes.contains(&shape) {
                        shapes.push(shape);
                    }
                }
                Self::List(shapes)
            }
            Json::Object(fields) => Self::Fields(
                fields
                    .iter()
                    .map(|(name, value)| (field_name(name), Self::of(value)))
                    .collect(),
            ),
        }
    }

    fn to_json(&self) -> Json {
        match self {
            Self::Number | Self::Text | Self::Flag | Self::Nothing => json!(self.to_string()),
            Self::List(shapes) => shapes.iter().map(Self::to_json).collect(),
            Self::Fields(fields) => fields
                .iter()
                .map(|(name, shape)| (name.clone(), shape.to_json()))
                .collect::<serde_json::Map<_, _>>()
                .into(),
        }
    }
}

/// `name` if it looks like the name of a field in the protocol, and a stand-in
/// otherwise. An object can be keyed by data instead (by an address or a serial
/// number, say), and then its keys are values under another name.
///
/// Every field seen so far is a lowerCamelCase word: `backlight`,
/// `pictureMode`. So that is all that is let through: a lower-case letter,
/// then letters, then at most two digits. Addresses, serial numbers and most
/// names given by people do not fit. A single lower-case word does, and cannot
/// be told from a field name.
fn field_name(name: &str) -> String {
    let word = name.trim_end_matches(|last: char| last.is_ascii_digit());
    let looks_like_one = name.len() <= 40
        && name.len() - word.len() <= 2
        && word.starts_with(|first: char| first.is_ascii_lowercase())
        && word.chars().all(|letter| letter.is_ascii_alphabetic());
    if looks_like_one {
        name.to_owned()
    } else {
        UNNAMED_FIELD.to_owned()
    }
}

/// `model` if it looks like a model code, and a stand-in otherwise. The model
/// code is the one thing in a report that is passed on as the Monitor gave it.
fn model_code(model: &str) -> String {
    let looks_like_one = (1..=32).contains(&model.len())
        && model
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-_/. ".contains(letter));
    if looks_like_one {
        model.to_owned()
    } else {
        UNREADABLE_MODEL.to_owned()
    }
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number => f.write_str("number"),
            Self::Text => f.write_str("string"),
            Self::Flag => f.write_str("boolean"),
            Self::Nothing => f.write_str("null"),
            Self::List(shapes) => {
                f.write_str("[")?;
                for (position, shape) in shapes.iter().enumerate() {
                    if position > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{shape}")?;
                }
                f.write_str("]")
            }
            Self::Fields(fields) => {
                f.write_str("{")?;
                for (position, (name, shape)) in fields.iter().enumerate() {
                    if position > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "\"{name}\": {shape}")?;
                }
                f.write_str("}")
            }
        }
    }
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("missing"),
            Self::Shape(shape) => write!(f, "{shape}"),
            Self::Error(code) => write!(f, "error {code}"),
            Self::Rejected => f.write_str("rejected"),
            Self::Unreadable => f.write_str("unreadable"),
        }
    }
}

impl MethodReport {
    fn to_json(&self) -> Json {
        match &self.answer {
            Answer::Missing => json!({"method": self.method, "exists": false}),
            Answer::Shape(shape) => {
                json!({"method": self.method, "exists": true, "answer": shape.to_json()})
            }
            Answer::Error(code) => json!({"method": self.method, "exists": true, "error": code}),
            Answer::Rejected => json!({"method": self.method, "exists": true, "rejected": true}),
            Answer::Unreadable => {
                json!({"method": self.method, "exists": true, "unreadable": true})
            }
        }
    }
}

impl ProbeReport {
    /// The report as JSON, for a program to read.
    pub fn to_json(&self) -> Json {
        let methods = |methods: &[MethodReport]| -> Vec<Json> {
            methods.iter().map(MethodReport::to_json).collect()
        };
        let mut report = json!({
            "sammydeck": env!("CARGO_PKG_VERSION"),
            "model": self.model,
            "known": methods(&self.known),
        });
        if let Some(explored) = &self.explored {
            report["explored"] = json!({
                "tried": explored.tried,
                "found": methods(&explored.found),
            });
        }
        report
    }
}

/// The report as text, for a person to read and to paste into an issue.
impl fmt::Display for ProbeReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let found = self.explored.iter().flat_map(|explored| &explored.found);
        let width = self
            .known
            .iter()
            .chain(found)
            .map(|method| method.method.len())
            .max()
            .unwrap_or(0);
        let listed = |f: &mut fmt::Formatter<'_>, methods: &[MethodReport]| -> fmt::Result {
            for method in methods {
                write!(f, "\n  {:<width$}  {}", method.method, method.answer)?;
            }
            Ok(())
        };

        write!(
            f,
            "SammyDeck probe report\nSammyDeck: {}",
            env!("CARGO_PKG_VERSION")
        )?;
        write!(f, "\nModel: {}\n\nKnown methods:", self.model)?;
        listed(f, &self.known)?;
        if let Some(explored) = &self.explored {
            match explored.found.len() {
                0 => write!(
                    f,
                    "\n\nExplored: none of {} other method names exist",
                    explored.tried
                )?,
                found => write!(
                    f,
                    "\n\nExplored: {found} of {} other method names exist:",
                    explored.tried
                )?,
            }
            listed(f, &explored.found)?;
        }
        Ok(())
    }
}

impl PairedClient<'_> {
    /// Asks the Monitor, without changing anything, for the method of every
    /// Capability SammyDeck knows, and reports what came back with nothing
    /// identifying in it.
    pub async fn report(&self) -> Result<ProbeReport> {
        let mut known = Vec::new();
        for capability in Capability::all() {
            known.push(self.answer_to(capability.method).await?);
        }
        Ok(ProbeReport {
            model: model_code(self.model()),
            known,
            explored: None,
        })
    }

    /// [`PairedClient::report`], and then tries, still without changing
    /// anything, method names that are not Capabilities yet, to find what
    /// nobody has documented.
    pub async fn explore(&self) -> Result<ProbeReport> {
        let mut report = self.report().await?;
        let mut found = Vec::new();
        for method in UNEXPLORED {
            let asked = self.answer_to(method).await?;
            if asked.answer != Answer::Missing {
                found.push(asked);
            }
        }
        report.explored = Some(Explored {
            tried: UNEXPLORED.len(),
            found,
        });
        Ok(report)
    }

    /// Calls `method` with the access token and nothing else, and says what
    /// came back. Fails only if the Monitor cannot be asked at all: one method
    /// answering oddly must not cost the rest of the report.
    async fn answer_to(&self, method: &'static str) -> Result<MethodReport> {
        let answer = match self.ask(method).await {
            Ok(reply) => Answer::Shape(Shape::of(&Json::Object(reply))),
            Err(Error::Rpc { code, .. }) if code == rpc::METHOD_NOT_FOUND => Answer::Missing,
            Err(Error::Rpc { code, .. }) => Answer::Error(code),
            // The answer itself is in the error, which is why it stops here.
            Err(Error::UnexpectedResponse(_)) => Answer::Unreadable,
            Err(Error::PairingRejected) if self.pairing_stands().await? => Answer::Rejected,
            Err(other) => return Err(other),
        };
        Ok(MethodReport { method, answer })
    }

    /// Whether the Monitor still accepts this computer's access token. A method
    /// that is refused the way an unknown token is refused does not settle it:
    /// asking for Brightness does.
    async fn pairing_stands(&self) -> Result<bool> {
        match self.ask(Capability::brightness().method).await {
            Err(Error::PairingRejected) => Ok(false),
            // Even an error answer shows that the token was accepted.
            Ok(_) | Err(Error::Rpc { .. } | Error::UnexpectedResponse(_)) => Ok(true),
            Err(other) => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_says_what_kind_of_value_sits_where() {
        let answer =
            json!({"volume": 15, "mute": "muteOff", "muted": false, "levels": [1, 2, "x"]});

        assert_eq!(
            Shape::of(&answer).to_string(),
            r#"{"levels": [number, string], "mute": string, "muted": boolean, "volume": number}"#
        );
    }

    #[test]
    fn a_shape_as_json_mirrors_the_answer_it_came_from() {
        let answer = json!({"volume": 15, "sources": [{"name": "HDMI1"}]});

        assert_eq!(
            Shape::of(&answer).to_json(),
            json!({"volume": "number", "sources": [{"name": "string"}]})
        );
    }

    #[test]
    fn a_field_named_by_a_value_is_given_a_stand_in_name() {
        let answer = json!({"A4:5E:60:C1:22:9B": {"signal": -40}});

        assert_eq!(
            Shape::of(&answer).to_string(),
            r#"{"<field>": {"signal": number}}"#
        );
    }

    #[test]
    fn only_what_looks_like_a_field_of_the_protocol_keeps_its_name() {
        let kept = |name: &str| field_name(name) == name;

        assert_eq!(
            [
                kept("backlight"),
                kept("pictureMode"),
                kept("hdmi1"),
                // An address, with and without separators.
                kept("10.11.12.13"),
                kept("a45e60c1229b"),
                // A serial number, a network name, a computer's name.
                kept("0ABC3HDX900123"),
                kept("RobinsHomeWifi"),
                kept("Robins-MacBook"),
            ],
            [true, true, true, false, false, false, false, false]
        );
    }

    #[test]
    fn a_model_code_is_passed_on() {
        assert_eq!(model_code("LS27C902PAUXUF"), "LS27C902PAUXUF");
    }

    #[test]
    fn something_that_does_not_look_like_a_model_code_is_not_passed_on() {
        assert_eq!(model_code("Robin's study (192.168.1.50)"), "<unreadable>");
    }

    #[test]
    fn the_report_reads_as_a_list_of_methods_under_the_model() {
        let report = ProbeReport {
            model: "LS27C902PAUXUF".to_owned(),
            known: vec![
                MethodReport {
                    method: "backlightControl",
                    answer: Answer::Shape(Shape::of(&json!({"backlight": 35}))),
                },
                MethodReport {
                    method: "colorToneControl",
                    answer: Answer::Error(-32002),
                },
                MethodReport {
                    method: "tintControl",
                    answer: Answer::Missing,
                },
            ],
            explored: Some(Explored {
                tried: 50,
                found: vec![MethodReport {
                    method: "artModeControl",
                    answer: Answer::Error(-32002),
                }],
            }),
        };

        assert_eq!(
            report.to_string(),
            format!(
                "SammyDeck probe report\n\
                 SammyDeck: {}\n\
                 Model: LS27C902PAUXUF\n\
                 \n\
                 Known methods:\n  \
                   backlightControl  {{\"backlight\": number}}\n  \
                   colorToneControl  error -32002\n  \
                   tintControl       missing\n\
                 \n\
                 Explored: 1 of 50 other method names exist:\n  \
                   artModeControl    error -32002",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn exploring_tries_no_method_that_is_already_a_capability() {
        let known: Vec<&str> = Capability::all()
            .iter()
            .map(|capability| capability.method)
            .filter(|method| UNEXPLORED.contains(method))
            .collect();

        assert_eq!(known, Vec::<&str>::new());
    }

    #[test]
    fn exploring_tries_no_method_twice() {
        let mut names = UNEXPLORED.to_vec();
        names.sort_unstable();
        names.dedup();

        assert_eq!(names.len(), UNEXPLORED.len());
    }

    #[test]
    fn exploring_tries_nothing_that_sounds_like_something_a_monitor_does() {
        let actions = [
            "reset", "restart", "reboot", "update", "upgrade", "launch", "start", "stop", "delete",
            "factory", "install", "format", "erase", "key", "updn", "press", "send",
        ];

        let alarming: Vec<&&str> = UNEXPLORED
            .iter()
            .filter(|name| {
                let name = name.to_lowercase();
                actions.iter().any(|action| name.contains(action))
            })
            .collect();

        assert_eq!(alarming, Vec::<&&str>::new());
    }
}
