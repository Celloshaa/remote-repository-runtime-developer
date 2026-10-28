// GENERATED FILE — DO NOT EDIT.
// Source: CONTRACT.json
// sha256: 3d01baa0c60a23db161e833605ee23512ad1398a152c29eafbd7af381492fb27
// Regenerate with: cargo xtask sync   (writes edge/src/contract.ts)
//
// CONTRACT.json.authority: generated TypeScript/Rust wire types MUST come from
// that file; hand-written duplicate wire types are prohibited.

export type JsonObject = Record<string, unknown>;

export const CONTRACT_SHA256 = "3d01baa0c60a23db161e833605ee23512ad1398a152c29eafbd7af381492fb27";
export const RELEASE_VERSION = "20.5.3";
export const MCP_REVISION = "2026-07-28";
export const GITNEXUS_ACCEPTANCE_RELEASE = "1.6.12";
export const NODE_BUILD_VERSION = "24.18.1";
export const SERVER_NAME = "repository-runtime";
export const SERVER_INFO_META_KEY = "io.modelcontextprotocol/serverInfo";
export const SERVER_INFO = {"name":"repository-runtime","version":"20.5.3"} as const;
export const REQUEST_META_KEYS = ["io.modelcontextprotocol/protocolVersion","io.modelcontextprotocol/clientCapabilities"] as const;
export const SLUG_PATTERN = "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$";
export const RESULT_TYPE_COMPLETE = "complete";

export const HEADER_ACCEPT = "Accept";
export const HEADER_CONTENT_TYPE = "Content-Type";
export const HEADER_MCP_PROTOCOL_VERSION = "MCP-Protocol-Version";
export const HEADER_MCP_METHOD = "Mcp-Method";
export const HEADER_MCP_NAME = "Mcp-Name";
export const HEADER_MCP_PARAM_SESSION_REF = "Mcp-Param-Session-Ref";

export const PUBLIC_TOOL_ORDER = ["manage_projects","start_session","find_capabilities","call_session_tool","set_execution_environment","end_session"] as const;
export type PublicToolName = (typeof PUBLIC_TOOL_ORDER)[number];
export const EDGE_PUBLIC_TOOL_ORDER = ["manage_runners","manage_projects","start_session","get_logs","find_capabilities","call_session_tool","set_execution_environment","end_session"] as const;
export type EdgePublicToolName = (typeof EDGE_PUBLIC_TOOL_ORDER)[number];
export const TRANSPORT_ERRORS = {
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
export const TOOL_ERROR_CODES = ["AmbiguousWorkingDir","ExecutionInProgress","InstallFailed","InternalError","InvalidConfig","LeaseInvalid","ObservabilityUnavailable","ProjectInUse","ProjectNotFound","RepositoryInUse","RepositoryNotFound","RunnerNotRegistered","RunnerUnreachable","SecretRequired","SessionMismatch","ToolNotFound"] as const;
export type ToolErrorCode = (typeof TOOL_ERROR_CODES)[number];

export const SERVER_DISCOVER_RESULT = {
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
} as const;
export const MCP_EVENT_DEFINITIONS = [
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
] as const;

export const PUBLIC_TOOLS = [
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
] as const;
export const EDGE_PUBLIC_TOOLS = [
  {
    "annotations": {
      "destructiveHint": false,
      "idempotentHint": false,
      "openWorldHint": false,
      "readOnlyHint": true
    },
    "description": "List setup-owned registered Runners or diagnose one Runner from the stateless Edge. This tool never selects a global active Runner and never mutates routing state.",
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
              "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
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
                        "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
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
                    "linux_systemd": {
                      "items": {
                        "type": "string"
                      },
                      "minItems": 1,
                      "type": "array"
                    },
                    "termux": {
                      "items": {
                        "type": "string"
                      },
                      "minItems": 1,
                      "type": "array"
                    }
                  },
                  "required": [
                    "termux",
                    "linux_systemd"
                  ],
                  "type": "object"
                },
                "runner": {
                  "minLength": 1,
                  "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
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
    "description": "Read Cloudflare-owned Worker telemetry and current Tunnel state for an explicitly selected Runner. Public Edge requires runner; managed /r/<slug> derives it from the path. lookback_ms and limit are optional caller-selected Cloudflare query controls; omission adds no Developer time window or result ceiling.",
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
          "pattern": "^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$",
          "type": "string"
        }
      },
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
] as const;

export interface CallSessionToolInput {
  "arguments": JsonObject;
  "defer"?: boolean;
  "session_ref": string;
  "tool": string;
}

export type EndSessionInputOutcome = "completed" | "completed_open" | "cancelled" | "interrupted" | "failed";

export interface EndSessionInput {
  "outcome"?: EndSessionInputOutcome;
  "session_ref": string;
}

export interface EndSessionOutput {
  "closed": true;
}

export interface FindCapabilitiesInput {
  "limit"?: number;
  "name"?: string;
  "offset"?: number;
  "provider"?: string;
  "query"?: string;
  "session_ref": string;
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
  "working_dirs": Array<string>;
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

export type ManageProjectsOutputRepositoryOperationOperation = "clone" | "fetch" | "pull";

export interface ManageProjectsOutputRepositoryOperation {
  "github_repository": string;
  "kind": ManageProjectsOutputRepositoryOperationKind;
  "operation": ManageProjectsOutputRepositoryOperationOperation;
  "project": string;
  "repository": string;
  "reused": boolean;
}

export type ManageProjectsOutputRecoveryReportKind = "recovery_report";

export interface ManageProjectsOutputRecoveryReport {
  "backup"?: string;
  "bom": boolean;
  "changed": boolean;
  "config_valid": boolean;
  "issues": Array<string>;
  "json_valid": boolean;
  "kind": ManageProjectsOutputRecoveryReportKind;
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

export type ManageRunnersInput =
  | ManageRunnersInputList
  | ManageRunnersInputDiagnoseRunner;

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
  "linux_systemd": Array<string>;
  "termux": Array<string>;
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

export type ManageRunnersOutput =
  | ManageRunnersOutputVariant1
  | ManageRunnersOutputRunnerDiagnosis;

export type SetExecutionEnvironmentInputTargetVariant1Kind = "machine_default";

export interface SetExecutionEnvironmentInputTargetVariant1 {
  "kind": SetExecutionEnvironmentInputTargetVariant1Kind;
}

export type SetExecutionEnvironmentInputTargetVariant2Kind = "native";

export interface SetExecutionEnvironmentInputTargetVariant2 {
  "kind": SetExecutionEnvironmentInputTargetVariant2Kind;
}

export type SetExecutionEnvironmentInputTargetVariant3Kind = "wsl";

export interface SetExecutionEnvironmentInputTargetVariant3 {
  "distribution": string;
  "kind": SetExecutionEnvironmentInputTargetVariant3Kind;
}

export type SetExecutionEnvironmentInputTarget =
  | SetExecutionEnvironmentInputTargetVariant1
  | SetExecutionEnvironmentInputTargetVariant2
  | SetExecutionEnvironmentInputTargetVariant3;

export interface SetExecutionEnvironmentInput {
  "owner_requested": true;
  "session_ref": string;
  "target": SetExecutionEnvironmentInputTarget;
}

export interface StartSessionInput {
  "project": string;
  "runner"?: string;
  "session_ref"?: string;
  "title"?: string;
}

export type StartSessionOutputCapabilityDirectoryCardsItemName = "browser" | "code_graph" | "tasks" | "language_intelligence";

export type StartSessionOutputCapabilityDirectoryCardsItemState = "disabled" | "not_started" | "starting" | "ready" | "unavailable";

export interface StartSessionOutputCapabilityDirectoryCardsItem {
  "name": StartSessionOutputCapabilityDirectoryCardsItemName;
  "query": string;
  "state": StartSessionOutputCapabilityDirectoryCardsItemState;
}

export type StartSessionOutputCapabilityDirectoryDiscoveryTool = "find_capabilities";

export type StartSessionOutputCapabilityDirectoryInvokeTool = "call_session_tool";

export type StartSessionOutputCapabilityDirectoryOperationTool = "manage_operation";

export type StartSessionOutputCapabilityDirectoryResumeTool = "read_continuity";

export interface StartSessionOutputCapabilityDirectory {
  "cards": Array<StartSessionOutputCapabilityDirectoryCardsItem>;
  "catalog_revision": string;
  "discovery_tool": StartSessionOutputCapabilityDirectoryDiscoveryTool;
  "invoke_tool": StartSessionOutputCapabilityDirectoryInvokeTool;
  "mcp_tools": number;
  "native_tools": number;
  "operation_tool": StartSessionOutputCapabilityDirectoryOperationTool;
  "resume_tool": StartSessionOutputCapabilityDirectoryResumeTool;
  "skills": number;
}

export type StartSessionOutputContinuityCheckpointState = "fresh" | "stale" | "missing";

export interface StartSessionOutputContinuity {
  "artifact_refs"?: Array<JsonObject>;
  "bootstrap_revision": string;
  "checkpoint_state"?: StartSessionOutputContinuityCheckpointState;
  "completed_milestones"?: Array<string>;
  "constraints"?: Array<string>;
  "current_task"?: JsonObject;
  "cursor"?: string;
  "decisions"?: Array<string>;
  "do_not_repeat"?: Array<string>;
  "next_action": string;
  "objective"?: string;
  "operations"?: Array<JsonObject>;
  "running_jobs"?: Array<JsonObject>;
  "suppressed": boolean;
  "unresolved_items"?: Array<string>;
}

export type StartSessionOutputExecutionEnvironmentVariant1Kind = "native";

export interface StartSessionOutputExecutionEnvironmentVariant1 {
  "kind": StartSessionOutputExecutionEnvironmentVariant1Kind;
}

export type StartSessionOutputExecutionEnvironmentVariant2Kind = "wsl";

export interface StartSessionOutputExecutionEnvironmentVariant2 {
  "distribution": string;
  "kind": StartSessionOutputExecutionEnvironmentVariant2Kind;
  "repository": string;
}

export type StartSessionOutputExecutionEnvironment =
  | StartSessionOutputExecutionEnvironmentVariant1
  | StartSessionOutputExecutionEnvironmentVariant2;

export interface StartSessionOutput {
  "activity_session_id": string;
  "activity_warning"?: string;
  "capability_directory": StartSessionOutputCapabilityDirectory;
  "continuity": StartSessionOutputContinuity;
  "execution_environment": StartSessionOutputExecutionEnvironment;
  "execution_label": string;
  "instructions": string;
  "project": string;
  "repository": string;
  "session_ref": string;
  "title": string;
}

export type CloseRepositoryInputOutcome = "completed" | "completed_open" | "cancelled" | "interrupted" | "failed";

export interface CloseRepositoryInput {
  "lease": string;
  "outcome"?: CloseRepositoryInputOutcome;
}

export interface CloseRepositoryOutput {
  "closed": true;
}

export interface InvokeInput {
  "arguments": JsonObject;
  "lease": string;
  "tool": string;
}

export interface OpenRepositoryInput {
  "repository": string;
  "runner"?: string;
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

export interface OpenRepositoryOutput {
  "instructions": string;
  "lease": string;
  "project": string;
  "repository": string;
  "skills": Array<OpenRepositoryOutputSkillsItem>;
  "tools": Array<OpenRepositoryOutputToolsItem>;
}

export type ManageExecutionInputRunAction = "run";

export interface ManageExecutionInputRun {
  "action": ManageExecutionInputRunAction;
  "command": string;
  "timeout_secs"?: number;
}

export type ManageExecutionInputStatusAction = "status";

export interface ManageExecutionInputStatus {
  "action": ManageExecutionInputStatusAction;
  "limit"?: number;
  "offset"?: number;
}

export type ManageExecutionInputOutputAction = "output";

export interface ManageExecutionInputOutput {
  "action": ManageExecutionInputOutputAction;
  "job_id": string;
  "max_bytes"?: number;
  "offset"?: number;
}

export type ManageExecutionInputStopAction = "stop";

export interface ManageExecutionInputStop {
  "action": ManageExecutionInputStopAction;
  "job_id": string;
}

export type ManageExecutionInput =
  | ManageExecutionInputRun
  | ManageExecutionInputStatus
  | ManageExecutionInputOutput
  | ManageExecutionInputStop;

export type ManageExecutionOutputJobsJobsItemState = "running" | "completed" | "failed" | "interrupted" | "unknown";

export interface ManageExecutionOutputJobsJobsItem {
  "command": string;
  "completed_at"?: number;
  "exit_code"?: number;
  "job_id": string;
  "pid": number;
  "started_at": number;
  "state": ManageExecutionOutputJobsJobsItemState;
  "stderr_tail": string;
  "stdout_tail": string;
}

export type ManageExecutionOutputJobsState = "jobs";

export interface ManageExecutionOutputJobs {
  "jobs": Array<ManageExecutionOutputJobsJobsItem>;
  "state": ManageExecutionOutputJobsState;
}

export type ManageExecutionOutputRunningJobState = "running" | "completed" | "failed" | "interrupted" | "unknown";

export interface ManageExecutionOutputRunningJob {
  "command": string;
  "completed_at"?: number;
  "exit_code"?: number;
  "job_id": string;
  "pid": number;
  "started_at": number;
  "state": ManageExecutionOutputRunningJobState;
  "stderr_tail": string;
  "stdout_tail": string;
}

export type ManageExecutionOutputRunningState = "running";

export interface ManageExecutionOutputRunning {
  "job": ManageExecutionOutputRunningJob;
  "operation_ref": string;
  "state": ManageExecutionOutputRunningState;
}

export type ManageExecutionOutputCompleteClassification = "managed_execution_success" | "source_build_failure" | "managed_execution_interrupted" | "managed_execution_unknown";

export type ManageExecutionOutputCompleteJobState = "running" | "completed" | "failed" | "interrupted" | "unknown";

export interface ManageExecutionOutputCompleteJob {
  "command": string;
  "completed_at"?: number;
  "exit_code"?: number;
  "job_id": string;
  "pid": number;
  "started_at": number;
  "state": ManageExecutionOutputCompleteJobState;
  "stderr_tail": string;
  "stdout_tail": string;
}

export type ManageExecutionOutputCompleteState = "complete";

export interface ManageExecutionOutputComplete {
  "classification": ManageExecutionOutputCompleteClassification;
  "job": ManageExecutionOutputCompleteJob;
  "result": JsonObject;
  "state": ManageExecutionOutputCompleteState;
}

export type ManageExecutionOutputOutputState = "output";

export interface ManageExecutionOutputOutput {
  "done": boolean;
  "job_id": string;
  "next_offset": number;
  "offset": number;
  "output": string;
  "state": ManageExecutionOutputOutputState;
}

export type ManageExecutionOutput =
  | ManageExecutionOutputJobs
  | ManageExecutionOutputRunning
  | ManageExecutionOutputComplete
  | ManageExecutionOutputOutput;

export type ManageOperationInputAction = "status" | "output" | "cancel";

export interface ManageOperationInput {
  "action": ManageOperationInputAction;
  "max_bytes"?: number;
  "offset"?: number;
  "operation_ref": string;
}

export interface ReadContinuityInput {
  "cursor": string;
  "limit"?: number;
}

export interface ReadContinuityOutputItemsItem {
  "checkpoint_id": string;
  "covers_through"?: number;
  "created_at": number;
  "sequence": number;
  "session_id": string;
  "source_revisions"?: JsonObject;
  "task_id"?: string;
  "text": string;
}

export interface ReadContinuityOutput {
  "bootstrap_revision": string;
  "complete": boolean;
  "items": Array<ReadContinuityOutputItemsItem>;
  "next_cursor"?: string;
}

export type ManageSkillsInputListAction = "list";

export interface ManageSkillsInputList {
  "action": ManageSkillsInputListAction;
}

export type ManageSkillsInputImportAction = "import";

export interface ManageSkillsInputImport {
  "action": ManageSkillsInputImportAction;
  "name": string;
  "source_path": string;
  "source_url": string;
  "version": string;
}

export type ManageSkillsInputInstallAction = "install";

export interface ManageSkillsInputInstall {
  "action": ManageSkillsInputInstallAction;
  "name": string;
  "source_path": string;
  "source_url": string;
  "version": string;
}

export type ManageSkillsInputUpdateAction = "update";

export interface ManageSkillsInputUpdate {
  "action": ManageSkillsInputUpdateAction;
  "name": string;
  "source_path": string;
  "source_url": string;
  "version": string;
}

export type ManageSkillsInputEnableAction = "enable";

export interface ManageSkillsInputEnable {
  "action": ManageSkillsInputEnableAction;
  "name": string;
}

export type ManageSkillsInputDisableAction = "disable";

export interface ManageSkillsInputDisable {
  "action": ManageSkillsInputDisableAction;
  "name": string;
}

export type ManageSkillsInputSetDefaultAction = "set-default";

export interface ManageSkillsInputSetDefault {
  "action": ManageSkillsInputSetDefaultAction;
  "enabled": boolean;
  "name": string;
}

export type ManageSkillsInputUninstallAction = "uninstall";

export interface ManageSkillsInputUninstall {
  "action": ManageSkillsInputUninstallAction;
  "name": string;
}

export type ManageSkillsInputBaselineAction = "baseline";

export interface ManageSkillsInputBaseline {
  "action": ManageSkillsInputBaselineAction;
  "names": Array<string>;
}

export type ManageSkillsInputPreflightAction = "preflight";

export interface ManageSkillsInputPreflight {
  "action": ManageSkillsInputPreflightAction;
}

export type ManageSkillsInput =
  | ManageSkillsInputList
  | ManageSkillsInputImport
  | ManageSkillsInputInstall
  | ManageSkillsInputUpdate
  | ManageSkillsInputEnable
  | ManageSkillsInputDisable
  | ManageSkillsInputSetDefault
  | ManageSkillsInputUninstall
  | ManageSkillsInputBaseline
  | ManageSkillsInputPreflight;

export type ManageSkillsOutputVariant1SkillsItemAllowedActionsItem = "update" | "enable" | "disable" | "set-default" | "uninstall";

export type ManageSkillsOutputVariant1SkillsItemBlockedActionsItemAction = "update" | "enable" | "disable" | "set-default" | "uninstall";

export interface ManageSkillsOutputVariant1SkillsItemBlockedActionsItem {
  "action": ManageSkillsOutputVariant1SkillsItemBlockedActionsItemAction;
  "reason": string;
}

export type ManageSkillsOutputVariant1SkillsItemLifecycleClass = "system" | "core" | "unmanaged" | "imported";

export type ManageSkillsOutputVariant1SkillsItemProvenanceKind = "release" | "unmanaged" | "declared";

export interface ManageSkillsOutputVariant1SkillsItemProvenance {
  "kind": ManageSkillsOutputVariant1SkillsItemProvenanceKind;
  "package_sha256"?: string;
  "source_url"?: string;
  "version"?: string;
}

export interface ManageSkillsOutputVariant1SkillsItem {
  "allowed_actions": Array<ManageSkillsOutputVariant1SkillsItemAllowedActionsItem>;
  "baseline": boolean;
  "blocked_actions": Array<ManageSkillsOutputVariant1SkillsItemBlockedActionsItem>;
  "configured_for_project": boolean;
  "default_for_new_projects": boolean;
  "dependency_complete": boolean;
  "enabled": boolean;
  "installed": boolean;
  "lifecycle_class": ManageSkillsOutputVariant1SkillsItemLifecycleClass;
  "name": string;
  "origin": JsonObject;
  "package_path"?: string;
  "provenance": ManageSkillsOutputVariant1SkillsItemProvenance;
  "remediation"?: string;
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

export interface OwnerActivityIdentity {
  "contract_version": number;
  "current": string | null;
  "project": string;
  "repository": string;
  "revision": string;
  "selected": string | null;
}

export type OwnerCapabilitiesResponseMcpServersItemAllowedActionsItem = "test" | "edit" | "enable" | "disable" | "remove";

export type OwnerCapabilitiesResponseMcpServersItemBlockedActionsItemAction = "test" | "edit" | "enable" | "disable" | "set-default" | "remove";

export interface OwnerCapabilitiesResponseMcpServersItemBlockedActionsItem {
  "action": OwnerCapabilitiesResponseMcpServersItemBlockedActionsItemAction;
  "reason": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfigurationEnvironmentCredentialRefsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialRefsItem {
  "credential": string;
  "name": string;
}

export interface OwnerCapabilitiesResponseMcpServersItemConfiguration {
  "argument_count": number;
  "command"?: string;
  "environment_credential_refs": Array<OwnerCapabilitiesResponseMcpServersItemConfigurationEnvironmentCredentialRefsItem>;
  "environment_names": Array<string>;
  "http_header_credential_refs": Array<OwnerCapabilitiesResponseMcpServersItemConfigurationHttpHeaderCredentialRefsItem>;
  "http_header_names": Array<string>;
  "tool_filter": Array<string>;
  "url"?: string;
}

export type OwnerCapabilitiesResponseMcpServersItemExecutionBinding = "repository" | "host" | "remote" | "unknown";

export type OwnerCapabilitiesResponseMcpServersItemLifecycleClass = "release" | "owner" | "unmanaged" | "missing";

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
  "readiness_kind": OwnerCapabilitiesResponseMcpServersItemReadinessKind;
  "readiness_state": string;
  "remediation"?: string;
  "transport": OwnerCapabilitiesResponseMcpServersItemTransport;
}

export type OwnerCapabilitiesResponseSkillsItemAllowedActionsItem = "update" | "enable" | "disable" | "set-default" | "uninstall";

export type OwnerCapabilitiesResponseSkillsItemBlockedActionsItemAction = "update" | "enable" | "disable" | "set-default" | "uninstall";

export interface OwnerCapabilitiesResponseSkillsItemBlockedActionsItem {
  "action": OwnerCapabilitiesResponseSkillsItemBlockedActionsItemAction;
  "reason": string;
}

export type OwnerCapabilitiesResponseSkillsItemLifecycleClass = "system" | "core" | "unmanaged" | "imported";

export type OwnerCapabilitiesResponseSkillsItemProvenanceKind = "release" | "unmanaged" | "declared";

export interface OwnerCapabilitiesResponseSkillsItemProvenance {
  "kind": OwnerCapabilitiesResponseSkillsItemProvenanceKind;
  "package_sha256"?: string;
  "source_url"?: string;
  "version"?: string;
}

export interface OwnerCapabilitiesResponseSkillsItem {
  "active_in_current_lease": boolean | null;
  "active_projects": Array<string>;
  "allowed_actions": Array<OwnerCapabilitiesResponseSkillsItemAllowedActionsItem>;
  "blocked_actions"?: Array<OwnerCapabilitiesResponseSkillsItemBlockedActionsItem>;
  "configured_for_project": boolean;
  "default_for_new_projects": boolean;
  "dependency_complete": boolean;
  "installed": boolean;
  "lifecycle_class": OwnerCapabilitiesResponseSkillsItemLifecycleClass;
  "name": string;
  "projects": Array<string>;
  "provenance": OwnerCapabilitiesResponseSkillsItemProvenance;
  "remediation"?: string;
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

export type OwnerCapabilityMutationRequestOperationSetDefaultAction = "set-default";

export interface OwnerCapabilityMutationRequestOperationSetDefault {
  "action": OwnerCapabilityMutationRequestOperationSetDefaultAction;
  "enabled": boolean;
  "name": string;
}

export type OwnerCapabilityMutationRequestOperationUninstallAction = "uninstall";

export interface OwnerCapabilityMutationRequestOperationUninstall {
  "action": OwnerCapabilityMutationRequestOperationUninstallAction;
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

export type OwnerCapabilityMutationRequestOperation =
  | OwnerCapabilityMutationRequestOperationInstall
  | OwnerCapabilityMutationRequestOperationUpdate
  | OwnerCapabilityMutationRequestOperationEnable
  | OwnerCapabilityMutationRequestOperationDisable
  | OwnerCapabilityMutationRequestOperationSetDefault
  | OwnerCapabilityMutationRequestOperationUninstall
  | OwnerCapabilityMutationRequestOperationAddMcp
  | OwnerCapabilityMutationRequestOperationEditMcp
  | OwnerCapabilityMutationRequestOperationTestMcp
  | OwnerCapabilityMutationRequestOperationEnableMcp
  | OwnerCapabilityMutationRequestOperationDisableMcp
  | OwnerCapabilityMutationRequestOperationRemoveMcp;

export interface OwnerCapabilityMutationRequest {
  "operation": OwnerCapabilityMutationRequestOperation;
  "project"?: string;
}

export type OwnerCapabilityMutationResponseTestExecutionBinding = "repository" | "host" | "remote";

export type OwnerCapabilityMutationResponseTestState = "ready";

export interface OwnerCapabilityMutationResponseTest {
  "execution_binding": OwnerCapabilityMutationResponseTestExecutionBinding;
  "repository_execution_target": string;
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

export type VersionResponseReleaseVersion = "20.5.3";

export interface VersionResponse {
  "contract_sha256": string;
  "mcp_revision": VersionResponseMcpRevision;
  "release_version": VersionResponseReleaseVersion;
}

export type ToolErrorContentCode = "AmbiguousWorkingDir" | "ExecutionInProgress" | "InstallFailed" | "InternalError" | "InvalidConfig" | "LeaseInvalid" | "ObservabilityUnavailable" | "ProjectInUse" | "ProjectNotFound" | "RepositoryInUse" | "RepositoryNotFound" | "RunnerNotRegistered" | "RunnerUnreachable" | "SecretRequired" | "SessionMismatch" | "ToolNotFound";

export interface ToolErrorContent {
  "code": ToolErrorContentCode;
  "details"?: JsonObject;
  "message": string;
}
