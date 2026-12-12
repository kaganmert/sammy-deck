//! The JSON-RPC dialect spoken by Samsung IP Control.
//!
//! Everything here was observed on a real monitor (ViewFinity S9, LS27C902) and
//! differs from textbook JSON-RPC in a few ways that matter:
//!
//! - A request with an empty `params` object is refused, so `params` is left out
//!   entirely when there is nothing to send.
//! - A missing or unknown access token is not answered with an "unauthorized"
//!   error but with a bare `{"code": -32700, "message": "Parse error"}`, without
//!   the usual envelope.
//! - Pairing again from the same computer ends the previous Pairing: the earlier
//!   access token stops working. Whether a Pairing made from a different computer
//!   does the same is not known.
//! - `id` comes back as a string whatever was sent.
//! - Below JSON-RPC, the Monitor's HTTP server matches header names by their exact
//!   spelling (`Accept`, not `accept`), which the HTTP client is configured for.

use serde::Serialize;
use serde_json::{Map, Value};

/// The Monitor could not make sense of the request. Also what it answers when the
/// access token is missing or unknown.
pub(crate) const PARSE_ERROR: i64 = -32700;
/// The Monitor has no method of that name.
pub(crate) const METHOD_NOT_FOUND: i64 = -32601;
/// Reported by other projects as the code for a rejected access token.
pub(crate) const UNAUTHORIZED: i64 = -32010;

#[derive(Serialize)]
struct Request<'a> {
    jsonrpc: &'static str,
    method: &'a str,
    id: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<&'a Map<String, Value>>,
}

/// What a Monitor answered.
#[derive(Debug, PartialEq)]
pub(crate) enum Reply {
    Result(Map<String, Value>),
    Error { code: i64, message: String },
}

pub(crate) fn request_body(method: &str, params: Option<&Map<String, Value>>) -> Vec<u8> {
    let request = Request {
        jsonrpc: "2.0",
        method,
        id: 1,
        params,
    };
    // A struct of strings, an integer and a JSON map always serializes.
    serde_json::to_vec(&request).unwrap_or_default()
}

/// Reads a reply body, or explains why it is not one.
pub(crate) fn parse_reply(body: &[u8]) -> Result<Reply, String> {
    let Ok(Value::Object(mut reply)) = serde_json::from_slice::<Value>(body) else {
        return Err(String::from_utf8_lossy(body).into_owned());
    };
    if let Some(Value::Object(error)) = reply.get("error") {
        return Ok(error_reply(error));
    }
    if reply.contains_key("code") {
        return Ok(error_reply(&reply));
    }
    match reply.remove("result") {
        Some(Value::Object(result)) => Ok(Reply::Result(result)),
        _ => Err(String::from_utf8_lossy(body).into_owned()),
    }
}

fn error_reply(error: &Map<String, Value>) -> Reply {
    Reply::Error {
        code: error
            .get("code")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
        message: error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    }
}

/// Reads an integer the Monitor may have sent as a number or as a string: it echoes
/// values back in whichever form they were written.
pub(crate) fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn request_without_params_leaves_the_key_out() {
        let body: Value = serde_json::from_slice(&request_body("createAccessToken", None)).unwrap();

        assert_eq!(
            body,
            json!({"jsonrpc": "2.0", "method": "createAccessToken", "id": 1})
        );
    }

    #[test]
    fn request_with_params_carries_them() {
        let params = object(json!({"AccessToken": "t", "backlight": 20}));

        let body: Value =
            serde_json::from_slice(&request_body("backlightControl", Some(&params))).unwrap();

        assert_eq!(body["params"], json!({"AccessToken": "t", "backlight": 20}));
    }

    #[test]
    fn reply_with_a_result_is_read() {
        let reply = parse_reply(br#"{"jsonrpc":"2.0","id":"1","result":{"backlight":35}}"#);

        assert_eq!(reply, Ok(Reply::Result(object(json!({"backlight": 35})))));
    }

    #[test]
    fn reply_with_an_enveloped_error_is_read() {
        let reply = parse_reply(
            br#"{"jsonrpc":"2.0","id":"1","error":{"code":-32601,"message":"Method not found"}}"#,
        );

        assert_eq!(
            reply,
            Ok(Reply::Error {
                code: -32601,
                message: "Method not found".to_owned()
            })
        );
    }

    #[test]
    fn reply_with_a_bare_error_is_read() {
        let reply = parse_reply(br#"{"code": -32700, "message": "Parse error"}"#);

        assert_eq!(
            reply,
            Ok(Reply::Error {
                code: PARSE_ERROR,
                message: "Parse error".to_owned()
            })
        );
    }

    #[test]
    fn reply_that_is_not_json_is_reported_verbatim() {
        assert_eq!(parse_reply(b"<html>"), Err("<html>".to_owned()));
    }

    #[test]
    fn reply_without_result_or_error_is_reported_verbatim() {
        assert_eq!(
            parse_reply(br#"{"jsonrpc":"2.0"}"#),
            Err(r#"{"jsonrpc":"2.0"}"#.to_owned())
        );
    }

    #[test]
    fn integer_is_read_from_a_number() {
        assert_eq!(integer(&json!(35)), Some(35));
    }

    #[test]
    fn integer_is_read_from_a_string() {
        assert_eq!(integer(&json!("35")), Some(35));
    }

    #[test]
    fn integer_is_not_read_from_other_text() {
        assert_eq!(integer(&json!("Off")), None);
    }
}
