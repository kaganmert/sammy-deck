//! The anonymous probe report: what a Monitor answers, with nothing in it that
//! says whose Monitor it is.
//!
//! SammyDeck has been run against few models. A report lets the owner of
//! another one tell the project what theirs answers. SammyDeck sends it nowhere
//! (see `docs/adr/0001-local-network-only.md`); sharing it is the owner's act.
//!
//! What keeps a report anonymous is that it holds **no value a Monitor answered
//! with**: only the model code, the names of methods, the names of the fields in
//! their answers, the kind of value in each field, and error codes. A value can
//! identify its owner even where that is not expected: an Input can be renamed,
//! and a method nobody has documented can answer with anything.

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
/// The first six exist on a ViewFinity S9 (LS27C902); the sixth was found by
/// exploring with this list. The rest are guesses, made from what Samsung's
/// menus offer and from how the known methods are named.
///
/// Every method here is called with the access token and nothing else. On the
/// known methods that reads a value, or is refused for want of a parameter.
/// Nothing says an unknown method behaves the same, so **only add names of
/// things a Monitor has or is, never of things it does**: no reset, restart,
/// update or launch.
const UNEXPLORED: &[&str] = &[
    "artModeControl",
    "directChannelControl",
    "remoteKeyControl",
    "volumeUpDnControl",
    "channelUpDnControl",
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
    /// region it was sold in, not the unit.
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
}

/// The shape of something a Monitor answered with: what kind of value sits
/// where, without the value.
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
    /// An object, with the shape of each field by the field's name.
    Fields(BTreeMap<String, Shape>),
}

/// Stands in for a field name that does not look like one.
const UNNAMED_FIELD: &str = "<field>";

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
/// otherwise. An object can be keyed by data instead (by an address, say), and
/// then its keys are values under another name.
fn field_name(name: &str) -> String {
    let looks_like_one = name.len() <= 40
        && name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_');
    if looks_like_one {
        name.to_owned()
    } else {
        UNNAMED_FIELD.to_owned()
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
            known.push(self.asked(capability.method).await?);
        }
        Ok(ProbeReport {
            model: self.monitor().model.clone(),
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
            let asked = self.asked(method).await?;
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

    /// Calls `method` with the access token and nothing else.
    async fn asked(&self, method: &'static str) -> Result<MethodReport> {
        let answer = match self.call(method, None).await {
            Ok(reply) => Answer::Shape(Shape::of(&Json::Object(reply))),
            Err(Error::Rpc { code, .. }) if code == rpc::METHOD_NOT_FOUND => Answer::Missing,
            Err(Error::Rpc { code, .. }) => Answer::Error(code),
            Err(other) => return Err(other),
        };
        Ok(MethodReport { method, answer })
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
    fn a_field_named_by_a_value_is_not_repeated() {
        let answer = json!({"A4:5E:60:C1:22:9B": {"signal": -40}, "10.11.12.13": true});

        assert!(!Shape::of(&answer).to_string().contains("A4:5E"));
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
            "factory", "install", "format", "erase",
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
