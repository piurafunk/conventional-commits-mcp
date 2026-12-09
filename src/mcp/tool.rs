//! The MCP tool definitions this server advertises.
//!
//! The JSON below is the tool contract documented in `docs/mcp-tool.md`,
//! kept verbatim so both transports advertise exactly what the docs promise.
//! Each definition mirrors its service request field for field: nothing the
//! service ignores appears here, and nothing the service accepts is missing.

use std::sync::OnceLock;

use serde_json::Value;

/// The `format_and_validate` contract: commit messages.
const FORMAT_AND_VALIDATE_JSON: &str = r#"{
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

/// The `format_and_validate_pull_request` contract: pull requests.
const FORMAT_AND_VALIDATE_PULL_REQUEST_JSON: &str = r#"{
  "name": "format_and_validate_pull_request",
  "description": "Format a Conventional Pull Request and report spec diagnostics. Pass discrete fields (type, scope, breaking, subject, draft, description, footers, coauthors), a raw pull request, or both; supplied fields override the parsed pull request's counterpart. Set validate_only to skip formatting.",
  "inputSchema": {
    "type": "object",
    "additionalProperties": false,
    "properties": {
      "pull_request": {
        "type": "string",
        "description": "A full, raw pull request: title, description, and footers. Parsed as the base of the model."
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
        "description": "Whether the title is marked breaking (!). Overrides the parsed marker."
      },
      "subject": {
        "type": "string",
        "description": "Title description, in the imperative and without a trailing period. Overrides the parsed subject."
      },
      "draft": {
        "type": "boolean",
        "description": "Whether the pull request is a draft. Overrides the `Draft:` title prefix the parser read from the raw text, and the formatter carries the merged flag back into that prefix."
      },
      "description": {
        "type": "object",
        "additionalProperties": false,
        "description": "The Markdown description, organized into `##` sections. Replaces the parsed description.",
        "properties": {
          "preamble": {
            "type": "string",
            "description": "Prose before the first section heading, when the description opens with prose rather than a section."
          },
          "sections": {
            "type": "array",
            "description": "The `##`-headed sections, in the order they appear. The specification asks for a `Summary` section, a `Testing` section unless no verification applies, and a `Breaking Changes` section when the title is marked breaking.",
            "items": {
              "type": "object",
              "additionalProperties": false,
              "required": ["heading", "content"],
              "properties": {
                "heading": {
                  "type": "string",
                  "description": "Heading text after the `##` markers, e.g. Summary. Compared case-insensitively."
                },
                "content": {
                  "type": "string",
                  "description": "Section body, verbatim Markdown. Blank lines inside are content, and nothing is reflowed."
                }
              }
            }
          }
        }
      },
      "footers": {
        "type": "array",
        "description": "Footer trailers, e.g. `Closes #123`. Replaces the parsed footers.",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": ["token", "value"],
          "properties": {
            "token": { "type": "string", "description": "Footer token, e.g. Closes or BREAKING CHANGE." },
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
        "description": "Whole-title length limits for validation.",
        "properties": {
          "subject_soft_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 50,
            "description": "Whole-title length that earns a warning (PR101)."
          },
          "subject_hard_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 72,
            "description": "Whole-title length that earns an error (PR102)."
          }
        }
      }
    }
  }
}"#;

/// The `format_and_validate` tool descriptor advertised by `tools/list`.
#[must_use]
pub fn tool_definition() -> Value {
    // The definitions are compile-time constants, so the cache is only a
    // way to avoid re-parsing on every `tools/list`.
    static TOOL: OnceLock<Value> = OnceLock::new();

    TOOL.get_or_init(|| parse(FORMAT_AND_VALIDATE_JSON)).clone()
}

/// The `format_and_validate_pull_request` tool descriptor advertised by
/// `tools/list`.
#[must_use]
pub fn pull_request_tool_definition() -> Value {
    static TOOL: OnceLock<Value> = OnceLock::new();

    TOOL.get_or_init(|| parse(FORMAT_AND_VALIDATE_PULL_REQUEST_JSON))
        .clone()
}

/// Every advertised tool, in the order `tools/list` reports it.
#[must_use]
pub fn tool_definitions() -> Vec<Value> {
    vec![tool_definition(), pull_request_tool_definition()]
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).expect("the embedded tool definition is valid JSON")
}

#[cfg(test)]
mod tests {
    use super::{pull_request_tool_definition, tool_definition, tool_definitions};
    use serde_json::Value;

    /// The JSON block in `docs/mcp-tool.md` that documents the named tool:
    /// the first fenced `json` block whose `name` matches.
    fn documented_tool_schema(name: &str) -> Value {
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
                && candidate["name"] == name
            {
                return candidate;
            }

            rest = &after[end + 3..];
        }
    }

    /// Structural comparison, not byte-for-byte: the doc may reflow or
    /// re-order freely as long as the contract it promises is unchanged.
    fn assert_matches_the_documented_contract(embedded: &Value) {
        let name = embedded["name"].as_str().expect("a tool definition names its tool");
        let documented = documented_tool_schema(name);

        assert_eq!(embedded["name"], documented["name"], "the tool name drifted");
        assert_eq!(
            embedded["inputSchema"], documented["inputSchema"],
            "the input schema of `{name}` drifted from docs/mcp-tool.md"
        );
    }

    #[test]
    fn the_embedded_definitions_match_the_documented_contracts() {
        assert_eq!(tool_definitions().len(), 2);

        for tool in tool_definitions() {
            assert_matches_the_documented_contract(&tool);
        }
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

    #[test]
    fn the_pull_request_tool_definition_parses_and_names_the_tool() {
        let tool = pull_request_tool_definition();

        assert_eq!(tool["name"], "format_and_validate_pull_request");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);

        let properties = tool["inputSchema"]["properties"].as_object().unwrap();
        let mut names: Vec<_> = properties.keys().collect();
        names.sort();
        assert_eq!(
            names,
            [
                "breaking",
                "coauthors",
                "description",
                "draft",
                "footers",
                "options",
                "pull_request",
                "scope",
                "subject",
                "type",
                "validate_only",
            ]
        );
    }
}
