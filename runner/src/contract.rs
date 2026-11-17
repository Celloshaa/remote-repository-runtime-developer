// GENERATED FILE — DO NOT EDIT.
// Source: CONTRACT.json
// sha256: 8dbe45fe99423a55b59505c080f5b5d1ba0a12541ee001ba07e1462b6271307f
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
    "8dbe45fe99423a55b59505c080f5b5d1ba0a12541ee001ba07e1462b6271307f";
pub const RELEASE_VERSION: &str = "8.2.0";
pub const MCP_REVISION: &str = "2026-07-28";
pub const GITNEXUS_ACCEPTANCE_RELEASE: &str = "1.6.12";
pub const NODE_BUILD_VERSION: &str = "24.18.1";
pub const RUST_BUILD_VERSION: &str = "1.96.1";
pub const SERVER_NAME: &str = "repository-runtime";
pub const SERVER_INFO_META_KEY: &str = "io.modelcontextprotocol/serverInfo";
pub const SLUG_PATTERN: &str = "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$";
pub const RESULT_TYPE_COMPLETE: &str = "complete";
pub const HEADER_ACCEPT: &str = "Accept";
pub const HEADER_CONTENT_TYPE: &str = "Content-Type";
pub const HEADER_MCP_PROTOCOL_VERSION: &str = "MCP-Protocol-Version";
pub const HEADER_MCP_METHOD: &str = "Mcp-Method";
pub const HEADER_MCP_NAME: &str = "Mcp-Name";
pub const HEADER_MCP_PARAM_LEASE: &str = "Mcp-Param-Lease";
pub const HEADER_MCP_PARAM_RUNNER: &str = "Mcp-Param-Runner";

pub const PUBLIC_TOOL_ORDER: [&str; 12] = [
    "capabilities",
    "runner_memory",
    "manage_projects",
    "manage_artifacts",
    "manage_mcp",
    "manage_workspaces",
    "open_repository",
    "query_history",
    "read_log_item",
    "open_ephemeral_workspace",
    "invoke",
    "close_repository",
];
pub const TOOL_ERROR_CODES: [&str; 18] = [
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
    "RepositoryWorkBusy",
    "RepositoryWorkSuperseded",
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

pub const CAPABILITY_TAXONOMY_JSON: &str = r#"[
  {
    "access": "Use runner_memory directly before opening a repository, or discover/invoke the same runner_memory authority from an open lease when the request depends on this machine.",
    "description": "Verified operational memory bound to one persistent Runner. Search it before machine-specific discovery or trial-and-error; record only stable facts and procedures that prevent future rediscovery.",
    "id": "runner-memory",
    "title": "Runner Memory"
  },
  {
    "access": "Open a repository/workspace, discover chrome-devtools, then use only the Developer-provided page-level Chrome MCP tools. new_page exposes only optional proxy:boolean for network selection: omitted/true uses the Runner-configured canonical proxy policy and protected credentials; false opens that requested page direct. Browser executable/profile/CDP paths and all proxy URL/server/PAC/auth/environment/Chrome configuration are private Runner state and must never be constructed or supplied by the model.",
    "description": "Developer-owned persistent Chrome for UI automation, screenshots, DOM, network and performance inspection. new_page proxy defaults to true; proxy failure is typed and fail-closed with no direct fallback, while direct and proxied pages coexist in isolated contexts without restarting/reconfiguring shared Chrome. Page enumeration/control is Work-Session scoped; close_page can close only a page owned by that Work Session, never the whole browser or another session's/pre-existing tab.",
    "id": "browser",
    "title": "Browser"
  },
  {
    "access": "Open a repository/workspace, then invoke manage_execution.",
    "description": "One durable asynchronous lifecycle for builds, tests, installs, downloads, compilers and internally adapted child MCP Tasks.",
    "id": "execution",
    "title": "Execution"
  },
  {
    "access": "Use manage_terminal for existing Windows consoles; discover terminal tools for Developer PTYs.",
    "description": "Interact with existing Windows Console/ConPTY sessions and Developer-created PTY/REPL sessions without SendKeys or focus injection.",
    "id": "terminals",
    "title": "Terminals"
  },
  {
    "access": "Open a repository/workspace, discover Octofs when needed, then invoke the exact file tool.",
    "description": "Repository/workspace file reading, search and exact edits through the host-native Octofs provider.",
    "id": "files",
    "title": "Files"
  },
  {
    "access": "Open a repository, then discover the specific GitNexus/LSP capability by intent.",
    "description": "Code graph, impact analysis, API shape analysis and language intelligence through GitNexus/LSP capabilities.",
    "id": "code-intelligence",
    "title": "Code Intelligence"
  },
  {
    "access": "Open a repository, then discover Shrimp tools; do not create a parallel task store.",
    "description": "Shrimp is the sole persistent task-state authority for plans, task execution guidance and acceptance verification.",
    "id": "task-authority",
    "title": "Shrimp Task Planning & Authority"
  },
  {
    "access": "Use discover_tools/load_skill inside a lease; manage_skills owns installation and enablement.",
    "description": "Reusable engineering workflows and project-enabled skills with explicit loading and Runner-global lifecycle management.",
    "id": "skills",
    "title": "Skills"
  },
  {
    "access": "Use manage_projects/manage_workspaces before a lease, then open the selected repository or workspace explicitly.",
    "description": "Create, open and inspect registered repositories and durable workspaces while keeping repository lifecycle separate from execution state.",
    "id": "projects-workspaces",
    "title": "Projects & Workspaces"
  },
  {
    "access": "Use manage_mcp for Runner-global provider lifecycle; inside a lease use discover_tools/invoke for exact provider capabilities.",
    "description": "Manage configured MCP providers and external integration capabilities without exposing every child tool eagerly.",
    "id": "integrations-mcp",
    "title": "Integrations & MCP"
  },
  {
    "access": "Use manage_artifacts/manage_credentials/manage_components/onboarding/get_logs as dedicated owner controls.",
    "description": "Owner-scoped portable artifacts, credentials, components, onboarding and Runner observability remain dedicated top-level controls rather than project or task state.",
    "id": "owner-operations",
    "title": "Owner Operations"
  }
]"#;
pub const SERVER_DISCOVER_RESULT_JSON: &str = r#"{
  "_meta": {
    "io.modelcontextprotocol/serverInfo": {
      "name": "repository-runtime",
      "version": "8.2.0"
    }
  },
  "cacheScope": "private",
  "capabilities": {
    "events": {},
    "tools": {}
  },
  "instructions": "Developer is local-first. Start with capabilities. Before machine-specific trial-and-error, search runner_memory on that Runner. Use manage_projects/open_repository, then discover_tools. Long work MUST use manage_execution and retain its operation_ref; manage_execution is the only public asynchronous lifecycle. Browser is Developer-owned: use only page-level chrome-devtools; never supply browser/profile/executable/CDP paths/ports or touch another Work Session's tabs. Windows consoles use manage_terminal; PTYs use terminal tools. Shrimp owns task state; Octofs owns files.",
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
    "description": "A durable managed execution reached a terminal state. Data is a compact host_job reference; read command output through manage_execution output instead of embedding logs in the event.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "operation_ref": {
          "pattern": "^job:[A-Za-z0-9_-]+$",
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
        "project",
        "operation_ref"
      ],
      "type": "object"
    },
    "name": "managed_execution.finished",
    "payloadSchema": {
      "additionalProperties": false,
      "properties": {
        "completed_at": {
          "minimum": 0,
          "type": "integer"
        },
        "exit_code": {
          "type": [
            "integer",
            "null"
          ]
        },
        "job_id": {
          "type": "string"
        },
        "operation_ref": {
          "type": "string"
        },
        "project": {
          "type": "string"
        },
        "result_available": {
          "const": true
        },
        "result_via": {
          "const": "manage_execution output"
        },
        "runner": {
          "type": "string"
        },
        "status": {
          "enum": [
            "completed",
            "failed",
            "timed_out",
            "cancelled",
            "interrupted"
          ],
          "type": "string"
        }
      },
      "required": [
        "runner",
        "project",
        "operation_ref",
        "job_id",
        "status",
        "exit_code",
        "completed_at",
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
    "description": "A Developer asynchronous operation completed successfully. Data is a compact Activity reference; read the operation result through manage_execution instead of embedding it in the event.",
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
          "const": "manage_execution output"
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
          "const": "manage_execution output"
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
    "description": "High-level Developer capability map. Shows the stable capability categories models should know without blind search: Runner Memory, Browser, Execution, Terminals, Files, Code Intelligence, Shrimp Task Planning & Authority, Skills, Projects & Workspaces, Integrations & MCP, and Owner Operations. This is navigation only; detailed child tools remain lazy through discover_tools/invoke.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {},
      "type": "object"
    },
    "name": "capabilities",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "capabilities": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "access": {
                    "type": "string"
                  },
                  "description": {
                    "type": "string"
                  },
                  "id": {
                    "type": "string"
                  },
                  "title": {
                    "type": "string"
                  }
                },
                "required": [
                  "id",
                  "title",
                  "description",
                  "access"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "kind": {
              "const": "developer_capabilities"
            }
          },
          "required": [
            "kind",
            "capabilities"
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Runner Memory is verified operational memory owned by one persistent Runner/machine. Before machine-specific discovery or trial-and-error, search this Runner first. search returns only bounded snippets and metadata; get returns one full record by id. Before recording, search for an existing record and update it when applicable. Record only verified stable machine-specific facts/procedures that prevent future rediscovery; never store transient output, noisy observations, credentials or secrets. Automatic/global memory does not exist: model writes are locked to the selected Runner.",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "runner"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "search"
            },
            "limit": {
              "default": 5,
              "maximum": 10,
              "minimum": 1,
              "type": "integer"
            },
            "query": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "snippet_chars": {
              "default": 320,
              "maximum": 800,
              "minimum": 1,
              "type": "integer"
            }
          },
          "required": [
            "action",
            "runner",
            "query"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "get"
            },
            "id": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "runner",
            "id"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "record-or-update"
            },
            "content": {
              "minLength": 1,
              "type": "string"
            },
            "id": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "tags": {
              "items": {
                "minLength": 1,
                "type": "string"
              },
              "type": "array"
            }
          },
          "required": [
            "action",
            "runner",
            "content",
            "tags"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "forget"
            },
            "id": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "runner",
            "id"
          ],
          "type": "object"
        }
      ],
      "type": "object"
    },
    "name": "runner_memory",
    "outputSchema": {
      "anyOf": [
        {
          "oneOf": [
            {
              "additionalProperties": false,
              "properties": {
                "kind": {
                  "const": "runner_memory_list"
                },
                "memories": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "id": {
                        "type": "string"
                      },
                      "runner": {
                        "type": "string"
                      },
                      "tags": {
                        "items": {
                          "type": "string"
                        },
                        "type": "array"
                      },
                      "updated_at": {
                        "type": "integer"
                      }
                    },
                    "required": [
                      "id",
                      "runner",
                      "tags",
                      "updated_at"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                },
                "runner": {
                  "type": "string"
                }
              },
              "required": [
                "kind",
                "runner",
                "memories"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "kind": {
                  "const": "runner_memory_search"
                },
                "limit": {
                  "type": "integer"
                },
                "memories": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "exact_phrase": {
                        "type": "boolean"
                      },
                      "exact_tags": {
                        "type": "integer"
                      },
                      "id": {
                        "type": "string"
                      },
                      "matched_terms": {
                        "items": {
                          "type": "string"
                        },
                        "type": "array"
                      },
                      "runner": {
                        "type": "string"
                      },
                      "score": {
                        "type": "integer"
                      },
                      "snippet": {
                        "type": "string"
                      },
                      "tags": {
                        "items": {
                          "type": "string"
                        },
                        "type": "array"
                      },
                      "updated_at": {
                        "type": "integer"
                      }
                    },
                    "required": [
                      "id",
                      "runner",
                      "tags",
                      "updated_at",
                      "score",
                      "matched_terms",
                      "exact_phrase",
                      "exact_tags",
                      "snippet"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                },
                "ranking": {
                  "type": "object"
                },
                "runner": {
                  "type": "string"
                },
                "snippet_chars": {
                  "type": "integer"
                },
                "total": {
                  "type": "integer"
                }
              },
              "required": [
                "kind",
                "runner",
                "memories",
                "total"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "memory": {
                  "additionalProperties": false,
                  "properties": {
                    "content": {
                      "type": "string"
                    },
                    "id": {
                      "type": "string"
                    },
                    "runner": {
                      "type": "string"
                    },
                    "tags": {
                      "items": {
                        "type": "string"
                      },
                      "type": "array"
                    },
                    "updated_at": {
                      "type": "integer"
                    }
                  },
                  "required": [
                    "id",
                    "runner",
                    "content",
                    "tags",
                    "updated_at"
                  ],
                  "type": "object"
                }
              },
              "required": [
                "memory"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "forgotten": {
                  "type": "string"
                },
                "runner": {
                  "type": "string"
                }
              },
              "required": [
                "forgotten",
                "runner"
              ],
              "type": "object"
            }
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "List, inspect, create, clone and safely onboard repositories on an explicitly selected username Runner. Public Edge requires runner routing metadata; a managed Runner path may omit it. For a brand-new repository use create with project only; Developer creates one new local folder named by project under the configured repository_root, initializes/publishes it safely, and registers it. To onboard one existing local folder use create with project plus working_dirs containing exactly that folder. To import an existing GitHub repository use clone_repository with owner/repository. For a read-only committed-source research snapshot use create_zip; it delegates to Git archive HEAD so untracked/ignored/generated files and uncommitted WIP are excluded without recursive copying. open_repository is only for repositories already registered by manage_projects; an ExecutionInProgress response means retry the same repository action after the short configuration transition, not switch to an Ephemeral Workspace. inspect_repository and list/list_remote_repositories remain read-only. initialize_repository/fetch_repository/pull_repository are recovery primitives; push_repository is an internal safe lifecycle/handoff publication primitive, not normal UI ceremony. delete removes registration only. repository_sync_status remains read-only handoff evidence. No lifecycle path force-pushes, rewrites history, discards local changes, or auto-commits arbitrary existing WIP.",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "description": "Registered Project name. When working_dirs is omitted this is also the new local folder/GitHub repository name: start and end with a letter or digit and use only letters, digits, dot, underscore or hyphen.",
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "working_dirs": {
              "description": "Optional existing-folder onboarding path. When supplied, provide exactly one existing local folder. Omit this field to create a brand-new repository under configured repository_root.",
              "items": {
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 1,
              "minItems": 1,
              "type": "array"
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
              "const": "set_working_dirs"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "description": "Existing GitHub repository identity in exact owner/repository form. Use create instead when the repository does not already exist remotely.",
              "pattern": "^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$",
              "type": "string"
            },
            "project": {
              "description": "Optional registered Project name. Omit it to derive a collision-safe name from the GitHub repository.",
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "const": "push_repository"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "const": "create_zip"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
                    "pull",
                    "push"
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
                "format": {
                  "const": "zip"
                },
                "kind": {
                  "const": "repository_archive"
                },
                "path": {
                  "type": "string"
                },
                "scope": {
                  "const": "committed HEAD source snapshot"
                }
              },
              "required": [
                "kind",
                "format",
                "path",
                "scope"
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Machine-scoped portable Artifact Inventory. Check this before acquiring Developer-managed artifacts. list/search inspect known artifacts and roots; register records an explicit local file/folder; remove forgets metadata only; index-root remembers a selected portable/media folder and indexes its artifacts/manifest.json when present; consolidate-export copies known artifacts into one movable folder with relative manifest paths and digest deduplication; rebase rebuilds paths after moving that folder. Exact healthy local artifacts are preferred before network acquisition.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "action": {
          "enum": [
            "list",
            "search",
            "register",
            "remove",
            "index-root",
            "consolidate-export",
            "rebase",
            "rebase-relocate"
          ],
          "type": "string"
        },
        "destination": {
          "type": "string"
        },
        "id": {
          "type": "string"
        },
        "package_type": {
          "type": "string"
        },
        "path": {
          "type": "string"
        },
        "provenance": {
          "type": "string"
        },
        "query": {
          "type": "string"
        },
        "root": {
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string"
        },
        "sha256": {
          "type": "string"
        },
        "version": {
          "type": "string"
        }
      },
      "required": [
        "action"
      ],
      "type": "object"
    },
    "name": "manage_artifacts",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": true,
          "properties": {
            "action": {
              "type": "string"
            },
            "artifacts": {
              "items": {
                "type": "object"
              },
              "type": "array"
            },
            "changed": {
              "type": "boolean"
            },
            "kind": {
              "type": "string"
            },
            "manifest": {
              "type": "string"
            },
            "roots": {
              "items": {
                "type": "object"
              },
              "type": "array"
            }
          },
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Manage Runner-global MCP servers. list returns canonical non-secret configuration, provisioning metadata, tool exposure, lifecycle state and backend-derived actions. install provisions an exact npm package/version into Developer-managed storage. register/edit manage owner definitions. test initializes the provider in a selected repository execution context. enable/disable are Runner-global for new leases. repair validates or repairs the owning Developer component/managed artifact. reinstall force-restores the exact managed package/component. remove is available only for owner-managed third-party MCPs. Release/baseline MCPs are non-removable. Existing leases remain immutable.",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "const": "install"
            },
            "args": {
              "items": {
                "type": "string"
              },
              "type": "array"
            },
            "binding": {
              "const": "host"
            },
            "entry": {
              "minLength": 1,
              "type": "string"
            },
            "env": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "value": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "value"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "env_credentials": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "credential": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "credential"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "install_scripts": {
              "type": "boolean"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "package": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "source": {
              "const": "npm"
            },
            "tools": {
              "items": {
                "minLength": 1,
                "type": "string"
              },
              "type": "array"
            },
            "version": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "source",
            "name",
            "package",
            "version",
            "entry",
            "binding"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "register"
            },
            "args": {
              "items": {
                "type": "string"
              },
              "type": "array"
            },
            "binding": {
              "enum": [
                "repository",
                "host",
                "remote"
              ],
              "type": "string"
            },
            "command": {
              "minLength": 1,
              "type": "string"
            },
            "env": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "value": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "value"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "env_credentials": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "credential": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "credential"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "http_header_credentials": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "credential": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "credential"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "http_headers": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "value": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "value"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "tools": {
              "items": {
                "minLength": 1,
                "type": "string"
              },
              "type": "array"
            },
            "transport": {
              "enum": [
                "stdio",
                "http"
              ],
              "type": "string"
            },
            "url": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "name",
            "transport",
            "binding"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "edit"
            },
            "args": {
              "items": {
                "type": "string"
              },
              "type": "array"
            },
            "binding": {
              "enum": [
                "repository",
                "host",
                "remote"
              ],
              "type": "string"
            },
            "clear_tools": {
              "type": "boolean"
            },
            "command": {
              "minLength": 1,
              "type": "string"
            },
            "env": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "value": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "value"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "env_credentials": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "credential": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "credential"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "http_header_credentials": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "credential": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "credential"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "http_headers": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "value": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "value"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "tools": {
              "items": {
                "minLength": 1,
                "type": "string"
              },
              "type": "array"
            },
            "transport": {
              "enum": [
                "stdio",
                "http"
              ],
              "type": "string"
            },
            "url": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "name"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "test"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "name",
            "project"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "enable"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "name"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "disable"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "name"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "remove"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "name"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "repair"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "name"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "reinstall"
            },
            "name": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9_-]+$",
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "name"
          ],
          "type": "object"
        }
      ],
      "type": "object"
    },
    "name": "manage_mcp",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "changed": {
              "type": "boolean"
            },
            "kind": {
              "type": "string"
            },
            "requires_lease_reopen": {
              "type": "boolean"
            },
            "server": {
              "additionalProperties": false,
              "properties": {
                "allowed_actions": {
                  "items": {
                    "enum": [
                      "test",
                      "edit",
                      "enable",
                      "disable",
                      "repair",
                      "reinstall",
                      "remove"
                    ],
                    "type": "string"
                  },
                  "type": "array"
                },
                "binding_explicit": {
                  "type": "boolean"
                },
                "blocked_actions": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "action": {
                        "enum": [
                          "test",
                          "edit",
                          "enable",
                          "disable",
                          "repair",
                          "reinstall",
                          "remove"
                        ],
                        "type": "string"
                      },
                      "reason": {
                        "minLength": 1,
                        "type": "string"
                      }
                    },
                    "required": [
                      "action",
                      "reason"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                },
                "configuration": {
                  "additionalProperties": false,
                  "properties": {
                    "args": {
                      "items": {
                        "type": "string"
                      },
                      "type": "array"
                    },
                    "command": {
                      "anyOf": [
                        {
                          "type": "string"
                        },
                        {
                          "type": "null"
                        }
                      ]
                    },
                    "env": {
                      "items": {
                        "additionalProperties": false,
                        "properties": {
                          "name": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "value": {
                            "type": "string"
                          }
                        },
                        "required": [
                          "name",
                          "value"
                        ],
                        "type": "object"
                      },
                      "type": "array"
                    },
                    "env_credentials": {
                      "items": {
                        "additionalProperties": false,
                        "properties": {
                          "credential": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "name": {
                            "minLength": 1,
                            "type": "string"
                          }
                        },
                        "required": [
                          "name",
                          "credential"
                        ],
                        "type": "object"
                      },
                      "type": "array"
                    },
                    "http_header_credentials": {
                      "items": {
                        "additionalProperties": false,
                        "properties": {
                          "credential": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "name": {
                            "minLength": 1,
                            "type": "string"
                          }
                        },
                        "required": [
                          "name",
                          "credential"
                        ],
                        "type": "object"
                      },
                      "type": "array"
                    },
                    "http_headers": {
                      "items": {
                        "additionalProperties": false,
                        "properties": {
                          "name": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "value": {
                            "type": "string"
                          }
                        },
                        "required": [
                          "name",
                          "value"
                        ],
                        "type": "object"
                      },
                      "type": "array"
                    },
                    "tools": {
                      "anyOf": [
                        {
                          "items": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "type": "array"
                        },
                        {
                          "type": "null"
                        }
                      ]
                    },
                    "url": {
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
                    "command",
                    "url",
                    "args",
                    "env",
                    "env_credentials",
                    "http_headers",
                    "http_header_credentials",
                    "tools"
                  ],
                  "type": "object"
                },
                "enabled": {
                  "type": "boolean"
                },
                "execution_binding": {
                  "enum": [
                    "repository",
                    "host",
                    "remote",
                    "unknown"
                  ],
                  "type": "string"
                },
                "lifecycle_class": {
                  "enum": [
                    "release",
                    "owner",
                    "missing"
                  ],
                  "type": "string"
                },
                "name": {
                  "minLength": 1,
                  "type": "string"
                },
                "provisioning": {
                  "anyOf": [
                    {
                      "additionalProperties": false,
                      "properties": {
                        "entry": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "install_scripts": {
                          "type": "boolean"
                        },
                        "integrity": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "lockfile_sha256": {
                          "pattern": "^[0-9a-f]{64}$",
                          "type": "string"
                        },
                        "package": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "source": {
                          "const": "npm"
                        },
                        "version": {
                          "minLength": 1,
                          "type": "string"
                        }
                      },
                      "required": [
                        "source",
                        "package",
                        "version",
                        "integrity",
                        "entry",
                        "lockfile_sha256",
                        "install_scripts"
                      ],
                      "type": "object"
                    },
                    {
                      "type": "null"
                    }
                  ]
                },
                "transport": {
                  "enum": [
                    "stdio",
                    "http",
                    "unknown"
                  ],
                  "type": "string"
                }
              },
              "required": [
                "name",
                "lifecycle_class",
                "transport",
                "execution_binding",
                "binding_explicit",
                "enabled",
                "allowed_actions",
                "blocked_actions",
                "configuration"
              ],
              "type": "object"
            },
            "servers": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "allowed_actions": {
                    "items": {
                      "enum": [
                        "test",
                        "edit",
                        "enable",
                        "disable",
                        "repair",
                        "reinstall",
                        "remove"
                      ],
                      "type": "string"
                    },
                    "type": "array"
                  },
                  "binding_explicit": {
                    "type": "boolean"
                  },
                  "blocked_actions": {
                    "items": {
                      "additionalProperties": false,
                      "properties": {
                        "action": {
                          "enum": [
                            "test",
                            "edit",
                            "enable",
                            "disable",
                            "repair",
                            "reinstall",
                            "remove"
                          ],
                          "type": "string"
                        },
                        "reason": {
                          "minLength": 1,
                          "type": "string"
                        }
                      },
                      "required": [
                        "action",
                        "reason"
                      ],
                      "type": "object"
                    },
                    "type": "array"
                  },
                  "configuration": {
                    "additionalProperties": false,
                    "properties": {
                      "args": {
                        "items": {
                          "type": "string"
                        },
                        "type": "array"
                      },
                      "command": {
                        "anyOf": [
                          {
                            "type": "string"
                          },
                          {
                            "type": "null"
                          }
                        ]
                      },
                      "env": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "name": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "value": {
                              "type": "string"
                            }
                          },
                          "required": [
                            "name",
                            "value"
                          ],
                          "type": "object"
                        },
                        "type": "array"
                      },
                      "env_credentials": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "credential": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "name": {
                              "minLength": 1,
                              "type": "string"
                            }
                          },
                          "required": [
                            "name",
                            "credential"
                          ],
                          "type": "object"
                        },
                        "type": "array"
                      },
                      "http_header_credentials": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "credential": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "name": {
                              "minLength": 1,
                              "type": "string"
                            }
                          },
                          "required": [
                            "name",
                            "credential"
                          ],
                          "type": "object"
                        },
                        "type": "array"
                      },
                      "http_headers": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "name": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "value": {
                              "type": "string"
                            }
                          },
                          "required": [
                            "name",
                            "value"
                          ],
                          "type": "object"
                        },
                        "type": "array"
                      },
                      "tools": {
                        "anyOf": [
                          {
                            "items": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "type": "array"
                          },
                          {
                            "type": "null"
                          }
                        ]
                      },
                      "url": {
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
                      "command",
                      "url",
                      "args",
                      "env",
                      "env_credentials",
                      "http_headers",
                      "http_header_credentials",
                      "tools"
                    ],
                    "type": "object"
                  },
                  "enabled": {
                    "type": "boolean"
                  },
                  "execution_binding": {
                    "enum": [
                      "repository",
                      "host",
                      "remote",
                      "unknown"
                    ],
                    "type": "string"
                  },
                  "lifecycle_class": {
                    "enum": [
                      "release",
                      "owner",
                      "missing"
                    ],
                    "type": "string"
                  },
                  "name": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "provisioning": {
                    "anyOf": [
                      {
                        "additionalProperties": false,
                        "properties": {
                          "entry": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "install_scripts": {
                            "type": "boolean"
                          },
                          "integrity": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "lockfile_sha256": {
                            "pattern": "^[0-9a-f]{64}$",
                            "type": "string"
                          },
                          "package": {
                            "minLength": 1,
                            "type": "string"
                          },
                          "source": {
                            "const": "npm"
                          },
                          "version": {
                            "minLength": 1,
                            "type": "string"
                          }
                        },
                        "required": [
                          "source",
                          "package",
                          "version",
                          "integrity",
                          "entry",
                          "lockfile_sha256",
                          "install_scripts"
                        ],
                        "type": "object"
                      },
                      {
                        "type": "null"
                      }
                    ]
                  },
                  "transport": {
                    "enum": [
                      "stdio",
                      "http",
                      "unknown"
                    ],
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "lifecycle_class",
                  "transport",
                  "execution_binding",
                  "binding_explicit",
                  "enabled",
                  "allowed_actions",
                  "blocked_actions",
                  "configuration"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "test": {
              "type": "object"
            }
          },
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "List or explicitly archive, delete, or promote durable Workspaces on one Runner. Ephemeral Workspace lifecycle is independent from Project registration. Promotion never initializes Git and requires confirm_workspace to exactly match the selected workspace.",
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
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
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
              "const": "archive"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "workspace": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "workspace"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "delete"
            },
            "confirm_workspace": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "workspace": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "workspace",
            "confirm_workspace"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "promote"
            },
            "confirm_workspace": {
              "minLength": 1,
              "type": "string"
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "workspace": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "workspace",
            "project",
            "confirm_workspace"
          ],
          "type": "object"
        }
      ],
      "type": "object"
    },
    "name": "manage_workspaces",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "kind": {
              "type": "string"
            },
            "project": {
              "type": "string"
            },
            "repository": {
              "type": "string"
            },
            "workspace": {
              "type": "string"
            },
            "workspaces": {
              "items": {
                "type": "object"
              },
              "type": "array"
            }
          },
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Open one already-registered repository on an explicitly selected Runner. open_repository itself creates no semantic Turn. It returns the current RHS-1 snapshot when present, latest 20 compact repository TurnBundles newest-first, and only non-empty live execution awareness. A Developer-issued opaque session_id is used for repository history; raw host conversation identifiers are never stored or exposed. turn_id remains absent until the first semantic work-producing invoke. Repeated opens from the same identifiable host conversation reuse its live lease.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "repository": {
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string"
        },
        "work_objective": {
          "maxLength": 480,
          "minLength": 1,
          "type": "string"
        },
        "work_title": {
          "maxLength": 160,
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "repository"
      ],
      "type": "object"
    },
    "name": "open_repository",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "handoff": {
              "additionalProperties": false,
              "properties": {
                "blockers": {
                  "items": {
                    "maxLength": 480,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 32,
                  "type": "array"
                },
                "changed_areas": {
                  "items": {
                    "maxLength": 480,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 32,
                  "type": "array"
                },
                "completed": {
                  "items": {
                    "maxLength": 480,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 32,
                  "type": "array"
                },
                "current_state": {
                  "maxLength": 2400,
                  "minLength": 1,
                  "type": "string"
                },
                "goal": {
                  "maxLength": 480,
                  "minLength": 1,
                  "type": "string"
                },
                "next_actions": {
                  "items": {
                    "maxLength": 480,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 32,
                  "type": "array"
                },
                "relevant_artifacts": {
                  "items": {
                    "maxLength": 1024,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 32,
                  "type": "array"
                },
                "verification": {
                  "items": {
                    "maxLength": 480,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 32,
                  "type": "array"
                }
              },
              "required": [
                "goal",
                "current_state",
                "completed",
                "next_actions",
                "blockers",
                "verification",
                "changed_areas",
                "relevant_artifacts"
              ],
              "type": "object"
            },
            "history": {
              "additionalProperties": false,
              "properties": {
                "has_more": {
                  "type": "boolean"
                },
                "next_cursor": {
                  "minLength": 1,
                  "type": "string"
                },
                "turns": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "artifacts": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "artifact_id": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "created_at": {
                              "minimum": 0,
                              "type": "integer"
                            },
                            "label": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "metadata": {
                              "type": "object"
                            },
                            "ordinal": {
                              "minimum": 0,
                              "type": "integer"
                            },
                            "stale": {
                              "type": "boolean"
                            },
                            "uri": {
                              "minLength": 1,
                              "type": "string"
                            }
                          },
                          "required": [
                            "artifact_id",
                            "ordinal",
                            "created_at",
                            "label",
                            "uri",
                            "stale"
                          ],
                          "type": "object"
                        },
                        "type": "array"
                      },
                      "log_items": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "detail_available": {
                              "type": "boolean"
                            },
                            "item_id": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "kind": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "occurred_at": {
                              "minimum": 0,
                              "type": "integer"
                            },
                            "ordinal": {
                              "minimum": 0,
                              "type": "integer"
                            },
                            "status": {
                              "type": "string"
                            },
                            "summary": {
                              "minLength": 1,
                              "type": "string"
                            }
                          },
                          "required": [
                            "item_id",
                            "ordinal",
                            "occurred_at",
                            "kind",
                            "summary",
                            "detail_available"
                          ],
                          "type": "object"
                        },
                        "type": "array"
                      },
                      "session_id": {
                        "minLength": 1,
                        "type": "string"
                      },
                      "started_at": {
                        "minimum": 0,
                        "type": "integer"
                      },
                      "title": {
                        "type": "string"
                      },
                      "turn_id": {
                        "minLength": 1,
                        "type": "string"
                      },
                      "user_prompt": {
                        "type": "string"
                      }
                    },
                    "required": [
                      "turn_id",
                      "session_id",
                      "started_at",
                      "log_items",
                      "artifacts"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                }
              },
              "required": [
                "turns",
                "has_more"
              ],
              "type": "object"
            },
            "instructions": {
              "type": "string"
            },
            "lease": {
              "type": "string"
            },
            "live_execution": {
              "type": "object"
            },
            "project": {
              "type": "string"
            },
            "repository": {
              "type": "string"
            },
            "session_id": {
              "description": "Developer-issued opaque semantic session identity for this host conversation. Raw host conversation identifiers are never stored or exposed.",
              "type": "string"
            },
            "skills": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "description": {
                    "type": "string"
                  },
                  "name": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "description"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "tools": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "_meta": {
                    "type": "object"
                  },
                  "annotations": {
                    "type": "object"
                  },
                  "description": {
                    "type": "string"
                  },
                  "icons": {
                    "items": {
                      "type": "object"
                    },
                    "type": "array"
                  },
                  "inputSchema": {
                    "type": "object"
                  },
                  "name": {
                    "type": "string"
                  },
                  "outputSchema": {
                    "type": "object"
                  },
                  "title": {
                    "type": "string"
                  }
                },
                "required": [
                  "name",
                  "description",
                  "inputSchema"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "turn_id": {
              "description": "Developer-issued opaque identity of the current Turn when one exists. It remains absent until semantic work creates or resumes a Turn.",
              "type": "string"
            },
            "work_objective": {
              "type": "string"
            },
            "work_session": {
              "type": "string"
            },
            "work_title": {
              "type": "string"
            },
            "workspace": {
              "type": "string"
            },
            "workspace_kind": {
              "const": "repository"
            }
          },
          "required": [
            "lease",
            "repository",
            "project",
            "workspace",
            "workspace_kind",
            "instructions",
            "skills",
            "tools",
            "session_id",
            "work_session",
            "history"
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Read the single compact repository TurnBundle stream newest-first. Initial open_repository already returns the latest 20; pass next_cursor to load older pages. This tool never returns full per-item invocation/result payloads; expand exactly one row with read_log_item. Optional repository is an exact assertion, never a selector.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "cursor": {
          "minLength": 1,
          "type": "string"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "limit": {
          "default": 20,
          "maximum": 50,
          "minimum": 1,
          "type": "integer"
        },
        "repository": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "lease"
      ],
      "type": "object"
    },
    "name": "query_history",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "has_more": {
              "type": "boolean"
            },
            "kind": {
              "const": "turn_bundles"
            },
            "next_cursor": {
              "minLength": 1,
              "type": "string"
            },
            "turns": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "artifacts": {
                    "items": {
                      "additionalProperties": false,
                      "properties": {
                        "artifact_id": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "created_at": {
                          "minimum": 0,
                          "type": "integer"
                        },
                        "label": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "metadata": {
                          "type": "object"
                        },
                        "ordinal": {
                          "minimum": 0,
                          "type": "integer"
                        },
                        "stale": {
                          "type": "boolean"
                        },
                        "uri": {
                          "minLength": 1,
                          "type": "string"
                        }
                      },
                      "required": [
                        "artifact_id",
                        "ordinal",
                        "created_at",
                        "label",
                        "uri",
                        "stale"
                      ],
                      "type": "object"
                    },
                    "type": "array"
                  },
                  "log_items": {
                    "items": {
                      "additionalProperties": false,
                      "properties": {
                        "detail_available": {
                          "type": "boolean"
                        },
                        "item_id": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "kind": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "occurred_at": {
                          "minimum": 0,
                          "type": "integer"
                        },
                        "ordinal": {
                          "minimum": 0,
                          "type": "integer"
                        },
                        "status": {
                          "type": "string"
                        },
                        "summary": {
                          "minLength": 1,
                          "type": "string"
                        }
                      },
                      "required": [
                        "item_id",
                        "ordinal",
                        "occurred_at",
                        "kind",
                        "summary",
                        "detail_available"
                      ],
                      "type": "object"
                    },
                    "type": "array"
                  },
                  "session_id": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "started_at": {
                    "minimum": 0,
                    "type": "integer"
                  },
                  "title": {
                    "type": "string"
                  },
                  "turn_id": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "user_prompt": {
                    "type": "string"
                  }
                },
                "required": [
                  "turn_id",
                  "session_id",
                  "started_at",
                  "log_items",
                  "artifacts"
                ],
                "type": "object"
              },
              "type": "array"
            }
          },
          "required": [
            "kind",
            "turns",
            "has_more"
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Expand exactly one compact repository log row by item_id and return its real redacted lazy detail. This tool never pages history or prefetches other rows. Optional repository is an exact assertion, never a selector.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "item_id": {
          "minLength": 1,
          "type": "string"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "repository": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "lease",
        "item_id"
      ],
      "type": "object"
    },
    "name": "read_log_item",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "detail": {
              "type": "object"
            },
            "item_id": {
              "minLength": 1,
              "type": "string"
            },
            "kind": {
              "minLength": 1,
              "type": "string"
            },
            "occurred_at": {
              "minimum": 0,
              "type": "integer"
            },
            "ordinal": {
              "minimum": 0,
              "type": "integer"
            },
            "status": {
              "type": "string"
            },
            "summary": {
              "minLength": 1,
              "type": "string"
            },
            "turn_id": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "item_id",
            "turn_id",
            "ordinal",
            "occurred_at",
            "kind",
            "summary"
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Create a durable non-Git Ephemeral Workspace or resume one by explicit workspace identity, then return a Runner-bound lease. Omitting workspace creates a new isolated durable root. No Project, last-repository fallback, Git initialization, or implicit promotion occurs.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "runner": {
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string"
        },
        "title": {
          "type": "string"
        },
        "workspace": {
          "minLength": 1,
          "type": "string"
        }
      },
      "type": "object"
    },
    "name": "open_ephemeral_workspace",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "instructions": {
              "type": "string"
            },
            "lease": {
              "type": "string"
            },
            "root": {
              "type": "string"
            },
            "skills": {
              "type": "array"
            },
            "title": {
              "type": "string"
            },
            "tools": {
              "type": "array"
            },
            "workspace": {
              "type": "string"
            },
            "workspace_kind": {
              "const": "ephemeral"
            }
          },
          "required": [
            "lease",
            "workspace",
            "workspace_kind",
            "root",
            "title",
            "instructions",
            "skills",
            "tools"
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
    "description": "Invoke one detailed tool from the immutable catalog of an open lease. Every call carries the complete Repository Handoff Snapshot v1 (RHS-1) reflecting all known results through the previous tool result. The Runner atomically replaces the repository singleton only when snapshot content changes. Do not paste chronological tool activity into RHS-1; TurnBundle log_items are the action-by-action audit authority. Optional work_session selects the Work Session returned by open_repository.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "arguments": {
          "type": "object"
        },
        "handoff": {
          "additionalProperties": false,
          "description": "Repository Handoff Snapshot v1 (RHS-1). Send the complete current repository state on every invoke/close. This object replaces the prior snapshot only when content changes; it is never an incremental diary or chronological tool log.",
          "properties": {
            "blockers": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "changed_areas": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "completed": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "current_state": {
              "maxLength": 2400,
              "minLength": 1,
              "type": "string"
            },
            "goal": {
              "maxLength": 480,
              "minLength": 1,
              "type": "string"
            },
            "next_actions": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "relevant_artifacts": {
              "items": {
                "maxLength": 1024,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "verification": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            }
          },
          "required": [
            "goal",
            "current_state",
            "completed",
            "next_actions",
            "blockers",
            "verification",
            "changed_areas",
            "relevant_artifacts"
          ],
          "type": "object"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "tool": {
          "type": "string"
        },
        "work_session": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "lease",
        "tool",
        "arguments",
        "handoff"
      ],
      "type": "object"
    },
    "name": "invoke"
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Close only the referenced repository lease ownership. Every close carries the complete final Repository Handoff Snapshot v1 (RHS-1), reflecting all known results through the last tool result. RHS-1 is a replaceable current-state snapshot, not a chronological log. Closing does not imply workflow success unless outcome says so.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "handoff": {
          "additionalProperties": false,
          "description": "Repository Handoff Snapshot v1 (RHS-1). Send the complete current repository state on every invoke/close. This object replaces the prior snapshot only when content changes; it is never an incremental diary or chronological tool log.",
          "properties": {
            "blockers": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "changed_areas": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "completed": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "current_state": {
              "maxLength": 2400,
              "minLength": 1,
              "type": "string"
            },
            "goal": {
              "maxLength": 480,
              "minLength": 1,
              "type": "string"
            },
            "next_actions": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "relevant_artifacts": {
              "items": {
                "maxLength": 1024,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            },
            "verification": {
              "items": {
                "maxLength": 480,
                "minLength": 1,
                "type": "string"
              },
              "maxItems": 32,
              "type": "array"
            }
          },
          "required": [
            "goal",
            "current_state",
            "completed",
            "next_actions",
            "blockers",
            "verification",
            "changed_areas",
            "relevant_artifacts"
          ],
          "type": "object"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "outcome": {
          "description": "Explicit agent-reported work outcome. Omit when only releasing a lease; closing alone does not prove task completion.",
          "enum": [
            "completed",
            "completed_open",
            "cancelled",
            "interrupted",
            "failed"
          ],
          "type": "string"
        },
        "work_session": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "lease",
        "handoff"
      ],
      "type": "object"
    },
    "name": "close_repository",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "closed": {
              "const": true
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
                "RepositoryWorkBusy",
                "RepositoryWorkSuperseded",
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
pub struct CapabilitiesInput {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilitiesOutputCapabilitiesItem {
    pub access: String,
    pub description: String,
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CapabilitiesOutputKind {
    #[default]
    #[serde(rename = "developer_capabilities")]
    DeveloperCapabilities,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilitiesOutput {
    pub capabilities: Vec<CapabilitiesOutputCapabilitiesItem>,
    pub kind: CapabilitiesOutputKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryInputHandoff {
    pub blockers: Vec<String>,
    pub changed_areas: Vec<String>,
    pub completed: Vec<String>,
    pub current_state: String,
    pub goal: String,
    pub next_actions: Vec<String>,
    pub relevant_artifacts: Vec<String>,
    pub verification: Vec<String>,
}

impl CloseRepositoryInputHandoff {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.blockers.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "blockers"));
            }
        }
        for item0 in self.changed_areas.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "changed_areas"
                ));
            }
        }
        for item0 in self.completed.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "completed"));
            }
        }
        if self.current_state.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_state"
            ));
        }
        if self.goal.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "goal"));
        }
        for item0 in self.next_actions.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "next_actions"
                ));
            }
        }
        for item0 in self.relevant_artifacts.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "relevant_artifacts"
                ));
            }
        }
        for item0 in self.verification.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "verification"
                ));
            }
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
    pub handoff: CloseRepositoryInputHandoff,
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<CloseRepositoryInputOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_session: Option<String>,
}

impl CloseRepositoryInput {
    pub fn validate(&self) -> Result<(), String> {
        self.handoff.validate()?;
        if let Some(value0) = self.work_session.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "work_session"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryOutput {
    pub closed: LiteralTrue,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInputHandoff {
    pub blockers: Vec<String>,
    pub changed_areas: Vec<String>,
    pub completed: Vec<String>,
    pub current_state: String,
    pub goal: String,
    pub next_actions: Vec<String>,
    pub relevant_artifacts: Vec<String>,
    pub verification: Vec<String>,
}

impl InvokeInputHandoff {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.blockers.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "blockers"));
            }
        }
        for item0 in self.changed_areas.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "changed_areas"
                ));
            }
        }
        for item0 in self.completed.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "completed"));
            }
        }
        if self.current_state.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_state"
            ));
        }
        if self.goal.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "goal"));
        }
        for item0 in self.next_actions.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "next_actions"
                ));
            }
        }
        for item0 in self.relevant_artifacts.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "relevant_artifacts"
                ));
            }
        }
        for item0 in self.verification.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "verification"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInput {
    pub arguments: JsonObject,
    pub handoff: InvokeInputHandoff,
    pub lease: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_session: Option<String>,
}

impl InvokeInput {
    pub fn validate(&self) -> Result<(), String> {
        self.handoff.validate()?;
        if let Some(value0) = self.work_session.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "work_session"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageArtifactsInputAction {
    #[default]
    #[serde(rename = "list")]
    List,
    #[serde(rename = "search")]
    Search,
    #[serde(rename = "register")]
    Register,
    #[serde(rename = "remove")]
    Remove,
    #[serde(rename = "index-root")]
    IndexRoot,
    #[serde(rename = "consolidate-export")]
    ConsolidateExport,
    #[serde(rename = "rebase")]
    Rebase,
    #[serde(rename = "rebase-relocate")]
    RebaseRelocate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageArtifactsInput {
    pub action: ManageArtifactsInputAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl ManageArtifactsInput {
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
pub struct ManageArtifactsOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<JsonObject>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roots: Option<Vec<JsonObject>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputList {
    pub action: ManageMcpInputListAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputList {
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
pub enum ManageMcpInputInstallHostNpmAction {
    #[default]
    #[serde(rename = "install")]
    Install,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputInstallHostNpmBinding {
    #[default]
    #[serde(rename = "host")]
    Host,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputInstallHostNpmEnvItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpInputInstallHostNpmEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputInstallHostNpmEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpInputInstallHostNpmEnvCredentialsItem {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputInstallHostNpmSource {
    #[default]
    #[serde(rename = "npm")]
    Npm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputInstallHostNpm {
    pub action: ManageMcpInputInstallHostNpmAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub binding: ManageMcpInputInstallHostNpmBinding,
    pub entry: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<ManageMcpInputInstallHostNpmEnvItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_credentials: Option<Vec<ManageMcpInputInstallHostNpmEnvCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_scripts: Option<bool>,
    pub name: String,
    pub package: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub source: ManageMcpInputInstallHostNpmSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    pub version: String,
}

impl ManageMcpInputInstallHostNpm {
    pub fn validate(&self) -> Result<(), String> {
        if self.entry.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "entry"));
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
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.package.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "package"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
            }
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputRegisterAction {
    #[default]
    #[serde(rename = "register")]
    Register,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputRegisterBinding {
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
pub struct ManageMcpInputRegisterEnvItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpInputRegisterEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputRegisterEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpInputRegisterEnvCredentialsItem {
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
pub struct ManageMcpInputRegisterHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpInputRegisterHttpHeaderCredentialsItem {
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
pub struct ManageMcpInputRegisterHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpInputRegisterHttpHeadersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputRegisterTransport {
    #[default]
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "http")]
    Http,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputRegister {
    pub action: ManageMcpInputRegisterAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub binding: ManageMcpInputRegisterBinding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<ManageMcpInputRegisterEnvItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_credentials: Option<Vec<ManageMcpInputRegisterEnvCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_header_credentials: Option<Vec<ManageMcpInputRegisterHttpHeaderCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_headers: Option<Vec<ManageMcpInputRegisterHttpHeadersItem>>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    pub transport: ManageMcpInputRegisterTransport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl ManageMcpInputRegister {
    pub fn validate(&self) -> Result<(), String> {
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
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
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
pub enum ManageMcpInputEditAction {
    #[default]
    #[serde(rename = "edit")]
    Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputEditBinding {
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
pub struct ManageMcpInputEditEnvItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpInputEditEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputEditEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpInputEditEnvCredentialsItem {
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
pub struct ManageMcpInputEditHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpInputEditHttpHeaderCredentialsItem {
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
pub struct ManageMcpInputEditHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpInputEditHttpHeadersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpInputEditTransport {
    #[default]
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "http")]
    Http,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputEdit {
    pub action: ManageMcpInputEditAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<ManageMcpInputEditBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<ManageMcpInputEditEnvItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_credentials: Option<Vec<ManageMcpInputEditEnvCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_header_credentials: Option<Vec<ManageMcpInputEditHttpHeaderCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_headers: Option<Vec<ManageMcpInputEditHttpHeadersItem>>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<ManageMcpInputEditTransport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl ManageMcpInputEdit {
    pub fn validate(&self) -> Result<(), String> {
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
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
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
pub enum ManageMcpInputTestAction {
    #[default]
    #[serde(rename = "test")]
    Test,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputTest {
    pub action: ManageMcpInputTestAction,
    pub name: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputTest {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum ManageMcpInputEnableAction {
    #[default]
    #[serde(rename = "enable")]
    Enable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputEnable {
    pub action: ManageMcpInputEnableAction,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputEnable {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum ManageMcpInputDisableAction {
    #[default]
    #[serde(rename = "disable")]
    Disable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputDisable {
    pub action: ManageMcpInputDisableAction,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputDisable {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum ManageMcpInputRemoveAction {
    #[default]
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputRemove {
    pub action: ManageMcpInputRemoveAction,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputRemove {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum ManageMcpInputRepairAction {
    #[default]
    #[serde(rename = "repair")]
    Repair,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputRepair {
    pub action: ManageMcpInputRepairAction,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputRepair {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum ManageMcpInputReinstallAction {
    #[default]
    #[serde(rename = "reinstall")]
    Reinstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpInputReinstall {
    pub action: ManageMcpInputReinstallAction,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageMcpInputReinstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum ManageMcpInput {
    List(ManageMcpInputList),
    InstallHostNpm(ManageMcpInputInstallHostNpm),
    Register(ManageMcpInputRegister),
    Edit(ManageMcpInputEdit),
    Test(ManageMcpInputTest),
    Enable(ManageMcpInputEnable),
    Disable(ManageMcpInputDisable),
    Remove(ManageMcpInputRemove),
    Repair(ManageMcpInputRepair),
    Reinstall(ManageMcpInputReinstall),
}

impl ManageMcpInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageMcpInput::List(inner) => inner.validate(),
            ManageMcpInput::InstallHostNpm(inner) => inner.validate(),
            ManageMcpInput::Register(inner) => inner.validate(),
            ManageMcpInput::Edit(inner) => inner.validate(),
            ManageMcpInput::Test(inner) => inner.validate(),
            ManageMcpInput::Enable(inner) => inner.validate(),
            ManageMcpInput::Disable(inner) => inner.validate(),
            ManageMcpInput::Remove(inner) => inner.validate(),
            ManageMcpInput::Repair(inner) => inner.validate(),
            ManageMcpInput::Reinstall(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServerAllowedActionsItem {
    #[default]
    #[serde(rename = "test")]
    Test,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "repair")]
    Repair,
    #[serde(rename = "reinstall")]
    Reinstall,
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServerBlockedActionsItemAction {
    #[default]
    #[serde(rename = "test")]
    Test,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "repair")]
    Repair,
    #[serde(rename = "reinstall")]
    Reinstall,
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServerBlockedActionsItem {
    pub action: ManageMcpOutputServerBlockedActionsItemAction,
    pub reason: String,
}

impl ManageMcpOutputServerBlockedActionsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.reason.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "reason"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServerConfigurationEnvItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpOutputServerConfigurationEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServerConfigurationEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpOutputServerConfigurationEnvCredentialsItem {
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
pub struct ManageMcpOutputServerConfigurationHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpOutputServerConfigurationHttpHeaderCredentialsItem {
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
pub struct ManageMcpOutputServerConfigurationHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpOutputServerConfigurationHttpHeadersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServerConfiguration {
    pub args: Vec<String>,
    pub command: Option<String>,
    pub env: Vec<ManageMcpOutputServerConfigurationEnvItem>,
    pub env_credentials: Vec<ManageMcpOutputServerConfigurationEnvCredentialsItem>,
    pub http_header_credentials: Vec<ManageMcpOutputServerConfigurationHttpHeaderCredentialsItem>,
    pub http_headers: Vec<ManageMcpOutputServerConfigurationHttpHeadersItem>,
    pub tools: Option<Vec<String>>,
    pub url: Option<String>,
}

impl ManageMcpOutputServerConfiguration {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.env.iter() {
            item0.validate()?;
        }
        for item0 in self.env_credentials.iter() {
            item0.validate()?;
        }
        for item0 in self.http_header_credentials.iter() {
            item0.validate()?;
        }
        for item0 in self.http_headers.iter() {
            item0.validate()?;
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServerExecutionBinding {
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
pub enum ManageMcpOutputServerLifecycleClass {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "missing")]
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServerProvisioningSource {
    #[default]
    #[serde(rename = "npm")]
    Npm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServerProvisioning {
    pub entry: String,
    pub install_scripts: bool,
    pub integrity: String,
    pub lockfile_sha256: String,
    pub package: String,
    pub source: ManageMcpOutputServerProvisioningSource,
    pub version: String,
}

impl ManageMcpOutputServerProvisioning {
    pub fn validate(&self) -> Result<(), String> {
        if self.entry.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "entry"));
        }
        if self.integrity.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "integrity"));
        }
        if self.package.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "package"));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServerTransport {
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
pub struct ManageMcpOutputServer {
    pub allowed_actions: Vec<ManageMcpOutputServerAllowedActionsItem>,
    pub binding_explicit: bool,
    pub blocked_actions: Vec<ManageMcpOutputServerBlockedActionsItem>,
    pub configuration: ManageMcpOutputServerConfiguration,
    pub enabled: bool,
    pub execution_binding: ManageMcpOutputServerExecutionBinding,
    pub lifecycle_class: ManageMcpOutputServerLifecycleClass,
    pub name: String,
    #[serde(default)]
    pub provisioning: Option<ManageMcpOutputServerProvisioning>,
    pub transport: ManageMcpOutputServerTransport,
}

impl ManageMcpOutputServer {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.blocked_actions.iter() {
            item0.validate()?;
        }
        self.configuration.validate()?;
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.provisioning.as_ref() {
            value0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServersItemAllowedActionsItem {
    #[default]
    #[serde(rename = "test")]
    Test,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "repair")]
    Repair,
    #[serde(rename = "reinstall")]
    Reinstall,
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServersItemBlockedActionsItemAction {
    #[default]
    #[serde(rename = "test")]
    Test,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "enable")]
    Enable,
    #[serde(rename = "disable")]
    Disable,
    #[serde(rename = "repair")]
    Repair,
    #[serde(rename = "reinstall")]
    Reinstall,
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServersItemBlockedActionsItem {
    pub action: ManageMcpOutputServersItemBlockedActionsItemAction,
    pub reason: String,
}

impl ManageMcpOutputServersItemBlockedActionsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.reason.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "reason"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServersItemConfigurationEnvItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpOutputServersItemConfigurationEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServersItemConfigurationEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpOutputServersItemConfigurationEnvCredentialsItem {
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
pub struct ManageMcpOutputServersItemConfigurationHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl ManageMcpOutputServersItemConfigurationHttpHeaderCredentialsItem {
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
pub struct ManageMcpOutputServersItemConfigurationHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl ManageMcpOutputServersItemConfigurationHttpHeadersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServersItemConfiguration {
    pub args: Vec<String>,
    pub command: Option<String>,
    pub env: Vec<ManageMcpOutputServersItemConfigurationEnvItem>,
    pub env_credentials: Vec<ManageMcpOutputServersItemConfigurationEnvCredentialsItem>,
    pub http_header_credentials:
        Vec<ManageMcpOutputServersItemConfigurationHttpHeaderCredentialsItem>,
    pub http_headers: Vec<ManageMcpOutputServersItemConfigurationHttpHeadersItem>,
    pub tools: Option<Vec<String>>,
    pub url: Option<String>,
}

impl ManageMcpOutputServersItemConfiguration {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.env.iter() {
            item0.validate()?;
        }
        for item0 in self.env_credentials.iter() {
            item0.validate()?;
        }
        for item0 in self.http_header_credentials.iter() {
            item0.validate()?;
        }
        for item0 in self.http_headers.iter() {
            item0.validate()?;
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServersItemExecutionBinding {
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
pub enum ManageMcpOutputServersItemLifecycleClass {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "missing")]
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServersItemProvisioningSource {
    #[default]
    #[serde(rename = "npm")]
    Npm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutputServersItemProvisioning {
    pub entry: String,
    pub install_scripts: bool,
    pub integrity: String,
    pub lockfile_sha256: String,
    pub package: String,
    pub source: ManageMcpOutputServersItemProvisioningSource,
    pub version: String,
}

impl ManageMcpOutputServersItemProvisioning {
    pub fn validate(&self) -> Result<(), String> {
        if self.entry.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "entry"));
        }
        if self.integrity.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "integrity"));
        }
        if self.package.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "package"));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageMcpOutputServersItemTransport {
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
pub struct ManageMcpOutputServersItem {
    pub allowed_actions: Vec<ManageMcpOutputServersItemAllowedActionsItem>,
    pub binding_explicit: bool,
    pub blocked_actions: Vec<ManageMcpOutputServersItemBlockedActionsItem>,
    pub configuration: ManageMcpOutputServersItemConfiguration,
    pub enabled: bool,
    pub execution_binding: ManageMcpOutputServersItemExecutionBinding,
    pub lifecycle_class: ManageMcpOutputServersItemLifecycleClass,
    pub name: String,
    #[serde(default)]
    pub provisioning: Option<ManageMcpOutputServersItemProvisioning>,
    pub transport: ManageMcpOutputServersItemTransport,
}

impl ManageMcpOutputServersItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.blocked_actions.iter() {
            item0.validate()?;
        }
        self.configuration.validate()?;
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.provisioning.as_ref() {
            value0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageMcpOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_lease_reopen: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ManageMcpOutputServer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub servers: Option<Vec<ManageMcpOutputServersItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<JsonObject>,
}

impl ManageMcpOutput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.server.as_ref() {
            value0.validate()?;
        }
        if let Some(value0) = self.servers.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        Ok(())
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dirs: Option<Vec<String>>,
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
        if let Some(value0) = self.working_dirs.as_ref() {
            if value0.is_empty() {
                return Err(format!("{} must have at least 1 item(s)", "working_dirs"));
            }
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "working_dirs"
                    ));
                }
            }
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
pub enum ManageProjectsInputPushRepositoryAction {
    #[default]
    #[serde(rename = "push_repository")]
    PushRepository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputPushRepository {
    pub action: ManageProjectsInputPushRepositoryAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputPushRepository {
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
pub enum ManageProjectsInputCreateZipAction {
    #[default]
    #[serde(rename = "create_zip")]
    CreateZip,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputCreateZip {
    pub action: ManageProjectsInputCreateZipAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputCreateZip {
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
    PushRepository(ManageProjectsInputPushRepository),
    CreateZip(ManageProjectsInputCreateZip),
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
            ManageProjectsInput::PushRepository(inner) => inner.validate(),
            ManageProjectsInput::CreateZip(inner) => inner.validate(),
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
    #[serde(rename = "push")]
    Push,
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
pub enum ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotFormat {
    #[default]
    #[serde(rename = "zip")]
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotKind {
    #[default]
    #[serde(rename = "repository_archive")]
    RepositoryArchive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotScope {
    #[default]
    #[serde(rename = "committed HEAD source snapshot")]
    CommittedHEADSourceSnapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshot {
    pub format: ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotFormat,
    pub kind: ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotKind,
    pub path: String,
    pub scope: ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotScope,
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
    ZipRepositoryArchiveCommittedHEADSourceSnapshot(
        ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshot,
    ),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageRunnersInputRestartRunnerAction {
    #[default]
    #[serde(rename = "restart_runner")]
    RestartRunner,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersInputRestartRunner {
    pub action: ManageRunnersInputRestartRunnerAction,
    pub runner: String,
}

impl ManageRunnersInputRestartRunner {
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
    RestartRunner(ManageRunnersInputRestartRunner),
}

impl ManageRunnersInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageRunnersInput::List(_) => Ok(()),
            ManageRunnersInput::DiagnoseRunner(inner) => inner.validate(),
            ManageRunnersInput::RestartRunner(inner) => inner.validate(),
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
    pub windows: Vec<String>,
}

impl ManageRunnersOutputRunnerDiagnosisRecoveryCommands {
    pub fn validate(&self) -> Result<(), String> {
        if self.windows.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "windows"));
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageRunnersOutputRunnerRestartRequestedKind {
    #[default]
    #[serde(rename = "runner_restart_requested")]
    RunnerRestartRequested,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageRunnersOutputRunnerRestartRequested {
    pub accepted: LiteralTrue,
    pub kind: ManageRunnersOutputRunnerRestartRequestedKind,
    pub message: String,
    pub runner: String,
}

impl ManageRunnersOutputRunnerRestartRequested {
    pub fn validate(&self) -> Result<(), String> {
        if self.message.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "message"));
        }
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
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
    RunnerRestartRequested(ManageRunnersOutputRunnerRestartRequested),
}

impl ManageRunnersOutput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageRunnersOutput::Variant1(inner) => inner.validate(),
            ManageRunnersOutput::RunnerDiagnosis(inner) => inner.validate(),
            ManageRunnersOutput::RunnerRestartRequested(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageWorkspacesInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageWorkspacesInputList {
    pub action: ManageWorkspacesInputListAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageWorkspacesInputList {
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
pub enum ManageWorkspacesInputArchiveAction {
    #[default]
    #[serde(rename = "archive")]
    Archive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageWorkspacesInputArchive {
    pub action: ManageWorkspacesInputArchiveAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub workspace: String,
}

impl ManageWorkspacesInputArchive {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.workspace.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "workspace"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageWorkspacesInputDeleteAction {
    #[default]
    #[serde(rename = "delete")]
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageWorkspacesInputDelete {
    pub action: ManageWorkspacesInputDeleteAction,
    pub confirm_workspace: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub workspace: String,
}

impl ManageWorkspacesInputDelete {
    pub fn validate(&self) -> Result<(), String> {
        if self.confirm_workspace.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "confirm_workspace"
            ));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.workspace.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "workspace"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageWorkspacesInputPromoteAction {
    #[default]
    #[serde(rename = "promote")]
    Promote,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageWorkspacesInputPromote {
    pub action: ManageWorkspacesInputPromoteAction,
    pub confirm_workspace: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub workspace: String,
}

impl ManageWorkspacesInputPromote {
    pub fn validate(&self) -> Result<(), String> {
        if self.confirm_workspace.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "confirm_workspace"
            ));
        }
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.workspace.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "workspace"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageWorkspacesInput {
    List(ManageWorkspacesInputList),
    Archive(ManageWorkspacesInputArchive),
    Delete(ManageWorkspacesInputDelete),
    Promote(ManageWorkspacesInputPromote),
}

impl ManageWorkspacesInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageWorkspacesInput::List(inner) => inner.validate(),
            ManageWorkspacesInput::Archive(inner) => inner.validate(),
            ManageWorkspacesInput::Delete(inner) => inner.validate(),
            ManageWorkspacesInput::Promote(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageWorkspacesOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Vec<JsonObject>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenEphemeralWorkspaceInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
}

impl OpenEphemeralWorkspaceInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if let Some(value0) = self.workspace.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "workspace"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OpenEphemeralWorkspaceOutputWorkspaceKind {
    #[default]
    #[serde(rename = "ephemeral")]
    Ephemeral,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenEphemeralWorkspaceOutput {
    pub instructions: String,
    pub lease: String,
    pub root: String,
    pub skills: Vec<JsonObject>,
    pub title: String,
    pub tools: Vec<JsonObject>,
    pub workspace: String,
    pub workspace_kind: OpenEphemeralWorkspaceOutputWorkspaceKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryInput {
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_title: Option<String>,
}

impl OpenRepositoryInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if let Some(value0) = self.work_objective.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "work_objective"
            ));
        }
        if let Some(value0) = self.work_title.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "work_title"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputHandoff {
    pub blockers: Vec<String>,
    pub changed_areas: Vec<String>,
    pub completed: Vec<String>,
    pub current_state: String,
    pub goal: String,
    pub next_actions: Vec<String>,
    pub relevant_artifacts: Vec<String>,
    pub verification: Vec<String>,
}

impl OpenRepositoryOutputHandoff {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.blockers.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "blockers"));
            }
        }
        for item0 in self.changed_areas.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "changed_areas"
                ));
            }
        }
        for item0 in self.completed.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "completed"));
            }
        }
        if self.current_state.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_state"
            ));
        }
        if self.goal.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "goal"));
        }
        for item0 in self.next_actions.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "next_actions"
                ));
            }
        }
        for item0 in self.relevant_artifacts.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "relevant_artifacts"
                ));
            }
        }
        for item0 in self.verification.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "verification"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputHistoryTurnsItemArtifactsItem {
    pub artifact_id: String,
    pub created_at: i64,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub ordinal: i64,
    pub stale: bool,
    pub uri: String,
}

impl OpenRepositoryOutputHistoryTurnsItemArtifactsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.artifact_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "artifact_id"
            ));
        }
        if self.label.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "label"));
        }
        if self.uri.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "uri"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputHistoryTurnsItemLogItemsItem {
    pub detail_available: bool,
    pub item_id: String,
    pub kind: String,
    pub occurred_at: i64,
    pub ordinal: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub summary: String,
}

impl OpenRepositoryOutputHistoryTurnsItemLogItemsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.item_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "item_id"));
        }
        if self.kind.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "kind"));
        }
        if self.summary.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "summary"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputHistoryTurnsItem {
    pub artifacts: Vec<OpenRepositoryOutputHistoryTurnsItemArtifactsItem>,
    pub log_items: Vec<OpenRepositoryOutputHistoryTurnsItemLogItemsItem>,
    pub session_id: String,
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
}

impl OpenRepositoryOutputHistoryTurnsItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.artifacts.iter() {
            item0.validate()?;
        }
        for item0 in self.log_items.iter() {
            item0.validate()?;
        }
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        if self.turn_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputHistory {
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub turns: Vec<OpenRepositoryOutputHistoryTurnsItem>,
}

impl OpenRepositoryOutputHistory {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.next_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "next_cursor"
            ));
        }
        for item0 in self.turns.iter() {
            item0.validate()?;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OpenRepositoryOutputWorkspaceKind {
    #[default]
    #[serde(rename = "repository")]
    Repository,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<OpenRepositoryOutputHandoff>,
    pub history: OpenRepositoryOutputHistory,
    pub instructions: String,
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_execution: Option<JsonObject>,
    pub project: String,
    pub repository: String,
    pub session_id: String,
    pub skills: Vec<OpenRepositoryOutputSkillsItem>,
    pub tools: Vec<OpenRepositoryOutputToolsItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_objective: Option<String>,
    pub work_session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_title: Option<String>,
    pub workspace: String,
    pub workspace_kind: OpenRepositoryOutputWorkspaceKind,
}

impl OpenRepositoryOutput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.handoff.as_ref() {
            value0.validate()?;
        }
        self.history.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}

impl QueryHistoryInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "cursor"));
        }
        if let Some(value0) = self.repository.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum QueryHistoryOutputKind {
    #[default]
    #[serde(rename = "turn_bundles")]
    TurnBundles,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutputTurnsItemArtifactsItem {
    pub artifact_id: String,
    pub created_at: i64,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub ordinal: i64,
    pub stale: bool,
    pub uri: String,
}

impl QueryHistoryOutputTurnsItemArtifactsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.artifact_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "artifact_id"
            ));
        }
        if self.label.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "label"));
        }
        if self.uri.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "uri"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutputTurnsItemLogItemsItem {
    pub detail_available: bool,
    pub item_id: String,
    pub kind: String,
    pub occurred_at: i64,
    pub ordinal: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub summary: String,
}

impl QueryHistoryOutputTurnsItemLogItemsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.item_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "item_id"));
        }
        if self.kind.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "kind"));
        }
        if self.summary.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "summary"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutputTurnsItem {
    pub artifacts: Vec<QueryHistoryOutputTurnsItemArtifactsItem>,
    pub log_items: Vec<QueryHistoryOutputTurnsItemLogItemsItem>,
    pub session_id: String,
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
}

impl QueryHistoryOutputTurnsItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.artifacts.iter() {
            item0.validate()?;
        }
        for item0 in self.log_items.iter() {
            item0.validate()?;
        }
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        if self.turn_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutput {
    pub has_more: bool,
    pub kind: QueryHistoryOutputKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub turns: Vec<QueryHistoryOutputTurnsItem>,
}

impl QueryHistoryOutput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.next_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "next_cursor"
            ));
        }
        for item0 in self.turns.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadLogItemInput {
    pub item_id: String,
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}

impl ReadLogItemInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.item_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "item_id"));
        }
        if let Some(value0) = self.repository.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadLogItemOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<JsonObject>,
    pub item_id: String,
    pub kind: String,
    pub occurred_at: i64,
    pub ordinal: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub summary: String,
    pub turn_id: String,
}

impl ReadLogItemOutput {
    pub fn validate(&self) -> Result<(), String> {
        if self.item_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "item_id"));
        }
        if self.kind.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "kind"));
        }
        if self.summary.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "summary"));
        }
        if self.turn_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryInputList {
    pub action: RunnerMemoryInputListAction,
    pub runner: String,
}

impl RunnerMemoryInputList {
    pub fn validate(&self) -> Result<(), String> {
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryInputSearchAction {
    #[default]
    #[serde(rename = "search")]
    Search,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryInputSearch {
    pub action: RunnerMemoryInputSearchAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    pub query: String,
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet_chars: Option<i64>,
}

impl RunnerMemoryInputSearch {
    pub fn validate(&self) -> Result<(), String> {
        if self.query.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "query"));
        }
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryInputGetAction {
    #[default]
    #[serde(rename = "get")]
    Get,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryInputGet {
    pub action: RunnerMemoryInputGetAction,
    pub id: String,
    pub runner: String,
}

impl RunnerMemoryInputGet {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
        }
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryInputRecordOrUpdateAction {
    #[default]
    #[serde(rename = "record-or-update")]
    RecordOrUpdate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryInputRecordOrUpdate {
    pub action: RunnerMemoryInputRecordOrUpdateAction,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub runner: String,
    pub tags: Vec<String>,
}

impl RunnerMemoryInputRecordOrUpdate {
    pub fn validate(&self) -> Result<(), String> {
        if self.content.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "content"));
        }
        if let Some(value0) = self.id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "id"));
        }
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        for item0 in self.tags.iter() {
            if item0.chars().count() < 1 {
                return Err(format!("{} must have at least 1 character(s)", "tags"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryInputForgetAction {
    #[default]
    #[serde(rename = "forget")]
    Forget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryInputForget {
    pub action: RunnerMemoryInputForgetAction,
    pub id: String,
    pub runner: String,
}

impl RunnerMemoryInputForget {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
        }
        if self.runner.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RunnerMemoryInput {
    List(RunnerMemoryInputList),
    Search(RunnerMemoryInputSearch),
    Get(RunnerMemoryInputGet),
    RecordOrUpdate(RunnerMemoryInputRecordOrUpdate),
    Forget(RunnerMemoryInputForget),
}

impl RunnerMemoryInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            RunnerMemoryInput::List(inner) => inner.validate(),
            RunnerMemoryInput::Search(inner) => inner.validate(),
            RunnerMemoryInput::Get(inner) => inner.validate(),
            RunnerMemoryInput::RecordOrUpdate(inner) => inner.validate(),
            RunnerMemoryInput::Forget(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryOutputRunnerMemoryListKind {
    #[default]
    #[serde(rename = "runner_memory_list")]
    RunnerMemoryList,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputRunnerMemoryListMemoriesItem {
    pub id: String,
    pub runner: String,
    pub tags: Vec<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputRunnerMemoryList {
    pub kind: RunnerMemoryOutputRunnerMemoryListKind,
    pub memories: Vec<RunnerMemoryOutputRunnerMemoryListMemoriesItem>,
    pub runner: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RunnerMemoryOutputRunnerMemorySearchKind {
    #[default]
    #[serde(rename = "runner_memory_search")]
    RunnerMemorySearch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputRunnerMemorySearchMemoriesItem {
    pub exact_phrase: bool,
    pub exact_tags: i64,
    pub id: String,
    pub matched_terms: Vec<String>,
    pub runner: String,
    pub score: i64,
    pub snippet: String,
    pub tags: Vec<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputRunnerMemorySearch {
    pub kind: RunnerMemoryOutputRunnerMemorySearchKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    pub memories: Vec<RunnerMemoryOutputRunnerMemorySearchMemoriesItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranking: Option<JsonObject>,
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet_chars: Option<i64>,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputVariant3Memory {
    pub content: String,
    pub id: String,
    pub runner: String,
    pub tags: Vec<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputVariant3 {
    pub memory: RunnerMemoryOutputVariant3Memory,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemoryOutputVariant4 {
    pub forgotten: String,
    pub runner: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RunnerMemoryOutput {
    RunnerMemoryList(RunnerMemoryOutputRunnerMemoryList),
    RunnerMemorySearch(RunnerMemoryOutputRunnerMemorySearch),
    Variant3(RunnerMemoryOutputVariant3),
    Variant4(RunnerMemoryOutputVariant4),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsoleEvent {
    pub event_id: String,
    pub references: JsonObject,
    pub session_id: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub text: String,
    pub timestamp: i64,
    pub tool: String,
    pub turn_id: Option<String>,
    pub verb: String,
}

impl ConsoleEvent {
    pub fn validate(&self) -> Result<(), String> {
        if self.event_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "event_id"));
        }
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        if self.source.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "source"));
        }
        if self.tool.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "tool"));
        }
        if self.verb.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "verb"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HandoffRecordKind {
    #[default]
    #[serde(rename = "continuation")]
    Continuation,
    #[serde(rename = "finding")]
    Finding,
    #[serde(rename = "decision")]
    Decision,
    #[serde(rename = "milestone")]
    Milestone,
    #[serde(rename = "verification")]
    Verification,
    #[serde(rename = "blocker")]
    Blocker,
    #[serde(rename = "handoff")]
    Handoff,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandoffRecord {
    pub created_at: i64,
    pub handoff_id: String,
    pub kind: HandoffRecordKind,
    pub linked_event_id: String,
    pub references: JsonObject,
    pub session_id: String,
    pub text: String,
    pub tool: String,
    pub turn_id: Option<String>,
}

impl HandoffRecord {
    pub fn validate(&self) -> Result<(), String> {
        if self.handoff_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "handoff_id"
            ));
        }
        if self.linked_event_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "linked_event_id"
            ));
        }
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        if self.tool.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "tool"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandoffSummary {
    pub blockers: Option<String>,
    pub changed_areas: Option<String>,
    pub decisions: Option<String>,
    pub findings: Vec<JsonObject>,
    pub next_safe_action: Option<String>,
    pub references: Vec<JsonObject>,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub updated_at: i64,
    pub verified_state: Option<String>,
}

impl HandoffSummary {
    pub fn validate(&self) -> Result<(), String> {
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FindingReportState {
    #[default]
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "superseded")]
    Superseded,
    #[serde(rename = "resolved")]
    Resolved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindingReport {
    pub created_at: i64,
    pub linked_event_id: String,
    pub references: JsonObject,
    pub report_id: String,
    pub session_id: String,
    pub state: FindingReportState,
    pub supersedes_report_id: Option<String>,
    pub text: String,
    pub title: String,
    pub turn_id: Option<String>,
}

impl FindingReport {
    pub fn validate(&self) -> Result<(), String> {
        if self.linked_event_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "linked_event_id"
            ));
        }
        if self.report_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "report_id"));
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
pub struct RepositoryContextSnapshot {
    pub latest_active_finding: Option<JsonObject>,
    pub latest_console_event: Option<JsonObject>,
    pub latest_handoff: Option<JsonObject>,
    pub predecessor_session_id: Option<String>,
    pub predecessor_turn_id: Option<String>,
    pub session_id: String,
    pub turn_id: Option<String>,
}

impl RepositoryContextSnapshot {
    pub fn validate(&self) -> Result<(), String> {
        if self.session_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "session_id"
            ));
        }
        Ok(())
    }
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
    pub idempotency_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<i64>,
}

impl ManageExecutionInputRun {
    pub fn validate(&self) -> Result<(), String> {
        if self.command.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "command"));
        }
        if let Some(value0) = self.idempotency_key.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "idempotency_key"
            ));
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
pub enum ManageExecutionInputWaitAction {
    #[default]
    #[serde(rename = "wait")]
    Wait,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputWait {
    pub action: ManageExecutionInputWaitAction,
    pub operation_ref: String,
    pub timeout_secs: i64,
}

impl ManageExecutionInputWait {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
    pub operation_ref: String,
}

impl ManageExecutionInputOutput {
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
    pub operation_ref: String,
}

impl ManageExecutionInputStop {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageExecutionInputUpdateAction {
    #[default]
    #[serde(rename = "update")]
    Update,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputUpdate {
    pub action: ManageExecutionInputUpdateAction,
    pub input_responses: JsonObject,
    pub operation_ref: String,
}

impl ManageExecutionInputUpdate {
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
#[serde(untagged)]
pub enum ManageExecutionInput {
    Run(ManageExecutionInputRun),
    Status(ManageExecutionInputStatus),
    Wait(ManageExecutionInputWait),
    Output(ManageExecutionInputOutput),
    Stop(ManageExecutionInputStop),
    Update(ManageExecutionInputUpdate),
}

impl ManageExecutionInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageExecutionInput::Run(inner) => inner.validate(),
            ManageExecutionInput::Status(_) => Ok(()),
            ManageExecutionInput::Wait(inner) => inner.validate(),
            ManageExecutionInput::Output(inner) => inner.validate(),
            ManageExecutionInput::Stop(inner) => inner.validate(),
            ManageExecutionInput::Update(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManageExecutionOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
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
pub enum ManageSkillsInputRemoveAction {
    #[default]
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputRemove {
    pub action: ManageSkillsInputRemoveAction,
    pub name: String,
}

impl ManageSkillsInputRemove {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsInputReinstallAction {
    #[default]
    #[serde(rename = "reinstall")]
    Reinstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputReinstall {
    pub action: ManageSkillsInputReinstallAction,
    pub name: String,
}

impl ManageSkillsInputReinstall {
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
    Install(ManageSkillsInputInstall),
    Update(ManageSkillsInputUpdate),
    Enable(ManageSkillsInputEnable),
    Disable(ManageSkillsInputDisable),
    Remove(ManageSkillsInputRemove),
    Reinstall(ManageSkillsInputReinstall),
    Baseline(ManageSkillsInputBaseline),
    Preflight(ManageSkillsInputPreflight),
}

impl ManageSkillsInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageSkillsInput::List(_) => Ok(()),
            ManageSkillsInput::Install(inner) => inner.validate(),
            ManageSkillsInput::Update(inner) => inner.validate(),
            ManageSkillsInput::Enable(inner) => inner.validate(),
            ManageSkillsInput::Disable(inner) => inner.validate(),
            ManageSkillsInput::Remove(inner) => inner.validate(),
            ManageSkillsInput::Reinstall(inner) => inner.validate(),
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
    #[serde(rename = "remove")]
    Remove,
    #[serde(rename = "reinstall")]
    Reinstall,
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
    #[serde(rename = "remove")]
    Remove,
    #[serde(rename = "reinstall")]
    Reinstall,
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
    #[serde(rename = "imported")]
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemProvenanceKind {
    #[default]
    #[serde(rename = "release")]
    Release,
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
    pub blocked_actions: Vec<ManageSkillsOutputVariant1SkillsItemBlockedActionsItem>,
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
    pub removed: bool,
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
        if let Some(value0) = self.current.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "current"));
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
        if let Some(value0) = self.selected.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "selected"));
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
    #[serde(rename = "repair")]
    Repair,
    #[serde(rename = "reinstall")]
    Reinstall,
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
    #[serde(rename = "repair")]
    Repair,
    #[serde(rename = "reinstall")]
    Reinstall,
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
pub struct OwnerCapabilitiesResponseMcpServersItemConfigurationEnvItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilitiesResponseMcpServersItemConfigurationEnvItem {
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
pub struct OwnerCapabilitiesResponseMcpServersItemConfigurationEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilitiesResponseMcpServersItemConfigurationEnvCredentialsItem {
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
pub struct OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialsItem {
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
pub struct OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeadersItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeadersItem {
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
pub struct OwnerCapabilitiesResponseMcpServersItemConfiguration {
    pub args: Vec<String>,
    pub command: Option<String>,
    pub env: Vec<OwnerCapabilitiesResponseMcpServersItemConfigurationEnvItem>,
    pub env_credentials:
        Vec<OwnerCapabilitiesResponseMcpServersItemConfigurationEnvCredentialsItem>,
    pub http_header_credentials:
        Vec<OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialsItem>,
    pub http_headers: Vec<OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeadersItem>,
    pub tools: Option<Vec<String>>,
    pub url: Option<String>,
}

impl OwnerCapabilitiesResponseMcpServersItemConfiguration {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.env.iter() {
            item0.validate()?;
        }
        for item0 in self.env_credentials.iter() {
            item0.validate()?;
        }
        for item0 in self.http_header_credentials.iter() {
            item0.validate()?;
        }
        for item0 in self.http_headers.iter() {
            item0.validate()?;
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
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
    #[serde(rename = "missing")]
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseMcpServersItemProvisioningSource {
    #[default]
    #[serde(rename = "npm")]
    Npm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseMcpServersItemProvisioning {
    pub entry: String,
    pub install_scripts: bool,
    pub integrity: String,
    pub lockfile_sha256: String,
    pub package: String,
    pub source: OwnerCapabilitiesResponseMcpServersItemProvisioningSource,
    pub version: String,
}

impl OwnerCapabilitiesResponseMcpServersItemProvisioning {
    pub fn validate(&self) -> Result<(), String> {
        if self.entry.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "entry"));
        }
        if self.integrity.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "integrity"));
        }
        if self.package.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "package"));
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
        }
        Ok(())
    }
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
    #[serde(default)]
    pub provisioning: Option<OwnerCapabilitiesResponseMcpServersItemProvisioning>,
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
        if let Some(value0) = self.provisioning.as_ref() {
            value0.validate()?;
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
    #[serde(rename = "remove")]
    Remove,
    #[serde(rename = "reinstall")]
    Reinstall,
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
    #[serde(rename = "remove")]
    Remove,
    #[serde(rename = "reinstall")]
    Reinstall,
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
    #[serde(rename = "imported")]
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseSkillsItemProvenanceKind {
    #[default]
    #[serde(rename = "release")]
    Release,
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
    pub allowed_actions: Vec<OwnerCapabilitiesResponseSkillsItemAllowedActionsItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_actions: Option<Vec<OwnerCapabilitiesResponseSkillsItemBlockedActionsItem>>,
    pub dependency_complete: bool,
    pub enabled: bool,
    pub installed: bool,
    pub lifecycle_class: OwnerCapabilitiesResponseSkillsItemLifecycleClass,
    pub name: String,
    pub provenance: OwnerCapabilitiesResponseSkillsItemProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
    pub removed: bool,
}

impl OwnerCapabilitiesResponseSkillsItem {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.blocked_actions.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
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
pub enum OwnerCapabilityMutationRequestOperationReinstallAction {
    #[default]
    #[serde(rename = "reinstall")]
    Reinstall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationReinstall {
    pub action: OwnerCapabilityMutationRequestOperationReinstallAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationReinstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationRemoveAction {
    #[default]
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationRemove {
    pub action: OwnerCapabilityMutationRequestOperationRemoveAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationRemove {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationRepairMcpAction {
    #[default]
    #[serde(rename = "repair-mcp")]
    RepairMcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationRepairMcp {
    pub action: OwnerCapabilityMutationRequestOperationRepairMcpAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationRepairMcp {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationReinstallMcpAction {
    #[default]
    #[serde(rename = "reinstall-mcp")]
    ReinstallMcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationReinstallMcp {
    pub action: OwnerCapabilityMutationRequestOperationReinstallMcpAction,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationReinstallMcp {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationInstallMcpHostNpmAction {
    #[default]
    #[serde(rename = "install-mcp")]
    InstallMcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationInstallMcpHostNpmBinding {
    #[default]
    #[serde(rename = "host")]
    Host,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvItem {
    pub name: String,
    pub value: String,
}

impl OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvCredentialsItem {
    pub credential: String,
    pub name: String,
}

impl OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvCredentialsItem {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilityMutationRequestOperationInstallMcpHostNpmSource {
    #[default]
    #[serde(rename = "npm")]
    Npm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationRequestOperationInstallMcpHostNpm {
    pub action: OwnerCapabilityMutationRequestOperationInstallMcpHostNpmAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub binding: OwnerCapabilityMutationRequestOperationInstallMcpHostNpmBinding,
    pub entry: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_credentials:
        Option<Vec<OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvCredentialsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_scripts: Option<bool>,
    pub name: String,
    pub package: String,
    pub source: OwnerCapabilityMutationRequestOperationInstallMcpHostNpmSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    pub version: String,
}

impl OwnerCapabilityMutationRequestOperationInstallMcpHostNpm {
    pub fn validate(&self) -> Result<(), String> {
        if self.entry.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "entry"));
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
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.package.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "package"));
        }
        if let Some(value0) = self.tools.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "tools"));
                }
            }
        }
        if self.version.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "version"));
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
    Reinstall(OwnerCapabilityMutationRequestOperationReinstall),
    Remove(OwnerCapabilityMutationRequestOperationRemove),
    AddMcp(OwnerCapabilityMutationRequestOperationAddMcp),
    EditMcp(OwnerCapabilityMutationRequestOperationEditMcp),
    TestMcp(OwnerCapabilityMutationRequestOperationTestMcp),
    EnableMcp(OwnerCapabilityMutationRequestOperationEnableMcp),
    DisableMcp(OwnerCapabilityMutationRequestOperationDisableMcp),
    RemoveMcp(OwnerCapabilityMutationRequestOperationRemoveMcp),
    RepairMcp(OwnerCapabilityMutationRequestOperationRepairMcp),
    ReinstallMcp(OwnerCapabilityMutationRequestOperationReinstallMcp),
    InstallMcpHostNpm(OwnerCapabilityMutationRequestOperationInstallMcpHostNpm),
}

impl OwnerCapabilityMutationRequestOperation {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            OwnerCapabilityMutationRequestOperation::Install(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Update(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Enable(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Disable(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Reinstall(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::Remove(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::AddMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::EditMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::TestMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::EnableMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::DisableMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::RemoveMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::RepairMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::ReinstallMcp(inner) => inner.validate(),
            OwnerCapabilityMutationRequestOperation::InstallMcpHostNpm(inner) => inner.validate(),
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilityMutationResponseTestStartupTimingMs {
    pub initialize: i64,
    pub prepare: i64,
    pub tools_list: i64,
    pub total: i64,
    pub transport: i64,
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
    pub startup_timing_ms: OwnerCapabilityMutationResponseTestStartupTimingMs,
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
    #[serde(rename = "8.2.0")]
    V820,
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
    #[serde(rename = "RepositoryWorkBusy")]
    RepositoryWorkBusy,
    #[serde(rename = "RepositoryWorkSuperseded")]
    RepositoryWorkSuperseded,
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
