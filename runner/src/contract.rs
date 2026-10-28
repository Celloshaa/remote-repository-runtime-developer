// GENERATED FILE — DO NOT EDIT.
// Source: CONTRACT.json
// sha256: 3d01baa0c60a23db161e833605ee23512ad1398a152c29eafbd7af381492fb27
// Regenerate with: cargo xtask sync   (writes runner/src/contract.rs)
//
// CONTRACT.json.authority: generated TypeScript/Rust wire types MUST come from
// that file; hand-written duplicate wire types are prohibited.

#![allow(dead_code)]

use serde::de::{Error as DeError, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub type JsonObject = serde_json::Map<String, serde_json::Value>;

/// A JSON `true` that cannot encode anything else, for contract `{"const": true}` fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LiteralTrue;

impl Serialize for LiteralTrue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for LiteralTrue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match bool::deserialize(deserializer)? {
            true => Ok(LiteralTrue),
            false => Err(D::Error::invalid_value(Unexpected::Bool(false), &"true")),
        }
    }
}

/// A JSON `false` that cannot encode anything else, for contract `{"const": false}` fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LiteralFalse;

impl Serialize for LiteralFalse {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(false)
    }
}

impl<'de> Deserialize<'de> for LiteralFalse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match bool::deserialize(deserializer)? {
            false => Ok(LiteralFalse),
            true => Err(D::Error::invalid_value(Unexpected::Bool(true), &"false")),
        }
    }
}

pub const CONTRACT_SHA256: &str =
    "3d01baa0c60a23db161e833605ee23512ad1398a152c29eafbd7af381492fb27";
pub const RELEASE_VERSION: &str = "20.5.3";
pub const MCP_REVISION: &str = "2026-07-28";
pub const GITNEXUS_ACCEPTANCE_RELEASE: &str = "1.6.12";
pub const NODE_BUILD_VERSION: &str = "24.18.1";
pub const RUST_BUILD_VERSION: &str = "1.96.1";
pub const SERVER_NAME: &str = "repository-runtime";
pub const SERVER_INFO_META_KEY: &str = "io.modelcontextprotocol/serverInfo";
pub const SLUG_PATTERN: &str = "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$";
pub const RESULT_TYPE_COMPLETE: &str = "complete";
pub const HEADER_ACCEPT: &str = "Accept";
pub const HEADER_CONTENT_TYPE: &str = "Content-Type";
pub const HEADER_MCP_PROTOCOL_VERSION: &str = "MCP-Protocol-Version";
pub const HEADER_MCP_METHOD: &str = "Mcp-Method";
pub const HEADER_MCP_NAME: &str = "Mcp-Name";
pub const HEADER_MCP_PARAM_SESSION_REF: &str = "Mcp-Param-Session-Ref";

pub const PUBLIC_TOOL_ORDER: [&str; 6] = [
    "manage_projects",
    "start_session",
    "find_capabilities",
    "call_session_tool",
    "set_execution_environment",
    "end_session",
];
pub const TOOL_ERROR_CODES: [&str; 16] = [
    "AmbiguousWorkingDir",
    "ExecutionInProgress",
    "InstallFailed",
    "InternalError",
    "InvalidConfig",
    "LeaseInvalid",
    "ObservabilityUnavailable",
    "ProjectInUse",
    "ProjectNotFound",
    "RepositoryInUse",
    "RepositoryNotFound",
    "RunnerNotRegistered",
    "RunnerUnreachable",
    "SecretRequired",
    "SessionMismatch",
    "ToolNotFound",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportError {
    pub name: &'static str,
    pub http: u16,
    pub json_rpc_code: i32,
}

pub const TRANSPORT_ERRORS: [TransportError; 4] = [
    TransportError {
        name: "HeaderMismatch",
        http: 400,
        json_rpc_code: -32020,
    },
    TransportError {
        name: "MethodNotFound",
        http: 404,
        json_rpc_code: -32601,
    },
    TransportError {
        name: "MissingRequiredClientCapability",
        http: 400,
        json_rpc_code: -32021,
    },
    TransportError {
        name: "UnsupportedProtocolVersion",
        http: 400,
        json_rpc_code: -32022,
    },
];

pub const SERVER_DISCOVER_RESULT_JSON: &str = r#"{
  "_meta": {
    "io.modelcontextprotocol/serverInfo": {
      "name": "repository-runtime",
      "version": "20.5.3"
    }
  },
  "cacheScope": "private",
  "capabilities": {
    "events": {},
    "tools": {}
  },
  "instructions": "Use manage_runners list only when the Runner is unknown and manage_projects list only when the project is unknown. start_session starts or continues one titled project session; keep session_ref and inspect its continuity before mutation. Use find_capabilities for discovery and exact authoritative schemas, then call_session_tool. Read more continuity only when a cursor is returned. Change execution environment only on explicit owner request. MUST use manage_execution run for long or indeterminate validation; shell timeout_secs is not a job boundary. Activity is work-history authority and Shrimp is task-state authority. end_session is optional and never cancels durable jobs. Diagnose on failure. Use required host-native Octofs view/text_editor/batch_edit/extract_lines for repository file work; native write/edit and Octofs shell/workdir are not available. Interactive terminal is PTY-only; normal commands stay with Developer shell/manage_execution. Repair missing/unhealthy Host file tools in Components before opening model work.",
  "resultType": "complete",
  "supportedVersions": [
    "2026-07-28"
  ],
  "ttlMs": 0
}"#;
pub const MCP_EVENT_DEFINITIONS_JSON: &str = r#"[
  {
    "delivery": [
      "webhook"
    ],
    "description": "A deferred Developer operation completed successfully. Data is a compact Activity reference; read the operation result through manage_operation instead of embedding it in the event.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "operation_ref": {
          "minLength": 1,
          "type": "string"
        },
        "project": {
          "minLength": 1,
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project"
      ],
      "type": "object"
    },
    "name": "operation.completed",
    "payloadSchema": {
      "additionalProperties": false,
      "properties": {
        "activity_sequence": {
          "minimum": 0,
          "type": "integer"
        },
        "operation_ref": {
          "type": "string"
        },
        "project": {
          "type": "string"
        },
        "result_available": {
          "type": "boolean"
        },
        "result_via": {
          "const": "manage_operation output"
        },
        "runner": {
          "type": "string"
        },
        "session_id": {
          "type": "string"
        },
        "status": {
          "const": "completed"
        },
        "tool": {
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project",
        "operation_ref",
        "session_id",
        "activity_sequence",
        "tool",
        "status",
        "result_available",
        "result_via"
      ],
      "type": "object"
    }
  },
  {
    "delivery": [
      "webhook"
    ],
    "description": "A deferred Developer operation reached a failed terminal Activity state. Data identifies the operation without duplicating its result payload.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "operation_ref": {
          "minLength": 1,
          "type": "string"
        },
        "project": {
          "minLength": 1,
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project"
      ],
      "type": "object"
    },
    "name": "operation.failed",
    "payloadSchema": {
      "additionalProperties": false,
      "properties": {
        "activity_sequence": {
          "minimum": 0,
          "type": "integer"
        },
        "operation_ref": {
          "type": "string"
        },
        "project": {
          "type": "string"
        },
        "result_available": {
          "type": "boolean"
        },
        "result_via": {
          "const": "manage_operation output"
        },
        "runner": {
          "type": "string"
        },
        "session_id": {
          "type": "string"
        },
        "status": {
          "const": "failed"
        },
        "tool": {
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project",
        "operation_ref",
        "session_id",
        "activity_sequence",
        "tool",
        "status",
        "result_available",
        "result_via"
      ],
      "type": "object"
    }
  },
  {
    "delivery": [
      "webhook"
    ],
    "description": "A Developer operation requires owner or model input before it can continue. The event is reserved in the Activity vocabulary; delivery occurs only when Activity records such a signal.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "operation_ref": {
          "minLength": 1,
          "type": "string"
        },
        "project": {
          "minLength": 1,
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project"
      ],
      "type": "object"
    },
    "name": "operation.input_required",
    "payloadSchema": {
      "additionalProperties": true,
      "properties": {
        "operation_ref": {
          "type": "string"
        },
        "project": {
          "type": "string"
        },
        "runner": {
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project",
        "operation_ref"
      ],
      "type": "object"
    }
  },
  {
    "delivery": [
      "webhook"
    ],
    "description": "A persisted Developer watch condition became true. The event is reserved in the Activity vocabulary; delivery occurs only when a watch records the trigger in Activity.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "operation_ref": {
          "minLength": 1,
          "type": "string"
        },
        "project": {
          "minLength": 1,
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project"
      ],
      "type": "object"
    },
    "name": "watch.triggered",
    "payloadSchema": {
      "additionalProperties": true,
      "properties": {
        "operation_ref": {
          "type": "string"
        },
        "project": {
          "type": "string"
        },
        "runner": {
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project"
      ],
      "type": "object"
    }
  }
]"#;

pub const PUBLIC_TOOLS_JSON: &str = r#"[
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "List, inspect and register repositories on an explicitly selected Runner. Public Edge requires runner routing metadata; a managed Runner path may omit it. list and plan inspect registered repositories and persisted Shrimp history without starting execution. list_remote_repositories reads the authenticated GitHub metadata catalog without cloning. inspect_repository validates an owner-selected local folder with host Git and returns canonical root/origin/branch metadata plus a suggested Project name without mutation. initialize_repository is the explicit owner opt-in that runs host Git init in a selected non-Git folder before returning inspection metadata. clone_repository explicitly materializes one selected GitHub repository into the owner-selected canonical host repository root with host-native Git and registers it; fetch_repository and pull_repository operate on that same clone. The current Windows edition keeps that root on a local Windows drive/folder even when execution uses WSL; a future Linux package uses a native Linux path. create and materialize preserve the existing local/exact-revision flows. delete removes registration only, preserving repository files. Browser lifecycle is managed through Components/Capabilities. doctor is read-only; repair and reset_runtime create a backup before recovery mutation. MCP providers are configured and enabled once for the whole Runner through owner Settings. repository_sync_status provides read-only Ready/Behind/Blocked/Missing Git continuity evidence; it does not itself synchronize or close/open sessions. Runner-bound leases are immutable; cross-machine continuation closes the source and opens a new target lease, with source-unverified requiring explicit decision.",
    "inputSchema": {
      "oneOf": [
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "list"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "doctor"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "repair"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "reset_runtime"
            },
            "confirm": {
              "const": "reset_minimal"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "confirm"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "create"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            },
            "working_dirs": {
              "description": "Exactly one canonical repository root per registered Project, as defined by Developer Project architecture.",
              "items": {
                "type": "string"
              },
              "maxItems": 1,
              "minItems": 1,
              "type": "array"
            }
          },
          "required": [
            "action",
            "project",
            "working_dirs"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "set_working_dirs"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            },
            "working_dirs": {
              "description": "Exactly one canonical repository root per registered Project, as defined by Developer Project architecture.",
              "items": {
                "type": "string"
              },
              "maxItems": 1,
              "minItems": 1,
              "type": "array"
            }
          },
          "required": [
            "action",
            "project",
            "working_dirs"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "inspect_repository"
            },
            "repository": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "repository"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "initialize_repository"
            },
            "repository": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "repository"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "materialize"
            },
            "git_ref": {
              "minLength": 1,
              "type": "string"
            },
            "github_repository": {
              "pattern": "^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$",
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "repository": {
              "pattern": "^/content/.+",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            },
            "sha": {
              "pattern": "^[0-9a-f]{40}$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "project",
            "github_repository",
            "repository",
            "git_ref",
            "sha"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "list_remote_repositories"
            },
            "filter": {
              "maxLength": 200,
              "type": "string"
            },
            "page": {
              "minimum": 1,
              "type": "integer"
            },
            "per_page": {
              "maximum": 100,
              "minimum": 1,
              "type": "integer"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "clone_repository"
            },
            "github_repository": {
              "pattern": "^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$",
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "github_repository"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "fetch_repository"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "project"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "pull_repository"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "project"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "delete"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "project"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "plan"
            },
            "after": {
              "description": "Wait until the snapshot revision differs; omit for immediate read.",
              "minLength": 1,
              "type": "string"
            },
            "plan": {
              "description": "ID returned in plans; omission selects current.",
              "minLength": 1,
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "project"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "repository_sync_status"
            },
            "github_repository": {
              "minLength": 1,
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action"
          ],
          "type": "object"
        }
      ],
      "type": "object"
    },
    "name": "manage_projects",
    "outputSchema": {
      "anyOf": [
        {
          "oneOf": [
            {
              "additionalProperties": false,
              "properties": {
                "active_repository": {
                  "type": "string"
                },
                "browser": {
                  "additionalProperties": false,
                  "properties": {
                    "enabled": {
                      "type": "boolean"
                    },
                    "launcher": {
                      "type": "string"
                    },
                    "supported": {
                      "type": "boolean"
                    }
                  },
                  "required": [
                    "supported",
                    "enabled"
                  ],
                  "type": "object"
                },
                "github_credential_configured": {
                  "description": "Whether the local Runner Vault contains the owner GitHub credential. The secret value is never returned.",
                  "type": "boolean"
                },
                "kind": {
                  "const": "project_list"
                },
                "projects": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "name": {
                        "type": "string"
                      },
                      "visible": {
                        "description": "Whether this registered repository is visible to model-facing project discovery/opening. Owner UI can still list hidden registrations.",
                        "type": "boolean"
                      },
                      "working_dirs": {
                        "items": {
                          "type": "string"
                        },
                        "type": "array"
                      }
                    },
                    "required": [
                      "name",
                      "visible",
                      "working_dirs"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                },
                "repository_root": {
                  "description": "Owner-selected canonical host repository root. The current Windows edition requires a writable local Windows drive/folder; a future Linux package uses a native Linux path. Omitted until configured.",
                  "type": "string"
                }
              },
              "required": [
                "kind",
                "github_credential_configured",
                "projects"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "has_more": {
                  "type": "boolean"
                },
                "kind": {
                  "const": "remote_repository_list"
                },
                "page": {
                  "minimum": 1,
                  "type": "integer"
                },
                "per_page": {
                  "maximum": 100,
                  "minimum": 1,
                  "type": "integer"
                },
                "repositories": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "archived": {
                        "type": "boolean"
                      },
                      "default_branch": {
                        "type": "string"
                      },
                      "full_name": {
                        "type": "string"
                      },
                      "name": {
                        "type": "string"
                      },
                      "private": {
                        "type": "boolean"
                      },
                      "updated_at": {
                        "type": "string"
                      }
                    },
                    "required": [
                      "full_name",
                      "name",
                      "private",
                      "archived",
                      "default_branch",
                      "updated_at"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                }
              },
              "required": [
                "kind",
                "page",
                "per_page",
                "has_more",
                "repositories"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "branch": {
                  "type": "string"
                },
                "kind": {
                  "const": "repository_inspection"
                },
                "origin": {
                  "type": "string"
                },
                "repository": {
                  "type": "string"
                },
                "suggested_project": {
                  "type": "string"
                }
              },
              "required": [
                "kind",
                "repository",
                "suggested_project"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "github_repository": {
                  "type": "string"
                },
                "kind": {
                  "const": "repository_operation"
                },
                "operation": {
                  "enum": [
                    "clone",
                    "fetch",
                    "pull"
                  ],
                  "type": "string"
                },
                "project": {
                  "type": "string"
                },
                "repository": {
                  "type": "string"
                },
                "reused": {
                  "type": "boolean"
                }
              },
              "required": [
                "kind",
                "operation",
                "project",
                "repository",
                "github_repository",
                "reused"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "backup": {
                  "type": "string"
                },
                "bom": {
                  "type": "boolean"
                },
                "changed": {
                  "type": "boolean"
                },
                "config_valid": {
                  "type": "boolean"
                },
                "issues": {
                  "items": {
                    "type": "string"
                  },
                  "type": "array"
                },
                "json_valid": {
                  "type": "boolean"
                },
                "kind": {
                  "const": "recovery_report"
                },
                "runtime_exists": {
                  "type": "boolean"
                }
              },
              "required": [
                "kind",
                "runtime_exists",
                "bom",
                "json_valid",
                "config_valid",
                "issues",
                "changed"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "changed": {
                  "const": true
                },
                "kind": {
                  "const": "mutation"
                }
              },
              "required": [
                "kind",
                "changed"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "exists": {
                  "type": "boolean"
                },
                "kind": {
                  "const": "plan_snapshot"
                },
                "plans": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "id": {
                        "type": "string"
                      },
                      "label": {
                        "type": "string"
                      },
                      "updated_at": {
                        "minimum": 0,
                        "type": "integer"
                      }
                    },
                    "required": [
                      "id",
                      "label",
                      "updated_at"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                },
                "project": {
                  "type": "string"
                },
                "revision": {
                  "type": "string"
                },
                "selected": {
                  "type": "string"
                },
                "tasks": {
                  "items": {
                    "additionalProperties": true,
                    "description": "Unmodified native Shrimp task record; preserves provider-owned detail fields.",
                    "type": "object"
                  },
                  "type": "array"
                }
              },
              "required": [
                "kind",
                "project",
                "selected",
                "revision",
                "exists",
                "plans",
                "tasks"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "active_operations": {
                  "type": "boolean"
                },
                "ahead": {
                  "anyOf": [
                    {
                      "type": "integer"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "behind": {
                  "anyOf": [
                    {
                      "type": "integer"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "branch": {
                  "anyOf": [
                    {
                      "type": "string"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "canonical_origin": {
                  "anyOf": [
                    {
                      "type": "string"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "dirty": {
                  "type": "boolean"
                },
                "kind": {
                  "const": "repository_sync_status"
                },
                "lease_held": {
                  "type": "boolean"
                },
                "project": {
                  "anyOf": [
                    {
                      "type": "string"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "reason": {
                  "type": "string"
                },
                "repository": {
                  "anyOf": [
                    {
                      "type": "string"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "state": {
                  "enum": [
                    "missing",
                    "ready",
                    "behind",
                    "blocked"
                  ],
                  "type": "string"
                },
                "upstream": {
                  "anyOf": [
                    {
                      "type": "string"
                    },
                    {
                      "type": "null"
                    }
                  ]
                }
              },
              "required": [
                "kind",
                "state",
                "reason",
                "canonical_origin",
                "project",
                "repository",
                "branch",
                "upstream",
                "dirty",
                "ahead",
                "behind",
                "active_operations",
                "lease_held"
              ],
              "type": "object"
            }
          ]
        },
        {
          "additionalProperties": false,
          "properties": {
            "code": {
              "enum": [
                "AmbiguousWorkingDir",
                "ExecutionInProgress",
                "InstallFailed",
                "InternalError",
                "InvalidConfig",
                "LeaseInvalid",
                "ObservabilityUnavailable",
                "ProjectInUse",
                "ProjectNotFound",
                "RepositoryInUse",
                "RepositoryNotFound",
                "RunnerNotRegistered",
                "RunnerUnreachable",
                "SecretRequired",
                "SessionMismatch",
                "ToolNotFound"
              ],
              "type": "string"
            },
            "details": {
              "type": "object"
            },
            "message": {
              "type": "string"
            }
          },
          "required": [
            "code",
            "message"
          ],
          "type": "object"
        }
      ]
    }
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Start a titled Developer work session on a registered project. Name the Runner on the public Edge. Reuse an existing session only by supplying its exact session_ref. Repository runtime/leases stay internal. Returns the effective execution environment, semantic capability directory, and a compact revisioned continuity bootstrap reconstructed from current Shrimp/runtime/job authorities plus Activity checkpoint hints. Raw history is not injected eagerly; use read_continuity only when the returned cursor says more checkpoint evidence exists. Optional providers must not prevent starting work.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "project": {
          "minLength": 1,
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
          "type": "string"
        },
        "session_ref": {
          "minLength": 1,
          "type": "string"
        },
        "title": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "project"
      ],
      "type": "object"
    },
    "name": "start_session",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "activity_session_id": {
              "minLength": 1,
              "type": "string"
            },
            "activity_warning": {
              "type": "string"
            },
            "capability_directory": {
              "additionalProperties": false,
              "properties": {
                "cards": {
                  "description": "Compact semantic provider directory. Cards expose only selection state and a natural-language find_capabilities query; provider schemas remain lazy and authoritative through exact discovery.",
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "name": {
                        "enum": [
                          "browser",
                          "code_graph",
                          "tasks",
                          "language_intelligence"
                        ],
                        "type": "string"
                      },
                      "query": {
                        "minLength": 1,
                        "type": "string"
                      },
                      "state": {
                        "enum": [
                          "disabled",
                          "not_started",
                          "starting",
                          "ready",
                          "unavailable"
                        ],
                        "type": "string"
                      }
                    },
                    "required": [
                      "name",
                      "state",
                      "query"
                    ],
                    "type": "object"
                  },
                  "maxItems": 4,
                  "type": "array"
                },
                "catalog_revision": {
                  "minLength": 1,
                  "type": "string"
                },
                "discovery_tool": {
                  "const": "find_capabilities"
                },
                "invoke_tool": {
                  "const": "call_session_tool"
                },
                "mcp_tools": {
                  "minimum": 0,
                  "type": "integer"
                },
                "native_tools": {
                  "minimum": 0,
                  "type": "integer"
                },
                "operation_tool": {
                  "const": "manage_operation"
                },
                "resume_tool": {
                  "const": "read_continuity"
                },
                "skills": {
                  "minimum": 0,
                  "type": "integer"
                }
              },
              "required": [
                "catalog_revision",
                "discovery_tool",
                "invoke_tool",
                "operation_tool",
                "resume_tool",
                "cards",
                "native_tools",
                "mcp_tools",
                "skills"
              ],
              "type": "object"
            },
            "continuity": {
              "additionalProperties": false,
              "properties": {
                "artifact_refs": {
                  "items": {
                    "type": "object"
                  },
                  "type": "array"
                },
                "bootstrap_revision": {
                  "minLength": 64,
                  "type": "string"
                },
                "checkpoint_state": {
                  "enum": [
                    "fresh",
                    "stale",
                    "missing"
                  ],
                  "type": "string"
                },
                "completed_milestones": {
                  "items": {
                    "type": "string"
                  },
                  "type": "array"
                },
                "constraints": {
                  "items": {
                    "type": "string"
                  },
                  "type": "array"
                },
                "current_task": {
                  "type": "object"
                },
                "cursor": {
                  "minLength": 1,
                  "type": "string"
                },
                "decisions": {
                  "items": {
                    "type": "string"
                  },
                  "type": "array"
                },
                "do_not_repeat": {
                  "items": {
                    "type": "string"
                  },
                  "type": "array"
                },
                "next_action": {
                  "type": "string"
                },
                "objective": {
                  "type": "string"
                },
                "operations": {
                  "items": {
                    "type": "object"
                  },
                  "type": "array"
                },
                "running_jobs": {
                  "items": {
                    "type": "object"
                  },
                  "type": "array"
                },
                "suppressed": {
                  "type": "boolean"
                },
                "unresolved_items": {
                  "items": {
                    "type": "string"
                  },
                  "type": "array"
                }
              },
              "required": [
                "suppressed",
                "bootstrap_revision",
                "next_action"
              ],
              "type": "object"
            },
            "execution_environment": {
              "oneOf": [
                {
                  "additionalProperties": false,
                  "properties": {
                    "kind": {
                      "enum": [
                        "native"
                      ],
                      "type": "string"
                    }
                  },
                  "required": [
                    "kind"
                  ],
                  "type": "object"
                },
                {
                  "additionalProperties": false,
                  "properties": {
                    "distribution": {
                      "minLength": 1,
                      "type": "string"
                    },
                    "kind": {
                      "enum": [
                        "wsl"
                      ],
                      "type": "string"
                    },
                    "repository": {
                      "minLength": 1,
                      "type": "string"
                    }
                  },
                  "required": [
                    "kind",
                    "distribution",
                    "repository"
                  ],
                  "type": "object"
                }
              ],
              "type": "object"
            },
            "execution_label": {
              "minLength": 1,
              "type": "string"
            },
            "instructions": {
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "repository": {
              "minLength": 1,
              "type": "string"
            },
            "session_ref": {
              "minLength": 1,
              "type": "string"
            },
            "title": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "session_ref",
            "activity_session_id",
            "capability_directory",
            "continuity",
            "title",
            "project",
            "repository",
            "execution_environment",
            "execution_label",
            "instructions"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "code": {
              "enum": [
                "AmbiguousWorkingDir",
                "ExecutionInProgress",
                "InstallFailed",
                "InternalError",
                "InvalidConfig",
                "LeaseInvalid",
                "ObservabilityUnavailable",
                "ProjectInUse",
                "ProjectNotFound",
                "RepositoryInUse",
                "RepositoryNotFound",
                "RunnerNotRegistered",
                "RunnerUnreachable",
                "SecretRequired",
                "SessionMismatch",
                "ToolNotFound"
              ],
              "type": "string"
            },
            "details": {
              "type": "object"
            },
            "message": {
              "type": "string"
            }
          },
          "required": [
            "code",
            "message"
          ],
          "type": "object"
        }
      ]
    }
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Find tools and Skills for this Developer session. Search with query, then use name for the exact authoritative schema before calling it. Discovery never starts execution or authorizes a provider.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "limit": {
          "default": 10,
          "description": "Page size; default 10, maximum 50.",
          "maximum": 50,
          "minimum": 1,
          "type": "integer"
        },
        "name": {
          "description": "Exact leased capability name; tool returns descriptor, Skill returns load instruction.",
          "minLength": 1,
          "type": "string"
        },
        "offset": {
          "default": 0,
          "description": "Zero-based page offset.",
          "minimum": 0,
          "type": "integer"
        },
        "provider": {
          "description": "Exact provider filter; never starts or authorizes a provider.",
          "minLength": 1,
          "type": "string"
        },
        "query": {
          "description": "Natural-language navigation query over leased capabilities.",
          "type": "string"
        },
        "session_ref": {
          "minLength": 1,
          "type": "string",
          "x-mcp-header": "Session-Ref"
        }
      },
      "required": [
        "session_ref"
      ],
      "type": "object"
    },
    "name": "find_capabilities"
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Call one exact capability within this Developer session. May run commands, change files or contact external services according to the capability schema. Long native commands use manage_execution and eligible long child MCP calls may use defer=true; both start once and return a Task or operation_ref so the caller remains usable. Long Chrome DevTools waits/evaluations are deferred automatically. Wrong or stale session_ref is rejected.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "arguments": {
          "type": "object"
        },
        "defer": {
          "description": "For an eligible child MCP capability, start exactly once and return immediately with an operation handle instead of holding this request open. Long browser wait/evaluation calls may be deferred automatically even when omitted.",
          "type": "boolean"
        },
        "session_ref": {
          "minLength": 1,
          "type": "string",
          "x-mcp-header": "Session-Ref"
        },
        "tool": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "session_ref",
        "tool",
        "arguments"
      ],
      "type": "object"
    },
    "name": "call_session_tool"
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Change only this session repository execution environment on explicit owner request. Set owner_requested=true only when the owner asked. target.kind=machine_default inherits the machine default; native uses the host-native shell/tooling (PowerShell/native tools on Windows, native Linux shell/tooling on Linux); wsl is a Windows-host capability and requires an exact installed WSL2 distribution. Returns a replacement session_ref after transition. Existing durable jobs keep their captured environment and are never restarted.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "owner_requested": {
          "const": true,
          "type": "boolean"
        },
        "session_ref": {
          "minLength": 1,
          "type": "string",
          "x-mcp-header": "Session-Ref"
        },
        "target": {
          "oneOf": [
            {
              "additionalProperties": false,
              "properties": {
                "kind": {
                  "enum": [
                    "machine_default"
                  ],
                  "type": "string"
                }
              },
              "required": [
                "kind"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "kind": {
                  "enum": [
                    "native"
                  ],
                  "type": "string"
                }
              },
              "required": [
                "kind"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "distribution": {
                  "minLength": 1,
                  "type": "string"
                },
                "kind": {
                  "enum": [
                    "wsl"
                  ],
                  "type": "string"
                }
              },
              "required": [
                "kind",
                "distribution"
              ],
              "type": "object"
            }
          ],
          "type": "object"
        }
      },
      "required": [
        "session_ref",
        "owner_requested",
        "target"
      ],
      "type": "object"
    },
    "name": "set_execution_environment"
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "End this Developer work session. This does not cancel independently running durable jobs. outcome is an explicit owner/model report, not proof of completion. Other conversations retain their own session context.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "outcome": {
          "description": "Explicit agent-reported work outcome. Omit when only ending a session; ending alone does not prove task completion.",
          "enum": [
            "completed",
            "completed_open",
            "cancelled",
            "interrupted",
            "failed"
          ],
          "type": "string"
        },
        "session_ref": {
          "minLength": 1,
          "type": "string",
          "x-mcp-header": "Session-Ref"
        }
      },
      "required": [
        "session_ref"
      ],
      "type": "object"
    },
    "name": "end_session",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "closed": {
              "const": true,
              "type": "boolean"
            }
          },
          "required": [
            "closed"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "code": {
              "enum": [
                "AmbiguousWorkingDir",
                "ExecutionInProgress",
                "InstallFailed",
                "InternalError",
                "InvalidConfig",
                "LeaseInvalid",
                "ObservabilityUnavailable",
                "ProjectInUse",
                "ProjectNotFound",
                "RepositoryInUse",
                "RepositoryNotFound",
                "RunnerNotRegistered",
                "RunnerUnreachable",
                "SecretRequired",
                "SessionMismatch",
                "ToolNotFound"
              ],
              "type": "string"
            },
            "details": {
              "type": "object"
            },
            "message": {
              "type": "string"
            }
          },
          "required": [
            "code",
            "message"
          ],
          "type": "object"
        }
      ]
    }
  }
]"#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallSessionToolInput {
    pub arguments: JsonObject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defer: Option<bool>,
    pub session_ref: String,
    pub tool: String,
}

impl CallSessionToolInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.session_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_ref"
            ));
        }
        if self.tool.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "tool"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EndSessionInputOutcome {
    #[default]
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "completed_open")]
    CompletedOpen,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "interrupted")]
    Interrupted,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndSessionInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<EndSessionInputOutcome>,
    pub session_ref: String,
}

impl EndSessionInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.session_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_ref"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndSessionOutput {
    pub closed: LiteralTrue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindCapabilitiesInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    pub session_ref: String,
}

impl FindCapabilitiesInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.name.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.provider.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "provider"));
        }
        if self.session_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_ref"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetLogsInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookback_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl GetLogsInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetLogsOutput {
    pub connections: Vec<JsonObject>,
    pub tunnel: JsonObject,
    pub worker_events: Vec<JsonObject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputList {
    pub action: ManageProjectsInputListAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputList {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputDoctorAction {
    #[default]
    #[serde(rename = "doctor")]
    Doctor,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputDoctor {
    pub action: ManageProjectsInputDoctorAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputDoctor {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputRepairAction {
    #[default]
    #[serde(rename = "repair")]
    Repair,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputRepair {
    pub action: ManageProjectsInputRepairAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputRepair {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputResetRuntimeResetMinimalAction {
    #[default]
    #[serde(rename = "reset_runtime")]
    ResetRuntime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputResetRuntimeResetMinimalConfirm {
    #[default]
    #[serde(rename = "reset_minimal")]
    ResetMinimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputResetRuntimeResetMinimal {
    pub action: ManageProjectsInputResetRuntimeResetMinimalAction,
    pub confirm: ManageProjectsInputResetRuntimeResetMinimalConfirm,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputResetRuntimeResetMinimal {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputCreateAction {
    #[default]
    #[serde(rename = "create")]
    Create,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputCreate {
    pub action: ManageProjectsInputCreateAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub working_dirs: Vec<String>,
}

impl ManageProjectsInputCreate {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.working_dirs.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "working_dirs"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputSetWorkingDirsAction {
    #[default]
    #[serde(rename = "set_working_dirs")]
    SetWorkingDirs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputSetWorkingDirs {
    pub action: ManageProjectsInputSetWorkingDirsAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub working_dirs: Vec<String>,
}

impl ManageProjectsInputSetWorkingDirs {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.working_dirs.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "working_dirs"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputInspectRepositoryAction {
    #[default]
    #[serde(rename = "inspect_repository")]
    InspectRepository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputInspectRepository {
    pub action: ManageProjectsInputInspectRepositoryAction,
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputInspectRepository {
    pub fn validate(&self) -> Result<(), String> {
        if self.repository.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputInitializeRepositoryAction {
    #[default]
    #[serde(rename = "initialize_repository")]
    InitializeRepository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputInitializeRepository {
    pub action: ManageProjectsInputInitializeRepositoryAction,
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputInitializeRepository {
    pub fn validate(&self) -> Result<(), String> {
        if self.repository.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputMaterializeAction {
    #[default]
    #[serde(rename = "materialize")]
    Materialize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputMaterialize {
    pub action: ManageProjectsInputMaterializeAction,
    pub git_ref: String,
    pub github_repository: String,
    pub project: String,
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub sha: String,
}

impl ManageProjectsInputMaterialize {
    pub fn validate(&self) -> Result<(), String> {
        if self.git_ref.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "git_ref"));
        }
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputListRemoteRepositoriesAction {
    #[default]
    #[serde(rename = "list_remote_repositories")]
    ListRemoteRepositories,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputListRemoteRepositories {
    pub action: ManageProjectsInputListRemoteRepositoriesAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_page: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputListRemoteRepositories {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputCloneRepositoryAction {
    #[default]
    #[serde(rename = "clone_repository")]
    CloneRepository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputCloneRepository {
    pub action: ManageProjectsInputCloneRepositoryAction,
    pub github_repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputCloneRepository {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.project.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputFetchRepositoryAction {
    #[default]
    #[serde(rename = "fetch_repository")]
    FetchRepository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputFetchRepository {
    pub action: ManageProjectsInputFetchRepositoryAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputFetchRepository {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputPullRepositoryAction {
    #[default]
    #[serde(rename = "pull_repository")]
    PullRepository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputPullRepository {
    pub action: ManageProjectsInputPullRepositoryAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputPullRepository {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputDeleteAction {
    #[default]
    #[serde(rename = "delete")]
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputDelete {
    pub action: ManageProjectsInputDeleteAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputDelete {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputPlanAction {
    #[default]
    #[serde(rename = "plan")]
    Plan,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputPlan {
    pub action: ManageProjectsInputPlanAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputPlan {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.after.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "after"));
        }
        if let Some(value0) = self.plan.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "plan"));
        }
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputRepositorySyncStatusAction {
    #[default]
    #[serde(rename = "repository_sync_status")]
    RepositorySyncStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputRepositorySyncStatus {
    pub action: ManageProjectsInputRepositorySyncStatusAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputRepositorySyncStatus {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.github_repository.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "github_repository"
            ));
        }
        if let Some(value0) = self.project.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageProjectsInput {
    List(ManageProjectsInputList),
    Doctor(ManageProjectsInputDoctor),
    Repair(ManageProjectsInputRepair),
    ResetRuntimeResetMinimal(ManageProjectsInputResetRuntimeResetMinimal),
    Create(ManageProjectsInputCreate),
    SetWorkingDirs(ManageProjectsInputSetWorkingDirs),
    InspectRepository(ManageProjectsInputInspectRepository),
    InitializeRepository(ManageProjectsInputInitializeRepository),
    Materialize(ManageProjectsInputMaterialize),
    ListRemoteRepositories(ManageProjectsInputListRemoteRepositories),
    CloneRepository(ManageProjectsInputCloneRepository),
    FetchRepository(ManageProjectsInputFetchRepository),
    PullRepository(ManageProjectsInputPullRepository),
    Delete(ManageProjectsInputDelete),
    Plan(ManageProjectsInputPlan),
    RepositorySyncStatus(ManageProjectsInputRepositorySyncStatus),
}

impl ManageProjectsInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageProjectsInput::List(inner) => inner.validate(),
            ManageProjectsInput::Doctor(inner) => inner.validate(),
            ManageProjectsInput::Repair(inner) => inner.validate(),
            ManageProjectsInput::ResetRuntimeResetMinimal(inner) => inner.validate(),
            ManageProjectsInput::Create(inner) => inner.validate(),
            ManageProjectsInput::SetWorkingDirs(inner) => inner.validate(),
            ManageProjectsInput::InspectRepository(inner) => inner.validate(),
            ManageProjectsInput::InitializeRepository(inner) => inner.validate(),
            ManageProjectsInput::Materialize(inner) => inner.validate(),
            ManageProjectsInput::ListRemoteRepositories(inner) => inner.validate(),
            ManageProjectsInput::CloneRepository(inner) => inner.validate(),
            ManageProjectsInput::FetchRepository(inner) => inner.validate(),
            ManageProjectsInput::PullRepository(inner) => inner.validate(),
            ManageProjectsInput::Delete(inner) => inner.validate(),
            ManageProjectsInput::Plan(inner) => inner.validate(),
            ManageProjectsInput::RepositorySyncStatus(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputProjectListBrowser {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<String>,
    pub supported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputProjectListKind {
    #[default]
    #[serde(rename = "project_list")]
    ProjectList,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputProjectListProjectsItem {
    pub name: String,
    pub visible: bool,
    pub working_dirs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputProjectList {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<ManageProjectsOutputProjectListBrowser>,
    pub github_credential_configured: bool,
    pub kind: ManageProjectsOutputProjectListKind,
    pub projects: Vec<ManageProjectsOutputProjectListProjectsItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_root: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRemoteRepositoryListKind {
    #[default]
    #[serde(rename = "remote_repository_list")]
    RemoteRepositoryList,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputRemoteRepositoryListRepositoriesItem {
    pub archived: bool,
    pub default_branch: String,
    pub full_name: String,
    pub name: String,
    pub private: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputRemoteRepositoryList {
    pub has_more: bool,
    pub kind: ManageProjectsOutputRemoteRepositoryListKind,
    pub page: i64,
    pub per_page: i64,
    pub repositories: Vec<ManageProjectsOutputRemoteRepositoryListRepositoriesItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRepositoryInspectionKind {
    #[default]
    #[serde(rename = "repository_inspection")]
    RepositoryInspection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputRepositoryInspection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub kind: ManageProjectsOutputRepositoryInspectionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub repository: String,
    pub suggested_project: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRepositoryOperationKind {
    #[default]
    #[serde(rename = "repository_operation")]
    RepositoryOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRepositoryOperationOperation {
    #[default]
    #[serde(rename = "clone")]
    Clone,
    #[serde(rename = "fetch")]
    Fetch,
    #[serde(rename = "pull")]
    Pull,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputRepositoryOperation {
    pub github_repository: String,
    pub kind: ManageProjectsOutputRepositoryOperationKind,
    pub operation: ManageProjectsOutputRepositoryOperationOperation,
    pub project: String,
    pub repository: String,
    pub reused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRecoveryReportKind {
    #[default]
    #[serde(rename = "recovery_report")]
    RecoveryReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputRecoveryReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    pub bom: bool,
    pub changed: bool,
    pub config_valid: bool,
    pub issues: Vec<String>,
    pub json_valid: bool,
    pub kind: ManageProjectsOutputRecoveryReportKind,
    pub runtime_exists: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputMutationKind {
    #[default]
    #[serde(rename = "mutation")]
    Mutation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputMutation {
    pub changed: LiteralTrue,
    pub kind: ManageProjectsOutputMutationKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputPlanSnapshotKind {
    #[default]
    #[serde(rename = "plan_snapshot")]
    PlanSnapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputPlanSnapshotPlansItem {
    pub id: String,
    pub label: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputPlanSnapshot {
    pub exists: bool,
    pub kind: ManageProjectsOutputPlanSnapshotKind,
    pub plans: Vec<ManageProjectsOutputPlanSnapshotPlansItem>,
    pub project: String,
    pub revision: String,
    pub selected: String,
    pub tasks: Vec<JsonObject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRepositorySyncStatusKind {
    #[default]
    #[serde(rename = "repository_sync_status")]
    RepositorySyncStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputRepositorySyncStatusState {
    #[default]
    #[serde(rename = "missing")]
    Missing,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "behind")]
    Behind,
    #[serde(rename = "blocked")]
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputRepositorySyncStatus {
    pub active_operations: bool,
    pub ahead: Option<i64>,
    pub behind: Option<i64>,
    pub branch: Option<String>,
    pub canonical_origin: Option<String>,
    pub dirty: bool,
    pub kind: ManageProjectsOutputRepositorySyncStatusKind,
    pub lease_held: bool,
    pub project: Option<String>,
    pub reason: String,
    pub repository: Option<String>,
    pub state: ManageProjectsOutputRepositorySyncStatusState,
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageProjectsOutput {
    ProjectList(ManageProjectsOutputProjectList),
    RemoteRepositoryList(ManageProjectsOutputRemoteRepositoryList),
    RepositoryInspection(ManageProjectsOutputRepositoryInspection),
    RepositoryOperation(ManageProjectsOutputRepositoryOperation),
    RecoveryReport(ManageProjectsOutputRecoveryReport),
    Mutation(ManageProjectsOutputMutation),
    PlanSnapshot(ManageProjectsOutputPlanSnapshot),
    RepositorySyncStatus(ManageProjectsOutputRepositorySyncStatus),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageRunnersInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersInputList {
    pub action: ManageRunnersInputListAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageRunnersInputDiagnoseRunnerAction {
    #[default]
    #[serde(rename = "diagnose_runner")]
    DiagnoseRunner,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersInputDiagnoseRunner {
    pub action: ManageRunnersInputDiagnoseRunnerAction,
    pub runner: String,
}

impl ManageRunnersInputDiagnoseRunner {
    pub fn validate(&self) -> Result<(), String> {
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageRunnersInput {
    List(ManageRunnersInputList),
    DiagnoseRunner(ManageRunnersInputDiagnoseRunner),
}

impl ManageRunnersInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageRunnersInput::List(_) => Ok(()),
            ManageRunnersInput::DiagnoseRunner(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersOutputVariant1RunnersItem {
    pub origin: String,
    pub slug: String,
}

impl ManageRunnersOutputVariant1RunnersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.origin.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "origin"));
        }
        if self.slug.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "slug"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersOutputVariant1 {
    pub runners: Vec<ManageRunnersOutputVariant1RunnersItem>,
}

impl ManageRunnersOutputVariant1 {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.runners.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageRunnersOutputRunnerDiagnosisFailureLayer {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(rename = "transport")]
    Transport,
    #[serde(rename = "runner_process")]
    RunnerProcess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageRunnersOutputRunnerDiagnosisKind {
    #[default]
    #[serde(rename = "runner_diagnosis")]
    RunnerDiagnosis,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersOutputRunnerDiagnosisProbe {
    pub cause: Option<String>,
    pub http_status: Option<i64>,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersOutputRunnerDiagnosisRecoveryCommands {
    pub linux_systemd: Vec<String>,
    pub termux: Vec<String>,
}

impl ManageRunnersOutputRunnerDiagnosisRecoveryCommands {
    pub fn validate(&self) -> Result<(), String> {
        if self.linux_systemd.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "linux_systemd"));
        }
        if self.termux.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "termux"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersOutputRunnerDiagnosis {
    pub connections: Vec<JsonObject>,
    pub failure_layer: ManageRunnersOutputRunnerDiagnosisFailureLayer,
    pub kind: ManageRunnersOutputRunnerDiagnosisKind,
    pub probe: ManageRunnersOutputRunnerDiagnosisProbe,
    pub reachable: bool,
    pub recovery_commands: ManageRunnersOutputRunnerDiagnosisRecoveryCommands,
    pub runner: String,
    pub summary: String,
    pub tunnel: JsonObject,
}

impl ManageRunnersOutputRunnerDiagnosis {
    pub fn validate(&self) -> Result<(), String> {
        self.recovery_commands.validate()?;
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.summary.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "summary"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
#[serde(untagged)]
pub enum ManageRunnersOutput {
    Variant1(ManageRunnersOutputVariant1),
    RunnerDiagnosis(ManageRunnersOutputRunnerDiagnosis),
}

impl ManageRunnersOutput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageRunnersOutput::Variant1(inner) => inner.validate(),
            ManageRunnersOutput::RunnerDiagnosis(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SetExecutionEnvironmentInputTargetVariant1Kind {
    #[default]
    #[serde(rename = "machine_default")]
    MachineDefault,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetExecutionEnvironmentInputTargetVariant1 {
    pub kind: SetExecutionEnvironmentInputTargetVariant1Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SetExecutionEnvironmentInputTargetVariant2Kind {
    #[default]
    #[serde(rename = "native")]
    Native,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetExecutionEnvironmentInputTargetVariant2 {
    pub kind: SetExecutionEnvironmentInputTargetVariant2Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SetExecutionEnvironmentInputTargetVariant3Kind {
    #[default]
    #[serde(rename = "wsl")]
    Wsl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetExecutionEnvironmentInputTargetVariant3 {
    pub distribution: String,
    pub kind: SetExecutionEnvironmentInputTargetVariant3Kind,
}

impl SetExecutionEnvironmentInputTargetVariant3 {
    pub fn validate(&self) -> Result<(), String> {
        if self.distribution.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "distribution"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SetExecutionEnvironmentInputTarget {
    Variant1(SetExecutionEnvironmentInputTargetVariant1),
    Variant2(SetExecutionEnvironmentInputTargetVariant2),
    Variant3(SetExecutionEnvironmentInputTargetVariant3),
}

impl SetExecutionEnvironmentInputTarget {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            SetExecutionEnvironmentInputTarget::Variant1(_) => Ok(()),
            SetExecutionEnvironmentInputTarget::Variant2(_) => Ok(()),
            SetExecutionEnvironmentInputTarget::Variant3(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetExecutionEnvironmentInput {
    pub owner_requested: LiteralTrue,
    pub session_ref: String,
    pub target: SetExecutionEnvironmentInputTarget,
}

impl SetExecutionEnvironmentInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.session_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_ref"
            ));
        }
        self.target.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionInput {
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl StartSessionInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if let Some(value0) = self.session_ref.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_ref"
            ));
        }
        if let Some(value0) = self.title.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "title"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputCapabilityDirectoryCardsItemName {
    #[default]
    #[serde(rename = "browser")]
    Browser,
    #[serde(rename = "code_graph")]
    CodeGraph,
    #[serde(rename = "tasks")]
    Tasks,
    #[serde(rename = "language_intelligence")]
    LanguageIntelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputCapabilityDirectoryCardsItemState {
    #[default]
    #[serde(rename = "disabled")]
    Disabled,
    #[serde(rename = "not_started")]
    NotStarted,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "unavailable")]
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionOutputCapabilityDirectoryCardsItem {
    pub name: StartSessionOutputCapabilityDirectoryCardsItemName,
    pub query: String,
    pub state: StartSessionOutputCapabilityDirectoryCardsItemState,
}

impl StartSessionOutputCapabilityDirectoryCardsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.query.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "query"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputCapabilityDirectoryDiscoveryTool {
    #[default]
    #[serde(rename = "find_capabilities")]
    FindCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputCapabilityDirectoryInvokeTool {
    #[default]
    #[serde(rename = "call_session_tool")]
    CallSessionTool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputCapabilityDirectoryOperationTool {
    #[default]
    #[serde(rename = "manage_operation")]
    ManageOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputCapabilityDirectoryResumeTool {
    #[default]
    #[serde(rename = "read_continuity")]
    ReadContinuity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionOutputCapabilityDirectory {
    pub cards: Vec<StartSessionOutputCapabilityDirectoryCardsItem>,
    pub catalog_revision: String,
    pub discovery_tool: StartSessionOutputCapabilityDirectoryDiscoveryTool,
    pub invoke_tool: StartSessionOutputCapabilityDirectoryInvokeTool,
    pub mcp_tools: i64,
    pub native_tools: i64,
    pub operation_tool: StartSessionOutputCapabilityDirectoryOperationTool,
    pub resume_tool: StartSessionOutputCapabilityDirectoryResumeTool,
    pub skills: i64,
}

impl StartSessionOutputCapabilityDirectory {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.cards.iter() {
            item0.validate()?;
        }
        if self.catalog_revision.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "catalog_revision"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputContinuityCheckpointState {
    #[default]
    #[serde(rename = "fresh")]
    Fresh,
    #[serde(rename = "stale")]
    Stale,
    #[serde(rename = "missing")]
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionOutputContinuity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_refs: Option<Vec<JsonObject>>,
    pub bootstrap_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_state: Option<StartSessionOutputContinuityCheckpointState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_milestones: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_task: Option<JsonObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decisions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub do_not_repeat: Option<Vec<String>>,
    pub next_action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operations: Option<Vec<JsonObject>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_jobs: Option<Vec<JsonObject>>,
    pub suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresolved_items: Option<Vec<String>>,
}

impl StartSessionOutputContinuity {
    pub fn validate(&self) -> Result<(), String> {
        if self.bootstrap_revision.chars().count() < 64 {
            return Err(format!(
                "{} must have at least 64 character(s)",
                "bootstrap_revision"
            ));
        }
        if let Some(value0) = self.cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "cursor"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputExecutionEnvironmentVariant1Kind {
    #[default]
    #[serde(rename = "native")]
    Native,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionOutputExecutionEnvironmentVariant1 {
    pub kind: StartSessionOutputExecutionEnvironmentVariant1Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartSessionOutputExecutionEnvironmentVariant2Kind {
    #[default]
    #[serde(rename = "wsl")]
    Wsl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionOutputExecutionEnvironmentVariant2 {
    pub distribution: String,
    pub kind: StartSessionOutputExecutionEnvironmentVariant2Kind,
    pub repository: String,
}

impl StartSessionOutputExecutionEnvironmentVariant2 {
    pub fn validate(&self) -> Result<(), String> {
        if self.distribution.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "distribution"
            ));
        }
        if self.repository.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StartSessionOutputExecutionEnvironment {
    Variant1(StartSessionOutputExecutionEnvironmentVariant1),
    Variant2(StartSessionOutputExecutionEnvironmentVariant2),
}

impl StartSessionOutputExecutionEnvironment {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            StartSessionOutputExecutionEnvironment::Variant1(_) => Ok(()),
            StartSessionOutputExecutionEnvironment::Variant2(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionOutput {
    pub activity_session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_warning: Option<String>,
    pub capability_directory: StartSessionOutputCapabilityDirectory,
    pub continuity: StartSessionOutputContinuity,
    pub execution_environment: StartSessionOutputExecutionEnvironment,
    pub execution_label: String,
    pub instructions: String,
    pub project: String,
    pub repository: String,
    pub session_ref: String,
    pub title: String,
}

impl StartSessionOutput {
    pub fn validate(&self) -> Result<(), String> {
        if self.activity_session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "activity_session_id"
            ));
        }
        self.capability_directory.validate()?;
        self.continuity.validate()?;
        self.execution_environment.validate()?;
        if self.execution_label.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "execution_label"
            ));
        }
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if self.repository.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        if self.session_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_ref"
            ));
        }
        if self.title.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "title"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CloseRepositoryInputOutcome {
    #[default]
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "completed_open")]
    CompletedOpen,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "interrupted")]
    Interrupted,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryInput {
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<CloseRepositoryInputOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryOutput {
    pub closed: LiteralTrue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInput {
    pub arguments: JsonObject,
    pub lease: String,
    pub tool: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryInput {
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl OpenRepositoryInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputSkillsItem {
    pub description: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputToolsItem {
    #[serde(rename = "_meta", default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<JsonObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotations: Option<JsonObject>,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icons: Option<Vec<JsonObject>>,
    #[serde(rename = "inputSchema")]
    pub input_schema: JsonObject,
    pub name: String,
    #[serde(
        rename = "outputSchema",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub output_schema: Option<JsonObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutput {
    pub instructions: String,
    pub lease: String,
    pub project: String,
    pub repository: String,
    pub skills: Vec<OpenRepositoryOutputSkillsItem>,
    pub tools: Vec<OpenRepositoryOutputToolsItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionInputRunAction {
    #[default]
    #[serde(rename = "run")]
    Run,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputRun {
    pub action: ManageExecutionInputRunAction,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<i64>,
}

impl ManageExecutionInputRun {
    pub fn validate(&self) -> Result<(), String> {
        if self.command.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "command"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionInputStatusAction {
    #[default]
    #[serde(rename = "status")]
    Status,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputStatus {
    pub action: ManageExecutionInputStatusAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionInputOutputAction {
    #[default]
    #[serde(rename = "output")]
    Output,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputOutput {
    pub action: ManageExecutionInputOutputAction,
    pub job_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
}

impl ManageExecutionInputOutput {
    pub fn validate(&self) -> Result<(), String> {
        if self.job_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "job_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionInputStopAction {
    #[default]
    #[serde(rename = "stop")]
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputStop {
    pub action: ManageExecutionInputStopAction,
    pub job_id: String,
}

impl ManageExecutionInputStop {
    pub fn validate(&self) -> Result<(), String> {
        if self.job_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "job_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageExecutionInput {
    Run(ManageExecutionInputRun),
    Status(ManageExecutionInputStatus),
    Output(ManageExecutionInputOutput),
    Stop(ManageExecutionInputStop),
}

impl ManageExecutionInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageExecutionInput::Run(inner) => inner.validate(),
            ManageExecutionInput::Status(_) => Ok(()),
            ManageExecutionInput::Output(inner) => inner.validate(),
            ManageExecutionInput::Stop(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputJobsJobsItemState {
    #[default]
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "interrupted")]
    Interrupted,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputJobsJobsItem {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    pub job_id: String,
    pub pid: i64,
    pub started_at: i64,
    pub state: ManageExecutionOutputJobsJobsItemState,
    pub stderr_tail: String,
    pub stdout_tail: String,
}

impl ManageExecutionOutputJobsJobsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.job_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "job_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputJobsState {
    #[default]
    #[serde(rename = "jobs")]
    Jobs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputJobs {
    pub jobs: Vec<ManageExecutionOutputJobsJobsItem>,
    pub state: ManageExecutionOutputJobsState,
}

impl ManageExecutionOutputJobs {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.jobs.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputRunningJobState {
    #[default]
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "interrupted")]
    Interrupted,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputRunningJob {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    pub job_id: String,
    pub pid: i64,
    pub started_at: i64,
    pub state: ManageExecutionOutputRunningJobState,
    pub stderr_tail: String,
    pub stdout_tail: String,
}

impl ManageExecutionOutputRunningJob {
    pub fn validate(&self) -> Result<(), String> {
        if self.job_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "job_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputRunningState {
    #[default]
    #[serde(rename = "running")]
    Running,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputRunning {
    pub job: ManageExecutionOutputRunningJob,
    pub operation_ref: String,
    pub state: ManageExecutionOutputRunningState,
}

impl ManageExecutionOutputRunning {
    pub fn validate(&self) -> Result<(), String> {
        self.job.validate()?;
        if self.operation_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "operation_ref"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputCompleteClassification {
    #[default]
    #[serde(rename = "managed_execution_success")]
    ManagedExecutionSuccess,
    #[serde(rename = "source_build_failure")]
    SourceBuildFailure,
    #[serde(rename = "managed_execution_interrupted")]
    ManagedExecutionInterrupted,
    #[serde(rename = "managed_execution_unknown")]
    ManagedExecutionUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputCompleteJobState {
    #[default]
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "interrupted")]
    Interrupted,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputCompleteJob {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    pub job_id: String,
    pub pid: i64,
    pub started_at: i64,
    pub state: ManageExecutionOutputCompleteJobState,
    pub stderr_tail: String,
    pub stdout_tail: String,
}

impl ManageExecutionOutputCompleteJob {
    pub fn validate(&self) -> Result<(), String> {
        if self.job_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "job_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputCompleteState {
    #[default]
    #[serde(rename = "complete")]
    Complete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputComplete {
    pub classification: ManageExecutionOutputCompleteClassification,
    pub job: ManageExecutionOutputCompleteJob,
    pub result: JsonObject,
    pub state: ManageExecutionOutputCompleteState,
}

impl ManageExecutionOutputComplete {
    pub fn validate(&self) -> Result<(), String> {
        self.job.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionOutputOutputState {
    #[default]
    #[serde(rename = "output")]
    Output,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionOutputOutput {
    pub done: bool,
    pub job_id: String,
    pub next_offset: i64,
    pub offset: i64,
    pub output: String,
    pub state: ManageExecutionOutputOutputState,
}

impl ManageExecutionOutputOutput {
    pub fn validate(&self) -> Result<(), String> {
        if self.job_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "job_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageExecutionOutput {
    Jobs(ManageExecutionOutputJobs),
    Running(ManageExecutionOutputRunning),
    Complete(ManageExecutionOutputComplete),
    Output(ManageExecutionOutputOutput),
}

impl ManageExecutionOutput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageExecutionOutput::Jobs(inner) => inner.validate(),
            ManageExecutionOutput::Running(inner) => inner.validate(),
            ManageExecutionOutput::Complete(inner) => inner.validate(),
            ManageExecutionOutput::Output(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageOperationInputAction {
    #[default]
    #[serde(rename = "status")]
    Status,
    #[serde(rename = "output")]
    Output,
    #[serde(rename = "cancel")]
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageOperationInput {
    pub action: ManageOperationInputAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
    pub operation_ref: String,
}

impl ManageOperationInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.operation_ref.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "operation_ref"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadContinuityInput {
    pub cursor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
}

impl ReadContinuityInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.cursor.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "cursor"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadContinuityOutputItemsItem {
    pub checkpoint_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covers_through: Option<i64>,
    pub created_at: i64,
    pub sequence: i64,
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_revisions: Option<JsonObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub text: String,
}

impl ReadContinuityOutputItemsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.checkpoint_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "checkpoint_id"
            ));
        }
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadContinuityOutput {
    pub bootstrap_revision: String,
    pub complete: bool,
    pub items: Vec<ReadContinuityOutputItemsItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

impl ReadContinuityOutput {
    pub fn validate(&self) -> Result<(), String> {
        if self.bootstrap_revision.chars().count() < 64 {
            return Err(format!(
                "{} must have at least 64 character(s)",
                "bootstrap_revision"
            ));
        }
        for item0 in self.items.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputList {
    pub action: ManageSkillsInputListAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputImportAction {
    #[default]
    #[serde(rename = "import")]
    Import,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputImport {
    pub action: ManageSkillsInputImportAction,
    pub name: String,
    pub source_path: String,
    pub source_url: String,
    pub version: String,
}

impl ManageSkillsInputImport {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.source_path.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_path"
            ));
        }
        if self.source_url.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_url"
            ));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputInstallAction {
    #[default]
    #[serde(rename = "install")]
    Install,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputInstall {
    pub action: ManageSkillsInputInstallAction,
    pub name: String,
    pub source_path: String,
    pub source_url: String,
    pub version: String,
}

impl ManageSkillsInputInstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.source_path.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_path"
            ));
        }
        if self.source_url.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_url"
            ));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputUpdateAction {
    #[default]
    #[serde(rename = "update")]
    Update,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputUpdate {
    pub action: ManageSkillsInputUpdateAction,
    pub name: String,
    pub source_path: String,
    pub source_url: String,
    pub version: String,
}

impl ManageSkillsInputUpdate {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.source_path.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_path"
            ));
        }
        if self.source_url.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_url"
            ));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputEnableAction {
    #[default]
    #[serde(rename = "enable")]
    Enable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputEnable {
    pub action: ManageSkillsInputEnableAction,
    pub name: String,
}

impl ManageSkillsInputEnable {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputDisableAction {
    #[default]
    #[serde(rename = "disable")]
    Disable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputDisable {
    pub action: ManageSkillsInputDisableAction,
    pub name: String,
}

impl ManageSkillsInputDisable {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputSetDefaultAction {
    #[default]
    #[serde(rename = "set-default")]
    SetDefault,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputSetDefault {
    pub action: ManageSkillsInputSetDefaultAction,
    pub enabled: bool,
    pub name: String,
}

impl ManageSkillsInputSetDefault {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputUninstallAction {
    #[default]
    #[serde(rename = "uninstall")]
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputUninstall {
    pub action: ManageSkillsInputUninstallAction,
    pub name: String,
}

impl ManageSkillsInputUninstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputBaselineAction {
    #[default]
    #[serde(rename = "baseline")]
    Baseline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputBaseline {
    pub action: ManageSkillsInputBaselineAction,
    pub names: Vec<String>,
}

impl ManageSkillsInputBaseline {
    pub fn validate(&self) -> Result<(), String> {
        if self.names.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "names"));
        }
        for item0 in self.names.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "names"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputPreflightAction {
    #[default]
    #[serde(rename = "preflight")]
    Preflight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputPreflight {
    pub action: ManageSkillsInputPreflightAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageSkillsInput {
    List(ManageSkillsInputList),
    Import(ManageSkillsInputImport),
    Install(ManageSkillsInputInstall),
    Update(ManageSkillsInputUpdate),
    Enable(ManageSkillsInputEnable),
    Disable(ManageSkillsInputDisable),
    SetDefault(ManageSkillsInputSetDefault),
    Uninstall(ManageSkillsInputUninstall),
    Baseline(ManageSkillsInputBaseline),
    Preflight(ManageSkillsInputPreflight),
}

impl ManageSkillsInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageSkillsInput::List(_) => Ok(()),
            ManageSkillsInput::Import(inner) => inner.validate(),
            ManageSkillsInput::Install(inner) => inner.validate(),
            ManageSkillsInput::Update(inner) => inner.validate(),
            ManageSkillsInput::Enable(inner) => inner.validate(),
            ManageSkillsInput::Disable(inner) => inner.validate(),
            ManageSkillsInput::SetDefault(inner) => inner.validate(),
            ManageSkillsInput::Uninstall(inner) => inner.validate(),
            ManageSkillsInput::Baseline(inner) => inner.validate(),
            ManageSkillsInput::Preflight(_) => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemAllowedActionsItem {
    #[default]
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "set-default")]
    SetDefault,
    #[serde(rename = "uninstall")]
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemBlockedActionsItemAction {
    #[default]
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "set-default")]
    SetDefault,
    #[serde(rename = "uninstall")]
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant1SkillsItemBlockedActionsItem {
    pub action: ManageSkillsOutputVariant1SkillsItemBlockedActionsItemAction,
    pub reason: String,
}

impl ManageSkillsOutputVariant1SkillsItemBlockedActionsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.reason.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "reason"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemLifecycleClass {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "core")]
    Core,
    #[serde(rename = "unmanaged")]
    Unmanaged,
    #[serde(rename = "imported")]
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemProvenanceKind {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "unmanaged")]
    Unmanaged,
    #[serde(rename = "declared")]
    Declared,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant1SkillsItemProvenance {
    pub kind: ManageSkillsOutputVariant1SkillsItemProvenanceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant1SkillsItem {
    pub allowed_actions: Vec<ManageSkillsOutputVariant1SkillsItemAllowedActionsItem>,
    pub baseline: bool,
    pub blocked_actions: Vec<ManageSkillsOutputVariant1SkillsItemBlockedActionsItem>,
    pub configured_for_project: bool,
    pub default_for_new_projects: bool,
    pub dependency_complete: bool,
    pub enabled: bool,
    pub installed: bool,
    pub lifecycle_class: ManageSkillsOutputVariant1SkillsItemLifecycleClass,
    pub name: String,
    pub origin: JsonObject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_path: Option<String>,
    pub provenance: ManageSkillsOutputVariant1SkillsItemProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl ManageSkillsOutputVariant1SkillsItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.blocked_actions.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant1 {
    pub membership_effect: String,
    pub skills: Vec<ManageSkillsOutputVariant1SkillsItem>,
}

impl ManageSkillsOutputVariant1 {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.skills.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant2 {
    pub name: String,
    pub sha256: String,
    pub source_url: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant3 {
    pub changed: bool,
    pub membership_effect: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant4 {
    pub capabilities: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageSkillsOutput {
    Variant1(ManageSkillsOutputVariant1),
    Variant2(ManageSkillsOutputVariant2),
    Variant3(ManageSkillsOutputVariant3),
    Variant4(ManageSkillsOutputVariant4),
}

impl ManageSkillsOutput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageSkillsOutput::Variant1(inner) => inner.validate(),
            ManageSkillsOutput::Variant2(_) => Ok(()),
            ManageSkillsOutput::Variant3(_) => Ok(()),
            ManageSkillsOutput::Variant4(_) => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerActivityIdentity {
    pub contract_version: i64,
    pub current: Option<String>,
    pub project: String,
    pub repository: String,
    pub revision: String,
    pub selected: Option<String>,
}

impl OwnerActivityIdentity {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.current.as_ref() {
            if value0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "current"));
            }
        }
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if self.repository.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        if self.revision.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "revision"));
        }
        if let Some(value0) = self.selected.as_ref() {
            if value0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "selected"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemAllowedActionsItem {
    #[default]
    #[serde(rename = "test")]
    Test,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemBlockedActionsItemAction {
    #[default]
    #[serde(rename = "test")]
    Test,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "set-default")]
    SetDefault,
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseMcpServersItemBlockedActionsItem {
    pub action: OwnerCapabilitiesResponseMcpServersItemBlockedActionsItemAction,
    pub reason: String,
}

impl OwnerCapabilitiesResponseMcpServersItemBlockedActionsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.reason.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "reason"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseMcpServersItemConfigurationEnvironmentCredentialRefsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilitiesResponseMcpServersItemConfigurationEnvironmentCredentialRefsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.credential.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "credential"
            ));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialRefsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialRefsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.credential.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "credential"
            ));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseMcpServersItemConfiguration {
    pub argument_count: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub environment_credential_refs:
        Vec<OwnerCapabilitiesResponseMcpServersItemConfigurationEnvironmentCredentialRefsItem>,
    pub environment_names: Vec<String>,
    pub http_header_credential_refs:
        Vec<OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialRefsItem>,
    pub http_header_names: Vec<String>,
    pub tool_filter: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl OwnerCapabilitiesResponseMcpServersItemConfiguration {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.environment_credential_refs.iter() {
            item0.validate()?;
        }
        for item0 in self.environment_names.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "environment_names"
                ));
            }
        }
        for item0 in self.http_header_credential_refs.iter() {
            item0.validate()?;
        }
        for item0 in self.http_header_names.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "http_header_names"
                ));
            }
        }
        for item0 in self.tool_filter.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "tool_filter"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemExecutionBinding {
    #[default]
    #[serde(rename = "repository")]
    Repository,
    #[serde(rename = "host")]
    Host,
    #[serde(rename = "remote")]
    Remote,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemLifecycleClass {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "unmanaged")]
    Unmanaged,
    #[serde(rename = "missing")]
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemReadinessKind {
    #[default]
    #[serde(rename = "verified")]
    Verified,
    #[serde(rename = "not-probed")]
    NotProbed,
    #[serde(rename = "not-applicable")]
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemTransport {
    #[default]
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "http")]
    Http,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseMcpServersItem {
    pub active_in_current_lease: Option<bool>,
    pub active_projects: Vec<String>,
    pub allowed_actions: Vec<OwnerCapabilitiesResponseMcpServersItemAllowedActionsItem>,
    pub binding_explicit: bool,
    pub blocked_actions: Vec<OwnerCapabilitiesResponseMcpServersItemBlockedActionsItem>,
    pub configuration: OwnerCapabilitiesResponseMcpServersItemConfiguration,
    pub configured_on_runner: bool,
    pub enabled: bool,
    pub execution_binding: OwnerCapabilitiesResponseMcpServersItemExecutionBinding,
    pub lifecycle_class: OwnerCapabilitiesResponseMcpServersItemLifecycleClass,
    pub name: String,
    pub projects: Vec<String>,
    pub readiness_kind: OwnerCapabilitiesResponseMcpServersItemReadinessKind,
    pub readiness_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
    pub transport: OwnerCapabilitiesResponseMcpServersItemTransport,
}

impl OwnerCapabilitiesResponseMcpServersItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.active_projects.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "active_projects"
                ));
            }
        }
        for item0 in self.blocked_actions.iter() {
            item0.validate()?;
        }
        self.configuration.validate()?;
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        for item0 in self.projects.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "projects"));
            }
        }
        if self.readiness_state.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "readiness_state"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseSkillsItemAllowedActionsItem {
    #[default]
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "set-default")]
    SetDefault,
    #[serde(rename = "uninstall")]
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseSkillsItemBlockedActionsItemAction {
    #[default]
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "set-default")]
    SetDefault,
    #[serde(rename = "uninstall")]
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseSkillsItemBlockedActionsItem {
    pub action: OwnerCapabilitiesResponseSkillsItemBlockedActionsItemAction,
    pub reason: String,
}

impl OwnerCapabilitiesResponseSkillsItemBlockedActionsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.reason.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "reason"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseSkillsItemLifecycleClass {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "core")]
    Core,
    #[serde(rename = "unmanaged")]
    Unmanaged,
    #[serde(rename = "imported")]
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseSkillsItemProvenanceKind {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "unmanaged")]
    Unmanaged,
    #[serde(rename = "declared")]
    Declared,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseSkillsItemProvenance {
    pub kind: OwnerCapabilitiesResponseSkillsItemProvenanceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseSkillsItem {
    pub active_in_current_lease: Option<bool>,
    pub active_projects: Vec<String>,
    pub allowed_actions: Vec<OwnerCapabilitiesResponseSkillsItemAllowedActionsItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_actions: Option<Vec<OwnerCapabilitiesResponseSkillsItemBlockedActionsItem>>,
    pub configured_for_project: bool,
    pub default_for_new_projects: bool,
    pub dependency_complete: bool,
    pub installed: bool,
    pub lifecycle_class: OwnerCapabilitiesResponseSkillsItemLifecycleClass,
    pub name: String,
    pub projects: Vec<String>,
    pub provenance: OwnerCapabilitiesResponseSkillsItemProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl OwnerCapabilitiesResponseSkillsItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.active_projects.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "active_projects"
                ));
            }
        }
        if let Some(value0) = self.blocked_actions.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        for item0 in self.projects.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "projects"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponse {
    pub lease_active: bool,
    pub mcp_servers: Vec<OwnerCapabilitiesResponseMcpServersItem>,
    pub project: String,
    pub projects: Vec<String>,
    pub skills: Vec<OwnerCapabilitiesResponseSkillsItem>,
}

impl OwnerCapabilitiesResponse {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.mcp_servers.iter() {
            item0.validate()?;
        }
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        for item0 in self.projects.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "projects"));
            }
        }
        for item0 in self.skills.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationInstallAction {
    #[default]
    #[serde(rename = "install")]
    Install,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationInstall {
    pub action: OwnerCapabilityMutationRequestOperationInstallAction,
    pub name: String,
    pub runner_source_path: String,
    pub source_url: String,
    pub version: String,
}

impl OwnerCapabilityMutationRequestOperationInstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.runner_source_path.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "runner_source_path"
            ));
        }
        if self.source_url.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_url"
            ));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationUpdateAction {
    #[default]
    #[serde(rename = "update")]
    Update,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationUpdate {
    pub action: OwnerCapabilityMutationRequestOperationUpdateAction,
    pub name: String,
    pub runner_source_path: String,
    pub source_url: String,
    pub version: String,
}

impl OwnerCapabilityMutationRequestOperationUpdate {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.runner_source_path.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "runner_source_path"
            ));
        }
        if self.source_url.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "source_url"
            ));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationEnableAction {
    #[default]
    #[serde(rename = "enable")]
    Enable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEnable {
    pub action: OwnerCapabilityMutationRequestOperationEnableAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationEnable {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationDisableAction {
    #[default]
    #[serde(rename = "disable")]
    Disable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationDisable {
    pub action: OwnerCapabilityMutationRequestOperationDisableAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationDisable {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationSetDefaultAction {
    #[default]
    #[serde(rename = "set-default")]
    SetDefault,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationSetDefault {
    pub action: OwnerCapabilityMutationRequestOperationSetDefaultAction,
    pub enabled: bool,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationSetDefault {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationUninstallAction {
    #[default]
    #[serde(rename = "uninstall")]
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationUninstall {
    pub action: OwnerCapabilityMutationRequestOperationUninstallAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationUninstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationAddMcpAction {
    #[default]
    #[serde(rename = "add-mcp")]
    AddMcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationAddMcpBinding {
    #[default]
    #[serde(rename = "repository")]
    Repository,
    #[serde(rename = "host")]
    Host,
    #[serde(rename = "remote")]
    Remote,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationAddMcpEnvItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilityMutationRequestOperationAddMcpEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.value.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "value"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationAddMcpEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationAddMcpEnvCredentialsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.credential.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "credential"
            ));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationAddMcpHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationAddMcpHttpHeaderCredentialsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.credential.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "credential"
            ));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationAddMcpHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilityMutationRequestOperationAddMcpHttpHeadersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.value.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "value"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationAddMcpTransport {
    #[default]
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "http")]
    Http,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationAddMcp {
    pub action: OwnerCapabilityMutationRequestOperationAddMcpAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub binding: OwnerCapabilityMutationRequestOperationAddMcpBinding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<OwnerCapabilityMutationRequestOperationAddMcpEnvItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_credentials:
        Option<Vec<OwnerCapabilityMutationRequestOperationAddMcpEnvCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_header_credentials:
        Option<Vec<OwnerCapabilityMutationRequestOperationAddMcpHttpHeaderCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_headers: Option<Vec<OwnerCapabilityMutationRequestOperationAddMcpHttpHeadersItem>>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    pub transport: OwnerCapabilityMutationRequestOperationAddMcpTransport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl OwnerCapabilityMutationRequestOperationAddMcp {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.args.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "args"));
                }
            }
        }
        if let Some(value0) = self.command.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "command"));
        }
        if let Some(value0) = self.env.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.env_credentials.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.http_header_credentials.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.http_headers.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
            }
        }
        if let Some(value0) = self.url.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "url"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationEditMcpAction {
    #[default]
    #[serde(rename = "edit-mcp")]
    EditMcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationEditMcpBinding {
    #[default]
    #[serde(rename = "repository")]
    Repository,
    #[serde(rename = "host")]
    Host,
    #[serde(rename = "remote")]
    Remote,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEditMcpEnvItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilityMutationRequestOperationEditMcpEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.value.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "value"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEditMcpEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationEditMcpEnvCredentialsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.credential.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "credential"
            ));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEditMcpHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationEditMcpHttpHeaderCredentialsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.credential.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "credential"
            ));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEditMcpHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilityMutationRequestOperationEditMcpHttpHeadersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.value.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "value"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationEditMcpTransport {
    #[default]
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "http")]
    Http,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEditMcp {
    pub action: OwnerCapabilityMutationRequestOperationEditMcpAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<OwnerCapabilityMutationRequestOperationEditMcpBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<OwnerCapabilityMutationRequestOperationEditMcpEnvItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_credentials:
        Option<Vec<OwnerCapabilityMutationRequestOperationEditMcpEnvCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_header_credentials:
        Option<Vec<OwnerCapabilityMutationRequestOperationEditMcpHttpHeaderCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_headers: Option<Vec<OwnerCapabilityMutationRequestOperationEditMcpHttpHeadersItem>>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<OwnerCapabilityMutationRequestOperationEditMcpTransport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl OwnerCapabilityMutationRequestOperationEditMcp {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.args.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "args"));
                }
            }
        }
        if let Some(value0) = self.command.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "command"));
        }
        if let Some(value0) = self.env.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.env_credentials.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.http_header_credentials.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.http_headers.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
            }
        }
        if let Some(value0) = self.url.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "url"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationTestMcpAction {
    #[default]
    #[serde(rename = "test-mcp")]
    TestMcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationTestMcp {
    pub action: OwnerCapabilityMutationRequestOperationTestMcpAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationTestMcp {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationEnableMcpAction {
    #[default]
    #[serde(rename = "enable-mcp")]
    EnableMcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationEnableMcp {
    pub action: OwnerCapabilityMutationRequestOperationEnableMcpAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationEnableMcp {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationDisableMcpAction {
    #[default]
    #[serde(rename = "disable-mcp")]
    DisableMcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationDisableMcp {
    pub action: OwnerCapabilityMutationRequestOperationDisableMcpAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationDisableMcp {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationRemoveMcpAction {
    #[default]
    #[serde(rename = "remove-mcp")]
    RemoveMcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationRemoveMcp {
    pub action: OwnerCapabilityMutationRequestOperationRemoveMcpAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationRemoveMcp {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OwnerCapabilityMutationRequestOperation {
    Install(OwnerCapabilityMutationRequestOperationInstall),
    Update(OwnerCapabilityMutationRequestOperationUpdate),
    Enable(OwnerCapabilityMutationRequestOperationEnable),
    Disable(OwnerCapabilityMutationRequestOperationDisable),
    SetDefault(OwnerCapabilityMutationRequestOperationSetDefault),
    Uninstall(OwnerCapabilityMutationRequestOperationUninstall),
    AddMcp(OwnerCapabilityMutationRequestOperationAddMcp),
    EditMcp(OwnerCapabilityMutationRequestOperationEditMcp),
    TestMcp(OwnerCapabilityMutationRequestOperationTestMcp),
    EnableMcp(OwnerCapabilityMutationRequestOperationEnableMcp),
    DisableMcp(OwnerCapabilityMutationRequestOperationDisableMcp),
    RemoveMcp(OwnerCapabilityMutationRequestOperationRemoveMcp),
}

impl OwnerCapabilityMutationRequestOperation {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            OwnerCapabilityMutationRequestOperation::Install(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Update(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Enable(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Disable(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::SetDefault(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Uninstall(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::AddMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::EditMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::TestMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::EnableMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::DisableMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::RemoveMcp(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequest {
    pub operation: OwnerCapabilityMutationRequestOperation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

impl OwnerCapabilityMutationRequest {
    pub fn validate(&self) -> Result<(), String> {
        self.operation.validate()?;
        if let Some(value0) = self.project.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationResponseTestExecutionBinding {
    #[default]
    #[serde(rename = "repository")]
    Repository,
    #[serde(rename = "host")]
    Host,
    #[serde(rename = "remote")]
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationResponseTestState {
    #[default]
    #[serde(rename = "ready")]
    Ready,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationResponseTest {
    pub execution_binding: OwnerCapabilityMutationResponseTestExecutionBinding,
    pub repository_execution_target: String,
    pub state: OwnerCapabilityMutationResponseTestState,
    pub tool_count: i64,
    pub tools: Vec<String>,
}

impl OwnerCapabilityMutationResponseTest {
    pub fn validate(&self) -> Result<(), String> {
        if self.repository_execution_target.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository_execution_target"
            ));
        }
        for item0 in self.tools.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "tools"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationResponse {
    pub changed: bool,
    pub requires_lease_reopen: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<OwnerCapabilityMutationResponseTest>,
}

impl OwnerCapabilityMutationResponse {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.test.as_ref() {
            value0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VersionResponseMcpRevision {
    #[default]
    #[serde(rename = "2026-07-28")]
    V20260728,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VersionResponseReleaseVersion {
    #[default]
    #[serde(rename = "20.5.3")]
    V2053,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionResponse {
    pub contract_sha256: String,
    pub mcp_revision: VersionResponseMcpRevision,
    pub release_version: VersionResponseReleaseVersion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ToolErrorContentCode {
    #[default]
    #[serde(rename = "AmbiguousWorkingDir")]
    AmbiguousWorkingDir,
    #[serde(rename = "ExecutionInProgress")]
    ExecutionInProgress,
    #[serde(rename = "InstallFailed")]
    InstallFailed,
    #[serde(rename = "InternalError")]
    InternalError,
    #[serde(rename = "InvalidConfig")]
    InvalidConfig,
    #[serde(rename = "LeaseInvalid")]
    LeaseInvalid,
    #[serde(rename = "ObservabilityUnavailable")]
    ObservabilityUnavailable,
    #[serde(rename = "ProjectInUse")]
    ProjectInUse,
    #[serde(rename = "ProjectNotFound")]
    ProjectNotFound,
    #[serde(rename = "RepositoryInUse")]
    RepositoryInUse,
    #[serde(rename = "RepositoryNotFound")]
    RepositoryNotFound,
    #[serde(rename = "RunnerNotRegistered")]
    RunnerNotRegistered,
    #[serde(rename = "RunnerUnreachable")]
    RunnerUnreachable,
    #[serde(rename = "SecretRequired")]
    SecretRequired,
    #[serde(rename = "SessionMismatch")]
    SessionMismatch,
    #[serde(rename = "ToolNotFound")]
    ToolNotFound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolErrorContent {
    pub code: ToolErrorContentCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<JsonObject>,
    pub message: String,
}
