// GENERATED FILE — DO NOT EDIT.
// Source: CONTRACT.json
// sha256: f0dbad9066ae7f8af39114f9779676423e74abea1bdd8c3042873734c053f5b4
// Regenerate with: cargo xtask sync   (writes edge/src/contract.ts)
//
// CONTRACT.json.authority: generated TypeScript/Rust wire types MUST come from
// that file; hand-written duplicate wire types are prohibited.

export type JsonObject = Record<string, unknown>;

export const CONTRACT_SHA256 = "f0dbad9066ae7f8af39114f9779676423e74abea1bdd8c3042873734c053f5b4";
export const RELEASE_VERSION = "2.5.26";
export const MCP_REVISION = "2026-07-28";
export const CONTRACT_IDENTITY = { release_version: RELEASE_VERSION, contract_sha256: CONTRACT_SHA256, mcp_revision: MCP_REVISION } as const;
export const CONTRACT_HEADER = 'X-Developer-Contract-Sha256';
export const GITNEXUS_ACCEPTANCE_RELEASE = "1.6.12";
export const NODE_BUILD_VERSION = "26.15.0";
export const SERVER_NAME = "repository-runtime";
export const SERVER_INFO_META_KEY = "io.modelcontextprotocol/serverInfo";
export const SERVER_INFO = {"name":"repository-runtime","version":"2.5.26"} as const;
export const REQUEST_META_KEYS = ["io.modelcontextprotocol/protocolVersion","io.modelcontextprotocol/clientCapabilities"] as const;
export const SLUG_PATTERN = "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$";
export const RESULT_TYPE_COMPLETE = "complete";
export const TOOL_ANNOTATION_PROJECTION = {"destructiveHint":false,"idempotentHint":false,"openWorldHint":false,"readOnlyHint":true} as const;

export const HEADER_ACCEPT = "Accept";
export const HEADER_CONTENT_TYPE = "Content-Type";
export const HEADER_MCP_PROTOCOL_VERSION = "MCP-Protocol-Version";
export const HEADER_MCP_METHOD = "Mcp-Method";
export const HEADER_MCP_NAME = "Mcp-Name";
export const HEADER_MCP_PARAM_LEASE = "Mcp-Param-Lease";
export const HEADER_MCP_PARAM_RUNNER = "Mcp-Param-Runner";

export const PUBLIC_TOOL_ORDER = ["capabilities","runner_memory","manage_projects","manage_artifacts","manage_mcp","manage_skills","manage_components","manage_workspaces","open_repository","query_history","read_log_item","open_ephemeral_workspace","invoke","finalize_turn","close_repository"] as const;
export type PublicToolName = (typeof PUBLIC_TOOL_ORDER)[number];
export const EDGE_PUBLIC_TOOL_ORDER = ["manage_runners","get_logs"] as const;
export type EdgePublicToolName = (typeof EDGE_PUBLIC_TOOL_ORDER)[number];
export const TRANSPORT_ERRORS = {
  "ContractGenerationMismatch": {
    "http": 409,
    "jsonRpcCode": -32000
  },
  "HeaderMismatch": {
    "http": 400,
    "jsonRpcCode": -32020
  },
  "MethodNotFound": {
    "http": 404,
    "jsonRpcCode": -32601
  },
  "MissingRequiredClientCapability": {
    "http": 400,
    "jsonRpcCode": -32021,
    "usage": "required request _meta/clientCapabilities metadata is missing or malformed"
  },
  "UnsupportedProtocolVersion": {
    "http": 400,
    "jsonRpcCode": -32022
  }
} as const;
export type TransportErrorName = keyof typeof TRANSPORT_ERRORS;
export const TOOL_ERROR_CODES = ["AmbiguousWorkingDir","ExecutionInProgress","InstallFailed","InternalError","InvalidConfig","LeaseInvalid","NoActiveTurn","ObservabilityUnavailable","ProjectInUse","ProjectNotFound","RepositoryInUse","RepositoryNotFound","RepositoryWorkBusy","RepositoryWorkSuperseded","RunnerNotRegistered","RunnerUnreachable","SecretRequired","SessionMismatch","ToolNotFound"] as const;
export type ToolErrorCode = (typeof TOOL_ERROR_CODES)[number];

export const DEVELOPER_CAPABILITY_TAXONOMY = [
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
] as const;
export const SERVER_DISCOVER_RESULT = {
  "_meta": {
    "io.modelcontextprotocol/serverInfo": {
      "name": "repository-runtime",
      "version": "2.5.26"
    }
  },
  "cacheScope": "private",
  "capabilities": {
    "events": {},
    "extensions": {
      "ir.7x0.developer/contractGeneration": {
        "contract_sha256": "f0dbad9066ae7f8af39114f9779676423e74abea1bdd8c3042873734c053f5b4",
        "mcp_revision": "2026-07-28",
        "release_version": "2.5.26"
      }
    },
    "tools": {}
  },
  "instructions": "An active Developer Turn is a continuous working session. MUST use review.owner_input_requests for all owner questions/approvals. Owner replies continue the same Turn. Continue independent work while waiting. Do not send a final answer or finalize merely to request input. Pending requests preserve Turn/resources without a deadline. Developer is local-first. Use discover_tools; search runner_memory. Use exact user_prompt/interaction_id/turn_id. Runner-local long work MUST use manage_execution+operation_ref. verify/build/package/release:GitHub MCP/Actions, never manage_execution. Browser is Developer-owned. Owner files: register it with manage_artifacts before Turn finalization using exact live lease/work_session/turn_id; not source/tests/config/cache/temp. Outputs: local_url/online_url; get_preview(path) only for interactive HTML. Finalize/close never publish Git. Review Handoff and Onboarding every Turn; read fully per new conversation. Do not keep a Developer Turn open solely to preserve an Artifact, managed execution or public URL. Artifacts and durable managed jobs have lifetimes independent of the Turn; managed jobs continue until explicitly stopped, explicitly timed out, intentionally replaced, or naturally terminal. GitHub repo create/onboard: manage_projects create. GitHub services: GitHub MCP, not Browser; gh not required.",
  "resultType": "complete",
  "supportedVersions": [
    "2026-07-28"
  ],
  "ttlMs": 0
} as const;
export const MCP_EVENT_DEFINITIONS = [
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
] as const;

export const EDGE_PUBLIC_TOOLS = [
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
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Read Cloudflare-owned Worker telemetry and current Tunnel state for an explicitly selected Runner. Public Edge requires runner; internal /r/<slug> derives it from the path. lookback_ms and limit are optional caller-selected Cloudflare query controls; omission adds no Developer time window or result ceiling.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "limit": {
          "description": "Optional caller-selected Cloudflare event limit. When omitted Developer sends no limit; Cloudflare's documented API behavior remains authoritative.",
          "minimum": 1,
          "type": "integer"
        },
        "lookback_ms": {
          "description": "Optional caller-selected Cloudflare telemetry lookback window. When omitted Developer queries from Unix epoch to now, subject only to Cloudflare retention.",
          "minimum": 1,
          "type": "integer"
        },
        "runner": {
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string",
          "x-mcp-header": "Runner"
        }
      },
      "required": [
        "runner"
      ],
      "type": "object"
    },
    "name": "get_logs",
    "outputSchema": {
      "anyOf": [
        {
          "additionalProperties": false,
          "properties": {
            "connections": {
              "description": "Sanitized current Cloudflare Tunnel client diagnostics returned from the official dedicated connections API; client/session identifiers and IP details are omitted.",
              "items": {
                "type": "object"
              },
              "type": "array"
            },
            "tunnel": {
              "description": "Sanitized current Cloudflare Tunnel diagnostics returned from the official Get Tunnel API; embedded client/session identifiers and IP details are omitted.",
              "type": "object"
            },
            "worker_events": {
              "description": "One sanitized diagnostic object per Cloudflare Worker invocation, grouped by Cloudflare request ID and combining the custom MCP route log with the official invocation outcome/timing event when both exist. Raw headers, Access assertions, client/session identifiers, IP details, and request query strings are never model-visible.",
              "items": {
                "type": "object"
              },
              "type": "array"
            }
          },
          "required": [
            "worker_events",
            "tunnel",
            "connections"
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
] as const;

export type CapabilitiesInput = Record<string, never>;

export interface CapabilitiesOutputCapabilitiesItem {
  "access": string;
  "description": string;
  "id": string;
  "title": string;
}

export type CapabilitiesOutputKind = "developer_capabilities";

export interface CapabilitiesOutput {
  "capabilities": Array<CapabilitiesOutputCapabilitiesItem>;
  "kind": CapabilitiesOutputKind;
}

export interface CloseRepositoryInputHandoffDelta {
  "blockers"?: Array<string>;
  "changed_areas"?: Array<string>;
  "completed"?: Array<string>;
  "continuity"?: string;
  "current_state"?: string;
  "goal"?: string;
  "next_actions"?: Array<string>;
  "onboarding"?: string;
  "relevant_artifacts"?: Array<string>;
  "verification"?: Array<string>;
}

export type CloseRepositoryInputOutcome = "completed" | "completed_open" | "cancelled" | "interrupted" | "failed";

export interface CloseRepositoryInputReviewGuidanceAnswersItem {
  "answer": string;
  "guidance_id": string;
}

export type CloseRepositoryInputReviewHandoffUpdate = "changed" | "unchanged";

export interface CloseRepositoryInputReviewOwnerInputRequestsItem {
  "prompt": string;
}

export type CloseRepositoryInputReviewRunnerMemory = "none" | "handled";

export type CloseRepositoryInputReviewTurnFinalization = "continue" | "close";

export interface CloseRepositoryInputReview {
  "blocker": string;
  "continuation": string;
  "decision": string;
  "finding": string;
  "guidance_answers"?: Array<CloseRepositoryInputReviewGuidanceAnswersItem>;
  "handoff_update": CloseRepositoryInputReviewHandoffUpdate;
  "milestone": string;
  "owner_input_requests"?: Array<CloseRepositoryInputReviewOwnerInputRequestsItem>;
  "runner_memory": CloseRepositoryInputReviewRunnerMemory;
  "turn_finalization": CloseRepositoryInputReviewTurnFinalization;
  "verification": string;
}

export interface CloseRepositoryInput {
  "final_summary"?: string;
  "handoff_delta": CloseRepositoryInputHandoffDelta;
  "lease": string;
  "next_action": string;
  "outcome"?: CloseRepositoryInputOutcome;
  "review"?: CloseRepositoryInputReview;
  "review_of"?: string;
  "turn_id"?: string;
  "work_session"?: string;
}

export interface CloseRepositoryOutput {
  "closed": true;
}

export interface FinalizeTurnInputHandoffDelta {
  "blockers"?: Array<string>;
  "changed_areas"?: Array<string>;
  "completed"?: Array<string>;
  "continuity"?: string;
  "current_state"?: string;
  "goal"?: string;
  "next_actions"?: Array<string>;
  "onboarding"?: string;
  "relevant_artifacts"?: Array<string>;
  "verification"?: Array<string>;
}

export type FinalizeTurnInputOutcome = "completed" | "completed_open" | "cancelled" | "interrupted" | "failed";

export interface FinalizeTurnInputReviewGuidanceAnswersItem {
  "answer": string;
  "guidance_id": string;
}

export type FinalizeTurnInputReviewHandoffUpdate = "changed" | "unchanged";

export interface FinalizeTurnInputReviewOwnerInputRequestsItem {
  "prompt": string;
}

export type FinalizeTurnInputReviewRunnerMemory = "none" | "handled";

export type FinalizeTurnInputReviewTurnFinalization = "continue" | "close";

export interface FinalizeTurnInputReview {
  "blocker": string;
  "continuation": string;
  "decision": string;
  "finding": string;
  "guidance_answers"?: Array<FinalizeTurnInputReviewGuidanceAnswersItem>;
  "handoff_update": FinalizeTurnInputReviewHandoffUpdate;
  "milestone": string;
  "owner_input_requests"?: Array<FinalizeTurnInputReviewOwnerInputRequestsItem>;
  "runner_memory": FinalizeTurnInputReviewRunnerMemory;
  "turn_finalization": FinalizeTurnInputReviewTurnFinalization;
  "verification": string;
}

export interface FinalizeTurnInput {
  "final_summary": string;
  "handoff_delta": FinalizeTurnInputHandoffDelta;
  "lease": string;
  "next_action": string;
  "outcome": FinalizeTurnInputOutcome;
  "review"?: FinalizeTurnInputReview;
  "review_of"?: string;
  "turn_id": string;
  "work_session"?: string;
}

export interface FinalizeTurnOutput {
  "closed": true;
}

export interface GetLogsInput {
  "limit"?: number;
  "lookback_ms"?: number;
  "runner"?: string;
}

export interface GetLogsOutput {
  "connections": Array<JsonObject>;
  "tunnel": JsonObject;
  "worker_events": Array<JsonObject>;
}

export interface InvokeInputHandoffDelta {
  "blockers"?: Array<string>;
  "changed_areas"?: Array<string>;
  "completed"?: Array<string>;
  "continuity"?: string;
  "current_state"?: string;
  "goal"?: string;
  "next_actions"?: Array<string>;
  "onboarding"?: string;
  "relevant_artifacts"?: Array<string>;
  "verification"?: Array<string>;
}

export interface InvokeInputReviewGuidanceAnswersItem {
  "answer": string;
  "guidance_id": string;
}

export type InvokeInputReviewHandoffUpdate = "changed" | "unchanged";

export interface InvokeInputReviewOwnerInputRequestsItem {
  "prompt": string;
}

export type InvokeInputReviewRunnerMemory = "none" | "handled";

export type InvokeInputReviewTurnFinalization = "continue" | "close";

export interface InvokeInputReview {
  "blocker": string;
  "continuation": string;
  "decision": string;
  "finding": string;
  "guidance_answers"?: Array<InvokeInputReviewGuidanceAnswersItem>;
  "handoff_update": InvokeInputReviewHandoffUpdate;
  "milestone": string;
  "owner_input_requests"?: Array<InvokeInputReviewOwnerInputRequestsItem>;
  "runner_memory": InvokeInputReviewRunnerMemory;
  "turn_finalization": InvokeInputReviewTurnFinalization;
  "verification": string;
}

export interface InvokeInput {
  "arguments": JsonObject;
  "handoff_delta": InvokeInputHandoffDelta;
  "interaction_id"?: string;
  "lease": string;
  "next_action": string;
  "review"?: InvokeInputReview;
  "review_of"?: string;
  "tool": string;
  "turn_id": string;
  "user_prompt"?: string;
  "work_session"?: string;
}

export type ManageArtifactsInputAction = "list" | "search" | "register" | "remove" | "index-root" | "consolidate-export" | "rebase" | "rebase-relocate";

export interface ManageArtifactsInput {
  "action": ManageArtifactsInputAction;
  "destination"?: string;
  "id"?: string;
  "lease"?: string;
  "package_type"?: string;
  "path"?: string;
  "provenance"?: string;
  "query"?: string;
  "root"?: string;
  "runner"?: string;
  "sha256"?: string;
  "turn_id"?: string;
  "version"?: string;
  "work_session"?: string;
}

export interface ManageArtifactsOutput {
  "action"?: string;
  "artifacts"?: Array<JsonObject>;
  "changed"?: boolean;
  "kind"?: string;
  "manifest"?: string;
  "roots"?: Array<JsonObject>;
}

export type ManageComponentsInputListAction = "list";

export interface ManageComponentsInputList {
  "action": ManageComponentsInputListAction;
  "runner"?: string;
}

export type ManageComponentsInputRefreshAction = "refresh";

export interface ManageComponentsInputRefresh {
  "action": ManageComponentsInputRefreshAction;
  "runner"?: string;
}

export type ManageComponentsInputSelectAction = "select";

export interface ManageComponentsInputSelect {
  "action": ManageComponentsInputSelectAction;
  "id": string;
  "runner"?: string;
}

export type ManageComponentsInputDeselectAction = "deselect";

export interface ManageComponentsInputDeselect {
  "action": ManageComponentsInputDeselectAction;
  "id": string;
  "runner"?: string;
}

export type ManageComponentsInputInstallAction = "install";

export interface ManageComponentsInputInstall {
  "action": ManageComponentsInputInstallAction;
  "id": string;
  "runner"?: string;
}

export type ManageComponentsInputInstallSelectedAction = "install-selected";

export interface ManageComponentsInputInstallSelected {
  "action": ManageComponentsInputInstallSelectedAction;
  "runner"?: string;
}

export type ManageComponentsInputInstallBaselineAction = "install-baseline";

export interface ManageComponentsInputInstallBaseline {
  "action": ManageComponentsInputInstallBaselineAction;
  "runner"?: string;
}

export type ManageComponentsInputUpdateAllAction = "update-all";

export interface ManageComponentsInputUpdateAll {
  "action": ManageComponentsInputUpdateAllAction;
  "runner"?: string;
}

export type ManageComponentsInputRepairAction = "repair";

export interface ManageComponentsInputRepair {
  "action": ManageComponentsInputRepairAction;
  "id": string;
  "runner"?: string;
}

export type ManageComponentsInputRemoveAction = "remove";

export interface ManageComponentsInputRemove {
  "action": ManageComponentsInputRemoveAction;
  "id": string;
  "runner"?: string;
}

export type ManageComponentsInput =
  | ManageComponentsInputList
  | ManageComponentsInputRefresh
  | ManageComponentsInputSelect
  | ManageComponentsInputDeselect
  | ManageComponentsInputInstall
  | ManageComponentsInputInstallSelected
  | ManageComponentsInputInstallBaseline
  | ManageComponentsInputUpdateAll
  | ManageComponentsInputRepair
  | ManageComponentsInputRemove;

export type ManageComponentsOutputKind = "component_snapshot" | "component_mutation";

export interface ManageComponentsOutput {
  "kind": ManageComponentsOutputKind;
}

export type ManageMcpInputListAction = "list";

export interface ManageMcpInputList {
  "action": ManageMcpInputListAction;
  "runner"?: string;
}

export type ManageMcpInputInstallHostNpmAction = "install";

export type ManageMcpInputInstallHostNpmBinding = "host";

export interface ManageMcpInputInstallHostNpmEnvItem {
  "name": string;
  "value": string;
}

export interface ManageMcpInputInstallHostNpmEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export type ManageMcpInputInstallHostNpmSource = "npm";

export interface ManageMcpInputInstallHostNpm {
  "action": ManageMcpInputInstallHostNpmAction;
  "args"?: Array<string>;
  "binding": ManageMcpInputInstallHostNpmBinding;
  "entry": string;
  "env"?: Array<ManageMcpInputInstallHostNpmEnvItem>;
  "env_credentials"?: Array<ManageMcpInputInstallHostNpmEnvCredentialsItem>;
  "install_scripts"?: boolean;
  "name": string;
  "package": string;
  "runner"?: string;
  "source": ManageMcpInputInstallHostNpmSource;
  "tools"?: Array<string>;
  "version": string;
}

export type ManageMcpInputRegisterAction = "register";

export type ManageMcpInputRegisterBinding = "repository" | "host" | "remote";

export interface ManageMcpInputRegisterEnvItem {
  "name": string;
  "value": string;
}

export interface ManageMcpInputRegisterEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpInputRegisterHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpInputRegisterHttpHeadersItem {
  "name": string;
  "value": string;
}

export type ManageMcpInputRegisterTransport = "stdio" | "http";

export interface ManageMcpInputRegister {
  "action": ManageMcpInputRegisterAction;
  "args"?: Array<string>;
  "binding": ManageMcpInputRegisterBinding;
  "command"?: string;
  "env"?: Array<ManageMcpInputRegisterEnvItem>;
  "env_credentials"?: Array<ManageMcpInputRegisterEnvCredentialsItem>;
  "http_header_credentials"?: Array<ManageMcpInputRegisterHttpHeaderCredentialsItem>;
  "http_headers"?: Array<ManageMcpInputRegisterHttpHeadersItem>;
  "name": string;
  "runner"?: string;
  "tools"?: Array<string>;
  "transport": ManageMcpInputRegisterTransport;
  "url"?: string;
}

export type ManageMcpInputEditAction = "edit";

export type ManageMcpInputEditBinding = "repository" | "host" | "remote";

export interface ManageMcpInputEditEnvItem {
  "name": string;
  "value": string;
}

export interface ManageMcpInputEditEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpInputEditHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpInputEditHttpHeadersItem {
  "name": string;
  "value": string;
}

export type ManageMcpInputEditTransport = "stdio" | "http";

export interface ManageMcpInputEdit {
  "action": ManageMcpInputEditAction;
  "args"?: Array<string>;
  "binding"?: ManageMcpInputEditBinding;
  "clear_tools"?: boolean;
  "command"?: string;
  "env"?: Array<ManageMcpInputEditEnvItem>;
  "env_credentials"?: Array<ManageMcpInputEditEnvCredentialsItem>;
  "http_header_credentials"?: Array<ManageMcpInputEditHttpHeaderCredentialsItem>;
  "http_headers"?: Array<ManageMcpInputEditHttpHeadersItem>;
  "name": string;
  "runner"?: string;
  "tools"?: Array<string>;
  "transport"?: ManageMcpInputEditTransport;
  "url"?: string;
}

export type ManageMcpInputTestAction = "test";

export interface ManageMcpInputTest {
  "action": ManageMcpInputTestAction;
  "name": string;
  "project": string;
  "runner"?: string;
}

export type ManageMcpInputEnableAction = "enable";

export interface ManageMcpInputEnable {
  "action": ManageMcpInputEnableAction;
  "name": string;
  "runner"?: string;
}

export type ManageMcpInputDisableAction = "disable";

export interface ManageMcpInputDisable {
  "action": ManageMcpInputDisableAction;
  "name": string;
  "runner"?: string;
}

export type ManageMcpInputRemoveAction = "remove";

export interface ManageMcpInputRemove {
  "action": ManageMcpInputRemoveAction;
  "name": string;
  "runner"?: string;
}

export type ManageMcpInputRepairAction = "repair";

export interface ManageMcpInputRepair {
  "action": ManageMcpInputRepairAction;
  "name": string;
  "runner"?: string;
}

export type ManageMcpInputReinstallAction = "reinstall";

export interface ManageMcpInputReinstall {
  "action": ManageMcpInputReinstallAction;
  "name": string;
  "runner"?: string;
}

export type ManageMcpInput =
  | ManageMcpInputList
  | ManageMcpInputInstallHostNpm
  | ManageMcpInputRegister
  | ManageMcpInputEdit
  | ManageMcpInputTest
  | ManageMcpInputEnable
  | ManageMcpInputDisable
  | ManageMcpInputRemove
  | ManageMcpInputRepair
  | ManageMcpInputReinstall;

export type ManageMcpOutputServerAllowedActionsItem = "test" | "edit" | "enable" | "disable" | "repair" | "reinstall" | "remove";

export type ManageMcpOutputServerBlockedActionsItemAction = "test" | "edit" | "enable" | "disable" | "repair" | "reinstall" | "remove";

export interface ManageMcpOutputServerBlockedActionsItem {
  "action": ManageMcpOutputServerBlockedActionsItemAction;
  "reason": string;
}

export interface ManageMcpOutputServerConfigurationEnvItem {
  "name": string;
  "value": string;
}

export interface ManageMcpOutputServerConfigurationEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpOutputServerConfigurationHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpOutputServerConfigurationHttpHeadersItem {
  "name": string;
  "value": string;
}

export interface ManageMcpOutputServerConfiguration {
  "args": Array<string>;
  "command": string | null;
  "env": Array<ManageMcpOutputServerConfigurationEnvItem>;
  "env_credentials": Array<ManageMcpOutputServerConfigurationEnvCredentialsItem>;
  "http_header_credentials": Array<ManageMcpOutputServerConfigurationHttpHeaderCredentialsItem>;
  "http_headers": Array<ManageMcpOutputServerConfigurationHttpHeadersItem>;
  "tools": Array<string> | null;
  "url": string | null;
}

export type ManageMcpOutputServerExecutionBinding = "repository" | "host" | "remote" | "unknown";

export type ManageMcpOutputServerLifecycleClass = "release" | "owner" | "missing";

export type ManageMcpOutputServerProvisioningSource = "npm";

export interface ManageMcpOutputServerProvisioning {
  "entry": string;
  "install_scripts": boolean;
  "integrity": string;
  "lockfile_sha256": string;
  "package": string;
  "source": ManageMcpOutputServerProvisioningSource;
  "version": string;
}

export type ManageMcpOutputServerTransport = "stdio" | "http" | "unknown";

export interface ManageMcpOutputServer {
  "allowed_actions": Array<ManageMcpOutputServerAllowedActionsItem>;
  "binding_explicit": boolean;
  "blocked_actions": Array<ManageMcpOutputServerBlockedActionsItem>;
  "configuration": ManageMcpOutputServerConfiguration;
  "enabled": boolean;
  "execution_binding": ManageMcpOutputServerExecutionBinding;
  "lifecycle_class": ManageMcpOutputServerLifecycleClass;
  "name": string;
  "provisioning"?: ManageMcpOutputServerProvisioning | null;
  "transport": ManageMcpOutputServerTransport;
}

export type ManageMcpOutputServersItemAllowedActionsItem = "test" | "edit" | "enable" | "disable" | "repair" | "reinstall" | "remove";

export type ManageMcpOutputServersItemBlockedActionsItemAction = "test" | "edit" | "enable" | "disable" | "repair" | "reinstall" | "remove";

export interface ManageMcpOutputServersItemBlockedActionsItem {
  "action": ManageMcpOutputServersItemBlockedActionsItemAction;
  "reason": string;
}

export interface ManageMcpOutputServersItemConfigurationEnvItem {
  "name": string;
  "value": string;
}

export interface ManageMcpOutputServersItemConfigurationEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpOutputServersItemConfigurationHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface ManageMcpOutputServersItemConfigurationHttpHeadersItem {
  "name": string;
  "value": string;
}

export interface ManageMcpOutputServersItemConfiguration {
  "args": Array<string>;
  "command": string | null;
  "env": Array<ManageMcpOutputServersItemConfigurationEnvItem>;
  "env_credentials": Array<ManageMcpOutputServersItemConfigurationEnvCredentialsItem>;
  "http_header_credentials": Array<ManageMcpOutputServersItemConfigurationHttpHeaderCredentialsItem>;
  "http_headers": Array<ManageMcpOutputServersItemConfigurationHttpHeadersItem>;
  "tools": Array<string> | null;
  "url": string | null;
}

export type ManageMcpOutputServersItemExecutionBinding = "repository" | "host" | "remote" | "unknown";

export type ManageMcpOutputServersItemLifecycleClass = "release" | "owner" | "missing";

export type ManageMcpOutputServersItemProvisioningSource = "npm";

export interface ManageMcpOutputServersItemProvisioning {
  "entry": string;
  "install_scripts": boolean;
  "integrity": string;
  "lockfile_sha256": string;
  "package": string;
  "source": ManageMcpOutputServersItemProvisioningSource;
  "version": string;
}

export type ManageMcpOutputServersItemTransport = "stdio" | "http" | "unknown";

export interface ManageMcpOutputServersItem {
  "allowed_actions": Array<ManageMcpOutputServersItemAllowedActionsItem>;
  "binding_explicit": boolean;
  "blocked_actions": Array<ManageMcpOutputServersItemBlockedActionsItem>;
  "configuration": ManageMcpOutputServersItemConfiguration;
  "enabled": boolean;
  "execution_binding": ManageMcpOutputServersItemExecutionBinding;
  "lifecycle_class": ManageMcpOutputServersItemLifecycleClass;
  "name": string;
  "provisioning"?: ManageMcpOutputServersItemProvisioning | null;
  "transport": ManageMcpOutputServersItemTransport;
}

export interface ManageMcpOutput {
  "changed"?: boolean;
  "kind"?: string;
  "requires_lease_reopen"?: boolean;
  "server"?: ManageMcpOutputServer;
  "servers"?: Array<ManageMcpOutputServersItem>;
  "test"?: JsonObject;
}

export type ManageProjectsInputListAction = "list";

export interface ManageProjectsInputList {
  "action": ManageProjectsInputListAction;
  "runner"?: string;
}

export type ManageProjectsInputDoctorAction = "doctor";

export interface ManageProjectsInputDoctor {
  "action": ManageProjectsInputDoctorAction;
  "runner"?: string;
}

export type ManageProjectsInputRepairAction = "repair";

export interface ManageProjectsInputRepair {
  "action": ManageProjectsInputRepairAction;
  "runner"?: string;
}

export type ManageProjectsInputResetRuntimeResetMinimalAction = "reset_runtime";

export type ManageProjectsInputResetRuntimeResetMinimalConfirm = "reset_minimal";

export interface ManageProjectsInputResetRuntimeResetMinimal {
  "action": ManageProjectsInputResetRuntimeResetMinimalAction;
  "confirm": ManageProjectsInputResetRuntimeResetMinimalConfirm;
  "runner"?: string;
}

export type ManageProjectsInputCreateAction = "create";

export interface ManageProjectsInputCreate {
  "action": ManageProjectsInputCreateAction;
  "project": string;
  "runner"?: string;
  "working_dirs"?: Array<string>;
}

export type ManageProjectsInputSetWorkingDirsAction = "set_working_dirs";

export interface ManageProjectsInputSetWorkingDirs {
  "action": ManageProjectsInputSetWorkingDirsAction;
  "project": string;
  "runner"?: string;
  "working_dirs": Array<string>;
}

export type ManageProjectsInputInspectRepositoryAction = "inspect_repository";

export interface ManageProjectsInputInspectRepository {
  "action": ManageProjectsInputInspectRepositoryAction;
  "repository": string;
  "runner"?: string;
}

export type ManageProjectsInputInitializeRepositoryAction = "initialize_repository";

export interface ManageProjectsInputInitializeRepository {
  "action": ManageProjectsInputInitializeRepositoryAction;
  "repository": string;
  "runner"?: string;
}

export type ManageProjectsInputMaterializeAction = "materialize";

export interface ManageProjectsInputMaterialize {
  "action": ManageProjectsInputMaterializeAction;
  "git_ref": string;
  "github_repository": string;
  "project": string;
  "repository": string;
  "runner"?: string;
  "sha": string;
}

export type ManageProjectsInputListRemoteRepositoriesAction = "list_remote_repositories";

export interface ManageProjectsInputListRemoteRepositories {
  "action": ManageProjectsInputListRemoteRepositoriesAction;
  "filter"?: string;
  "page"?: number;
  "per_page"?: number;
  "runner"?: string;
}

export type ManageProjectsInputCloneRepositoryAction = "clone_repository";

export interface ManageProjectsInputCloneRepository {
  "action": ManageProjectsInputCloneRepositoryAction;
  "github_repository": string;
  "project"?: string;
  "runner"?: string;
}

export type ManageProjectsInputFetchRepositoryAction = "fetch_repository";

export interface ManageProjectsInputFetchRepository {
  "action": ManageProjectsInputFetchRepositoryAction;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputPullRepositoryAction = "pull_repository";

export interface ManageProjectsInputPullRepository {
  "action": ManageProjectsInputPullRepositoryAction;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputPushRepositoryAction = "push_repository";

export interface ManageProjectsInputPushRepository {
  "action": ManageProjectsInputPushRepositoryAction;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputCreateZipAction = "create_zip";

export interface ManageProjectsInputCreateZip {
  "action": ManageProjectsInputCreateZipAction;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputDeleteAction = "delete";

export interface ManageProjectsInputDelete {
  "action": ManageProjectsInputDeleteAction;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputPlanAction = "plan";

export interface ManageProjectsInputPlan {
  "action": ManageProjectsInputPlanAction;
  "after"?: string;
  "plan"?: string;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputRepositorySyncStatusAction = "repository_sync_status";

export interface ManageProjectsInputRepositorySyncStatus {
  "action": ManageProjectsInputRepositorySyncStatusAction;
  "github_repository"?: string;
  "project"?: string;
  "runner"?: string;
}

export type ManageProjectsInputGetGitRulesetAction = "get_git_ruleset";

export interface ManageProjectsInputGetGitRuleset {
  "action": ManageProjectsInputGetGitRulesetAction;
  "project": string;
  "runner"?: string;
}

export type ManageProjectsInputSetGitRulesetAction = "set_git_ruleset";

export interface ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant1 {
  "exact": string;
}

export interface ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant2 {
  "pattern": string;
}

export type ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector =
  | ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant1
  | ManageProjectsInputSetGitRulesetRulesetBranchesItemSelectorVariant2;

export interface ManageProjectsInputSetGitRulesetRulesetBranchesItem {
  "creation_bases": Array<string>;
  "protected": boolean;
  "selector": ManageProjectsInputSetGitRulesetRulesetBranchesItemSelector;
}

export interface ManageProjectsInputSetGitRulesetRuleset {
  "branches": Array<ManageProjectsInputSetGitRulesetRulesetBranchesItem>;
  "version": number;
}

export interface ManageProjectsInputSetGitRuleset {
  "action": ManageProjectsInputSetGitRulesetAction;
  "project": string;
  "ruleset": ManageProjectsInputSetGitRulesetRuleset;
  "runner"?: string;
}

export type ManageProjectsInput =
  | ManageProjectsInputList
  | ManageProjectsInputDoctor
  | ManageProjectsInputRepair
  | ManageProjectsInputResetRuntimeResetMinimal
  | ManageProjectsInputCreate
  | ManageProjectsInputSetWorkingDirs
  | ManageProjectsInputInspectRepository
  | ManageProjectsInputInitializeRepository
  | ManageProjectsInputMaterialize
  | ManageProjectsInputListRemoteRepositories
  | ManageProjectsInputCloneRepository
  | ManageProjectsInputFetchRepository
  | ManageProjectsInputPullRepository
  | ManageProjectsInputPushRepository
  | ManageProjectsInputCreateZip
  | ManageProjectsInputDelete
  | ManageProjectsInputPlan
  | ManageProjectsInputRepositorySyncStatus
  | ManageProjectsInputGetGitRuleset
  | ManageProjectsInputSetGitRuleset;

export interface ManageProjectsOutputProjectListBrowser {
  "enabled": boolean;
  "launcher"?: string;
  "supported": boolean;
}

export type ManageProjectsOutputProjectListKind = "project_list";

export interface ManageProjectsOutputProjectListProjectsItem {
  "name": string;
  "visible": boolean;
  "working_dirs": Array<string>;
}

export interface ManageProjectsOutputProjectList {
  "active_repository"?: string;
  "browser"?: ManageProjectsOutputProjectListBrowser;
  "github_credential_configured": boolean;
  "kind": ManageProjectsOutputProjectListKind;
  "projects": Array<ManageProjectsOutputProjectListProjectsItem>;
  "repository_root"?: string;
}

export type ManageProjectsOutputRemoteRepositoryListKind = "remote_repository_list";

export interface ManageProjectsOutputRemoteRepositoryListRepositoriesItem {
  "archived": boolean;
  "default_branch": string;
  "full_name": string;
  "name": string;
  "private": boolean;
  "updated_at": string;
}

export interface ManageProjectsOutputRemoteRepositoryList {
  "has_more": boolean;
  "kind": ManageProjectsOutputRemoteRepositoryListKind;
  "page": number;
  "per_page": number;
  "repositories": Array<ManageProjectsOutputRemoteRepositoryListRepositoriesItem>;
}

export type ManageProjectsOutputRepositoryInspectionKind = "repository_inspection";

export interface ManageProjectsOutputRepositoryInspection {
  "branch"?: string;
  "kind": ManageProjectsOutputRepositoryInspectionKind;
  "origin"?: string;
  "repository": string;
  "suggested_project": string;
}

export type ManageProjectsOutputRepositoryOperationKind = "repository_operation";

export type ManageProjectsOutputRepositoryOperationOperation = "clone" | "fetch" | "pull" | "push";

export interface ManageProjectsOutputRepositoryOperation {
  "github_repository": string;
  "kind": ManageProjectsOutputRepositoryOperationKind;
  "operation": ManageProjectsOutputRepositoryOperationOperation;
  "project": string;
  "repository": string;
  "reused": boolean;
}

export type ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotFormat = "zip";

export type ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotKind = "repository_archive";

export type ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotScope = "committed HEAD source snapshot";

export interface ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshot {
  "format": ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotFormat;
  "kind": ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotKind;
  "path": string;
  "scope": ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshotScope;
}

export type ManageProjectsOutputRecoveryReportKind = "recovery_report";

export interface ManageProjectsOutputRecoveryReport {
  "backup"?: string;
  "bom": boolean;
  "changed": boolean;
  "components_ready": boolean;
  "config_valid": boolean;
  "host_files_configured": boolean;
  "issues": Array<string>;
  "json_valid": boolean;
  "kind": ManageProjectsOutputRecoveryReportKind;
  "model_work_ready": boolean;
  "runtime_exists": boolean;
}

export type ManageProjectsOutputMutationKind = "mutation";

export interface ManageProjectsOutputMutation {
  "changed": true;
  "kind": ManageProjectsOutputMutationKind;
}

export type ManageProjectsOutputPlanSnapshotKind = "plan_snapshot";

export interface ManageProjectsOutputPlanSnapshotPlansItem {
  "id": string;
  "label": string;
  "updated_at": number;
}

export interface ManageProjectsOutputPlanSnapshot {
  "exists": boolean;
  "kind": ManageProjectsOutputPlanSnapshotKind;
  "plans": Array<ManageProjectsOutputPlanSnapshotPlansItem>;
  "project": string;
  "revision": string;
  "selected": string;
  "tasks": Array<JsonObject>;
}

export type ManageProjectsOutputRepositorySyncStatusKind = "repository_sync_status";

export type ManageProjectsOutputRepositorySyncStatusState = "missing" | "ready" | "behind" | "blocked";

export interface ManageProjectsOutputRepositorySyncStatus {
  "active_operations": boolean;
  "ahead": number | null;
  "behind": number | null;
  "branch": string | null;
  "canonical_origin": string | null;
  "dirty": boolean;
  "kind": ManageProjectsOutputRepositorySyncStatusKind;
  "lease_held": boolean;
  "project": string | null;
  "reason": string;
  "repository": string | null;
  "state": ManageProjectsOutputRepositorySyncStatusState;
  "upstream": string | null;
}

export type ManageProjectsOutputGitRulesetKind = "git_ruleset";

export interface ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant1 {
  "exact": string;
}

export interface ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant2 {
  "pattern": string;
}

export type ManageProjectsOutputGitRulesetRulesetBranchesItemSelector =
  | ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant1
  | ManageProjectsOutputGitRulesetRulesetBranchesItemSelectorVariant2;

export interface ManageProjectsOutputGitRulesetRulesetBranchesItem {
  "creation_bases": Array<string>;
  "protected": boolean;
  "selector": ManageProjectsOutputGitRulesetRulesetBranchesItemSelector;
}

export interface ManageProjectsOutputGitRulesetRuleset {
  "branches": Array<ManageProjectsOutputGitRulesetRulesetBranchesItem>;
  "version": number;
}

export interface ManageProjectsOutputGitRuleset {
  "kind": ManageProjectsOutputGitRulesetKind;
  "project": string;
  "ruleset": ManageProjectsOutputGitRulesetRuleset;
}

export type ManageProjectsOutput =
  | ManageProjectsOutputProjectList
  | ManageProjectsOutputRemoteRepositoryList
  | ManageProjectsOutputRepositoryInspection
  | ManageProjectsOutputRepositoryOperation
  | ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshot
  | ManageProjectsOutputRecoveryReport
  | ManageProjectsOutputMutation
  | ManageProjectsOutputPlanSnapshot
  | ManageProjectsOutputRepositorySyncStatus
  | ManageProjectsOutputGitRuleset;

export type ManageRunnersInputListAction = "list";

export interface ManageRunnersInputList {
  "action": ManageRunnersInputListAction;
}

export type ManageRunnersInputDiagnoseRunnerAction = "diagnose_runner";

export interface ManageRunnersInputDiagnoseRunner {
  "action": ManageRunnersInputDiagnoseRunnerAction;
  "runner": string;
}

export type ManageRunnersInputRestartRunnerAction = "restart_runner";

export interface ManageRunnersInputRestartRunner {
  "action": ManageRunnersInputRestartRunnerAction;
  "runner": string;
}

export type ManageRunnersInput =
  | ManageRunnersInputList
  | ManageRunnersInputDiagnoseRunner
  | ManageRunnersInputRestartRunner;

export interface ManageRunnersOutputVariant1RunnersItem {
  "mcp_url"?: string;
  "origin": string;
  "slug": string;
}

export interface ManageRunnersOutputVariant1 {
  "runners": Array<ManageRunnersOutputVariant1RunnersItem>;
}

export type ManageRunnersOutputRunnerDiagnosisFailureLayer = "none" | "transport" | "runner_process";

export type ManageRunnersOutputRunnerDiagnosisKind = "runner_diagnosis";

export interface ManageRunnersOutputRunnerDiagnosisProbe {
  "cause": string | null;
  "http_status": number | null;
  "ok": boolean;
}

export interface ManageRunnersOutputRunnerDiagnosisRecoveryCommands {
  "windows": Array<string>;
}

export interface ManageRunnersOutputRunnerDiagnosis {
  "connections": Array<JsonObject>;
  "failure_layer": ManageRunnersOutputRunnerDiagnosisFailureLayer;
  "kind": ManageRunnersOutputRunnerDiagnosisKind;
  "probe": ManageRunnersOutputRunnerDiagnosisProbe;
  "reachable": boolean;
  "recovery_commands": ManageRunnersOutputRunnerDiagnosisRecoveryCommands;
  "runner": string;
  "summary": string;
  "tunnel": JsonObject;
}

export type ManageRunnersOutputRunnerRestartRequestedKind = "runner_restart_requested";

export interface ManageRunnersOutputRunnerRestartRequested {
  "accepted": true;
  "kind": ManageRunnersOutputRunnerRestartRequestedKind;
  "message": string;
  "runner": string;
}

export type ManageRunnersOutput =
  | ManageRunnersOutputVariant1
  | ManageRunnersOutputRunnerDiagnosis
  | ManageRunnersOutputRunnerRestartRequested;

export type ManageSkillsInputListAction = "list";

export interface ManageSkillsInputList {
  "action": ManageSkillsInputListAction;
  "runner"?: string;
}

export type ManageSkillsInputInstallAction = "install";

export interface ManageSkillsInputInstall {
  "action": ManageSkillsInputInstallAction;
  "name": string;
  "runner"?: string;
  "source_path": string;
  "source_url": string;
  "version": string;
}

export type ManageSkillsInputUpdateAction = "update";

export interface ManageSkillsInputUpdate {
  "action": ManageSkillsInputUpdateAction;
  "name": string;
  "runner"?: string;
  "source_path": string;
  "source_url": string;
  "version": string;
}

export type ManageSkillsInputEnableAction = "enable";

export interface ManageSkillsInputEnable {
  "action": ManageSkillsInputEnableAction;
  "name": string;
  "runner"?: string;
}

export type ManageSkillsInputDisableAction = "disable";

export interface ManageSkillsInputDisable {
  "action": ManageSkillsInputDisableAction;
  "name": string;
  "runner"?: string;
}

export type ManageSkillsInputRemoveAction = "remove";

export interface ManageSkillsInputRemove {
  "action": ManageSkillsInputRemoveAction;
  "name": string;
  "runner"?: string;
}

export type ManageSkillsInputReinstallAction = "reinstall";

export interface ManageSkillsInputReinstall {
  "action": ManageSkillsInputReinstallAction;
  "name": string;
  "runner"?: string;
}

export type ManageSkillsInputBaselineAction = "baseline";

export interface ManageSkillsInputBaseline {
  "action": ManageSkillsInputBaselineAction;
  "names": Array<string>;
  "runner"?: string;
}

export type ManageSkillsInput =
  | ManageSkillsInputList
  | ManageSkillsInputInstall
  | ManageSkillsInputUpdate
  | ManageSkillsInputEnable
  | ManageSkillsInputDisable
  | ManageSkillsInputRemove
  | ManageSkillsInputReinstall
  | ManageSkillsInputBaseline;

export type ManageSkillsOutputVariant1SkillsItemAllowedActionsItem = "update" | "enable" | "disable" | "remove" | "reinstall";

export type ManageSkillsOutputVariant1SkillsItemBlockedActionsItemAction = "update" | "enable" | "disable" | "remove" | "reinstall";

export interface ManageSkillsOutputVariant1SkillsItemBlockedActionsItem {
  "action": ManageSkillsOutputVariant1SkillsItemBlockedActionsItemAction;
  "reason": string;
}

export type ManageSkillsOutputVariant1SkillsItemLifecycleClass = "system" | "core" | "imported";

export type ManageSkillsOutputVariant1SkillsItemProvenanceKind = "release" | "declared";

export interface ManageSkillsOutputVariant1SkillsItemProvenance {
  "kind": ManageSkillsOutputVariant1SkillsItemProvenanceKind;
  "package_sha256"?: string;
  "source_url"?: string;
  "version"?: string;
}

export interface ManageSkillsOutputVariant1SkillsItem {
  "allowed_actions": Array<ManageSkillsOutputVariant1SkillsItemAllowedActionsItem>;
  "blocked_actions": Array<ManageSkillsOutputVariant1SkillsItemBlockedActionsItem>;
  "dependency_complete": boolean;
  "enabled": boolean;
  "installed": boolean;
  "lifecycle_class": ManageSkillsOutputVariant1SkillsItemLifecycleClass;
  "name": string;
  "origin": JsonObject;
  "package_path"?: string;
  "provenance": ManageSkillsOutputVariant1SkillsItemProvenance;
  "remediation"?: string;
  "removed": boolean;
}

export interface ManageSkillsOutputVariant1 {
  "membership_effect": string;
  "skills": Array<ManageSkillsOutputVariant1SkillsItem>;
}

export interface ManageSkillsOutputVariant2 {
  "name": string;
  "sha256": string;
  "source_url": string;
  "version": string;
}

export interface ManageSkillsOutputVariant3 {
  "changed": boolean;
  "membership_effect": string;
}

export interface ManageSkillsOutputVariant4 {
  "capabilities": JsonObject;
}

export type ManageSkillsOutput =
  | ManageSkillsOutputVariant1
  | ManageSkillsOutputVariant2
  | ManageSkillsOutputVariant3
  | ManageSkillsOutputVariant4;

export type ManageWorkspacesInputListAction = "list";

export interface ManageWorkspacesInputList {
  "action": ManageWorkspacesInputListAction;
  "runner"?: string;
}

export type ManageWorkspacesInputArchiveAction = "archive";

export interface ManageWorkspacesInputArchive {
  "action": ManageWorkspacesInputArchiveAction;
  "runner"?: string;
  "workspace": string;
}

export type ManageWorkspacesInputDeleteAction = "delete";

export interface ManageWorkspacesInputDelete {
  "action": ManageWorkspacesInputDeleteAction;
  "confirm_workspace": string;
  "runner"?: string;
  "workspace": string;
}

export type ManageWorkspacesInputPromoteAction = "promote";

export interface ManageWorkspacesInputPromote {
  "action": ManageWorkspacesInputPromoteAction;
  "confirm_workspace": string;
  "project": string;
  "runner"?: string;
  "workspace": string;
}

export type ManageWorkspacesInput =
  | ManageWorkspacesInputList
  | ManageWorkspacesInputArchive
  | ManageWorkspacesInputDelete
  | ManageWorkspacesInputPromote;

export interface ManageWorkspacesOutput {
  "kind"?: string;
  "project"?: string;
  "repository"?: string;
  "workspace"?: string;
  "workspaces"?: Array<JsonObject>;
}

export interface OpenEphemeralWorkspaceInput {
  "interaction_id"?: string;
  "runner"?: string;
  "title"?: string;
  "user_prompt": string;
  "workspace"?: string;
}

export type OpenEphemeralWorkspaceOutputWorkspaceKind = "ephemeral";

export interface OpenEphemeralWorkspaceOutput {
  "conversation_id": string;
  "instructions": string;
  "lease": string;
  "root": string;
  "skills": Array<JsonObject>;
  "title": string;
  "tools": Array<JsonObject>;
  "turn_id": string;
  "work_session": string;
  "workspace": string;
  "workspace_kind": OpenEphemeralWorkspaceOutputWorkspaceKind;
}

export interface OpenRepositoryInput {
  "authorize_branch_change"?: boolean;
  "base_ref"?: string;
  "branch"?: string;
  "conversation_id"?: string;
  "interaction_id"?: string;
  "known_handoff_sha256"?: string;
  "repository": string;
  "runner"?: string;
  "take_over"?: boolean;
  "user_prompt": string;
  "work_objective"?: string;
  "work_title"?: string;
}

export interface OpenRepositoryOutputConversation {
  "conversation_id": string;
  "created_at": number;
  "current_turn_id"?: string;
  "metadata"?: JsonObject;
  "turn_count": number;
  "updated_at": number;
}

export interface OpenRepositoryOutputCriticalPathCurrentTask {
  "id": string;
  "name": string;
  "status": string;
}

export interface OpenRepositoryOutputCriticalPath {
  "current_task"?: OpenRepositoryOutputCriticalPathCurrentTask;
  "next_action": string;
  "plan_revision": string;
  "remaining_gates": Array<string>;
}

export interface OpenRepositoryOutputGit {
  "branch"?: string;
  "changed_file_count": number;
  "changed_files": Array<string>;
  "changed_files_has_more": boolean;
  "diff_stat"?: string;
  "dirty": boolean;
  "head"?: string;
}

export interface OpenRepositoryOutputHandoff {
  "blockers": Array<string>;
  "changed_areas": Array<string>;
  "completed": Array<string>;
  "continuity"?: string;
  "current_state": string;
  "goal": string;
  "next_actions": Array<string>;
  "onboarding"?: string;
  "relevant_artifacts": Array<string>;
  "verification": Array<string>;
}

export interface OpenRepositoryOutputHistoryTurnsItemArtifactsItem {
  "artifact_id": string;
  "created_at": number;
  "label": string;
  "metadata"?: JsonObject;
  "ordinal": number;
  "stale": boolean;
  "uri": string;
}

export interface OpenRepositoryOutputHistoryTurnsItemLogItemsItem {
  "detail_available": boolean;
  "item_id": string;
  "kind": string;
  "occurred_at": number;
  "ordinal": number;
  "request_preview"?: string;
  "result_preview"?: string;
  "status"?: string;
  "summary": string;
  "tool"?: string;
}

export interface OpenRepositoryOutputHistoryTurnsItem {
  "artifact_has_more"?: boolean;
  "artifact_next_cursor"?: string;
  "artifacts"?: Array<OpenRepositoryOutputHistoryTurnsItemArtifactsItem>;
  "completed_at"?: number;
  "conversation_id": string;
  "hydrated": boolean;
  "log_has_more"?: boolean;
  "log_items"?: Array<OpenRepositoryOutputHistoryTurnsItemLogItemsItem>;
  "log_next_cursor"?: string;
  "metadata"?: JsonObject;
  "ordinal": number;
  "started_at": number;
  "status": string;
  "title"?: string;
  "turn_id": string;
  "user_prompt"?: string;
}

export interface OpenRepositoryOutputHistory {
  "has_more": boolean;
  "next_cursor"?: string;
  "turns": Array<OpenRepositoryOutputHistoryTurnsItem>;
}

export interface OpenRepositoryOutputSkillsItem {
  "description": string;
  "name": string;
}

export interface OpenRepositoryOutputToolsItem {
  "_meta"?: JsonObject;
  "annotations"?: JsonObject;
  "description": string;
  "icons"?: Array<JsonObject>;
  "inputSchema": JsonObject;
  "name": string;
  "outputSchema"?: JsonObject;
  "title"?: string;
}

export type OpenRepositoryOutputWorkspaceKind = "repository";

export interface OpenRepositoryOutput {
  "branch"?: string;
  "conversation": OpenRepositoryOutputConversation;
  "critical_path"?: OpenRepositoryOutputCriticalPath;
  "git": OpenRepositoryOutputGit;
  "handoff"?: OpenRepositoryOutputHandoff;
  "handoff_sha256"?: string;
  "history": OpenRepositoryOutputHistory;
  "instructions": string;
  "lease": string;
  "live_execution"?: JsonObject;
  "project": string;
  "repository": string;
  "repository_artifacts": JsonObject;
  "session_id": string;
  "skills": Array<OpenRepositoryOutputSkillsItem>;
  "tools": Array<OpenRepositoryOutputToolsItem>;
  "turn_id": string;
  "work_objective"?: string;
  "work_session": string;
  "work_title"?: string;
  "workspace": string;
  "workspace_kind": OpenRepositoryOutputWorkspaceKind;
}

export interface QueryHistoryInput {
  "artifact_cursor"?: string;
  "artifact_limit"?: number;
  "branch"?: string;
  "conversation_id"?: string;
  "cursor"?: string;
  "kind"?: string;
  "lease": string;
  "limit"?: number;
  "log_cursor"?: string;
  "log_limit"?: number;
  "repository"?: string;
  "scope"?: string;
  "status"?: string;
  "tool"?: string;
  "turn_id"?: string;
  "view"?: string;
}

export interface QueryHistoryOutputConversation {
  "conversation_id": string;
  "created_at": number;
  "current_turn_id"?: string;
  "metadata"?: JsonObject;
  "turn_count": number;
  "updated_at": number;
}

export interface QueryHistoryOutputConversationsItem {
  "conversation_id": string;
  "created_at": number;
  "current_turn_id"?: string;
  "metadata"?: JsonObject;
  "turn_count": number;
  "updated_at": number;
}

export type QueryHistoryOutputKind = "turn_bundles";

export interface QueryHistoryOutputTurnsItemArtifactsItem {
  "artifact_id": string;
  "created_at": number;
  "label": string;
  "metadata"?: JsonObject;
  "ordinal": number;
  "stale": boolean;
  "uri": string;
}

export interface QueryHistoryOutputTurnsItemLogItemsItem {
  "detail_available": boolean;
  "item_id": string;
  "kind": string;
  "occurred_at": number;
  "ordinal": number;
  "request_preview"?: string;
  "result_preview"?: string;
  "status"?: string;
  "summary": string;
  "tool"?: string;
}

export interface QueryHistoryOutputTurnsItem {
  "artifact_has_more"?: boolean;
  "artifact_next_cursor"?: string;
  "artifacts"?: Array<QueryHistoryOutputTurnsItemArtifactsItem>;
  "completed_at"?: number;
  "conversation_id": string;
  "hydrated": boolean;
  "log_has_more"?: boolean;
  "log_items"?: Array<QueryHistoryOutputTurnsItemLogItemsItem>;
  "log_next_cursor"?: string;
  "metadata"?: JsonObject;
  "ordinal": number;
  "started_at": number;
  "status": string;
  "title"?: string;
  "turn_id": string;
  "user_prompt"?: string;
}

export interface QueryHistoryOutput {
  "conversation": QueryHistoryOutputConversation;
  "conversations"?: Array<QueryHistoryOutputConversationsItem>;
  "has_more": boolean;
  "kind": QueryHistoryOutputKind;
  "next_cursor"?: string;
  "repository_artifacts"?: JsonObject;
  "turns": Array<QueryHistoryOutputTurnsItem>;
}

export interface ReadLogItemInput {
  "item_id": string;
  "lease": string;
  "repository"?: string;
}

export interface ReadLogItemOutput {
  "detail"?: JsonObject;
  "item_id": string;
  "kind": string;
  "occurred_at": number;
  "ordinal": number;
  "status"?: string;
  "summary": string;
  "turn_id": string;
}

export type RunnerMemoryInputListAction = "list";

export interface RunnerMemoryInputList {
  "action": RunnerMemoryInputListAction;
  "runner": string;
}

export type RunnerMemoryInputSearchAction = "search";

export interface RunnerMemoryInputSearch {
  "action": RunnerMemoryInputSearchAction;
  "limit"?: number;
  "query": string;
  "runner": string;
  "snippet_chars"?: number;
}

export type RunnerMemoryInputGetAction = "get";

export interface RunnerMemoryInputGet {
  "action": RunnerMemoryInputGetAction;
  "id": string;
  "runner": string;
}

export type RunnerMemoryInputRecordOrUpdateAction = "record-or-update";

export interface RunnerMemoryInputRecordOrUpdate {
  "action": RunnerMemoryInputRecordOrUpdateAction;
  "content": string;
  "id"?: string;
  "runner": string;
  "tags": Array<string>;
}

export type RunnerMemoryInputForgetAction = "forget";

export interface RunnerMemoryInputForget {
  "action": RunnerMemoryInputForgetAction;
  "id": string;
  "runner": string;
}

export type RunnerMemoryInput =
  | RunnerMemoryInputList
  | RunnerMemoryInputSearch
  | RunnerMemoryInputGet
  | RunnerMemoryInputRecordOrUpdate
  | RunnerMemoryInputForget;

export type RunnerMemoryOutputRunnerMemoryListKind = "runner_memory_list";

export interface RunnerMemoryOutputRunnerMemoryListMemoriesItem {
  "id": string;
  "runner": string;
  "tags": Array<string>;
  "updated_at": number;
}

export interface RunnerMemoryOutputRunnerMemoryList {
  "kind": RunnerMemoryOutputRunnerMemoryListKind;
  "memories": Array<RunnerMemoryOutputRunnerMemoryListMemoriesItem>;
  "runner": string;
}

export type RunnerMemoryOutputRunnerMemorySearchKind = "runner_memory_search";

export interface RunnerMemoryOutputRunnerMemorySearchMemoriesItem {
  "exact_phrase": boolean;
  "exact_tags": number;
  "id": string;
  "matched_terms": Array<string>;
  "runner": string;
  "score": number;
  "snippet": string;
  "tags": Array<string>;
  "updated_at": number;
}

export interface RunnerMemoryOutputRunnerMemorySearch {
  "kind": RunnerMemoryOutputRunnerMemorySearchKind;
  "limit"?: number;
  "memories": Array<RunnerMemoryOutputRunnerMemorySearchMemoriesItem>;
  "ranking"?: JsonObject;
  "runner": string;
  "snippet_chars"?: number;
  "total": number;
}

export interface RunnerMemoryOutputVariant3Memory {
  "content": string;
  "id": string;
  "runner": string;
  "tags": Array<string>;
  "updated_at": number;
}

export interface RunnerMemoryOutputVariant3 {
  "memory": RunnerMemoryOutputVariant3Memory;
}

export interface RunnerMemoryOutputVariant4 {
  "forgotten": string;
  "runner": string;
}

export type RunnerMemoryOutput =
  | RunnerMemoryOutputRunnerMemoryList
  | RunnerMemoryOutputRunnerMemorySearch
  | RunnerMemoryOutputVariant3
  | RunnerMemoryOutputVariant4;

export type ManageExecutionInputRunAction = "run";

export interface ManageExecutionInputRun {
  "action": ManageExecutionInputRunAction;
  "command": string;
  "idempotency_key"?: string;
  "timeout_secs"?: number;
}

export type ManageExecutionInputStatusAction = "status";

export interface ManageExecutionInputStatus {
  "action": ManageExecutionInputStatusAction;
  "limit"?: number;
  "offset"?: number;
}

export type ManageExecutionInputWaitAction = "wait";

export interface ManageExecutionInputWait {
  "action": ManageExecutionInputWaitAction;
  "operation_ref": string;
  "timeout_secs": number;
}

export type ManageExecutionInputWaitTerminalAction = "wait_terminal";

export interface ManageExecutionInputWaitTerminal {
  "action": ManageExecutionInputWaitTerminalAction;
  "operation_ref": string;
}

export type ManageExecutionInputOutputAction = "output";

export interface ManageExecutionInputOutput {
  "action": ManageExecutionInputOutputAction;
  "max_bytes"?: number;
  "offset"?: number;
  "operation_ref": string;
}

export type ManageExecutionInputStopAction = "stop";

export interface ManageExecutionInputStop {
  "action": ManageExecutionInputStopAction;
  "operation_ref": string;
}

export type ManageExecutionInputUpdateAction = "update";

export interface ManageExecutionInputUpdate {
  "action": ManageExecutionInputUpdateAction;
  "input_responses": JsonObject;
  "operation_ref": string;
}

export type ManageExecutionInput =
  | ManageExecutionInputRun
  | ManageExecutionInputStatus
  | ManageExecutionInputWait
  | ManageExecutionInputWaitTerminal
  | ManageExecutionInputOutput
  | ManageExecutionInputStop
  | ManageExecutionInputUpdate;

export interface ManageExecutionOutput {
  "operation_ref"?: string;
  "state"?: string;
}

export interface OwnerActivityIdentity {
  "contract_version": number;
  "current": string | null;
  "project": string;
  "repository": string;
  "revision": string;
  "selected": string | null;
}

export type OwnerCapabilitiesResponseMcpServersItemAllowedActionsItem = "test" | "edit" | "enable" | "disable" | "repair" | "reinstall" | "remove";

export type OwnerCapabilitiesResponseMcpServersItemBlockedActionsItemAction = "test" | "edit" | "enable" | "disable" | "repair" | "reinstall" | "remove";

export interface OwnerCapabilitiesResponseMcpServersItemBlockedActionsItem {
  "action": OwnerCapabilitiesResponseMcpServersItemBlockedActionsItemAction;
  "reason": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfigurationEnvItem {
  "name": string;
  "value": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfigurationEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeadersItem {
  "name": string;
  "value": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfiguration {
  "args": Array<string>;
  "command": string | null;
  "env": Array<OwnerCapabilitiesResponseMcpServersItemConfigurationEnvItem>;
  "env_credentials": Array<OwnerCapabilitiesResponseMcpServersItemConfigurationEnvCredentialsItem>;
  "http_header_credentials": Array<OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialsItem>;
  "http_headers": Array<OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeadersItem>;
  "tools": Array<string> | null;
  "url": string | null;
}

export type OwnerCapabilitiesResponseMcpServersItemExecutionBinding = "repository" | "host" | "remote" | "unknown";

export type OwnerCapabilitiesResponseMcpServersItemLifecycleClass = "release" | "owner" | "missing";

export type OwnerCapabilitiesResponseMcpServersItemProvisioningSource = "npm";

export interface OwnerCapabilitiesResponseMcpServersItemProvisioning {
  "entry": string;
  "install_scripts": boolean;
  "integrity": string;
  "lockfile_sha256": string;
  "package": string;
  "source": OwnerCapabilitiesResponseMcpServersItemProvisioningSource;
  "version": string;
}

export type OwnerCapabilitiesResponseMcpServersItemReadinessKind = "verified" | "not-probed" | "not-applicable";

export type OwnerCapabilitiesResponseMcpServersItemTransport = "stdio" | "http" | "unknown";

export interface OwnerCapabilitiesResponseMcpServersItem {
  "active_in_current_lease": boolean | null;
  "active_projects": Array<string>;
  "allowed_actions": Array<OwnerCapabilitiesResponseMcpServersItemAllowedActionsItem>;
  "binding_explicit": boolean;
  "blocked_actions": Array<OwnerCapabilitiesResponseMcpServersItemBlockedActionsItem>;
  "configuration": OwnerCapabilitiesResponseMcpServersItemConfiguration;
  "configured_on_runner": boolean;
  "enabled": boolean;
  "execution_binding": OwnerCapabilitiesResponseMcpServersItemExecutionBinding;
  "lifecycle_class": OwnerCapabilitiesResponseMcpServersItemLifecycleClass;
  "name": string;
  "projects": Array<string>;
  "provisioning"?: OwnerCapabilitiesResponseMcpServersItemProvisioning | null;
  "readiness_kind": OwnerCapabilitiesResponseMcpServersItemReadinessKind;
  "readiness_state": string;
  "remediation"?: string;
  "transport": OwnerCapabilitiesResponseMcpServersItemTransport;
}

export type OwnerCapabilitiesResponseSkillsItemAllowedActionsItem = "update" | "enable" | "disable" | "remove" | "reinstall";

export type OwnerCapabilitiesResponseSkillsItemBlockedActionsItemAction = "update" | "enable" | "disable" | "remove" | "reinstall";

export interface OwnerCapabilitiesResponseSkillsItemBlockedActionsItem {
  "action": OwnerCapabilitiesResponseSkillsItemBlockedActionsItemAction;
  "reason": string;
}

export type OwnerCapabilitiesResponseSkillsItemLifecycleClass = "system" | "core" | "imported";

export type OwnerCapabilitiesResponseSkillsItemProvenanceKind = "release" | "declared";

export interface OwnerCapabilitiesResponseSkillsItemProvenance {
  "kind": OwnerCapabilitiesResponseSkillsItemProvenanceKind;
  "package_sha256"?: string;
  "source_url"?: string;
  "version"?: string;
}

export interface OwnerCapabilitiesResponseSkillsItem {
  "active_in_current_lease": boolean | null;
  "allowed_actions": Array<OwnerCapabilitiesResponseSkillsItemAllowedActionsItem>;
  "blocked_actions"?: Array<OwnerCapabilitiesResponseSkillsItemBlockedActionsItem>;
  "dependency_complete": boolean;
  "enabled": boolean;
  "installed": boolean;
  "lifecycle_class": OwnerCapabilitiesResponseSkillsItemLifecycleClass;
  "name": string;
  "provenance": OwnerCapabilitiesResponseSkillsItemProvenance;
  "remediation"?: string;
  "removed": boolean;
}

export interface OwnerCapabilitiesResponse {
  "lease_active": boolean;
  "mcp_servers": Array<OwnerCapabilitiesResponseMcpServersItem>;
  "project": string;
  "projects": Array<string>;
  "skills": Array<OwnerCapabilitiesResponseSkillsItem>;
}

export type OwnerCapabilityMutationRequestOperationInstallAction = "install";

export interface OwnerCapabilityMutationRequestOperationInstall {
  "action": OwnerCapabilityMutationRequestOperationInstallAction;
  "name": string;
  "runner_source_path": string;
  "source_url": string;
  "version": string;
}

export type OwnerCapabilityMutationRequestOperationUpdateAction = "update";

export interface OwnerCapabilityMutationRequestOperationUpdate {
  "action": OwnerCapabilityMutationRequestOperationUpdateAction;
  "name": string;
  "runner_source_path": string;
  "source_url": string;
  "version": string;
}

export type OwnerCapabilityMutationRequestOperationEnableAction = "enable";

export interface OwnerCapabilityMutationRequestOperationEnable {
  "action": OwnerCapabilityMutationRequestOperationEnableAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationDisableAction = "disable";

export interface OwnerCapabilityMutationRequestOperationDisable {
  "action": OwnerCapabilityMutationRequestOperationDisableAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationReinstallAction = "reinstall";

export interface OwnerCapabilityMutationRequestOperationReinstall {
  "action": OwnerCapabilityMutationRequestOperationReinstallAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationRemoveAction = "remove";

export interface OwnerCapabilityMutationRequestOperationRemove {
  "action": OwnerCapabilityMutationRequestOperationRemoveAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationAddMcpAction = "add-mcp";

export type OwnerCapabilityMutationRequestOperationAddMcpBinding = "repository" | "host" | "remote";

export interface OwnerCapabilityMutationRequestOperationAddMcpEnvItem {
  "name": string;
  "value": string;
}

export interface OwnerCapabilityMutationRequestOperationAddMcpEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilityMutationRequestOperationAddMcpHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilityMutationRequestOperationAddMcpHttpHeadersItem {
  "name": string;
  "value": string;
}

export type OwnerCapabilityMutationRequestOperationAddMcpTransport = "stdio" | "http";

export interface OwnerCapabilityMutationRequestOperationAddMcp {
  "action": OwnerCapabilityMutationRequestOperationAddMcpAction;
  "args"?: Array<string>;
  "binding": OwnerCapabilityMutationRequestOperationAddMcpBinding;
  "clear_tools"?: boolean;
  "command"?: string;
  "env"?: Array<OwnerCapabilityMutationRequestOperationAddMcpEnvItem>;
  "env_credentials"?: Array<OwnerCapabilityMutationRequestOperationAddMcpEnvCredentialsItem>;
  "http_header_credentials"?: Array<OwnerCapabilityMutationRequestOperationAddMcpHttpHeaderCredentialsItem>;
  "http_headers"?: Array<OwnerCapabilityMutationRequestOperationAddMcpHttpHeadersItem>;
  "name": string;
  "tools"?: Array<string>;
  "transport": OwnerCapabilityMutationRequestOperationAddMcpTransport;
  "url"?: string;
}

export type OwnerCapabilityMutationRequestOperationEditMcpAction = "edit-mcp";

export type OwnerCapabilityMutationRequestOperationEditMcpBinding = "repository" | "host" | "remote";

export interface OwnerCapabilityMutationRequestOperationEditMcpEnvItem {
  "name": string;
  "value": string;
}

export interface OwnerCapabilityMutationRequestOperationEditMcpEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilityMutationRequestOperationEditMcpHttpHeaderCredentialsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilityMutationRequestOperationEditMcpHttpHeadersItem {
  "name": string;
  "value": string;
}

export type OwnerCapabilityMutationRequestOperationEditMcpTransport = "stdio" | "http";

export interface OwnerCapabilityMutationRequestOperationEditMcp {
  "action": OwnerCapabilityMutationRequestOperationEditMcpAction;
  "args"?: Array<string>;
  "binding"?: OwnerCapabilityMutationRequestOperationEditMcpBinding;
  "clear_tools"?: boolean;
  "command"?: string;
  "env"?: Array<OwnerCapabilityMutationRequestOperationEditMcpEnvItem>;
  "env_credentials"?: Array<OwnerCapabilityMutationRequestOperationEditMcpEnvCredentialsItem>;
  "http_header_credentials"?: Array<OwnerCapabilityMutationRequestOperationEditMcpHttpHeaderCredentialsItem>;
  "http_headers"?: Array<OwnerCapabilityMutationRequestOperationEditMcpHttpHeadersItem>;
  "name": string;
  "tools"?: Array<string>;
  "transport"?: OwnerCapabilityMutationRequestOperationEditMcpTransport;
  "url"?: string;
}

export type OwnerCapabilityMutationRequestOperationTestMcpAction = "test-mcp";

export interface OwnerCapabilityMutationRequestOperationTestMcp {
  "action": OwnerCapabilityMutationRequestOperationTestMcpAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationEnableMcpAction = "enable-mcp";

export interface OwnerCapabilityMutationRequestOperationEnableMcp {
  "action": OwnerCapabilityMutationRequestOperationEnableMcpAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationDisableMcpAction = "disable-mcp";

export interface OwnerCapabilityMutationRequestOperationDisableMcp {
  "action": OwnerCapabilityMutationRequestOperationDisableMcpAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationRemoveMcpAction = "remove-mcp";

export interface OwnerCapabilityMutationRequestOperationRemoveMcp {
  "action": OwnerCapabilityMutationRequestOperationRemoveMcpAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationRepairMcpAction = "repair-mcp";

export interface OwnerCapabilityMutationRequestOperationRepairMcp {
  "action": OwnerCapabilityMutationRequestOperationRepairMcpAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationReinstallMcpAction = "reinstall-mcp";

export interface OwnerCapabilityMutationRequestOperationReinstallMcp {
  "action": OwnerCapabilityMutationRequestOperationReinstallMcpAction;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationInstallMcpHostNpmAction = "install-mcp";

export type OwnerCapabilityMutationRequestOperationInstallMcpHostNpmBinding = "host";

export interface OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvItem {
  "name": string;
  "value": string;
}

export interface OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvCredentialsItem {
  "credential": string;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationInstallMcpHostNpmSource = "npm";

export interface OwnerCapabilityMutationRequestOperationInstallMcpHostNpm {
  "action": OwnerCapabilityMutationRequestOperationInstallMcpHostNpmAction;
  "args"?: Array<string>;
  "binding": OwnerCapabilityMutationRequestOperationInstallMcpHostNpmBinding;
  "entry": string;
  "env"?: Array<OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvItem>;
  "env_credentials"?: Array<OwnerCapabilityMutationRequestOperationInstallMcpHostNpmEnvCredentialsItem>;
  "install_scripts"?: boolean;
  "name": string;
  "package": string;
  "source": OwnerCapabilityMutationRequestOperationInstallMcpHostNpmSource;
  "tools"?: Array<string>;
  "version": string;
}

export type OwnerCapabilityMutationRequestOperation =
  | OwnerCapabilityMutationRequestOperationInstall
  | OwnerCapabilityMutationRequestOperationUpdate
  | OwnerCapabilityMutationRequestOperationEnable
  | OwnerCapabilityMutationRequestOperationDisable
  | OwnerCapabilityMutationRequestOperationReinstall
  | OwnerCapabilityMutationRequestOperationRemove
  | OwnerCapabilityMutationRequestOperationAddMcp
  | OwnerCapabilityMutationRequestOperationEditMcp
  | OwnerCapabilityMutationRequestOperationTestMcp
  | OwnerCapabilityMutationRequestOperationEnableMcp
  | OwnerCapabilityMutationRequestOperationDisableMcp
  | OwnerCapabilityMutationRequestOperationRemoveMcp
  | OwnerCapabilityMutationRequestOperationRepairMcp
  | OwnerCapabilityMutationRequestOperationReinstallMcp
  | OwnerCapabilityMutationRequestOperationInstallMcpHostNpm;

export interface OwnerCapabilityMutationRequest {
  "operation": OwnerCapabilityMutationRequestOperation;
  "project"?: string;
}

export type OwnerCapabilityMutationResponseTestExecutionBinding = "repository" | "host" | "remote";

export interface OwnerCapabilityMutationResponseTestStartupTimingMs {
  "initialize": number;
  "prepare": number;
  "tools_list": number;
  "total": number;
  "transport": number;
}

export type OwnerCapabilityMutationResponseTestState = "ready";

export interface OwnerCapabilityMutationResponseTest {
  "execution_binding": OwnerCapabilityMutationResponseTestExecutionBinding;
  "repository_execution_target": string;
  "startup_timing_ms": OwnerCapabilityMutationResponseTestStartupTimingMs;
  "state": OwnerCapabilityMutationResponseTestState;
  "tool_count": number;
  "tools": Array<string>;
}

export interface OwnerCapabilityMutationResponse {
  "changed": boolean;
  "requires_lease_reopen": boolean;
  "test"?: OwnerCapabilityMutationResponseTest;
}

export type VersionResponseMcpRevision = "2026-07-28";

export type VersionResponseReleaseVersion = "2.5.26";

export interface VersionResponse {
  "contract_sha256": string;
  "mcp_revision": VersionResponseMcpRevision;
  "release_version": VersionResponseReleaseVersion;
}

export type ToolErrorContentCode = "AmbiguousWorkingDir" | "ExecutionInProgress" | "InstallFailed" | "InternalError" | "InvalidConfig" | "LeaseInvalid" | "NoActiveTurn" | "ObservabilityUnavailable" | "ProjectInUse" | "ProjectNotFound" | "RepositoryInUse" | "RepositoryNotFound" | "RepositoryWorkBusy" | "RepositoryWorkSuperseded" | "RunnerNotRegistered" | "RunnerUnreachable" | "SecretRequired" | "SessionMismatch" | "ToolNotFound";

export interface ToolErrorContent {
  "code": ToolErrorContentCode;
  "details"?: JsonObject;
  "message": string;
}
