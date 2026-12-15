// GENERATED FILE — DO NOT EDIT.
// Source: CONTRACT.json
// sha256: dd48ea563eb69a4208c6de521cd6a602322fc8af1dcabdaced6e9965197ba07d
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
    "dd48ea563eb69a4208c6de521cd6a602322fc8af1dcabdaced6e9965197ba07d";
pub const RELEASE_VERSION: &str = "2.5.30";
pub const MCP_REVISION: &str = "2026-07-28";
pub const CONTRACT_HEADER: &str = "x-developer-contract-sha256";
pub const GITNEXUS_ACCEPTANCE_RELEASE: &str = "1.6.12";
pub const NODE_BUILD_VERSION: &str = "26.15.0";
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

pub const PUBLIC_TOOL_ORDER: [&str; 15] = [
    "capabilities",
    "runner_memory",
    "manage_projects",
    "manage_artifacts",
    "manage_mcp",
    "manage_skills",
    "manage_components",
    "manage_workspaces",
    "open_repository",
    "query_history",
    "read_log_item",
    "open_ephemeral_workspace",
    "invoke",
    "finalize_turn",
    "close_repository",
];
pub const TOOL_ERROR_CODES: [&str; 19] = [
    "AmbiguousWorkingDir",
    "ExecutionInProgress",
    "InstallFailed",
    "InternalError",
    "InvalidConfig",
    "LeaseInvalid",
    "NoActiveTurn",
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

pub const TRANSPORT_ERRORS: [TransportError; 5] = [
    TransportError {
        name: "ContractGenerationMismatch",
        http: 409,
        json_rpc_code: -32000,
    },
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

pub const REPOSITORY_GIT_GUIDANCE: &str = "Git is the repository source workflow. Edit and commit in the assigned Workspace, then invoke publish_current_branch for same-branch origin publication. Developer manages Git authentication; gh is not required. GitHub MCP handles Actions, runs/jobs/logs/artifacts/releases and PR/issue collaboration, not repository source writes.";
pub const GITHUB_SERVICE_GUIDANCE: &str = "GitHub MCP provides Actions workflows/runs/jobs/logs/artifacts, releases, PR/issues and inspection; do not use Browser automation. Create/onboard: manage_projects create; clone: manage_projects clone_repository. Source/publication: Developer Git. gh is not required. Discover with provider=github or exact name; reuse schemas. Vault credentials are automatic; only credential_unavailable means missing authentication. Report unsupported operations as capability gaps.";
pub const CAPABILITY_TAXONOMY_JSON: &str = r#"[
  {
    "access": "Use runner_memory directly before opening a repository, or discover/invoke the same runner_memory authority from an open lease when the request depends on this machine.",
    "description": "Verified operational memory bound to one persistent Runner. Search it before machine-specific discovery or trial-and-error; record only stable facts and procedures that prevent future rediscovery.",
    "id": "runner-memory",
    "title": "Runner Memory"
  },
  {
    "access": "Open a repository/workspace, discover chrome-devtools, then use only the Developer-provided page-level Chrome MCP tools. new_page exposes only optional proxy:boolean for network selection. On Linux, omit proxy to use the persistent authenticated profile with Chrome's native network settings; proxy=false requests an isolated direct session. On non-Linux Runners, omit proxy or set true for the Runner-configured canonical proxy, and set false only when the owner explicitly requests a direct page. Browser executable/profile/CDP paths and all proxy URL/server/PAC/auth/environment/Chrome configuration are private Runner state and must never be constructed or supplied by the model.",
    "description": "Browse in the user's Google Chrome, where their Google account is already signed in. The existing profile, cookies and sign-in sessions are preserved across Browser restarts. Supports normal browsing, screenshots, DOM, network and performance inspection. On Linux this profile uses Chrome native network settings; on non-Linux Runners the normal page path uses the Runner-configured proxy by default. Page enumeration/control remains Work-Session scoped; close_page can close only a page owned by that Work Session, never the whole browser or another session/pre-existing tab.",
    "id": "browser",
    "title": "Browser"
  },
  {
    "access": "Open a repository/workspace, then use manage_execution only when a real running process/backend is required. Never invent a timeout; omit timeout_secs for keep-running/until-stopped intent. Before starting another ongoing app server, reuse the existing running job when possible; if replacing it, stop the old canonical job first. Do not keep a Turn open solely to preserve the job or URL. Hosted verification/build/package/release still belongs to GitHub Actions when available.",
    "description": "Interactive app with a backend -> Managed Execution. One durable asynchronous lifecycle owns Runner-local processes and internally adapted child MCP Tasks. Managed jobs are independent of Turn lifetime and should be reused across Turns when they are the same ongoing owner application. Static file/document/site -> Artifact. Temporary visual inspection -> Preview.",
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
    "access": "Call manage_projects create with project to create local + GitHub repositories; add one working_dirs path to onboard an existing folder. Use clone_repository for an existing remote, then open_repository. delete only unregisters the Project.",
    "description": "Create local/private GitHub repositories, onboard existing folders, clone and inspect Projects, and open branch Workspaces. Developer handles Git/GitHub credentials; gh and browser setup are not required.",
    "id": "projects-workspaces",
    "title": "Projects & Workspaces"
  },
  {
    "access": "Use manage_mcp for provider lifecycle. Use GitHub MCP for Actions, artifacts, releases and collaboration, not Browser automation; Git source/publication uses Developer native Git. Discover an exact schema once and reuse it.",
    "description": "Manage configured MCP providers and external integration capabilities without exposing every child tool eagerly.",
    "id": "integrations-mcp",
    "title": "Integrations & MCP"
  },
  {
    "access": "After open_repository, use query_history(scope=repository, view=artifacts) for older registered Artifacts. Registered Artifact URLs are already Developer-hosted: prefer local_path/local_url locally and use online_url directly for remote owner access. Do not create Preview or managed HTTP hosting merely to turn an existing static Artifact into a link.",
    "description": "Static file/document/site -> Artifact. Artifacts are Developer's canonical way to retain, retrieve and share static user-facing files such as HTML, PDF, images, documents, reports and exports. Registered Artifacts may expose local_url and online_url; use online_url directly for remote owner access. Do not start a server, managed execution, Preview, reverse proxy, tunnel or external host solely to share static content. open_repository includes the latest bounded Artifact page and query_history pages older registrations.",
    "id": "repository-history-artifacts",
    "title": "Repository History & Artifacts"
  },
  {
    "access": "Use manage_artifacts/manage_credentials/manage_components/onboarding/get_logs as dedicated owner controls.",
    "description": "Owner operations include the canonical static-sharing path: static file/document/site -> manage_artifacts -> Artifact local_url/online_url. Credentials, components, onboarding and Runner observability remain dedicated controls. Interactive backends use Managed Execution; temporary inspection uses Preview.",
    "id": "owner-operations",
    "title": "Owner Operations"
  }
]"#;
pub const SERVER_DISCOVER_RESULT_JSON: &str = r#"{
  "_meta": {
    "io.modelcontextprotocol/serverInfo": {
      "name": "repository-runtime",
      "version": "2.5.30"
    }
  },
  "cacheScope": "private",
  "capabilities": {
    "events": {},
    "extensions": {
      "ir.7x0.developer/contractGeneration": {
        "contract_sha256": "dd48ea563eb69a4208c6de521cd6a602322fc8af1dcabdaced6e9965197ba07d",
        "mcp_revision": "2026-07-28",
        "release_version": "2.5.30"
      }
    },
    "tools": {}
  },
  "instructions": "An active Developer Turn is a continuous working session. MUST use review.owner_input_requests for owner questions/approvals. Owner replies continue the same Turn. Continue independent work while waiting. Do not send a final answer or finalize merely to request input. Developer is local-first. Use discover_tools and search runner_memory. Runner-local long work MUST use manage_execution+operation_ref; verify/build/package/release uses GitHub MCP/Actions, never manage_execution. Browser is Developer-owned. Owner files: register it with manage_artifacts before Turn finalization using exact live lease/work_session/turn_id. Finalize/close never publish Git. Review Handoff and Onboarding every Turn; read fully per new conversation. GitHub repo create/onboard: manage_projects create. GitHub services: GitHub MCP, not Browser; gh not required. Durable artifacts/jobs outlive Turns; do not keep a Turn open only to preserve them.",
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
    "description": "High-level Developer capability map. Shows the stable capability categories models should know without blind search: Runner Memory, Browser, Execution, Terminals, Files, Code Intelligence, Shrimp Task Planning & Authority, Skills, Projects & Workspaces, Integrations & MCP, Repository History & Artifacts, and Owner Operations. Repository artifact retrieval uses the top-level query_history tool directly; no discover_tools step is required. This is navigation only; detailed child tools remain lazy through discover_tools/invoke.",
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
                "NoActiveTurn",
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
    "description": "Runner Memory is verified MACHINE-OPERATION memory owned by one persistent Runner/machine and is strictly independent of repository, project and task state. Before machine-specific discovery or trial-and-error, search this Runner first. Allowed content is stable machine facts/procedures such as executable/tool locations, machine-specific Browser/Chrome/ADB/terminal procedures, machine limitations, and repeatable machine procedures that prevent rediscovery. Repository/project/task names or paths, phases, benchmarks, audits, decisions/findings, commits/branches, task progress and project-specific continuation guidance are forbidden and are rejected server-side. search returns only bounded snippets and metadata from the valid machine-only corpus; get returns one full valid record by id. Before recording, search for an existing record and update it when applicable. Never store transient output, noisy observations, credentials or secrets.",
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
                "NoActiveTurn",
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
    "description": "Create, onboard and manage repositories using Developer-managed Git/GitHub credentials. For a new local + private GitHub repository, use action=create with project; omit working_dirs. To onboard an existing folder, use create with one working_dirs path. No gh, token handling or GitHub website is required. clone_repository retrieves an existing remote. delete unregisters the Project only; it does not delete local files or the GitHub repository. Git handles source work. Use get_git_ruleset/set_git_ruleset for rules and invoke publish_current_branch during active branch work; push_repository is the separate safe lifecycle/handoff publication operation. Never force or discard WIP.",
    "inputSchema": {
      "oneOf": [
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "list",
              "description": "List registered Projects, repository root and GitHub credential availability."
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
              "const": "doctor",
              "description": "Inspect Runner configuration without opening a lease or starting providers."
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
              "const": "repair",
              "description": "Back up and repair only invalid Runner configuration references; preserve repositories and credentials."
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
              "const": "reset_runtime",
              "description": "Explicit emergency configuration reset; requires reset_minimal confirmation and preserves repository data."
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
              "const": "create",
              "description": "Create a new local AND private GitHub repository using the Vault credential, then register it. Omit working_dirs for a new repository; supply one existing folder to onboard it. No gh, API token or browser setup is needed."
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
              "const": "set_working_dirs",
              "description": "Explicitly reassign a registered Project to one existing Git worktree; rejects active ownership or preserved branch Workspaces."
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
              "const": "inspect_repository",
              "description": "Inspect an existing local Git folder without changing it or registering it."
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
              "const": "initialize_repository",
              "description": "Exceptional explicit Git initialization; normal creation/onboarding uses create instead."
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
              "const": "materialize",
              "description": "Materialize an exact supplied Git commit into the supplied runtime target and register it; never guess a ref or SHA."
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
              "const": "list_remote_repositories",
              "description": "List accessible GitHub repositories with the existing Vault credential; no token handling or browser required."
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
              "const": "clone_repository",
              "description": "Clone or reuse an existing GitHub repository and register its local Project with Developer-managed credentials."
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
              "const": "fetch_repository",
              "description": "Explicitly fetch a registered repository without changing its worktree."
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
              "const": "pull_repository",
              "description": "Explicit ff-only synchronization of an idle registered repository; never merge, rebase or reset."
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
              "const": "push_repository",
              "description": "Safe idle Project/handoff publication; requires clean tracked non-diverged state. During active branch work use invoke publish_current_branch instead."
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
              "const": "create_zip",
              "description": "Export committed HEAD as a source ZIP; exclude dirty/untracked WIP and leave it unchanged."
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
              "const": "delete",
              "description": "Remove only the Developer Project registration. Preserve local files and the remote GitHub repository."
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
              "const": "plan",
              "description": "Read the existing Project Shrimp task authority; does not create another plan or start a provider."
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
              "const": "repository_sync_status",
              "description": "Inspect local/remote tracking status without fetching or mutating source."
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
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "get_git_ruleset",
              "description": "Read the one effective Git ruleset shared by all Project worktrees."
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
              "const": "set_git_ruleset",
              "description": "Validate and atomically replace the complete shared Git ruleset; never partially install it."
            },
            "project": {
              "minLength": 1,
              "type": "string"
            },
            "ruleset": {
              "additionalProperties": false,
              "properties": {
                "branches": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "creation_bases": {
                        "description": "Allowed local branch names for creation. Empty permits any explicitly supplied base. HEAD is resolved to its local symbolic branch; anonymous commits cannot satisfy a restricted base.",
                        "items": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "type": "array",
                        "uniqueItems": true
                      },
                      "protected": {
                        "description": "Reject deletion of this branch. Non-fast-forward and cross-branch publication are always rejected by Developer.",
                        "type": "boolean"
                      },
                      "selector": {
                        "oneOf": [
                          {
                            "additionalProperties": false,
                            "properties": {
                              "exact": {
                                "minLength": 1,
                                "type": "string"
                              }
                            },
                            "required": [
                              "exact"
                            ],
                            "type": "object"
                          },
                          {
                            "additionalProperties": false,
                            "properties": {
                              "pattern": {
                                "description": "Anchored Rust regular expression (^...$). Matching multiple selectors is rejected.",
                                "minLength": 2,
                                "type": "string"
                              }
                            },
                            "required": [
                              "pattern"
                            ],
                            "type": "object"
                          }
                        ]
                      }
                    },
                    "required": [
                      "selector",
                      "creation_bases",
                      "protected"
                    ],
                    "type": "object"
                  },
                  "minItems": 1,
                  "type": "array"
                },
                "version": {
                  "const": 1,
                  "type": "integer"
                }
              },
              "required": [
                "version",
                "branches"
              ],
              "type": "object"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "project",
            "ruleset"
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
                "components_ready": {
                  "type": "boolean"
                },
                "config_valid": {
                  "type": "boolean"
                },
                "host_files_configured": {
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
                "model_work_ready": {
                  "type": "boolean"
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
                "changed",
                "host_files_configured",
                "components_ready",
                "model_work_ready"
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
            },
            {
              "additionalProperties": false,
              "properties": {
                "kind": {
                  "const": "git_ruleset"
                },
                "project": {
                  "minLength": 1,
                  "type": "string"
                },
                "ruleset": {
                  "additionalProperties": false,
                  "properties": {
                    "branches": {
                      "items": {
                        "additionalProperties": false,
                        "properties": {
                          "creation_bases": {
                            "description": "Allowed local branch names for creation. Empty permits any explicitly supplied base. HEAD is resolved to its local symbolic branch; anonymous commits cannot satisfy a restricted base.",
                            "items": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "type": "array",
                            "uniqueItems": true
                          },
                          "protected": {
                            "description": "Reject deletion of this branch. Non-fast-forward and cross-branch publication are always rejected by Developer.",
                            "type": "boolean"
                          },
                          "selector": {
                            "oneOf": [
                              {
                                "additionalProperties": false,
                                "properties": {
                                  "exact": {
                                    "minLength": 1,
                                    "type": "string"
                                  }
                                },
                                "required": [
                                  "exact"
                                ],
                                "type": "object"
                              },
                              {
                                "additionalProperties": false,
                                "properties": {
                                  "pattern": {
                                    "description": "Anchored Rust regular expression (^...$). Matching multiple selectors is rejected.",
                                    "minLength": 2,
                                    "type": "string"
                                  }
                                },
                                "required": [
                                  "pattern"
                                ],
                                "type": "object"
                              }
                            ]
                          }
                        },
                        "required": [
                          "selector",
                          "creation_bases",
                          "protected"
                        ],
                        "type": "object"
                      },
                      "minItems": 1,
                      "type": "array"
                    },
                    "version": {
                      "const": 1,
                      "type": "integer"
                    }
                  },
                  "required": [
                    "version",
                    "branches"
                  ],
                  "type": "object"
                }
              },
              "required": [
                "kind",
                "project",
                "ruleset"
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
                "NoActiveTurn",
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
    "description": "Static file/document/site -> Artifact. Manage Developer-owned user-facing static Artifacts that the owner may need to download, reopen or access online across Turns, including HTML documents/static sites, PDFs, images, reports, exported data and generated documents. register records an existing local file or directory and immediately returns its Artifact descriptor; when serving is available that descriptor includes local_url and online_url so the model can give the owner the link without another discovery call. If the owner asks for a static deliverable to be online/shareable/openable by URL or available after the current Turn, register it and use its Developer online_url when present. Do not start manage_execution, a local HTTP server, Preview, Caddy, Cloudflare, a tunnel, reverse proxy or external host solely to expose static content. Use Preview only for temporary inspection and manage_execution only when a real running backend/process is required. Artifact lifetime is independent of the current Turn unless the Artifact is explicitly removed. list/search inspect known artifacts and roots; remove forgets metadata only; index-root/consolidate-export/rebase retain their existing inventory semantics.",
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
        "lease": {
          "description": "Optional live repository lease used only by action=register for exact Turn attribution. Registration still succeeds machine-globally if attribution validation fails.",
          "minLength": 1,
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
        "turn_id": {
          "description": "Optional exact active Turn used only by action=register together with lease.",
          "minLength": 1,
          "type": "string"
        },
        "version": {
          "type": "string"
        },
        "work_session": {
          "description": "Optional repository work_session to validate for action=register Turn attribution; when omitted the lease current work session is used.",
          "minLength": 1,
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
                "NoActiveTurn",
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
                "NoActiveTurn",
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
    "description": "Manage Runner-global Agent Skills. list reports installed/enabled/removed state, provenance, dependencies, and backend-derived allowed/blocked actions. install adds a new Developer-managed Skill and enables it globally for new leases; update preserves source identity; enable/disable changes the Runner-global active set for new leases; remove takes a Skill out of the Runner registry while retaining immutable package history; reinstall restores a removed Skill or repairs an installed managed package when available. The mandatory system delivery Skill remains always active, but its content may use a managed runtime override for new leases; models may install or update that system override only when the current owner explicitly requests the policy change, never autonomously. baseline enables an approved Skill closure globally. Skills are never owned by Projects. Call directly without a repository or lease.",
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
            "name": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "source_path": {
              "minLength": 1,
              "type": "string"
            },
            "source_url": {
              "minLength": 1,
              "type": "string"
            },
            "version": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "name",
            "source_path",
            "source_url",
            "version"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "update"
            },
            "name": {
              "minLength": 1,
              "type": "string"
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            },
            "source_path": {
              "minLength": 1,
              "type": "string"
            },
            "source_url": {
              "minLength": 1,
              "type": "string"
            },
            "version": {
              "minLength": 1,
              "type": "string"
            }
          },
          "required": [
            "action",
            "name",
            "source_path",
            "source_url",
            "version"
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
              "const": "baseline"
            },
            "names": {
              "items": {
                "minLength": 1,
                "type": "string"
              },
              "minItems": 1,
              "type": "array",
              "uniqueItems": true
            },
            "runner": {
              "minLength": 1,
              "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
              "type": "string"
            }
          },
          "required": [
            "action",
            "names"
          ],
          "type": "object"
        }
      ],
      "type": "object"
    },
    "name": "manage_skills",
    "outputSchema": {
      "anyOf": [
        {
          "oneOf": [
            {
              "additionalProperties": false,
              "properties": {
                "membership_effect": {
                  "type": "string"
                },
                "skills": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "allowed_actions": {
                        "items": {
                          "enum": [
                            "install",
                            "update",
                            "enable",
                            "disable",
                            "remove",
                            "reinstall"
                          ],
                          "type": "string"
                        },
                        "type": "array"
                      },
                      "blocked_actions": {
                        "items": {
                          "additionalProperties": false,
                          "properties": {
                            "action": {
                              "enum": [
                                "update",
                                "enable",
                                "disable",
                                "remove",
                                "reinstall"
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
                      "dependency_complete": {
                        "type": "boolean"
                      },
                      "enabled": {
                        "type": "boolean"
                      },
                      "installed": {
                        "type": "boolean"
                      },
                      "lifecycle_class": {
                        "enum": [
                          "system",
                          "core",
                          "imported"
                        ],
                        "type": "string"
                      },
                      "name": {
                        "type": "string"
                      },
                      "origin": {
                        "type": "object"
                      },
                      "package_path": {
                        "type": "string"
                      },
                      "provenance": {
                        "additionalProperties": false,
                        "properties": {
                          "fallback": {
                            "enum": [
                              "release"
                            ],
                            "type": "string"
                          },
                          "kind": {
                            "enum": [
                              "release",
                              "declared",
                              "managed-system-override"
                            ],
                            "type": "string"
                          },
                          "package_sha256": {
                            "type": "string"
                          },
                          "source_url": {
                            "type": "string"
                          },
                          "version": {
                            "type": "string"
                          }
                        },
                        "required": [
                          "kind"
                        ],
                        "type": "object"
                      },
                      "remediation": {
                        "type": "string"
                      },
                      "removed": {
                        "type": "boolean"
                      }
                    },
                    "required": [
                      "name",
                      "installed",
                      "enabled",
                      "removed",
                      "lifecycle_class",
                      "dependency_complete",
                      "origin",
                      "provenance",
                      "allowed_actions",
                      "blocked_actions"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                }
              },
              "required": [
                "skills",
                "membership_effect"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "name": {
                  "type": "string"
                },
                "sha256": {
                  "type": "string"
                },
                "source_url": {
                  "type": "string"
                },
                "version": {
                  "type": "string"
                }
              },
              "required": [
                "name",
                "source_url",
                "version",
                "sha256"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "changed": {
                  "type": "boolean"
                },
                "membership_effect": {
                  "type": "string"
                }
              },
              "required": [
                "changed",
                "membership_effect"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "capabilities": {
                  "type": "object"
                }
              },
              "required": [
                "capabilities"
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
                "NoActiveTurn",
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
    "description": "Manage Runner-global installed components without a repository or lease. list returns inventory/status, selected membership, dependencies and in-use state. select/deselect enable/disable global selection. install/repair/remove reuse the same component authority as the owner UI, including active-use and core/baseline protections. Existing healthy local artifacts are reused before acquisition; install/repair may acquire missing artifacts only when requested. Component selection is separate from MCP provider enablement; use manage_mcp for provider settings.",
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
              "const": "refresh"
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
              "const": "select"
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
            "id"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "deselect"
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
            "id"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "install"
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
            "id"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "install-selected"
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
              "const": "install-baseline"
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
              "const": "update-all"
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
            "id"
          ],
          "type": "object"
        },
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "remove"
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
            "id"
          ],
          "type": "object"
        }
      ],
      "type": "object"
    },
    "name": "manage_components",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": true,
          "properties": {
            "kind": {
              "enum": [
                "component_snapshot",
                "component_mutation"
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
            "code": {
              "enum": [
                "AmbiguousWorkingDir",
                "ExecutionInProgress",
                "InstallFailed",
                "InternalError",
                "InvalidConfig",
                "LeaseInvalid",
                "NoActiveTurn",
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
                "NoActiveTurn",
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
    "description": "Open one already-registered repository on an explicitly selected Runner. Start a Turn for a new task; reopening the same Conversation while owner input is pending resumes its existing Turn and resources. Ask all owner questions through review.owner_input_requests in Live Guidance, never by ending the host chat. The calling model MUST explicitly copy the current user message into user_prompt; ChatGPT does not supply it automatically. user_prompt is the sole product-level prompt ingress and is persisted immediately in the repository-scoped Conversation before any tool action. The response returns the current Handoff once, a bounded newest-first repository_artifacts page of registered Artifact descriptors with local-first access metadata, current Conversation context, newest 10 Turn headers with only the active Turn hydrated to its latest 20 compact log rows, and non-empty live execution awareness. Older registered Artifacts are paged directly with top-level query_history(scope=repository, view=artifacts); no discover_tools step or Prompt/Log hydration is required. Registered Artifacts are already Developer-hosted resources. Prefer local_path/local_url on the current Runner and use online_url directly for remote owner access. Do not create a Preview, managed HTTP server, reverse proxy, tunnel or external host merely to turn an existing static Artifact into a link. Raw host conversation identifiers are never stored or exposed. Conversation identity persists independently of leases. Generic hosts must explicitly reuse conversation_id; ChatGPT uses host metadata, never a model-copied session identifier. On every open, repository-owned .developer/PROJECT_POLICY.md is read afresh and supplied as advisory repository policy alongside configured project instructions; it does not override system or developer instructions. An explicit branch uses a stable exclusive linked-worktree Workspace; different branches may work concurrently. Project policy and Shrimp remain shared; Turn/Handoff/history are Workspace-scoped. A continuing Conversation resumes its assigned Workspace when branch is omitted. Creating or reassigning a branch requires explicit owner authorization via authorize_branch_change. Missing branches require base_ref; no implicit Git integration or deployment occurs. Git is available for source work. Developer manages Git credentials. Repository Git rules are supplied automatically. Use publish_current_branch for the assigned branch and GitHub MCP for GitHub services/Actions; gh is not required.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "authorize_branch_change": {
          "description": "Set true only when the current owner request explicitly authorizes creating, switching or reassigning the Conversation branch. Omit for automatic continuation. take_over transfers lease ownership only.",
          "type": "boolean"
        },
        "base_ref": {
          "description": "Explicit base for an owner-authorized missing local branch. Requires authorize_branch_change=true; rejected for an existing branch. No implicit fetch or guessed base.",
          "maxLength": 1024,
          "minLength": 1,
          "type": "string"
        },
        "branch": {
          "description": "Optional exact local branch. Omit to resume this Conversation's assigned Workspace automatically. A new Conversation without branch retains legacy repository opening. Repository Git rules apply; never switch branches inside a bound Workspace.",
          "maxLength": 255,
          "minLength": 1,
          "type": "string"
        },
        "conversation_id": {
          "description": "Generic MCP hosts: omit to create a conversation; pass the returned conversation_id to resume it across lease releases and restarts. ChatGPT host metadata resolves the conversation automatically; an explicit conflicting ID is rejected.",
          "minLength": 1,
          "type": "string"
        },
        "interaction_id": {
          "description": "Preferred opaque UUID v4 generated once for the current user message and reused unchanged across every Developer call made while handling that message. Older clients may omit it: the Runner then uses trusted host ingress identity when available, otherwise it reuses only the current active Turn whose exact user_prompt bytes match. A completed Turn is never reused by this fallback.",
          "maxLength": 36,
          "minLength": 36,
          "pattern": "^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-4[0-9a-fA-F]{3}-[89aAbB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}$",
          "type": "string"
        },
        "known_handoff_sha256": {
          "description": "Hash of a Handoff body this client already has. Only an exact match suppresses that unchanged body; omit to request the full current body.",
          "pattern": "^[a-f0-9]{64}$",
          "type": "string"
        },
        "repository": {
          "type": "string"
        },
        "runner": {
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string"
        },
        "take_over": {
          "description": "Use true only when the owner explicitly requests taking over an existing branch session. Requires branch. Transfers an idle lease to this conversation without changing files or Git state; the previous lease is closed before the new sole owner is opened. Active operations must finish or be stopped through existing execution controls first. Omit for normal branch isolation; never use to share a checkout between models.",
          "type": "boolean"
        },
        "user_prompt": {
          "maxLength": 120000,
          "minLength": 1,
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
        "repository",
        "user_prompt"
      ],
      "type": "object"
    },
    "name": "open_repository",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "branch": {
              "description": "The explicitly assigned Git branch, when requested.",
              "type": "string"
            },
            "conversation": {
              "additionalProperties": false,
              "properties": {
                "conversation_id": {
                  "minLength": 1,
                  "type": "string"
                },
                "created_at": {
                  "minimum": 0,
                  "type": "integer"
                },
                "current_turn_id": {
                  "minLength": 1,
                  "type": "string"
                },
                "metadata": {
                  "type": "object"
                },
                "turn_count": {
                  "minimum": 0,
                  "type": "integer"
                },
                "updated_at": {
                  "minimum": 0,
                  "type": "integer"
                }
              },
              "required": [
                "conversation_id",
                "created_at",
                "updated_at",
                "turn_count"
              ],
              "type": "object"
            },
            "critical_path": {
              "additionalProperties": false,
              "properties": {
                "current_task": {
                  "additionalProperties": false,
                  "properties": {
                    "id": {
                      "maxLength": 128,
                      "minLength": 1,
                      "type": "string"
                    },
                    "name": {
                      "maxLength": 240,
                      "minLength": 1,
                      "type": "string"
                    },
                    "status": {
                      "maxLength": 64,
                      "minLength": 1,
                      "type": "string"
                    }
                  },
                  "required": [
                    "id",
                    "name",
                    "status"
                  ],
                  "type": "object"
                },
                "next_action": {
                  "maxLength": 480,
                  "type": "string"
                },
                "plan_revision": {
                  "pattern": "^[a-f0-9]{64}$",
                  "type": "string"
                },
                "remaining_gates": {
                  "items": {
                    "maxLength": 480,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 6,
                  "type": "array"
                }
              },
              "required": [
                "plan_revision",
                "remaining_gates",
                "next_action"
              ],
              "type": "object"
            },
            "git": {
              "additionalProperties": false,
              "description": "Bounded current Git state for model orientation. Never contains full diff content.",
              "properties": {
                "branch": {
                  "maxLength": 256,
                  "minLength": 1,
                  "type": "string"
                },
                "changed_file_count": {
                  "minimum": 0,
                  "type": "integer"
                },
                "changed_files": {
                  "items": {
                    "maxLength": 1024,
                    "minLength": 1,
                    "type": "string"
                  },
                  "maxItems": 50,
                  "type": "array"
                },
                "changed_files_has_more": {
                  "type": "boolean"
                },
                "diff_stat": {
                  "maxLength": 2001,
                  "type": "string"
                },
                "dirty": {
                  "type": "boolean"
                },
                "head": {
                  "maxLength": 64,
                  "minLength": 1,
                  "type": "string"
                }
              },
              "required": [
                "dirty",
                "changed_file_count",
                "changed_files",
                "changed_files_has_more"
              ],
              "type": "object"
            },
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
                "continuity": {
                  "description": "Comprehensive current Handoff Markdown: objective and constraints, implementation/environment state, decisions, exact evidence references, failures, open work and executable continuation. Review every Turn; update changed facts without secrets or invented evidence.",
                  "type": "string"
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
                "onboarding": {
                  "description": "Repository Onboarding Markdown: product/users/domain/glossary, architecture/context/interfaces/data/security, development/delivery/operations, history/decisions and authoritative references. Review every Turn and update changed facts; stable knowledge separate from current work.",
                  "type": "string"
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
            "handoff_sha256": {
              "description": "Digest of the current Handoff body. Matching known_handoff_sha256 means the omitted body is unchanged.",
              "pattern": "^[a-f0-9]{64}$",
              "type": "string"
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
                      "artifact_has_more": {
                        "type": "boolean"
                      },
                      "artifact_next_cursor": {
                        "minLength": 1,
                        "type": "string"
                      },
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
                        "maxItems": 20,
                        "type": "array"
                      },
                      "completed_at": {
                        "minimum": 0,
                        "type": "integer"
                      },
                      "conversation_id": {
                        "minLength": 1,
                        "type": "string"
                      },
                      "hydrated": {
                        "type": "boolean"
                      },
                      "log_has_more": {
                        "type": "boolean"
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
                            "request_preview": {
                              "type": "string"
                            },
                            "result_preview": {
                              "type": "string"
                            },
                            "status": {
                              "type": "string"
                            },
                            "summary": {
                              "minLength": 1,
                              "type": "string"
                            },
                            "tool": {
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
                      "log_next_cursor": {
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
                      "started_at": {
                        "minimum": 0,
                        "type": "integer"
                      },
                      "status": {
                        "minLength": 1,
                        "type": "string"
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
                      "conversation_id",
                      "ordinal",
                      "started_at",
                      "status",
                      "hydrated"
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
            "repository_artifacts": {
              "description": "Bounded newest-first registered Artifact page. Each item includes source Turn/Conversation identity plus derived local-first access metadata; URLs are response-only and are never persisted as a second Artifact authority.",
              "type": "object"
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
              "description": "Developer-issued opaque identity of the Turn created by this open_repository interaction.",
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
            "turn_id",
            "conversation",
            "git",
            "history",
            "repository_artifacts"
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
                "NoActiveTurn",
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
    "description": "Use scope=repository for unified newest-first headers across all Project branches; optional branch filters before pagination. Browse repository Conversations, Turn evidence, and registered Artifacts lazily. Select conversation_id to inspect prior chats. With turn_id, view selects prompt, logs, artifacts or final_state independently and preserves per-Turn artifact_cursor pagination. Without turn_id, scope=repository plus view=artifacts returns a flat repository_artifacts page directly from the existing Artifact history authority using cursor plus artifact_limit; it does not hydrate Prompt/Log bodies and requires no discover_tools step. Prefer local_path/local_url on the current Runner; online_url is secondary remote access. view=conversations returns descriptor pages only.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "artifact_cursor": {
          "minLength": 1,
          "type": "string"
        },
        "artifact_limit": {
          "default": 20,
          "maximum": 20,
          "minimum": 1,
          "type": "integer"
        },
        "branch": {
          "description": "Optional exact branch filter over unified repository Turn headers, applied before pagination. Omit for all branches.",
          "minLength": 1,
          "type": "string"
        },
        "conversation_id": {
          "description": "Select any existing Conversation in the leased repository; omitted selects the current host Conversation.",
          "minLength": 1,
          "type": "string"
        },
        "cursor": {
          "description": "Generic page cursor. For scope=repository, view=artifacts and no turn_id, this is the repository Artifact continuation cursor returned by the previous repository_artifacts page.",
          "minLength": 1,
          "type": "string"
        },
        "kind": {
          "minLength": 1,
          "type": "string"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "limit": {
          "default": 10,
          "maximum": 10,
          "minimum": 1,
          "type": "integer"
        },
        "log_cursor": {
          "minLength": 1,
          "type": "string"
        },
        "log_limit": {
          "default": 20,
          "maximum": 20,
          "minimum": 1,
          "type": "integer"
        },
        "repository": {
          "minLength": 1,
          "type": "string"
        },
        "scope": {
          "description": "Default conversation. repository pages Turns across all Conversations, except scope=repository with view=artifacts and no turn_id, which pages flat registered Artifact history directly without loading Turn Prompt/Log bodies.",
          "pattern": "^(conversation|repository)$",
          "type": "string"
        },
        "status": {
          "minLength": 1,
          "type": "string"
        },
        "tool": {
          "minLength": 1,
          "type": "string"
        },
        "turn_id": {
          "minLength": 1,
          "type": "string"
        },
        "view": {
          "description": "Optional lazy selection. conversations lists repository Conversation descriptors. With turn_id selects only that Turn evidence; artifacts then retain per-Turn artifact_cursor continuation. Without turn_id, scope=repository plus artifacts returns the flat repository_artifacts page using cursor plus artifact_limit; other selected evidence remains Turn-paged.",
          "pattern": "^(conversations|prompt|logs|artifacts|final_state)$",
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
            "conversation": {
              "additionalProperties": false,
              "properties": {
                "conversation_id": {
                  "minLength": 1,
                  "type": "string"
                },
                "created_at": {
                  "minimum": 0,
                  "type": "integer"
                },
                "current_turn_id": {
                  "minLength": 1,
                  "type": "string"
                },
                "metadata": {
                  "type": "object"
                },
                "turn_count": {
                  "minimum": 0,
                  "type": "integer"
                },
                "updated_at": {
                  "minimum": 0,
                  "type": "integer"
                }
              },
              "required": [
                "conversation_id",
                "created_at",
                "updated_at",
                "turn_count"
              ],
              "type": "object"
            },
            "conversations": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "conversation_id": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "created_at": {
                    "minimum": 0,
                    "type": "integer"
                  },
                  "current_turn_id": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "metadata": {
                    "type": "object"
                  },
                  "turn_count": {
                    "minimum": 0,
                    "type": "integer"
                  },
                  "updated_at": {
                    "minimum": 0,
                    "type": "integer"
                  }
                },
                "required": [
                  "conversation_id",
                  "created_at",
                  "updated_at",
                  "turn_count"
                ],
                "type": "object"
              },
              "maxItems": 10,
              "type": "array"
            },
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
            "repository_artifacts": {
              "description": "Present for scope=repository, view=artifacts. Flat registered Artifact page with source identity and derived local-first access metadata; no Prompt/Log bodies are hydrated.",
              "type": "object"
            },
            "turns": {
              "items": {
                "additionalProperties": false,
                "properties": {
                  "artifact_has_more": {
                    "type": "boolean"
                  },
                  "artifact_next_cursor": {
                    "minLength": 1,
                    "type": "string"
                  },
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
                    "maxItems": 20,
                    "type": "array"
                  },
                  "completed_at": {
                    "minimum": 0,
                    "type": "integer"
                  },
                  "conversation_id": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "hydrated": {
                    "type": "boolean"
                  },
                  "log_has_more": {
                    "type": "boolean"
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
                        "request_preview": {
                          "type": "string"
                        },
                        "result_preview": {
                          "type": "string"
                        },
                        "status": {
                          "type": "string"
                        },
                        "summary": {
                          "minLength": 1,
                          "type": "string"
                        },
                        "tool": {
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
                  "log_next_cursor": {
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
                  "started_at": {
                    "minimum": 0,
                    "type": "integer"
                  },
                  "status": {
                    "minLength": 1,
                    "type": "string"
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
                  "conversation_id",
                  "ordinal",
                  "started_at",
                  "status",
                  "hydrated"
                ],
                "type": "object"
              },
              "type": "array"
            }
          },
          "required": [
            "kind",
            "conversation",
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
                "NoActiveTurn",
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
                "NoActiveTurn",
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
    "description": "Create or resume a durable non-Git workspace on the selected Runner and start one Turn for the current user request. Copy the exact user message into user_prompt. Omit workspace only to create a new workspace; reuse the returned workspace identity for later turns. Use the returned lease, turn_id and work_session with invoke to discover and execute tools. Use review.owner_input_requests for every owner question or approval. Owner replies continue this same Turn; continue independent work while waiting. Finalize only terminal work with owner input resolved; close_repository releases the lease.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "interaction_id": {
          "description": "Preferred opaque UUID v4 generated once for the current user message and reused unchanged across every Developer call made while handling that message. Older clients may omit it: the Runner then uses trusted host ingress identity when available, otherwise it reuses only the current active Turn whose exact user_prompt bytes match. A completed Turn is never reused by this fallback.",
          "maxLength": 36,
          "minLength": 36,
          "pattern": "^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-4[0-9a-fA-F]{3}-[89aAbB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}$",
          "type": "string"
        },
        "runner": {
          "description": "Optional explicit override for internal callers. Normal use inherits the owner-selected Runner.",
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string"
        },
        "title": {
          "type": "string"
        },
        "user_prompt": {
          "description": "Exact current user message, copied verbatim. Establishes the workspace Turn before invoke can execute tools.",
          "maxLength": 120000,
          "minLength": 1,
          "type": "string"
        },
        "workspace": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "user_prompt"
      ],
      "type": "object"
    },
    "name": "open_ephemeral_workspace",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "conversation_id": {
              "description": "Durable workspace conversation identity.",
              "minLength": 1,
              "type": "string"
            },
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
            "turn_id": {
              "description": "Active Turn for this user request. Pass it to invoke and finalize_turn.",
              "minLength": 1,
              "type": "string"
            },
            "work_session": {
              "description": "Work Session owning this workspace Turn. Reuse it with invoke and close_repository.",
              "minLength": 1,
              "type": "string"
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
            "tools",
            "turn_id",
            "work_session",
            "conversation_id"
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
                "NoActiveTurn",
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
    "description": "Invoke one detailed tool from the immutable catalog of an open lease. If the current Turn already has a linked tool result, review_of must equal that latest linked_event_id and review must answer the six independent semantic questions plus Handoff-update, Turn-finalization and Runner-Memory questions; omit both before the first linked result. invoke requires review.turn_finalization=continue. The same call carries only the bounded handoff_delta plus next_action, with no acknowledgement-only round trip. The Runner atomically merges the delta into the single evolving structured Handoff before executing the next action. Non-empty semantic review answers are persisted into the current Turn chronology. Do not copy chronological tool activity into Handoff. Optional work_session selects the Work Session returned by open_repository. Every invocation must name the returned active turn_id. Open a Turn for a new task with open_repository or open_ephemeral_workspace. Continue owner replies and independent work in the existing Turn; do not reopen merely to ask or wait. invoke never begins an implicit Turn. Discover an exact tool schema once when needed; reuse its descriptor instead of repeatedly rediscovering it.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "arguments": {
          "type": "object"
        },
        "handoff_delta": {
          "additionalProperties": false,
          "description": "Bounded update to the one canonical current repository Handoff. Only fields that changed are sent; the Runner atomically merges them into the singleton document.",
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
            "continuity": {
              "description": "Comprehensive current Handoff Markdown: objective and constraints, implementation/environment state, decisions, exact evidence references, failures, open work and executable continuation. Review every Turn; update changed facts without secrets or invented evidence.",
              "type": "string"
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
            "onboarding": {
              "description": "Repository Onboarding Markdown: product/users/domain/glossary, architecture/context/interfaces/data/security, development/delivery/operations, history/decisions and authoritative references. Review every Turn and update changed facts; stable knowledge separate from current work.",
              "type": "string"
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
          "type": "object"
        },
        "interaction_id": {
          "description": "Preferred opaque UUID v4 generated once for the current user message and reused unchanged across every Developer call made while handling that message. Older clients may omit it: the Runner then uses trusted host ingress identity when available, otherwise it reuses only the current active Turn whose exact user_prompt bytes match. A completed Turn is never reused by this fallback.",
          "maxLength": 36,
          "minLength": 36,
          "pattern": "^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-4[0-9a-fA-F]{3}-[89aAbB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}$",
          "type": "string"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "next_action": {
          "maxLength": 480,
          "minLength": 1,
          "type": "string"
        },
        "review": {
          "additionalProperties": false,
          "description": "Independent answers for the previous linked tool result. Required by runtime when review_of is required; omit both before the first linked result. Empty semantic strings mean no update for that category.",
          "properties": {
            "blocker": {
              "maxLength": 480,
              "type": "string"
            },
            "continuation": {
              "maxLength": 480,
              "type": "string"
            },
            "decision": {
              "maxLength": 480,
              "type": "string"
            },
            "finding": {
              "maxLength": 480,
              "type": "string"
            },
            "guidance_answers": {
              "description": "When Live Guidance is delivered, answer in assistant commentary and persist the same answers here on the next exact review_of call. Close-after-response requires finalize_turn or close_repository with turn_finalization=close. Omit when there is no Guidance.",
              "items": {
                "additionalProperties": false,
                "properties": {
                  "answer": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "guidance_id": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "guidance_id",
                  "answer"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "handoff_update": {
              "enum": [
                "changed",
                "unchanged"
              ],
              "type": "string"
            },
            "milestone": {
              "maxLength": 480,
              "type": "string"
            },
            "owner_input_requests": {
              "description": "Required route whenever you need owner input, clarification or approval during an active Turn: ask through review.owner_input_requests in Live Guidance. Do not ask by ending the host chat or opening another Turn. Owner replies continue this same Turn; one message can answer all preceding requests. Continue independent work; otherwise wait without polling or a deadline. Finalize/close is blocked while owner input is pending. Omit when no owner input is needed.",
              "items": {
                "additionalProperties": false,
                "properties": {
                  "prompt": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "prompt"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "runner_memory": {
              "description": "none = no machine-operation memory applies; handled = relevant machine-operation memory was independently searched and recorded/updated through runner_memory before this repository continuation.",
              "enum": [
                "none",
                "handled"
              ],
              "type": "string"
            },
            "turn_finalization": {
              "enum": [
                "continue",
                "close"
              ],
              "type": "string"
            },
            "verification": {
              "maxLength": 480,
              "type": "string"
            }
          },
          "required": [
            "finding",
            "decision",
            "milestone",
            "verification",
            "blocker",
            "continuation",
            "handoff_update",
            "turn_finalization",
            "runner_memory"
          ],
          "type": "object"
        },
        "review_of": {
          "description": "Exact latest linked_event_id for the current Turn when a prior linked tool result exists; omit before the first linked result.",
          "minLength": 1,
          "type": "string"
        },
        "tool": {
          "type": "string"
        },
        "turn_id": {
          "description": "Returned Turn identity. Reject a stale or different active Turn.",
          "minLength": 1,
          "type": "string"
        },
        "user_prompt": {
          "description": "Optional consistency assertion for the active Turn. A new user message must begin with open_repository; invoke never silently creates a Turn.",
          "maxLength": 120000,
          "minLength": 1,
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
        "handoff_delta",
        "next_action",
        "turn_id"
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
    "description": "An active Developer Turn is a continuous working session. Keep it active while the task is in progress and communicate with the owner through Live Guidance. You MUST ask through review.owner_input_requests in Live Guidance; do not send a final answer merely to request owner input. Normal finalize/close cannot end a Turn with unanswered owner requests or unconsumed owner replies. Finalize the current Developer Turn when work is complete, the owner stops it, or another terminal condition exists, before the final answer, recording outcome, final_summary, verification in review, handoff_delta and next_action. This is a semantic lifecycle operation only. It never stages, commits, pushes, selects branches, or publishes source or documents. Git operations are explicit model decisions governed by repository policy. Dirty or unpublished work, arbitrary branches, detached HEAD and missing upstream do not prevent finalization; record the actual outcome and preserve existing work. The repository lease stays available and the durable Conversation remains unchanged. Further work needs a new Turn via open_repository or open_ephemeral_workspace. Retry the same final state safely; conflicting finalization is rejected.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "final_summary": {
          "description": "Model-recorded final semantic state; not an automatically captured ChatGPT final message.",
          "maxLength": 2400,
          "minLength": 1,
          "type": "string"
        },
        "handoff_delta": {
          "additionalProperties": false,
          "description": "Bounded update to the one canonical current repository Handoff. Only fields that changed are sent; the Runner atomically merges them into the singleton document.",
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
            "continuity": {
              "description": "Comprehensive current Handoff Markdown: objective and constraints, implementation/environment state, decisions, exact evidence references, failures, open work and executable continuation. Review every Turn; update changed facts without secrets or invented evidence.",
              "type": "string"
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
            "onboarding": {
              "description": "Repository Onboarding Markdown: product/users/domain/glossary, architecture/context/interfaces/data/security, development/delivery/operations, history/decisions and authoritative references. Review every Turn and update changed facts; stable knowledge separate from current work.",
              "type": "string"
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
          "type": "object"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "next_action": {
          "maxLength": 480,
          "minLength": 1,
          "type": "string"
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
        "review": {
          "additionalProperties": false,
          "description": "Independent answers for the previous linked tool result. Required by runtime when review_of is required; omit both before the first linked result. Empty semantic strings mean no update for that category.",
          "properties": {
            "blocker": {
              "maxLength": 480,
              "type": "string"
            },
            "continuation": {
              "maxLength": 480,
              "type": "string"
            },
            "decision": {
              "maxLength": 480,
              "type": "string"
            },
            "finding": {
              "maxLength": 480,
              "type": "string"
            },
            "guidance_answers": {
              "description": "When Live Guidance is delivered, answer in assistant commentary and persist the same answers here on the next exact review_of call. Close-after-response requires finalize_turn or close_repository with turn_finalization=close. Omit when there is no Guidance.",
              "items": {
                "additionalProperties": false,
                "properties": {
                  "answer": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "guidance_id": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "guidance_id",
                  "answer"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "handoff_update": {
              "enum": [
                "changed",
                "unchanged"
              ],
              "type": "string"
            },
            "milestone": {
              "maxLength": 480,
              "type": "string"
            },
            "owner_input_requests": {
              "description": "Required route whenever you need owner input, clarification or approval during an active Turn: ask through review.owner_input_requests in Live Guidance. Do not ask by ending the host chat or opening another Turn. Owner replies continue this same Turn; one message can answer all preceding requests. Continue independent work; otherwise wait without polling or a deadline. Finalize/close is blocked while owner input is pending. Omit when no owner input is needed.",
              "items": {
                "additionalProperties": false,
                "properties": {
                  "prompt": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "prompt"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "runner_memory": {
              "description": "none = no machine-operation memory applies; handled = relevant machine-operation memory was independently searched and recorded/updated through runner_memory before this repository continuation.",
              "enum": [
                "none",
                "handled"
              ],
              "type": "string"
            },
            "turn_finalization": {
              "enum": [
                "continue",
                "close"
              ],
              "type": "string"
            },
            "verification": {
              "maxLength": 480,
              "type": "string"
            }
          },
          "required": [
            "finding",
            "decision",
            "milestone",
            "verification",
            "blocker",
            "continuation",
            "handoff_update",
            "turn_finalization",
            "runner_memory"
          ],
          "type": "object"
        },
        "review_of": {
          "description": "Exact latest linked_event_id for the current Turn when a prior linked tool result exists; omit before the first linked result.",
          "minLength": 1,
          "type": "string"
        },
        "turn_id": {
          "description": "Returned Turn identity. Reject a stale or different active Turn.",
          "minLength": 1,
          "type": "string"
        },
        "work_session": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "lease",
        "handoff_delta",
        "next_action",
        "turn_id",
        "outcome",
        "final_summary"
      ],
      "type": "object"
    },
    "name": "finalize_turn",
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
                "NoActiveTurn",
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
    "description": "Only after work is terminal and owner-input requests are resolved, mandatory repository-work step before the assistant sends its final user-visible response: finalize the current Turn and close only the referenced repository lease ownership. This is a semantic lifecycle operation only. It never stages, commits, pushes, selects branches, or publishes source or documents. Git operations are explicit model decisions governed by repository policy. Dirty or unpublished work, arbitrary branches, detached HEAD and missing upstream do not prevent finalization; record the actual outcome and preserve existing work. If the current Turn already has a linked tool result, review_of must equal that latest linked_event_id and review must answer the six independent semantic questions plus Handoff-update, Turn-finalization and Runner-Memory questions; omit both before the first linked result. close requires review.turn_finalization=close. The same close carries only the final bounded handoff_delta plus next_action, with no acknowledgement-only round trip. The Handoff remains one evolving structured current-state document, not a chronological log. Closing does not imply workflow success when an explicit non-success outcome is supplied. Finalizes an unfinished Turn and releases its execution lease; an already finalized Turn remains unchanged. Omitting outcome releases unfinished work as interrupted, never as proven completion. Conversation identity persists.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "final_summary": {
          "description": "Model-recorded final semantic state; not an automatically captured ChatGPT final message.",
          "maxLength": 2400,
          "minLength": 1,
          "type": "string"
        },
        "handoff_delta": {
          "additionalProperties": false,
          "description": "Bounded update to the one canonical current repository Handoff. Only fields that changed are sent; the Runner atomically merges them into the singleton document.",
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
            "continuity": {
              "description": "Comprehensive current Handoff Markdown: objective and constraints, implementation/environment state, decisions, exact evidence references, failures, open work and executable continuation. Review every Turn; update changed facts without secrets or invented evidence.",
              "type": "string"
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
            "onboarding": {
              "description": "Repository Onboarding Markdown: product/users/domain/glossary, architecture/context/interfaces/data/security, development/delivery/operations, history/decisions and authoritative references. Review every Turn and update changed facts; stable knowledge separate from current work.",
              "type": "string"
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
          "type": "object"
        },
        "lease": {
          "type": "string",
          "x-mcp-header": "Lease"
        },
        "next_action": {
          "maxLength": 480,
          "minLength": 1,
          "type": "string"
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
        "review": {
          "additionalProperties": false,
          "description": "Independent answers for the previous linked tool result. Required by runtime when review_of is required; omit both before the first linked result. Empty semantic strings mean no update for that category.",
          "properties": {
            "blocker": {
              "maxLength": 480,
              "type": "string"
            },
            "continuation": {
              "maxLength": 480,
              "type": "string"
            },
            "decision": {
              "maxLength": 480,
              "type": "string"
            },
            "finding": {
              "maxLength": 480,
              "type": "string"
            },
            "guidance_answers": {
              "description": "When Live Guidance is delivered, answer in assistant commentary and persist the same answers here on the next exact review_of call. Close-after-response requires finalize_turn or close_repository with turn_finalization=close. Omit when there is no Guidance.",
              "items": {
                "additionalProperties": false,
                "properties": {
                  "answer": {
                    "minLength": 1,
                    "type": "string"
                  },
                  "guidance_id": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "guidance_id",
                  "answer"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "handoff_update": {
              "enum": [
                "changed",
                "unchanged"
              ],
              "type": "string"
            },
            "milestone": {
              "maxLength": 480,
              "type": "string"
            },
            "owner_input_requests": {
              "description": "Required route whenever you need owner input, clarification or approval during an active Turn: ask through review.owner_input_requests in Live Guidance. Do not ask by ending the host chat or opening another Turn. Owner replies continue this same Turn; one message can answer all preceding requests. Continue independent work; otherwise wait without polling or a deadline. Finalize/close is blocked while owner input is pending. Omit when no owner input is needed.",
              "items": {
                "additionalProperties": false,
                "properties": {
                  "prompt": {
                    "minLength": 1,
                    "type": "string"
                  }
                },
                "required": [
                  "prompt"
                ],
                "type": "object"
              },
              "type": "array"
            },
            "runner_memory": {
              "description": "none = no machine-operation memory applies; handled = relevant machine-operation memory was independently searched and recorded/updated through runner_memory before this repository continuation.",
              "enum": [
                "none",
                "handled"
              ],
              "type": "string"
            },
            "turn_finalization": {
              "enum": [
                "continue",
                "close"
              ],
              "type": "string"
            },
            "verification": {
              "maxLength": 480,
              "type": "string"
            }
          },
          "required": [
            "finding",
            "decision",
            "milestone",
            "verification",
            "blocker",
            "continuation",
            "handoff_update",
            "turn_finalization",
            "runner_memory"
          ],
          "type": "object"
        },
        "review_of": {
          "description": "Exact latest linked_event_id for the current Turn when a prior linked tool result exists; omit before the first linked result.",
          "minLength": 1,
          "type": "string"
        },
        "turn_id": {
          "description": "Returned Turn identity. Reject a stale or different active Turn.",
          "minLength": 1,
          "type": "string"
        },
        "work_session": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "lease",
        "handoff_delta",
        "next_action"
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
                "NoActiveTurn",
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

pub const RUNNER_CONTROL_TOOLS_JSON: &str = r#"[
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "List setup-owned registered Runners, diagnose one Runner from the stateless Edge, or request one safe graceful restart through that Runner's existing Desktop lifecycle authority. This tool never selects a global active Runner.",
    "inputSchema": {
      "oneOf": [
        {
          "additionalProperties": false,
          "properties": {
            "action": {
              "const": "list"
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
              "const": "diagnose_runner"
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
              "const": "restart_runner"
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
        }
      ],
      "type": "object"
    },
    "name": "manage_runners",
    "outputSchema": {
      "anyOf": [
        {
          "oneOf": [
            {
              "additionalProperties": false,
              "properties": {
                "runners": {
                  "items": {
                    "additionalProperties": false,
                    "properties": {
                      "mcp_url": {
                        "description": "Explicit selected-machine MCP URL on the shared public origin; use for Runner-owned discovery without a mirrored Edge product catalog.",
                        "type": "string"
                      },
                      "origin": {
                        "minLength": 1,
                        "type": "string"
                      },
                      "slug": {
                        "minLength": 1,
                        "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
                        "type": "string"
                      }
                    },
                    "required": [
                      "slug",
                      "origin"
                    ],
                    "type": "object"
                  },
                  "type": "array"
                }
              },
              "required": [
                "runners"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "connections": {
                  "description": "Sanitized current Cloudflare Tunnel client diagnostics; client/session identifiers and IP details are omitted.",
                  "items": {
                    "type": "object"
                  },
                  "type": "array"
                },
                "failure_layer": {
                  "enum": [
                    "none",
                    "transport",
                    "runner_process"
                  ],
                  "type": "string"
                },
                "kind": {
                  "const": "runner_diagnosis"
                },
                "probe": {
                  "additionalProperties": false,
                  "properties": {
                    "cause": {
                      "anyOf": [
                        {
                          "type": "string"
                        },
                        {
                          "type": "null"
                        }
                      ]
                    },
                    "http_status": {
                      "anyOf": [
                        {
                          "maximum": 599,
                          "minimum": 100,
                          "type": "integer"
                        },
                        {
                          "type": "null"
                        }
                      ]
                    },
                    "ok": {
                      "type": "boolean"
                    }
                  },
                  "required": [
                    "ok",
                    "http_status",
                    "cause"
                  ],
                  "type": "object"
                },
                "reachable": {
                  "type": "boolean"
                },
                "recovery_commands": {
                  "additionalProperties": false,
                  "properties": {
                    "windows": {
                      "items": {
                        "type": "string"
                      },
                      "minItems": 1,
                      "type": "array"
                    }
                  },
                  "required": [
                    "windows"
                  ],
                  "type": "object"
                },
                "runner": {
                  "minLength": 1,
                  "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
                  "type": "string"
                },
                "summary": {
                  "minLength": 1,
                  "type": "string"
                },
                "tunnel": {
                  "description": "Sanitized current Cloudflare Tunnel diagnostics for this Runner; embedded client/session identifiers and IP details are omitted.",
                  "type": "object"
                }
              },
              "required": [
                "kind",
                "runner",
                "summary",
                "reachable",
                "probe",
                "tunnel",
                "connections",
                "recovery_commands",
                "failure_layer"
              ],
              "type": "object"
            },
            {
              "additionalProperties": false,
              "properties": {
                "accepted": {
                  "const": true
                },
                "kind": {
                  "const": "runner_restart_requested"
                },
                "message": {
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
                "kind",
                "runner",
                "accepted",
                "message"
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
                "NoActiveTurn",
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
pub struct CloseRepositoryInputHandoffDelta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blockers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_areas: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_actions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relevant_artifacts: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Vec<String>>,
}

impl CloseRepositoryInputHandoffDelta {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.blockers.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "blockers"));
                }
            }
        }
        if let Some(value0) = self.changed_areas.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "changed_areas"
                    ));
                }
            }
        }
        if let Some(value0) = self.completed.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "completed"));
                }
            }
        }
        if let Some(value0) = self.current_state.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_state"
            ));
        }
        if let Some(value0) = self.goal.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "goal"));
        }
        if let Some(value0) = self.next_actions.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "next_actions"
                    ));
                }
            }
        }
        if let Some(value0) = self.relevant_artifacts.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "relevant_artifacts"
                    ));
                }
            }
        }
        if let Some(value0) = self.verification.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "verification"
                    ));
                }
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
pub struct CloseRepositoryInputReviewGuidanceAnswersItem {
    pub answer: String,
    pub guidance_id: String,
}

impl CloseRepositoryInputReviewGuidanceAnswersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.answer.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "answer"));
        }
        if self.guidance_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "guidance_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CloseRepositoryInputReviewHandoffUpdate {
    #[default]
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "unchanged")]
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryInputReviewOwnerInputRequestsItem {
    pub prompt: String,
}

impl CloseRepositoryInputReviewOwnerInputRequestsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.prompt.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "prompt"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CloseRepositoryInputReviewRunnerMemory {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(rename = "handled")]
    Handled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CloseRepositoryInputReviewTurnFinalization {
    #[default]
    #[serde(rename = "continue")]
    Continue,
    #[serde(rename = "close")]
    Close,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryInputReview {
    pub blocker: String,
    pub continuation: String,
    pub decision: String,
    pub finding: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance_answers: Option<Vec<CloseRepositoryInputReviewGuidanceAnswersItem>>,
    pub handoff_update: CloseRepositoryInputReviewHandoffUpdate,
    pub milestone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_input_requests: Option<Vec<CloseRepositoryInputReviewOwnerInputRequestsItem>>,
    pub runner_memory: CloseRepositoryInputReviewRunnerMemory,
    pub turn_finalization: CloseRepositoryInputReviewTurnFinalization,
    pub verification: String,
}

impl CloseRepositoryInputReview {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.guidance_answers.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.owner_input_requests.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRepositoryInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_summary: Option<String>,
    pub handoff_delta: CloseRepositoryInputHandoffDelta,
    pub lease: String,
    pub next_action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<CloseRepositoryInputOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<CloseRepositoryInputReview>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_session: Option<String>,
}

impl CloseRepositoryInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.final_summary.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "final_summary"
            ));
        }
        self.handoff_delta.validate()?;
        if self.next_action.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "next_action"
            ));
        }
        if let Some(value0) = self.review.as_ref() {
            value0.validate()?;
        }
        if let Some(value0) = self.review_of.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "review_of"));
        }
        if let Some(value0) = self.turn_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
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
pub struct FinalizeTurnInputHandoffDelta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blockers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_areas: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_actions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relevant_artifacts: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Vec<String>>,
}

impl FinalizeTurnInputHandoffDelta {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.blockers.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "blockers"));
                }
            }
        }
        if let Some(value0) = self.changed_areas.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "changed_areas"
                    ));
                }
            }
        }
        if let Some(value0) = self.completed.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "completed"));
                }
            }
        }
        if let Some(value0) = self.current_state.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_state"
            ));
        }
        if let Some(value0) = self.goal.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "goal"));
        }
        if let Some(value0) = self.next_actions.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "next_actions"
                    ));
                }
            }
        }
        if let Some(value0) = self.relevant_artifacts.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "relevant_artifacts"
                    ));
                }
            }
        }
        if let Some(value0) = self.verification.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "verification"
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FinalizeTurnInputOutcome {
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
pub struct FinalizeTurnInputReviewGuidanceAnswersItem {
    pub answer: String,
    pub guidance_id: String,
}

impl FinalizeTurnInputReviewGuidanceAnswersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.answer.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "answer"));
        }
        if self.guidance_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "guidance_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FinalizeTurnInputReviewHandoffUpdate {
    #[default]
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "unchanged")]
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalizeTurnInputReviewOwnerInputRequestsItem {
    pub prompt: String,
}

impl FinalizeTurnInputReviewOwnerInputRequestsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.prompt.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "prompt"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FinalizeTurnInputReviewRunnerMemory {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(rename = "handled")]
    Handled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FinalizeTurnInputReviewTurnFinalization {
    #[default]
    #[serde(rename = "continue")]
    Continue,
    #[serde(rename = "close")]
    Close,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalizeTurnInputReview {
    pub blocker: String,
    pub continuation: String,
    pub decision: String,
    pub finding: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance_answers: Option<Vec<FinalizeTurnInputReviewGuidanceAnswersItem>>,
    pub handoff_update: FinalizeTurnInputReviewHandoffUpdate,
    pub milestone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_input_requests: Option<Vec<FinalizeTurnInputReviewOwnerInputRequestsItem>>,
    pub runner_memory: FinalizeTurnInputReviewRunnerMemory,
    pub turn_finalization: FinalizeTurnInputReviewTurnFinalization,
    pub verification: String,
}

impl FinalizeTurnInputReview {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.guidance_answers.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.owner_input_requests.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalizeTurnInput {
    pub final_summary: String,
    pub handoff_delta: FinalizeTurnInputHandoffDelta,
    pub lease: String,
    pub next_action: String,
    pub outcome: FinalizeTurnInputOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<FinalizeTurnInputReview>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_of: Option<String>,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_session: Option<String>,
}

impl FinalizeTurnInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.final_summary.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "final_summary"
            ));
        }
        self.handoff_delta.validate()?;
        if self.next_action.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "next_action"
            ));
        }
        if let Some(value0) = self.review.as_ref() {
            value0.validate()?;
        }
        if let Some(value0) = self.review_of.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "review_of"));
        }
        if self.turn_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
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
pub struct FinalizeTurnOutput {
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
pub struct InvokeInputHandoffDelta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blockers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_areas: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_actions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relevant_artifacts: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Vec<String>>,
}

impl InvokeInputHandoffDelta {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.blockers.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "blockers"));
                }
            }
        }
        if let Some(value0) = self.changed_areas.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "changed_areas"
                    ));
                }
            }
        }
        if let Some(value0) = self.completed.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!("{} must have at least 1 character(s)", "completed"));
                }
            }
        }
        if let Some(value0) = self.current_state.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_state"
            ));
        }
        if let Some(value0) = self.goal.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "goal"));
        }
        if let Some(value0) = self.next_actions.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "next_actions"
                    ));
                }
            }
        }
        if let Some(value0) = self.relevant_artifacts.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "relevant_artifacts"
                    ));
                }
            }
        }
        if let Some(value0) = self.verification.as_ref() {
            for item1 in value0.iter() {
                if item1.chars().count() < 1 {
                    return Err(format!(
                        "{} must have at least 1 character(s)",
                        "verification"
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInputReviewGuidanceAnswersItem {
    pub answer: String,
    pub guidance_id: String,
}

impl InvokeInputReviewGuidanceAnswersItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.answer.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "answer"));
        }
        if self.guidance_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "guidance_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InvokeInputReviewHandoffUpdate {
    #[default]
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "unchanged")]
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInputReviewOwnerInputRequestsItem {
    pub prompt: String,
}

impl InvokeInputReviewOwnerInputRequestsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.prompt.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "prompt"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InvokeInputReviewRunnerMemory {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(rename = "handled")]
    Handled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InvokeInputReviewTurnFinalization {
    #[default]
    #[serde(rename = "continue")]
    Continue,
    #[serde(rename = "close")]
    Close,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInputReview {
    pub blocker: String,
    pub continuation: String,
    pub decision: String,
    pub finding: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance_answers: Option<Vec<InvokeInputReviewGuidanceAnswersItem>>,
    pub handoff_update: InvokeInputReviewHandoffUpdate,
    pub milestone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_input_requests: Option<Vec<InvokeInputReviewOwnerInputRequestsItem>>,
    pub runner_memory: InvokeInputReviewRunnerMemory,
    pub turn_finalization: InvokeInputReviewTurnFinalization,
    pub verification: String,
}

impl InvokeInputReview {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.guidance_answers.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.owner_input_requests.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokeInput {
    pub arguments: JsonObject,
    pub handoff_delta: InvokeInputHandoffDelta,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_id: Option<String>,
    pub lease: String,
    pub next_action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<InvokeInputReview>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_of: Option<String>,
    pub tool: String,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_session: Option<String>,
}

impl InvokeInput {
    pub fn validate(&self) -> Result<(), String> {
        self.handoff_delta.validate()?;
        if let Some(value0) = self.interaction_id.as_ref()
            && value0.chars().count() < 36
        {
            return Err(format!(
                "{} must have at least 36 character(s)",
                "interaction_id"
            ));
        }
        if self.next_action.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "next_action"
            ));
        }
        if let Some(value0) = self.review.as_ref() {
            value0.validate()?;
        }
        if let Some(value0) = self.review_of.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "review_of"));
        }
        if self.turn_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
        if let Some(value0) = self.user_prompt.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "user_prompt"
            ));
        }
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
    pub lease: Option<String>,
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
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_session: Option<String>,
}

impl ManageArtifactsInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.lease.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "lease"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if let Some(value0) = self.turn_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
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
pub enum ManageComponentsInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputList {
    pub action: ManageComponentsInputListAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputList {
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
pub enum ManageComponentsInputRefreshAction {
    #[default]
    #[serde(rename = "refresh")]
    Refresh,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputRefresh {
    pub action: ManageComponentsInputRefreshAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputRefresh {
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
pub enum ManageComponentsInputSelectAction {
    #[default]
    #[serde(rename = "select")]
    Select,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputSelect {
    pub action: ManageComponentsInputSelectAction,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputSelect {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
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
pub enum ManageComponentsInputDeselectAction {
    #[default]
    #[serde(rename = "deselect")]
    Deselect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputDeselect {
    pub action: ManageComponentsInputDeselectAction,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputDeselect {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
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
pub enum ManageComponentsInputInstallAction {
    #[default]
    #[serde(rename = "install")]
    Install,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputInstall {
    pub action: ManageComponentsInputInstallAction,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputInstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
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
pub enum ManageComponentsInputInstallSelectedAction {
    #[default]
    #[serde(rename = "install-selected")]
    InstallSelected,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputInstallSelected {
    pub action: ManageComponentsInputInstallSelectedAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputInstallSelected {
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
pub enum ManageComponentsInputInstallBaselineAction {
    #[default]
    #[serde(rename = "install-baseline")]
    InstallBaseline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputInstallBaseline {
    pub action: ManageComponentsInputInstallBaselineAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputInstallBaseline {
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
pub enum ManageComponentsInputUpdateAllAction {
    #[default]
    #[serde(rename = "update-all")]
    UpdateAll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputUpdateAll {
    pub action: ManageComponentsInputUpdateAllAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputUpdateAll {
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
pub enum ManageComponentsInputRepairAction {
    #[default]
    #[serde(rename = "repair")]
    Repair,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputRepair {
    pub action: ManageComponentsInputRepairAction,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputRepair {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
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
pub enum ManageComponentsInputRemoveAction {
    #[default]
    #[serde(rename = "remove")]
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageComponentsInputRemove {
    pub action: ManageComponentsInputRemoveAction,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageComponentsInputRemove {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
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
pub enum ManageComponentsInput {
    List(ManageComponentsInputList),
    Refresh(ManageComponentsInputRefresh),
    Select(ManageComponentsInputSelect),
    Deselect(ManageComponentsInputDeselect),
    Install(ManageComponentsInputInstall),
    InstallSelected(ManageComponentsInputInstallSelected),
    InstallBaseline(ManageComponentsInputInstallBaseline),
    UpdateAll(ManageComponentsInputUpdateAll),
    Repair(ManageComponentsInputRepair),
    Remove(ManageComponentsInputRemove),
}

impl ManageComponentsInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageComponentsInput::List(inner) => inner.validate(),
            ManageComponentsInput::Refresh(inner) => inner.validate(),
            ManageComponentsInput::Select(inner) => inner.validate(),
            ManageComponentsInput::Deselect(inner) => inner.validate(),
            ManageComponentsInput::Install(inner) => inner.validate(),
            ManageComponentsInput::InstallSelected(inner) => inner.validate(),
            ManageComponentsInput::InstallBaseline(inner) => inner.validate(),
            ManageComponentsInput::UpdateAll(inner) => inner.validate(),
            ManageComponentsInput::Repair(inner) => inner.validate(),
            ManageComponentsInput::Remove(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageComponentsOutputKind {
    #[default]
    #[serde(rename = "component_snapshot")]
    ComponentSnapshot,
    #[serde(rename = "component_mutation")]
    ComponentMutation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManageComponentsOutput {
    pub kind: ManageComponentsOutputKind,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsInputGetGitRulesetAction {
    #[default]
    #[serde(rename = "get_git_ruleset")]
    GetGitRuleset,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputGetGitRuleset {
    pub action: ManageProjectsInputGetGitRulesetAction,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputGetGitRuleset {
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
pub enum ManageProjectsInputSetGitRulesetAction {
    #[default]
    #[serde(rename = "set_git_ruleset")]
    SetGitRuleset,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant1 {
    pub exact: String,
}

impl ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant1 {
    pub fn validate(&self) -> Result<(), String> {
        if self.exact.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "exact"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant2 {
    pub pattern: String,
}

impl ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant2 {
    pub fn validate(&self) -> Result<(), String> {
        if self.pattern.chars().count() < 2 {
            return Err(format!("{} must have at least 2 character(s)", "pattern"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector {
    Variant1(ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant1),
    Variant2(ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant2),
}

impl ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector::Variant1(inner) => {
                inner.validate()
            }
            ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector::Variant2(inner) => {
                inner.validate()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputSetGitRulesetRulesetBranchesItem {
    pub creation_bases: Vec<String>,
    pub protected: bool,
    pub selector: ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector,
}

impl ManageProjectsInputSetGitRulesetRulesetBranchesItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.creation_bases.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "creation_bases"
                ));
            }
        }
        self.selector.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputSetGitRulesetRuleset {
    pub branches: Vec<ManageProjectsInputSetGitRulesetRulesetBranchesItem>,
    pub version: i64,
}

impl ManageProjectsInputSetGitRulesetRuleset {
    pub fn validate(&self) -> Result<(), String> {
        if self.branches.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "branches"));
        }
        for item0 in self.branches.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsInputSetGitRuleset {
    pub action: ManageProjectsInputSetGitRulesetAction,
    pub project: String,
    pub ruleset: ManageProjectsInputSetGitRulesetRuleset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageProjectsInputSetGitRuleset {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        self.ruleset.validate()?;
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
    GetGitRuleset(ManageProjectsInputGetGitRuleset),
    SetGitRuleset(ManageProjectsInputSetGitRuleset),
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
            ManageProjectsInput::GetGitRuleset(inner) => inner.validate(),
            ManageProjectsInput::SetGitRuleset(inner) => inner.validate(),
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
    pub components_ready: bool,
    pub config_valid: bool,
    pub host_files_configured: bool,
    pub issues: Vec<String>,
    pub json_valid: bool,
    pub kind: ManageProjectsOutputRecoveryReportKind,
    pub model_work_ready: bool,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageProjectsOutputGitRulesetKind {
    #[default]
    #[serde(rename = "git_ruleset")]
    GitRuleset,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant1 {
    pub exact: String,
}

impl ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant1 {
    pub fn validate(&self) -> Result<(), String> {
        if self.exact.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "exact"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant2 {
    pub pattern: String,
}

impl ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant2 {
    pub fn validate(&self) -> Result<(), String> {
        if self.pattern.chars().count() < 2 {
            return Err(format!("{} must have at least 2 character(s)", "pattern"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ManageProjectsOutputGitRulesetRulesetBranchesItemSelector {
    Variant1(ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant1),
    Variant2(ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant2),
}

impl ManageProjectsOutputGitRulesetRulesetBranchesItemSelector {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageProjectsOutputGitRulesetRulesetBranchesItemSelector::Variant1(inner) => {
                inner.validate()
            }
            ManageProjectsOutputGitRulesetRulesetBranchesItemSelector::Variant2(inner) => {
                inner.validate()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputGitRulesetRulesetBranchesItem {
    pub creation_bases: Vec<String>,
    pub protected: bool,
    pub selector: ManageProjectsOutputGitRulesetRulesetBranchesItemSelector,
}

impl ManageProjectsOutputGitRulesetRulesetBranchesItem {
    pub fn validate(&self) -> Result<(), String> {
        for item0 in self.creation_bases.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "creation_bases"
                ));
            }
        }
        self.selector.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputGitRulesetRuleset {
    pub branches: Vec<ManageProjectsOutputGitRulesetRulesetBranchesItem>,
    pub version: i64,
}

impl ManageProjectsOutputGitRulesetRuleset {
    pub fn validate(&self) -> Result<(), String> {
        if self.branches.is_empty() {
            return Err(format!("{} must have at least 1 item(s)", "branches"));
        }
        for item0 in self.branches.iter() {
            item0.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageProjectsOutputGitRuleset {
    pub kind: ManageProjectsOutputGitRulesetKind,
    pub project: String,
    pub ruleset: ManageProjectsOutputGitRulesetRuleset,
}

impl ManageProjectsOutputGitRuleset {
    pub fn validate(&self) -> Result<(), String> {
        if self.project.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "project"));
        }
        self.ruleset.validate()?;
        Ok(())
    }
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
    GitRuleset(ManageProjectsOutputGitRuleset),
}

impl ManageProjectsOutput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageProjectsOutput::ProjectList(_) => Ok(()),
            ManageProjectsOutput::RemoteRepositoryList(_) => Ok(()),
            ManageProjectsOutput::RepositoryInspection(_) => Ok(()),
            ManageProjectsOutput::RepositoryOperation(_) => Ok(()),
            ManageProjectsOutput::ZipRepositoryArchiveCommittedHEADSourceSnapshot(_) => Ok(()),
            ManageProjectsOutput::RecoveryReport(_) => Ok(()),
            ManageProjectsOutput::Mutation(_) => Ok(()),
            ManageProjectsOutput::PlanSnapshot(_) => Ok(()),
            ManageProjectsOutput::RepositorySyncStatus(_) => Ok(()),
            ManageProjectsOutput::GitRuleset(inner) => inner.validate(),
        }
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_url: Option<String>,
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
pub enum ManageSkillsInputListAction {
    #[default]
    #[serde(rename = "list")]
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsInputList {
    pub action: ManageSkillsInputListAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageSkillsInputList {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub source_path: String,
    pub source_url: String,
    pub version: String,
}

impl ManageSkillsInputInstall {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    pub source_path: String,
    pub source_url: String,
    pub version: String,
}

impl ManageSkillsInputUpdate {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageSkillsInputEnable {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageSkillsInputDisable {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageSkillsInputRemove {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

impl ManageSkillsInputReinstall {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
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
pub enum ManageSkillsInput {
    List(ManageSkillsInputList),
    Install(ManageSkillsInputInstall),
    Update(ManageSkillsInputUpdate),
    Enable(ManageSkillsInputEnable),
    Disable(ManageSkillsInputDisable),
    Remove(ManageSkillsInputRemove),
    Reinstall(ManageSkillsInputReinstall),
    Baseline(ManageSkillsInputBaseline),
}

impl ManageSkillsInput {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ManageSkillsInput::List(inner) => inner.validate(),
            ManageSkillsInput::Install(inner) => inner.validate(),
            ManageSkillsInput::Update(inner) => inner.validate(),
            ManageSkillsInput::Enable(inner) => inner.validate(),
            ManageSkillsInput::Disable(inner) => inner.validate(),
            ManageSkillsInput::Remove(inner) => inner.validate(),
            ManageSkillsInput::Reinstall(inner) => inner.validate(),
            ManageSkillsInput::Baseline(inner) => inner.validate(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemAllowedActionsItem {
    #[default]
    #[serde(rename = "install")]
    Install,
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
pub enum ManageSkillsOutputVariant1SkillsItemProvenanceFallback {
    #[default]
    #[serde(rename = "release")]
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ManageSkillsOutputVariant1SkillsItemProvenanceKind {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "declared")]
    Declared,
    #[serde(rename = "managed-system-override")]
    ManagedSystemOverride,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageSkillsOutputVariant1SkillsItemProvenance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<ManageSkillsOutputVariant1SkillsItemProvenanceFallback>,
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
    pub interaction_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub user_prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
}

impl OpenEphemeralWorkspaceInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.interaction_id.as_ref()
            && value0.chars().count() < 36
        {
            return Err(format!(
                "{} must have at least 36 character(s)",
                "interaction_id"
            ));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.user_prompt.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "user_prompt"
            ));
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
    pub conversation_id: String,
    pub instructions: String,
    pub lease: String,
    pub root: String,
    pub skills: Vec<JsonObject>,
    pub title: String,
    pub tools: Vec<JsonObject>,
    pub turn_id: String,
    pub work_session: String,
    pub workspace: String,
    pub workspace_kind: OpenEphemeralWorkspaceOutputWorkspaceKind,
}

impl OpenEphemeralWorkspaceOutput {
    pub fn validate(&self) -> Result<(), String> {
        if self.conversation_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if self.turn_id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
        if self.work_session.chars().count() < 1 {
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
pub struct OpenRepositoryInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorize_branch_change: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known_handoff_sha256: Option<String>,
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take_over: Option<bool>,
    pub user_prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_title: Option<String>,
}

impl OpenRepositoryInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.base_ref.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "base_ref"));
        }
        if let Some(value0) = self.branch.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "branch"));
        }
        if let Some(value0) = self.conversation_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.interaction_id.as_ref()
            && value0.chars().count() < 36
        {
            return Err(format!(
                "{} must have at least 36 character(s)",
                "interaction_id"
            ));
        }
        if let Some(value0) = self.runner.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "runner"));
        }
        if self.user_prompt.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "user_prompt"
            ));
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
pub struct OpenRepositoryOutputConversation {
    pub conversation_id: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub turn_count: i64,
    pub updated_at: i64,
}

impl OpenRepositoryOutputConversation {
    pub fn validate(&self) -> Result<(), String> {
        if self.conversation_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.current_turn_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_turn_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputCriticalPathCurrentTask {
    pub id: String,
    pub name: String,
    pub status: String,
}

impl OpenRepositoryOutputCriticalPathCurrentTask {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "id"));
        }
        if self.name.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "name"));
        }
        if self.status.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "status"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputCriticalPath {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_task: Option<OpenRepositoryOutputCriticalPathCurrentTask>,
    pub next_action: String,
    pub plan_revision: String,
    pub remaining_gates: Vec<String>,
}

impl OpenRepositoryOutputCriticalPath {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.current_task.as_ref() {
            value0.validate()?;
        }
        for item0 in self.remaining_gates.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "remaining_gates"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputGit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub changed_file_count: i64,
    pub changed_files: Vec<String>,
    pub changed_files_has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_stat: Option<String>,
    pub dirty: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
}

impl OpenRepositoryOutputGit {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.branch.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "branch"));
        }
        for item0 in self.changed_files.iter() {
            if item0.chars().count() < 1 {
                return Err(format!(
                    "{} must have at least 1 character(s)",
                    "changed_files"
                ));
            }
        }
        if let Some(value0) = self.head.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "head"));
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<String>,
    pub current_state: String,
    pub goal: String,
    pub next_actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarding: Option<String>,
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
    pub request_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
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
        if let Some(value0) = self.tool.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "tool"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRepositoryOutputHistoryTurnsItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_has_more: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<OpenRepositoryOutputHistoryTurnsItemArtifactsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    pub conversation_id: String,
    pub hydrated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_has_more: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_items: Option<Vec<OpenRepositoryOutputHistoryTurnsItemLogItemsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub ordinal: i64,
    pub started_at: i64,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
}

impl OpenRepositoryOutputHistoryTurnsItem {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.artifact_next_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "artifact_next_cursor"
            ));
        }
        if let Some(value0) = self.artifacts.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if self.conversation_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.log_items.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.log_next_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "log_next_cursor"
            ));
        }
        if self.status.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "status"));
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
    pub branch: Option<String>,
    pub conversation: OpenRepositoryOutputConversation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub critical_path: Option<OpenRepositoryOutputCriticalPath>,
    pub git: OpenRepositoryOutputGit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<OpenRepositoryOutputHandoff>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff_sha256: Option<String>,
    pub history: OpenRepositoryOutputHistory,
    pub instructions: String,
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_execution: Option<JsonObject>,
    pub project: String,
    pub repository: String,
    pub repository_artifacts: JsonObject,
    pub session_id: String,
    pub skills: Vec<OpenRepositoryOutputSkillsItem>,
    pub tools: Vec<OpenRepositoryOutputToolsItem>,
    pub turn_id: String,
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
        self.conversation.validate()?;
        if let Some(value0) = self.critical_path.as_ref() {
            value0.validate()?;
        }
        self.git.validate()?;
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
    pub artifact_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
}

impl QueryHistoryInput {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.artifact_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "artifact_cursor"
            ));
        }
        if let Some(value0) = self.branch.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "branch"));
        }
        if let Some(value0) = self.conversation_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "cursor"));
        }
        if let Some(value0) = self.kind.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "kind"));
        }
        if let Some(value0) = self.log_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "log_cursor"
            ));
        }
        if let Some(value0) = self.repository.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "repository"
            ));
        }
        if let Some(value0) = self.status.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "status"));
        }
        if let Some(value0) = self.tool.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "tool"));
        }
        if let Some(value0) = self.turn_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "turn_id"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutputConversation {
    pub conversation_id: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub turn_count: i64,
    pub updated_at: i64,
}

impl QueryHistoryOutputConversation {
    pub fn validate(&self) -> Result<(), String> {
        if self.conversation_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.current_turn_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_turn_id"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutputConversationsItem {
    pub conversation_id: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub turn_count: i64,
    pub updated_at: i64,
}

impl QueryHistoryOutputConversationsItem {
    pub fn validate(&self) -> Result<(), String> {
        if self.conversation_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.current_turn_id.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "current_turn_id"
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
    pub request_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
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
        if let Some(value0) = self.tool.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!("{} must have at least 1 character(s)", "tool"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryHistoryOutputTurnsItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_has_more: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<QueryHistoryOutputTurnsItemArtifactsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    pub conversation_id: String,
    pub hydrated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_has_more: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_items: Option<Vec<QueryHistoryOutputTurnsItemLogItemsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JsonObject>,
    pub ordinal: i64,
    pub started_at: i64,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
}

impl QueryHistoryOutputTurnsItem {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value0) = self.artifact_next_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "artifact_next_cursor"
            ));
        }
        if let Some(value0) = self.artifacts.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if self.conversation_id.chars().count() < 1 {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "conversation_id"
            ));
        }
        if let Some(value0) = self.log_items.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
        if let Some(value0) = self.log_next_cursor.as_ref()
            && value0.chars().count() < 1
        {
            return Err(format!(
                "{} must have at least 1 character(s)",
                "log_next_cursor"
            ));
        }
        if self.status.chars().count() < 1 {
            return Err(format!("{} must have at least 1 character(s)", "status"));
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
    pub conversation: QueryHistoryOutputConversation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversations: Option<Vec<QueryHistoryOutputConversationsItem>>,
    pub has_more: bool,
    pub kind: QueryHistoryOutputKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_artifacts: Option<JsonObject>,
    pub turns: Vec<QueryHistoryOutputTurnsItem>,
}

impl QueryHistoryOutput {
    pub fn validate(&self) -> Result<(), String> {
        self.conversation.validate()?;
        if let Some(value0) = self.conversations.as_ref() {
            for item1 in value0.iter() {
                item1.validate()?;
            }
        }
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
pub enum ManageExecutionInputWaitTerminalAction {
    #[default]
    #[serde(rename = "wait_terminal")]
    WaitTerminal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManageExecutionInputWaitTerminal {
    pub action: ManageExecutionInputWaitTerminalAction,
    pub operation_ref: String,
}

impl ManageExecutionInputWaitTerminal {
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
    WaitTerminal(ManageExecutionInputWaitTerminal),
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
            ManageExecutionInput::WaitTerminal(inner) => inner.validate(),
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
    #[serde(rename = "install")]
    Install,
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
pub enum OwnerCapabilitiesResponseSkillsItemProvenanceFallback {
    #[default]
    #[serde(rename = "release")]
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnerCapabilitiesResponseSkillsItemProvenanceKind {
    #[default]
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "declared")]
    Declared,
    #[serde(rename = "managed-system-override")]
    ManagedSystemOverride,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCapabilitiesResponseSkillsItemProvenance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<OwnerCapabilitiesResponseSkillsItemProvenanceFallback>,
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
    #[serde(rename = "2.5.30")]
    V2530,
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
    #[serde(rename = "NoActiveTurn")]
    NoActiveTurn,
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
