//! The `format_and_validate` tool definition.
//!
//! The JSON below is the tool contract documented in `docs/mcp-tool.md`,
//! kept verbatim so both transports advertise exactly what the docs promise.

use std::sync::OnceLock;

use serde_json::Value;

const TOOL_JSON: &str = r#"{
  "name": "format_and_validate",
  "description": "Format a Conventional Commits message and report spec diagnostics. Pass discrete fields (type, scope, subject, body, footers, coauthors), a raw message, or both; supplied fields override the parsed message's counterpart. Set validate_only to skip formatting.",
  "inputSchema": {
    "type": "object",
    "additionalProperties": false,
    "properties": {
      "message": {
        "type": "string",
        "description": "A full, raw commit message. Parsed as the base of the model."
      },
      "type": {
        "type": "string",
        "description": "Change type, e.g. feat, fix, test. Overrides the parsed type."
      },
      "scope": {
        "type": "string",
        "description": "Scope without parentheses. Overrides the parsed scope."
      },
      "breaking": {
        "type": "boolean",
        "description": "Whether the change is marked breaking (!). Overrides the parsed marker."
      },
      "subject": {
        "type": "string",
        "description": "Imperative summary. Overrides the parsed subject."
      },
      "body": {
        "type": "string",
        "description": "Free-form description. Overrides the parsed body."
      },
      "footers": {
        "type": "array",
        "description": "Footer trailers. Replaces the parsed footers.",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": ["token", "value"],
          "properties": {
            "token": { "type": "string", "description": "Footer token, e.g. BREAKING CHANGE." },
            "value": { "type": "string", "description": "Value after the colon." }
          }
        }
      },
      "coauthors": {
        "type": "array",
        "description": "Co-authored-by trailers. Replaces the parsed co-authors.",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": ["value"],
          "properties": {
            "value": {
              "type": "string",
              "description": "Trailer value as written, e.g. Ada Lovelace <ada@example.com>."
            },
            "name": { "type": "string", "description": "Display name, when present." },
            "email": { "type": "string", "description": "Email address, when present." }
          }
        }
      },
      "validate_only": {
        "type": "boolean",
        "default": false,
        "description": "Skip formatting; formatted comes back null."
      },
      "options": {
        "type": "object",
        "additionalProperties": false,
        "description": "Subject length limits for validation.",
        "properties": {
          "subject_soft_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 50,
            "description": "Subject length that earns a warning (CC102)."
          },
          "subject_hard_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 72,
            "description": "Subject length that earns an error (CC103)."
          }
        }
      }
    }
  }
}"#;

/// The tool descriptor advertised by `tools/list`.
pub fn tool_definition() -> Value {
    static TOOL: OnceLock<Value> = OnceLock::new();

    TOOL.get_or_init(|| serde_json::from_str(TOOL_JSON).expect("the embedded tool definition is valid JSON"))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::{Value, tool_definition};

    /// The JSON block in `docs/mcp-tool.md` that documents the tool: the
    /// first fenced `json` block carrying both `name` and `inputSchema`.
    fn documented_tool_schema() -> Value {
        let doc = include_str!("../../docs/mcp-tool.md");

        let mut rest = doc;
        loop {
            let Some(start) = rest.find("```json") else {
                panic!("docs/mcp-tool.md has no fenced json block");
            };
            let after = &rest[start + "```json".len()..];
            let Some(end) = after.find("```") else {
                panic!("docs/mcp-tool.md has an unterminated json block");
            };

            if let Ok(candidate) = serde_json::from_str::<Value>(&after[..end])
                && candidate.get("name").is_some()
                && candidate.get("inputSchema").is_some()
            {
                return candidate;
            }

            rest = &after[end + 3..];
        }
    }

    #[test]
    fn the_embedded_definition_matches_the_documented_contract() {
        // Structural comparison, not byte-for-byte: the doc may reflow or
        // re-order freely as long as the contract it promises is unchanged.
        let documented = documented_tool_schema();
        let embedded = tool_definition();

        assert_eq!(
            embedded["name"], documented["name"],
            "the tool name drifted from docs/mcp-tool.md"
        );
        assert_eq!(
            embedded["inputSchema"], documented["inputSchema"],
            "the input schema drifted from docs/mcp-tool.md"
        );
    }

    #[test]
    fn the_tool_definition_parses_and_names_the_tool() {
        let tool = tool_definition();

        assert_eq!(tool["name"], "format_and_validate");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);

        let properties = tool["inputSchema"]["properties"].as_object().unwrap();
        let mut names: Vec<_> = properties.keys().collect();
        names.sort();
        assert_eq!(
            names,
            [
                "body",
                "breaking",
                "coauthors",
                "footers",
                "message",
                "options",
                "scope",
                "subject",
                "type",
                "validate_only",
            ]
        );
    }
}
