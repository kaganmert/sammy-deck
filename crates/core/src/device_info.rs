use serde_json::Value;

/// How a Monitor identifies itself, read from its device-info endpoint. No Pairing
/// is needed to ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorInfo {
    /// The Monitor's own unique, stable identifier.
    pub id: String,
    /// The name given to the Monitor in its settings.
    pub name: String,
    /// The model code, such as `LS27C902PAUXUF`.
    pub model: String,
}

impl MonitorInfo {
    /// Whether the model code is that of a smart monitor.
    ///
    /// Samsung TVs speak the same protocols and are not turned away, but only
    /// monitors, whose model codes start with `LS`, are tested.
    pub fn is_smart_monitor(&self) -> bool {
        is_smart_monitor_model(&self.model)
    }

    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let reply: Value = serde_json::from_slice(body).ok()?;
        let device = reply.get("device")?;
        let id = device.get("id")?.as_str()?;
        let model = device.get("modelName")?.as_str()?;
        let name = device.get("name").and_then(Value::as_str).unwrap_or(model);
        Some(Self {
            id: id.to_owned(),
            name: unescape(name),
            model: model.to_owned(),
        })
    }
}

pub(crate) fn is_smart_monitor_model(model: &str) -> bool {
    model.starts_with("LS")
}

/// The endpoint HTML-escapes the name: `27&quot; ViewFinity S9`.
fn unescape(text: &str) -> String {
    // `&amp;` goes last so that `&amp;quot;` does not turn into a quote.
    [
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (entity, character)| {
        text.replace(entity, character)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const S9: &[u8] = br#"{
        "device": {
            "id": "uuid:00000000-0000-0000-0000-000000000001",
            "modelName": "LS27C902PAUXUF",
            "name": "27&quot; ViewFinity S9 Upright",
            "type": "Samsung SmartTV"
        },
        "version": "2.0.25"
    }"#;

    #[test]
    fn reads_identity_from_a_device_info_reply() {
        assert_eq!(
            MonitorInfo::parse(S9),
            Some(MonitorInfo {
                id: "uuid:00000000-0000-0000-0000-000000000001".to_owned(),
                name: "27\" ViewFinity S9 Upright".to_owned(),
                model: "LS27C902PAUXUF".to_owned(),
            })
        );
    }

    #[test]
    fn falls_back_to_the_model_when_the_name_is_missing() {
        let info = MonitorInfo::parse(br#"{"device":{"id":"uuid:1","modelName":"LS32BM80"}}"#);

        assert_eq!(info.map(|info| info.name), Some("LS32BM80".to_owned()));
    }

    #[test]
    fn refuses_a_reply_without_an_id() {
        assert_eq!(
            MonitorInfo::parse(br#"{"device":{"modelName":"LS32BM80"}}"#),
            None
        );
    }

    #[test]
    fn refuses_a_reply_that_is_not_device_info() {
        assert_eq!(MonitorInfo::parse(b"<html>router</html>"), None);
    }

    #[test]
    fn recognises_a_smart_monitor_by_its_model_code() {
        assert!(MonitorInfo::parse(S9).unwrap().is_smart_monitor());
    }

    #[test]
    fn does_not_take_a_tv_for_a_smart_monitor() {
        let tv = MonitorInfo::parse(br#"{"device":{"id":"uuid:2","modelName":"QE55S95F"}}"#);

        assert!(!tv.unwrap().is_smart_monitor());
    }

    #[test]
    fn unescapes_an_ampersand_last() {
        assert_eq!(unescape("A &amp;quot; B &amp; C"), "A &quot; B & C");
    }
}
