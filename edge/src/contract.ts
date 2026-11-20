// GENERATED FILE — DO NOT EDIT.
// Source: CONTRACT.json
// sha256: 390ad80c5cad61e1536def961cb2918719f7808cfe654d232e7b664fe5f855db
// Regenerate with: cargo xtask sync   (writes edge/src/contract.ts)
//
// CONTRACT.json.authority: generated TypeScript/Rust wire types MUST come from
// that file; hand-written duplicate wire types are prohibited.

export type JsonObject = Record<string, unknown>;

export const CONTRACT_SHA256 = "390ad80c5cad61e1536def961cb2918719f7808cfe654d232e7b664fe5f855db";
export const RELEASE_VERSION = "2.4.11";
export const MCP_REVISION = "2026-07-28";
export const CONTRACT_IDENTITY = { release_version: RELEASE_VERSION, contract_sha256: CONTRACT_SHA256, mcp_revision: MCP_REVISION } as const;
export const CONTRACT_HEADER = 'X-Developer-Contract-Sha256';
export const GITNEXUS_ACCEPTANCE_RELEASE = "1.6.12";
export const NODE_BUILD_VERSION = "24.18.1";
export const SERVER_NAME = "repository-runtime";
export const SERVER_INFO_META_KEY = "io.modelcontextprotocol/serverInfo";
export const SERVER_INFO = {"name":"repository-runtime","version":"2.4.11"} as const;
export const REQUEST_META_KEYS = ["io.modelcontextprotocol/protocolVersion","io.modelcontextprotocol/clientCapabilities"] as const;
export const SLUG_PATTERN = "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$";
export const RESULT_TYPE_COMPLETE = "complete";

export const HEADER_ACCEPT = "Accept";
export const HEADER_CONTENT_TYPE = "Content-Type";
export const HEADER_MCP_PROTOCOL_VERSION = "MCP-Protocol-Version";
export const HEADER_MCP_METHOD = "Mcp-Method";
export const HEADER_MCP_NAME = "Mcp-Name";
export const HEADER_MCP_PARAM_LEASE = "Mcp-Param-Lease";
export const HEADER_MCP_PARAM_RUNNER = "Mcp-Param-Runner";

export const PUBLIC_TOOL_ORDER = ["capabilities","runner_memory","manage_projects","manage_artifacts","manage_mcp","manage_skills","manage_components","manage_workspaces","open_repository","query_history","read_log_item","open_ephemeral_workspace","invoke","finalize_turn","close_repository"] as const;
export type PublicToolName = (typeof PUBLIC_TOOL_ORDER)[number];
export const EDGE_PUBLIC_TOOL_ORDER = ["capabilities","manage_runners","runner_memory","manage_projects","manage_artifacts","manage_mcp","manage_skills","manage_components","manage_workspaces","open_repository","query_history","read_log_item","open_ephemeral_workspace","get_logs","invoke","finalize_turn","close_repository"] as const;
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
    "access": "Open a repository/workspace, discover chrome-devtools, then use only the Developer-provided page-level Chrome MCP tools. new_page exposes only optional proxy:boolean for network selection: omitted/true uses the Runner-configured canonical proxy policy and protected credentials; false opens that requested page direct. Browser executable/profile/CDP paths and all proxy URL/server/PAC/auth/environment/Chrome configuration are private Runner state and must never be constructed or supplied by the model.",
    "description": "Developer-owned persistent Chrome for UI automation, screenshots, DOM, network and performance inspection. new_page proxy defaults to true and uses the selected persistent profile with the Runner-configured manual proxy; sign-in survives managed Browser restarts. proxy=false is an explicit owner-requested isolated direct page. Configuration mismatches fail before navigation with Browser restart diagnostics, with no direct fallback. Page enumeration/control remains Work-Session scoped; close_page can close only a page owned by that Work Session, never the whole browser or another session/pre-existing tab.",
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
    "access": "After open_repository, use the top-level query_history tool directly with scope=repository and view=artifacts for lazy registered-artifact history; no discover_tools step is required. Prefer local_path/local_url on the current Runner and use online_url only for remote access.",
    "description": "Repository semantic history and registered Artifacts stay in the existing repository-history authority. open_repository includes the latest bounded repository Artifact page; query_history pages older registrations without loading Prompt/Log bodies or creating new registrations.",
    "id": "repository-history-artifacts",
    "title": "Repository History & Artifacts"
  },
  {
    "access": "Use manage_artifacts/manage_credentials/manage_components/onboarding/get_logs as dedicated owner controls.",
    "description": "Owner-scoped portable artifacts, credentials, components, onboarding and Runner observability remain dedicated top-level controls rather than project or task state.",
    "id": "owner-operations",
    "title": "Owner Operations"
  }
] as const;
export const SERVER_DISCOVER_RESULT = {
  "_meta": {
    "io.modelcontextprotocol/serverInfo": {
      "name": "repository-runtime",
      "version": "2.4.11"
    }
  },
  "cacheScope": "private",
  "capabilities": {
    "events": {},
    "extensions": {
      "ir.7x0.developer/contractGeneration": {
        "contract_sha256": "390ad80c5cad61e1536def961cb2918719f7808cfe654d232e7b664fe5f855db",
        "mcp_revision": "2026-07-28",
        "release_version": "2.4.11"
      }
    },
    "tools": {}
  },
  "instructions": "Developer is local-first. Use capabilities then discover_tools; search runner_memory before machine trials. Open each request with exact user_prompt and fresh interaction_id; pass turn_id to invoke. Finalize truthfully; close_repository releases only the lease. Long work MUST use manage_execution, the only public asynchronous lifecycle; retain operation_ref. Browser is Developer-owned. Shrimp plans; Octofs files. For a persistent Turn document/evidence, register it with manage_artifacts before Turn finalization using the exact live lease/work_session/turn_id; publish by staging only those Turn-owned document paths, commit/push, verifying the tracking remote contains the commit; otherwise preserve local work and report the exact blocker.",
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

export const PUBLIC_TOOLS = [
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
    "description": "Machine-scoped portable Artifact Inventory plus optional exact-Turn attribution for explicit register. Check this before acquiring Developer-managed artifacts. list/search inspect known artifacts and roots; register records an explicit local file/folder and, only when lease plus turn_id (and optional work_session) identify the exact live repository Turn, appends one idempotent Turn Artifact reference and chronology row. Registration without Turn context remains machine-inventory-only; invalid context never guesses or cross-links and reports partial success. remove forgets metadata only; index-root remembers a selected portable/media folder and indexes its artifacts/manifest.json when present; consolidate-export copies known artifacts into one movable folder with relative manifest paths and digest deduplication; rebase rebuilds paths after moving that folder. Exact healthy local artifacts are preferred before network acquisition.",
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
    "description": "Manage Runner-global Agent Skills. list reports installed/enabled/removed state, provenance, dependencies, and backend-derived allowed/blocked actions. install adds a new Developer-managed Skill and enables it globally for new leases; update preserves source identity; enable/disable changes the Runner-global active set for new leases; remove takes a Skill out of the Runner registry while retaining immutable package history; reinstall restores a removed Skill or repairs an installed managed package when available. baseline enables an approved Skill closure globally. Skills are never owned by Projects. Call directly without a repository or lease.",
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
                          "kind": {
                            "enum": [
                              "release",
                              "declared"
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
    "description": "Open one already-registered repository on an explicitly selected Runner and start exactly one Turn for this user interaction. The calling model MUST explicitly copy the current user message into user_prompt; ChatGPT does not supply it automatically. user_prompt is the sole product-level prompt ingress and is persisted immediately in the repository-scoped Conversation before any tool action. The response returns the current Handoff once, a bounded newest-first repository_artifacts page of registered Artifact descriptors with local-first access metadata, current Conversation context, newest 10 Turn headers with only the active Turn hydrated to its latest 20 compact log rows, and non-empty live execution awareness. Older registered Artifacts are paged directly with top-level query_history(scope=repository, view=artifacts); no discover_tools step or Prompt/Log hydration is required. Prefer local_path/local_url on the current Runner and use online_url only for remote access. Raw host conversation identifiers are never stored or exposed. Conversation identity persists independently of leases. Generic hosts must explicitly reuse conversation_id; ChatGPT uses host metadata, never a model-copied session identifier.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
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
    "description": "Browse repository Conversations, Turn evidence, and registered Artifacts lazily. Select conversation_id to inspect prior chats. With turn_id, view selects prompt, logs, artifacts or final_state independently and preserves per-Turn artifact_cursor pagination. Without turn_id, scope=repository plus view=artifacts returns a flat repository_artifacts page directly from the existing Artifact history authority using cursor plus artifact_limit; it does not hydrate Prompt/Log bodies and requires no discover_tools step. Prefer local_path/local_url on the current Runner; online_url is secondary remote access. view=conversations returns descriptor pages only.",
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
    "description": "Invoke one detailed tool from the immutable catalog of an open lease. If the current Turn already has a linked tool result, review_of must equal that latest linked_event_id and review must answer the six independent semantic questions plus Handoff-update, Turn-finalization and Runner-Memory questions; omit both before the first linked result. invoke requires review.turn_finalization=continue. The same call carries only the bounded handoff_delta plus next_action, with no acknowledgement-only round trip. The Runner atomically merges the delta into the single evolving structured Handoff before executing the next action. Non-empty semantic review answers are persisted into the current Turn chronology. Do not copy chronological tool activity into Handoff. Optional work_session selects the Work Session returned by open_repository. Every invocation must name the returned active turn_id. Call open_repository first for each new user interaction; invoke never begins an unrecorded or implicit Turn.",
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
    "description": "Finalize the current Developer Turn exactly once before the final answer, recording outcome, final_summary, verification in review, handoff_delta and next_action. The repository lease stays available and the durable Conversation remains unchanged. Further work needs a new Turn via open_repository. Retry the same final state safely; conflicting finalization is rejected.",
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
    "description": "Mandatory terminal repository-work step before the assistant sends its final user-visible response: finalize the current Turn and close only the referenced repository lease ownership. If the current Turn already has a linked tool result, review_of must equal that latest linked_event_id and review must answer the six independent semantic questions plus Handoff-update, Turn-finalization and Runner-Memory questions; omit both before the first linked result. close requires review.turn_finalization=close. The same close carries only the final bounded handoff_delta plus next_action, with no acknowledgement-only round trip. When outcome is omitted, successful close records the Turn as completed. The Handoff remains one evolving structured current-state document, not a chronological log. Closing does not imply workflow success when an explicit non-success outcome is supplied. Finalizes an unfinished Turn and releases its execution lease; an already finalized Turn remains unchanged. Omitting outcome releases unfinished work as interrupted, never as proven completion. Conversation identity persists.",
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
] as const;
export const EDGE_PUBLIC_TOOLS = [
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
      "properties": {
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
            "action",
            "runner"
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
            "action",
            "runner"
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
            "action",
            "runner"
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
            "confirm",
            "runner"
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
            "project",
            "runner"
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
            "working_dirs",
            "runner"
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
            "repository",
            "runner"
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
            "repository",
            "runner"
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
            "sha",
            "runner"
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
            "action",
            "runner"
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
            "github_repository",
            "runner"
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
            "project",
            "runner"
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
            "project",
            "runner"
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
            "project",
            "runner"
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
            "project",
            "runner"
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
            "project",
            "runner"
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
            "project",
            "runner"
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
            "action",
            "runner"
          ],
          "type": "object"
        }
      ],
      "properties": {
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
    "description": "Machine-scoped portable Artifact Inventory plus optional exact-Turn attribution for explicit register. Check this before acquiring Developer-managed artifacts. list/search inspect known artifacts and roots; register records an explicit local file/folder and, only when lease plus turn_id (and optional work_session) identify the exact live repository Turn, appends one idempotent Turn Artifact reference and chronology row. Registration without Turn context remains machine-inventory-only; invalid context never guesses or cross-links and reports partial success. remove forgets metadata only; index-root remembers a selected portable/media folder and indexes its artifacts/manifest.json when present; consolidate-export copies known artifacts into one movable folder with relative manifest paths and digest deduplication; rebase rebuilds paths after moving that folder. Exact healthy local artifacts are preferred before network acquisition.",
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
          "type": "string",
          "x-mcp-header": "Runner"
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
        "action",
        "runner"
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
            "action",
            "runner"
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
            "binding",
            "runner"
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
            "binding",
            "runner"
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
            "name",
            "runner"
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
            "project",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
          ],
          "type": "object"
        }
      ],
      "properties": {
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
    "description": "Manage Runner-global Agent Skills. list reports installed/enabled/removed state, provenance, dependencies, and backend-derived allowed/blocked actions. install adds a new Developer-managed Skill and enables it globally for new leases; update preserves source identity; enable/disable changes the Runner-global active set for new leases; remove takes a Skill out of the Runner registry while retaining immutable package history; reinstall restores a removed Skill or repairs an installed managed package when available. baseline enables an approved Skill closure globally. Skills are never owned by Projects. Call directly without a repository or lease.",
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
            "version",
            "runner"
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
            "version",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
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
            "name",
            "runner"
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
            "names",
            "runner"
          ],
          "type": "object"
        }
      ],
      "properties": {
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
                          "kind": {
                            "enum": [
                              "release",
                              "declared"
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
            "action",
            "runner"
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
            "action",
            "runner"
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
            "id",
            "runner"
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
            "id",
            "runner"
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
            "id",
            "runner"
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
            "action",
            "runner"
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
            "action",
            "runner"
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
            "action",
            "runner"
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
            "id",
            "runner"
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
            "id",
            "runner"
          ],
          "type": "object"
        }
      ],
      "properties": {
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
            "action",
            "runner"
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
            "workspace",
            "runner"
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
            "confirm_workspace",
            "runner"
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
            "confirm_workspace",
            "runner"
          ],
          "type": "object"
        }
      ],
      "properties": {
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
    "description": "Open one already-registered repository on an explicitly selected Runner and start exactly one Turn for this user interaction. The calling model MUST explicitly copy the current user message into user_prompt; ChatGPT does not supply it automatically. user_prompt is the sole product-level prompt ingress and is persisted immediately in the repository-scoped Conversation before any tool action. The response returns the current Handoff once, a bounded newest-first repository_artifacts page of registered Artifact descriptors with local-first access metadata, current Conversation context, newest 10 Turn headers with only the active Turn hydrated to its latest 20 compact log rows, and non-empty live execution awareness. Older registered Artifacts are paged directly with top-level query_history(scope=repository, view=artifacts); no discover_tools step or Prompt/Log hydration is required. Prefer local_path/local_url on the current Runner and use online_url only for remote access. Raw host conversation identifiers are never stored or exposed. Conversation identity persists independently of leases. Generic hosts must explicitly reuse conversation_id; ChatGPT uses host metadata, never a model-copied session identifier.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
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
          "type": "string",
          "x-mcp-header": "Runner"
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
        "user_prompt",
        "runner"
      ],
      "type": "object"
    },
    "name": "open_repository",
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
    "description": "Browse repository Conversations, Turn evidence, and registered Artifacts lazily. Select conversation_id to inspect prior chats. With turn_id, view selects prompt, logs, artifacts or final_state independently and preserves per-Turn artifact_cursor pagination. Without turn_id, scope=repository plus view=artifacts returns a flat repository_artifacts page directly from the existing Artifact history authority using cursor plus artifact_limit; it does not hydrate Prompt/Log bodies and requires no discover_tools step. Prefer local_path/local_url on the current Runner; online_url is secondary remote access. view=conversations returns descriptor pages only.",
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
    "description": "Create a durable non-Git Ephemeral Workspace or resume one by explicit workspace identity, then return a Runner-bound lease. Omitting workspace creates a new isolated durable root. No Project, last-repository fallback, Git initialization, or implicit promotion occurs.",
    "inputSchema": {
      "additionalProperties": false,
      "properties": {
        "runner": {
          "minLength": 1,
          "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$",
          "type": "string",
          "x-mcp-header": "Runner"
        },
        "title": {
          "type": "string"
        },
        "workspace": {
          "minLength": 1,
          "type": "string"
        }
      },
      "required": [
        "runner"
      ],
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
  },
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "Invoke one detailed tool from the immutable catalog of an open lease. If the current Turn already has a linked tool result, review_of must equal that latest linked_event_id and review must answer the six independent semantic questions plus Handoff-update, Turn-finalization and Runner-Memory questions; omit both before the first linked result. invoke requires review.turn_finalization=continue. The same call carries only the bounded handoff_delta plus next_action, with no acknowledgement-only round trip. The Runner atomically merges the delta into the single evolving structured Handoff before executing the next action. Non-empty semantic review answers are persisted into the current Turn chronology. Do not copy chronological tool activity into Handoff. Optional work_session selects the Work Session returned by open_repository. Every invocation must name the returned active turn_id. Call open_repository first for each new user interaction; invoke never begins an unrecorded or implicit Turn.",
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
    "description": "Finalize the current Developer Turn exactly once before the final answer, recording outcome, final_summary, verification in review, handoff_delta and next_action. The repository lease stays available and the durable Conversation remains unchanged. Further work needs a new Turn via open_repository. Retry the same final state safely; conflicting finalization is rejected.",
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
    "description": "Mandatory terminal repository-work step before the assistant sends its final user-visible response: finalize the current Turn and close only the referenced repository lease ownership. If the current Turn already has a linked tool result, review_of must equal that latest linked_event_id and review must answer the six independent semantic questions plus Handoff-update, Turn-finalization and Runner-Memory questions; omit both before the first linked result. close requires review.turn_finalization=close. The same close carries only the final bounded handoff_delta plus next_action, with no acknowledgement-only round trip. When outcome is omitted, successful close records the Turn as completed. The Handoff remains one evolving structured current-state document, not a chronological log. Closing does not imply workflow success when an explicit non-success outcome is supplied. Finalizes an unfinished Turn and releases its execution lease; an already finalized Turn remains unchanged. Omitting outcome releases unfinished work as interrupted, never as proven completion. Conversation identity persists.",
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
  "current_state"?: string;
  "goal"?: string;
  "next_actions"?: Array<string>;
  "relevant_artifacts"?: Array<string>;
  "verification"?: Array<string>;
}

export type CloseRepositoryInputOutcome = "completed" | "completed_open" | "cancelled" | "interrupted" | "failed";

export type CloseRepositoryInputReviewHandoffUpdate = "changed" | "unchanged";

export type CloseRepositoryInputReviewRunnerMemory = "none" | "handled";

export type CloseRepositoryInputReviewTurnFinalization = "continue" | "close";

export interface CloseRepositoryInputReview {
  "blocker": string;
  "continuation": string;
  "decision": string;
  "finding": string;
  "handoff_update": CloseRepositoryInputReviewHandoffUpdate;
  "milestone": string;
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
  "current_state"?: string;
  "goal"?: string;
  "next_actions"?: Array<string>;
  "relevant_artifacts"?: Array<string>;
  "verification"?: Array<string>;
}

export type FinalizeTurnInputOutcome = "completed" | "completed_open" | "cancelled" | "interrupted" | "failed";

export type FinalizeTurnInputReviewHandoffUpdate = "changed" | "unchanged";

export type FinalizeTurnInputReviewRunnerMemory = "none" | "handled";

export type FinalizeTurnInputReviewTurnFinalization = "continue" | "close";

export interface FinalizeTurnInputReview {
  "blocker": string;
  "continuation": string;
  "decision": string;
  "finding": string;
  "handoff_update": FinalizeTurnInputReviewHandoffUpdate;
  "milestone": string;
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
  "current_state"?: string;
  "goal"?: string;
  "next_actions"?: Array<string>;
  "relevant_artifacts"?: Array<string>;
  "verification"?: Array<string>;
}

export type InvokeInputReviewHandoffUpdate = "changed" | "unchanged";

export type InvokeInputReviewRunnerMemory = "none" | "handled";

export type InvokeInputReviewTurnFinalization = "continue" | "close";

export interface InvokeInputReview {
  "blocker": string;
  "continuation": string;
  "decision": string;
  "finding": string;
  "handoff_update": InvokeInputReviewHandoffUpdate;
  "milestone": string;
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
  | ManageProjectsInputRepositorySyncStatus;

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

export type ManageProjectsOutput =
  | ManageProjectsOutputProjectList
  | ManageProjectsOutputRemoteRepositoryList
  | ManageProjectsOutputRepositoryInspection
  | ManageProjectsOutputRepositoryOperation
  | ManageProjectsOutputZipRepositoryArchiveCommittedHEADSourceSnapshot
  | ManageProjectsOutputRecoveryReport
  | ManageProjectsOutputMutation
  | ManageProjectsOutputPlanSnapshot
  | ManageProjectsOutputRepositorySyncStatus;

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
  "runner"?: string;
  "title"?: string;
  "workspace"?: string;
}

export type OpenEphemeralWorkspaceOutputWorkspaceKind = "ephemeral";

export interface OpenEphemeralWorkspaceOutput {
  "instructions": string;
  "lease": string;
  "root": string;
  "skills": Array<JsonObject>;
  "title": string;
  "tools": Array<JsonObject>;
  "workspace": string;
  "workspace_kind": OpenEphemeralWorkspaceOutputWorkspaceKind;
}

export interface OpenRepositoryInput {
  "conversation_id"?: string;
  "interaction_id"?: string;
  "known_handoff_sha256"?: string;
  "repository": string;
  "runner"?: string;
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
  "current_state": string;
  "goal": string;
  "next_actions": Array<string>;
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

export type VersionResponseReleaseVersion = "2.4.11";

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
