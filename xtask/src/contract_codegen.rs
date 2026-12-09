use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::pins::Pins;

#[derive(Debug, Clone, PartialEq)]
enum TypeRef {
    Named(String),
    String {
        min_length: Option<u64>,
    },
    Bool,
    Integer,
    Number,
    JsonObject,
    LiteralTrue,
    LiteralFalse,
    Array {
        items: Box<TypeRef>,
        min_items: Option<u64>,
    },
    Nullable(Box<TypeRef>),
}

#[derive(Debug, Clone, PartialEq)]
struct Field {
    name: String,
    required: bool,
    reference: TypeRef,
}

#[derive(Debug, Clone, PartialEq)]
enum Decl {
    Struct {
        deny_unknown: bool,
        fields: Vec<Field>,
    },
    Union {
        variants: Vec<TypeRef>,
    },
    ConstString(String),
    StringEnum(Vec<String>),
}

#[derive(Default)]
struct Model {
    decls: Vec<(String, Decl)>,
}

impl Model {
    fn declare(&mut self, name: &str, decl: Decl) -> Result<TypeRef> {
        if let Some((_, existing)) = self.decls.iter().find(|(existing, _)| existing == name) {
            if existing != &decl {
                bail!("generated type {name} would be declared twice with different shapes");
            }
            return Ok(TypeRef::Named(name.to_string()));
        }
        self.decls.push((name.to_string(), decl));
        Ok(TypeRef::Named(name.to_string()))
    }

    fn get(&self, name: &str) -> Option<&Decl> {
        self.decls
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value))
    }
}

fn object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .with_context(|| format!("{path} must be an object"))
}

fn array<'a>(value: &'a Value, path: &str) -> Result<&'a Vec<Value>> {
    value
        .as_array()
        .with_context(|| format!("{path} must be an array"))
}

fn string<'a>(value: &'a Value, path: &str) -> Result<&'a str> {
    value
        .as_str()
        .with_context(|| format!("{path} must be a string"))
}

fn path<'a>(root: &'a Value, pointer: &str) -> Result<&'a Value> {
    root.pointer(pointer)
        .with_context(|| format!("CONTRACT.json is missing {pointer}"))
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One digest implementation for generated wire contracts and packaged Edge payloads.
/// serde_json's sorted maps and compact encoding make it independent of checkout EOLs.
pub(crate) fn contract_digest(bytes: &[u8]) -> Result<String> {
    let contract: Value = serde_json::from_slice(bytes).context("CONTRACT.json is invalid")?;
    Ok(sha256(&serde_json::to_vec(&contract)?))
}

fn pascal(text: &str) -> String {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn variant_ident(value: &str) -> String {
    let name = if value.bytes().any(|c| c.is_ascii_uppercase())
        && !value.bytes().any(|c| c.is_ascii_lowercase())
    {
        pascal(&value.to_ascii_lowercase())
    } else {
        pascal(value)
    };
    if name.is_empty() {
        "Empty".to_string()
    } else if name.starts_with(|ch: char| ch.is_ascii_digit()) {
        format!("V{name}")
    } else {
        name
    }
}

fn snake(text: &str) -> String {
    let chars = text.chars().collect::<Vec<_>>();
    let mut out = String::new();
    for (index, ch) in chars.iter().copied().enumerate() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase()
                && index > 0
                && chars[index - 1].is_ascii_lowercase()
                && !out.ends_with('_')
            {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

fn variant_suffix(schema: &Value, index: usize) -> Result<String> {
    let mut values = Vec::new();
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (key, value) in properties {
            if let Some(constant) = value.get("const").and_then(Value::as_str) {
                values.push(constant.to_string());
            } else if key == "target" || key == "action" {
                values.push(key.to_string());
            }
        }
    }
    Ok(if values.is_empty() {
        format!("Variant{}", index + 1)
    } else {
        values
            .iter()
            .map(|value| pascal(value))
            .collect::<Vec<_>>()
            .join("")
    })
}

fn walk(model: &mut Model, schema: &Value, name: &str) -> Result<TypeRef> {
    if let Some(one_of) = schema.get("oneOf").and_then(Value::as_array) {
        let mut variants = Vec::new();
        for (index, variant) in one_of.iter().enumerate() {
            variants.push(walk(
                model,
                variant,
                &format!("{name}{}", variant_suffix(variant, index)?),
            )?);
        }
        return model.declare(name, Decl::Union { variants });
    }

    if let Some(any_of) = schema.get("anyOf").and_then(Value::as_array) {
        let non_null = any_of
            .iter()
            .filter(|entry| entry.get("type").and_then(Value::as_str) != Some("null"))
            .collect::<Vec<_>>();
        let nullable = non_null.len() != any_of.len();
        if non_null.len() != 1 {
            bail!("unsupported anyOf for {name}");
        }
        let inner = walk(model, non_null[0], name)?;
        return Ok(if nullable {
            TypeRef::Nullable(Box::new(inner))
        } else {
            inner
        });
    }

    if schema.get("const") == Some(&Value::Bool(true)) {
        return Ok(TypeRef::LiteralTrue);
    }
    if schema.get("const") == Some(&Value::Bool(false)) {
        return Ok(TypeRef::LiteralFalse);
    }
    if let Some(value) = schema.get("const").and_then(Value::as_str) {
        return model.declare(name, Decl::ConstString(value.to_string()));
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        let mut strings = Vec::new();
        for value in values {
            strings.push(string(value, &format!("{name}.enum"))?.to_string());
        }
        return model.declare(name, Decl::StringEnum(strings));
    }

    match schema.get("type").and_then(Value::as_str) {
        Some("string") => Ok(TypeRef::String {
            min_length: schema.get("minLength").and_then(Value::as_u64),
        }),
        Some("boolean") => Ok(TypeRef::Bool),
        Some("integer") => Ok(TypeRef::Integer),
        Some("number") => Ok(TypeRef::Number),
        Some("array") => {
            let items = schema.get("items").cloned().unwrap_or_else(|| json!({}));
            Ok(TypeRef::Array {
                items: Box::new(walk(model, &items, &format!("{name}Item"))?),
                min_items: schema.get("minItems").and_then(Value::as_u64),
            })
        }
        Some("object") => {
            let properties = schema.get("properties").and_then(Value::as_object);
            if properties.is_none_or(Map::is_empty) {
                if schema.get("additionalProperties") != Some(&Value::Bool(false)) {
                    return Ok(TypeRef::JsonObject);
                }
                return model.declare(
                    name,
                    Decl::Struct {
                        deny_unknown: true,
                        fields: Vec::new(),
                    },
                );
            }
            let required = schema
                .get("required")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<HashSet<_>>()
                })
                .unwrap_or_default();
            let mut fields = Vec::new();
            for (property, property_schema) in properties.expect("checked above") {
                fields.push(Field {
                    name: property.clone(),
                    required: required.contains(property.as_str()),
                    reference: walk(
                        model,
                        property_schema,
                        &format!("{name}{}", pascal(property)),
                    )?,
                });
            }
            model.declare(
                name,
                Decl::Struct {
                    deny_unknown: schema.get("additionalProperties") == Some(&Value::Bool(false)),
                    fields,
                },
            )
        }
        None if schema.as_object().is_some_and(Map::is_empty) => Ok(TypeRef::JsonObject),
        other => bail!("unsupported schema type {other:?} for {name}"),
    }
}

fn root_type(model: &mut Model, name: &str, schema: &Value) -> Result<()> {
    if !matches!(walk(model, schema, name)?, TypeRef::Named(_)) {
        bail!("contract root {name} did not produce a named type");
    }
    Ok(())
}

fn ts_ref(reference: &TypeRef) -> Result<String> {
    Ok(match reference {
        TypeRef::Named(name) => name.clone(),
        TypeRef::String { .. } => "string".to_string(),
        TypeRef::Bool => "boolean".to_string(),
        TypeRef::Integer | TypeRef::Number => "number".to_string(),
        TypeRef::JsonObject => "JsonObject".to_string(),
        TypeRef::LiteralTrue => "true".to_string(),
        TypeRef::LiteralFalse => "false".to_string(),
        TypeRef::Array { items, .. } => format!("Array<{}>", ts_ref(items)?),
        TypeRef::Nullable(inner) => format!("{} | null", ts_ref(inner)?),
    })
}

fn ts_decls(model: &Model) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (name, decl) in &model.decls {
        match decl {
            Decl::Struct { fields, .. } if fields.is_empty() => {
                out.push(format!("export type {name} = Record<string, never>;"));
            }
            Decl::Struct { fields, .. } => {
                let mut lines = Vec::new();
                for field in fields {
                    lines.push(format!(
                        "  {}{}: {};",
                        serde_json::to_string(&field.name)?,
                        if field.required { "" } else { "?" },
                        ts_ref(&field.reference)?
                    ));
                }
                out.push(format!(
                    "export interface {name} {{\n{}\n}}",
                    lines.join("\n")
                ));
            }
            Decl::Union { variants } => {
                out.push(format!(
                    "export type {name} =\n{};",
                    variants
                        .iter()
                        .map(|reference| Ok(format!("  | {}", ts_ref(reference)?)))
                        .collect::<Result<Vec<_>>>()?
                        .join("\n")
                ));
            }
            Decl::ConstString(value) => {
                out.push(format!(
                    "export type {name} = {};",
                    serde_json::to_string(value)?
                ));
            }
            Decl::StringEnum(values) => {
                out.push(format!(
                    "export type {name} = {};",
                    values
                        .iter()
                        .map(serde_json::to_string)
                        .collect::<std::result::Result<Vec<_>, _>>()?
                        .join(" | ")
                ));
            }
        }
    }
    Ok(out)
}

fn rust_ref(reference: &TypeRef) -> Result<String> {
    Ok(match reference {
        TypeRef::Named(name) => name.clone(),
        TypeRef::String { .. } => "String".to_string(),
        TypeRef::Bool => "bool".to_string(),
        TypeRef::Integer => "i64".to_string(),
        TypeRef::Number => "f64".to_string(),
        TypeRef::JsonObject => "JsonObject".to_string(),
        TypeRef::LiteralTrue => "LiteralTrue".to_string(),
        TypeRef::LiteralFalse => "LiteralFalse".to_string(),
        TypeRef::Array { items, .. } => format!("Vec<{}>", rust_ref(items)?),
        TypeRef::Nullable(inner) => format!("Option<{}>", rust_ref(inner)?),
    })
}

fn variant_name(parent: &str, reference: &TypeRef) -> Result<String> {
    let TypeRef::Named(name) = reference else {
        bail!("union variant of {parent} is not a named type");
    };
    Ok(name
        .strip_prefix(parent)
        .filter(|suffix| !suffix.is_empty())
        .unwrap_or(name)
        .to_string())
}

fn ref_needs_validation(model: &Model, reference: &TypeRef, seen: &mut HashSet<String>) -> bool {
    match reference {
        TypeRef::String { min_length } => min_length.is_some(),
        TypeRef::Array { items, min_items } => {
            min_items.is_some() || ref_needs_validation(model, items, seen)
        }
        TypeRef::Nullable(inner) => ref_needs_validation(model, inner, seen),
        TypeRef::Named(name) => decl_needs_validation(model, name, seen),
        _ => false,
    }
}

fn decl_needs_validation(model: &Model, name: &str, seen: &mut HashSet<String>) -> bool {
    if !seen.insert(name.to_string()) {
        return false;
    }
    match model.get(name) {
        Some(Decl::Struct { fields, .. }) => fields
            .iter()
            .any(|field| ref_needs_validation(model, &field.reference, seen)),
        Some(Decl::Union { variants }) => variants
            .iter()
            .any(|reference| ref_needs_validation(model, reference, seen)),
        _ => false,
    }
}

fn validation_lines(
    model: &Model,
    expression: &str,
    reference: &TypeRef,
    json_name: &str,
    depth: usize,
) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    match reference {
        TypeRef::String { min_length: Some(min) } => lines.push(format!(
            "if {expression}.chars().count() < {min} {{ return Err(format!(\"{{}} must have at least {min} character(s)\", {})); }}",
            serde_json::to_string(json_name)?
        )),
        TypeRef::Array { items, min_items } => {
            if let Some(min) = min_items {
                let check = if *min == 1 { format!("{expression}.is_empty()") } else { format!("{expression}.len() < {min}") };
                lines.push(format!(
                    "if {check} {{ return Err(format!(\"{{}} must have at least {min} item(s)\", {})); }}",
                    serde_json::to_string(json_name)?
                ));
            }
            if ref_needs_validation(model, items, &mut HashSet::new()) {
                let item = format!("item{depth}");
                let inner = validation_lines(model, &item, items, json_name, depth + 1)?;
                lines.push(format!("for {item} in {expression}.iter() {{"));
                lines.extend(inner.into_iter().map(|line| format!("    {line}")));
                lines.push("}".to_string());
            }
        }
        TypeRef::Nullable(inner) if ref_needs_validation(model, inner, &mut HashSet::new()) => {
            let value = format!("value{depth}");
            if let TypeRef::String {
                min_length: Some(min),
            } = inner.as_ref()
            {
                lines.push(format!(
                    "if let Some({value}) = {expression}.as_ref() && {value}.chars().count() < {min} {{ return Err(format!(\"{{}} must have at least {min} character(s)\", {})); }}",
                    serde_json::to_string(json_name)?
                ));
            } else {
                let inner_lines = validation_lines(model, &value, inner, json_name, depth + 1)?;
                lines.push(format!("if let Some({value}) = {expression}.as_ref() {{"));
                lines.extend(inner_lines.into_iter().map(|line| format!("    {line}")));
                lines.push("}".to_string());
            }
        }
        TypeRef::Named(name) if decl_needs_validation(model, name, &mut HashSet::new()) => {
            lines.push(format!("{expression}.validate()?;"));
        }
        _ => {}
    }
    Ok(lines)
}

fn rust_decls(model: &Model) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (name, decl) in &model.decls {
        match decl {
            Decl::Struct { deny_unknown, fields } => {
                let mut rendered = Vec::new();
                for field in fields {
                    let rust_name = snake(&field.name);
                    let mut attrs = Vec::new();
                    if rust_name != field.name {
                        attrs.push(format!("rename = {}", serde_json::to_string(&field.name)?));
                    }
                    let mut ty = rust_ref(&field.reference)?;
                    if !field.required && !matches!(field.reference, TypeRef::Nullable(_)) {
                        ty = format!("Option<{ty}>");
                        attrs.push("default".to_string());
                        attrs.push("skip_serializing_if = \"Option::is_none\"".to_string());
                    } else if !field.required {
                        attrs.push("default".to_string());
                    }
                    let attr = if attrs.is_empty() {
                        String::new()
                    } else {
                        format!("    #[serde({})]\n", attrs.join(", "))
                    };
                    rendered.push(format!("{attr}    pub {rust_name}: {ty},"));
                }
                let deny = if *deny_unknown { "\n#[serde(deny_unknown_fields)]" } else { "" };
                out.push(format!(
                    "#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]{deny}\npub struct {name} {{\n{}\n}}",
                    rendered.join("\n")
                ));
                if decl_needs_validation(model, name, &mut HashSet::new()) {
                    let mut body = Vec::new();
                    for field in fields {
                        let expression = format!("self.{}", snake(&field.name));
                        if !field.required && !matches!(field.reference, TypeRef::Nullable(_)) {
                            let value = "value0";
                            if let TypeRef::String {
                                min_length: Some(min),
                            } = &field.reference
                            {
                                body.push(format!(
                                    "if let Some({value}) = {expression}.as_ref() && {value}.chars().count() < {min} {{ return Err(format!(\"{{}} must have at least {min} character(s)\", {})); }}",
                                    serde_json::to_string(&field.name)?
                                ));
                            } else {
                                let inner = validation_lines(
                                    model,
                                    value,
                                    &field.reference,
                                    &field.name,
                                    1,
                                )?;
                                if !inner.is_empty() {
                                    body.push(format!("if let Some({value}) = {expression}.as_ref() {{"));
                                    body.extend(inner.into_iter().map(|line| format!("    {line}")));
                                    body.push("}".to_string());
                                }
                            }
                        } else {
                            body.extend(validation_lines(
                                model,
                                &expression,
                                &field.reference,
                                &field.name,
                                0,
                            )?);
                        }
                    }
                    out.push(format!(
                        "impl {name} {{\n    pub fn validate(&self) -> Result<(), String> {{\n{}\n        Ok(())\n    }}\n}}",
                        body.into_iter().map(|line| format!("        {line}")).collect::<Vec<_>>().join("\n")
                    ));
                }
            }
            Decl::Union { variants } => {
                let mut rendered = Vec::new();
                for reference in variants {
                    rendered.push(format!("    {}({}),", variant_name(name, reference)?, rust_ref(reference)?));
                }
                let lint = if name == "ManageRunnersOutput" {
                    "#[allow(clippy::large_enum_variant)]\n"
                } else {
                    ""
                };
                out.push(format!(
                    "#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n{lint}#[serde(untagged)]\npub enum {name} {{\n{}\n}}",
                    rendered.join("\n")
                ));
                if decl_needs_validation(model, name, &mut HashSet::new()) {
                    let mut arms = Vec::new();
                    for reference in variants {
                        let variant = variant_name(name, reference)?;
                        if ref_needs_validation(model, reference, &mut HashSet::new()) {
                            arms.push(format!("            {name}::{variant}(inner) => inner.validate(),"));
                        } else {
                            arms.push(format!("            {name}::{variant}(_) => Ok(()),"));
                        }
                    }
                    out.push(format!(
                        "impl {name} {{\n    pub fn validate(&self) -> Result<(), String> {{\n        match self {{\n{}\n        }}\n    }}\n}}",
                        arms.join("\n")
                    ));
                }
            }
            Decl::ConstString(value) => out.push(format!(
                "#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]\npub enum {name} {{\n    #[default]\n    #[serde(rename = {})]\n    {},\n}}",
                serde_json::to_string(value)?,
                variant_ident(value)
            )),
            Decl::StringEnum(values) => {
                let mut variants = Vec::new();
                for (index, value) in values.iter().enumerate() {
                    if index == 0 {
                        variants.push("    #[default]".to_string());
                    }
                    variants.push(format!("    #[serde(rename = {})]", serde_json::to_string(value)?));
                    variants.push(format!("    {},", variant_ident(value)));
                }
                out.push(format!(
                    "#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]\npub enum {name} {{\n{}\n}}",
                    variants.join("\n")
                ));
            }
        }
    }
    Ok(out)
}

fn header_constant(header: &str) -> String {
    format!("HEADER_{}", header.replace('-', "_").to_ascii_uppercase())
}

fn banner(path: &str, digest: &str) -> String {
    format!(
        "// GENERATED FILE — DO NOT EDIT.\n// Source: CONTRACT.json\n// sha256: {digest}\n// Regenerate with: cargo xtask sync   (writes {path})\n//\n// CONTRACT.json.authority: generated TypeScript/Rust wire types MUST come from\n// that file; hand-written duplicate wire types are prohibited."
    )
}

fn discover_result(contract: &Value, digest: &str) -> Result<Value> {
    let mut result = path(contract, "/serverDiscover/result")?.clone();
    result["capabilities"]["extensions"] = json!({"ir.7x0.developer/contractGeneration": {
        "release_version": path(contract, "/version")?,
        "contract_sha256": digest,
        "mcp_revision": path(contract, "/mcpRevision")?,
    }});
    Ok(result)
}

fn make_model(contract: &Value) -> Result<Model> {
    let mut model = Model::default();
    let public_tools = object(path(contract, "/publicTools")?, "publicTools")?;
    // Runner consumes these canonical definitions; Edge only projects routing metadata.
    // Runtime operation aliases must never carry a second semantic schema.
    for (tool, alias) in object(path(contract, "/runtimeOperations")?, "runtimeOperations")? {
        if alias != &json!({"$ref": format!("#/publicTools/{tool}")})
            || !public_tools.contains_key(tool)
        {
            bail!("runtimeOperations.{tool} must reference its canonical publicTools definition");
        }
    }
    for (tool, definition) in public_tools {
        let input = definition
            .get("inputSchema")
            .context("public tool missing inputSchema")?;
        if input.get("type").and_then(Value::as_str) != Some("object") {
            bail!("public tool {tool} inputSchema root type must be object");
        }
        root_type(&mut model, &format!("{}Input", pascal(tool)), input)?;
        if let Some(output) = definition.get("outputSchema") {
            root_type(&mut model, &format!("{}Output", pascal(tool)), output)?;
        }
    }
    if path(contract, "/openRepositoryResult")?
        != &json!({"$ref":"#/publicTools/open_repository/outputSchema"})
    {
        bail!("openRepositoryResult must reference the canonical Runner outputSchema");
    }
    root_type(
        &mut model,
        "ManageExecutionInput",
        path(contract, "/innerTools/manage_execution/inputSchema")?,
    )?;
    root_type(
        &mut model,
        "ManageExecutionOutput",
        path(contract, "/innerTools/manage_execution/outputSchema")?,
    )?;
    root_type(
        &mut model,
        "OwnerActivityIdentity",
        path(contract, "/endpoints/ownerActivity/identitySchema")?,
    )?;
    for (name, pointer) in [
        (
            "OwnerCapabilitiesResponse",
            "/endpoints/ownerCapabilities/getResponseSchema",
        ),
        (
            "OwnerCapabilityMutationRequest",
            "/endpoints/ownerCapabilities/mutationRequestSchema",
        ),
        (
            "OwnerCapabilityMutationResponse",
            "/endpoints/ownerCapabilities/mutationResponseSchema",
        ),
    ] {
        root_type(&mut model, name, path(contract, pointer)?)?;
    }
    root_type(
        &mut model,
        "VersionResponse",
        path(contract, "/versionEndpoint/schema")?,
    )?;

    root_type(
        &mut model,
        "ToolErrorContent",
        &tool_error_schema(contract)?,
    )?;
    Ok(model)
}

fn tool_error_schema(contract: &Value) -> Result<Value> {
    let codes = object(path(contract, "/errors/toolErrors")?, "errors.toolErrors")?
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    Ok(json!({
        "type":"object", "additionalProperties":false,
        "required":["code","message"],
        "properties":{
            "code":{"type":"string","enum":codes},
            "message":{"type":"string"},
            "details":{"type":"object"}
        }
    }))
}

fn require_runner(object: &mut Map<String, Value>) -> Result<()> {
    let required = object
        .entry("required")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .context("public Runner projection required must be an array")?;
    if !required
        .iter()
        .any(|value| value.as_str() == Some("runner"))
    {
        required.push(Value::String("runner".into()));
    }
    Ok(())
}

fn direct_runner_schema(object: &Map<String, Value>) -> Option<Value> {
    object
        .get("properties")
        .and_then(Value::as_object)
        .and_then(|properties| properties.get("runner"))
        .cloned()
}

fn project_public_runner_header(schema: &mut Value) -> Result<()> {
    let Value::Object(object) = schema else {
        bail!("public Runner projection root must be an object");
    };

    let mut runner_schema = direct_runner_schema(object);
    if runner_schema.is_none() {
        for keyword in ["oneOf", "anyOf", "allOf"] {
            let Some(Value::Array(branches)) = object.get_mut(keyword) else {
                continue;
            };
            for branch in branches {
                let Value::Object(branch_object) = branch else {
                    continue;
                };
                let Some(candidate) = direct_runner_schema(branch_object) else {
                    continue;
                };
                if let Some(existing) = runner_schema.as_ref() {
                    if existing != &candidate {
                        bail!("public Runner projection branches disagree on runner schema");
                    }
                } else {
                    runner_schema = Some(candidate);
                }
                require_runner(branch_object)?;
            }
        }
    }

    let mut runner_schema = runner_schema.context(
        "publicRunnerHeader tool schema has no directly branch-reachable runner property",
    )?;
    let runner = runner_schema
        .as_object_mut()
        .context("public Runner projection runner property must be an object")?;
    runner.remove("x-mcp-header");
    runner.insert("x-mcp-header".into(), Value::String("Runner".into()));

    let properties = object
        .entry("properties")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .context("public Runner projection root properties must be an object")?;
    properties.insert("runner".into(), runner_schema);
    require_runner(object)?;
    Ok(())
}

fn descriptor_input_schema(
    definition: &Map<String, Value>,
    public_projection: bool,
) -> Result<Value> {
    let mut input = definition
        .get("inputSchema")
        .cloned()
        .context("tool missing inputSchema")?;
    if public_projection
        && definition
            .get("publicRunnerHeader")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        project_public_runner_header(&mut input)?;
    }
    Ok(input)
}

fn tool_descriptors(
    contract: &Value,
    order_pointer: &str,
    order_name: &str,
    public_projection: bool,
) -> Result<Value> {
    let public_tools = object(path(contract, "/publicTools")?, "publicTools")?;
    let order = array(path(contract, order_pointer)?, order_name)?;
    let mut descriptors = Vec::new();
    for tool in order {
        let tool = string(tool, &format!("{order_name}[]"))?;
        let definition = object(
            public_tools.get(tool).context("missing tool definition")?,
            tool,
        )?;
        let mut descriptor = Map::new();
        descriptor.insert("name".into(), Value::String(tool.to_string()));
        descriptor.insert(
            "description".into(),
            definition
                .get("description")
                .cloned()
                .context("tool missing description")?,
        );
        descriptor.insert(
            "inputSchema".into(),
            descriptor_input_schema(definition, public_projection)?,
        );
        let mut annotations = object(
            definition
                .get("annotations")
                .context("tool missing behavior annotations")?,
            "tool annotations",
        )?
        .clone();
        annotations.extend(
            object(
                path(contract, "/toolsList/annotationProjection")?,
                "annotationProjection",
            )?
            .clone(),
        );
        descriptor.insert("annotations".into(), Value::Object(annotations));
        if let Some(meta) = definition.get("_meta") {
            descriptor.insert("_meta".into(), meta.clone());
        }
        if let Some(output) = definition.get("outputSchema") {
            descriptor.insert(
                "outputSchema".into(),
                json!({"anyOf":[output, tool_error_schema(contract)?]}),
            );
        }
        descriptors.push(Value::Object(descriptor));
    }
    Ok(Value::Array(descriptors))
}

fn render_ts(
    contract: &Value,
    pins: &Pins,
    model: &Model,
    digest: &str,
    output_path: &str,
) -> Result<String> {
    let order = path(contract, "/toolsList/order")?;
    let edge_order = path(contract, "/toolsList/edgeOrder")?;
    let transport_errors = path(contract, "/errors/transport")?;
    let tool_error_codes = object(path(contract, "/errors/toolErrors")?, "errors.toolErrors")?
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let server_info = path(
        contract,
        "/serverDiscover/result/_meta/io.modelcontextprotocol~1serverInfo",
    )?;
    if server_info.get("name") != Some(path(contract, "/constants/serverName")?)
        || server_info.get("version") != Some(path(contract, "/version")?)
    {
        bail!("serverDiscover serverInfo disagrees with constants/version");
    }
    let headers = object(
        path(contract, "/mcpTransport/requiredHeaders")?,
        "requiredHeaders",
    )?;
    let mut lines = vec![
        banner(output_path, digest),
        String::new(),
        "export type JsonObject = Record<string, unknown>;".into(),
        String::new(),
    ];
    let q = |value: &Value| serde_json::to_string(value).map_err(anyhow::Error::from);
    lines.push(format!(
        "export const CONTRACT_SHA256 = {};",
        serde_json::to_string(digest)?
    ));
    lines.push(format!(
        "export const RELEASE_VERSION = {};",
        q(path(contract, "/version")?)?
    ));
    lines.push(format!(
        "export const MCP_REVISION = {};",
        q(path(contract, "/mcpRevision")?)?
    ));
    lines.push("export const CONTRACT_IDENTITY = { release_version: RELEASE_VERSION, contract_sha256: CONTRACT_SHA256, mcp_revision: MCP_REVISION } as const;".into());
    lines.push("export const CONTRACT_HEADER = 'X-Developer-Contract-Sha256';".into());
    if output_path.starts_with("edge/") {
        lines.push(format!(
            "export const GITNEXUS_ACCEPTANCE_RELEASE = {};",
            serde_json::to_string(&pins.gitnexus_acceptance_release)?
        ));
        lines.push(format!(
            "export const NODE_BUILD_VERSION = {};",
            serde_json::to_string(&pins.node_build)?
        ));
    }
    lines.push(format!(
        "export const SERVER_NAME = {};",
        q(path(contract, "/constants/serverName")?)?
    ));
    lines
        .push("export const SERVER_INFO_META_KEY = \"io.modelcontextprotocol/serverInfo\";".into());
    lines.push(format!(
        "export const SERVER_INFO = {} as const;",
        q(server_info)?
    ));
    lines.push(format!(
        "export const REQUEST_META_KEYS = {} as const;",
        q(path(contract, "/mcpTransport/requestMeta/required")?)?
    ));
    lines.push(format!(
        "export const SLUG_PATTERN = {};",
        q(path(contract, "/slug/pattern")?)?
    ));
    lines.push(format!(
        "export const RESULT_TYPE_COMPLETE = {};",
        q(path(contract, "/toolsList/resultType")?)?
    ));
    lines.push(format!(
        "export const TOOL_ANNOTATION_PROJECTION = {} as const;",
        q(path(contract, "/toolsList/annotationProjection")?)?
    ));
    lines.push(String::new());
    for header in headers.keys() {
        lines.push(format!(
            "export const {} = {};",
            header_constant(header),
            serde_json::to_string(header)?
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "export const PUBLIC_TOOL_ORDER = {} as const;",
        q(order)?
    ));
    lines.push("export type PublicToolName = (typeof PUBLIC_TOOL_ORDER)[number];".into());
    lines.push(format!(
        "export const EDGE_PUBLIC_TOOL_ORDER = {} as const;",
        q(edge_order)?
    ));
    lines.push("export type EdgePublicToolName = (typeof EDGE_PUBLIC_TOOL_ORDER)[number];".into());
    lines.push(format!(
        "export const TRANSPORT_ERRORS = {} as const;",
        serde_json::to_string_pretty(transport_errors)?
    ));
    lines.push("export type TransportErrorName = keyof typeof TRANSPORT_ERRORS;".into());
    lines.push(format!(
        "export const TOOL_ERROR_CODES = {} as const;",
        serde_json::to_string(&tool_error_codes)?
    ));
    lines.push("export type ToolErrorCode = (typeof TOOL_ERROR_CODES)[number];".into());
    lines.push(String::new());
    lines.push(format!(
        "export const DEVELOPER_CAPABILITY_TAXONOMY = {} as const;",
        serde_json::to_string_pretty(path(contract, "/capabilityTaxonomy")?)?
    ));
    lines.push(format!(
        "export const SERVER_DISCOVER_RESULT = {} as const;",
        serde_json::to_string_pretty(&discover_result(contract, digest)?)?
    ));
    lines.push(format!(
        "export const MCP_EVENT_DEFINITIONS = {} as const;",
        serde_json::to_string_pretty(path(contract, "/mcpEvents/definitions")?)?
    ));
    lines.push(String::new());
    // Edge routes product requests; it does not publish a duplicate Runner catalog.
    // UI retains descriptors for existing typed presentation; Runner owns wire discovery.
    if output_path != "edge/src/contract.ts" {
        lines.push(format!(
            "export const PUBLIC_TOOLS = {} as const;",
            serde_json::to_string_pretty(&tool_descriptors(
                contract,
                "/toolsList/order",
                "toolsList.order",
                false,
            )?)?
        ));
    }
    lines.push(format!(
        "export const EDGE_PUBLIC_TOOLS = {} as const;",
        serde_json::to_string_pretty(&tool_descriptors(
            contract,
            "/toolsList/edgeOrder",
            "toolsList.edgeOrder",
            true,
        )?)?
    ));
    lines.push(String::new());
    for decl in ts_decls(model)? {
        lines.push(decl);
        lines.push(String::new());
    }
    let _ = pins;
    Ok(lines.join("\n").trim_end().to_string() + "\n")
}

fn rust_raw(value: &Value) -> Result<String> {
    let text = serde_json::to_string_pretty(value)?;
    if text.contains("\"#") {
        bail!("contract JSON cannot be embedded as a Rust raw string");
    }
    Ok(format!("r#\"{text}\"#"))
}

fn rustfmt(source: &str, edition: &str) -> Result<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", edition, "--emit", "stdout", "--quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("cannot start rustfmt")?;
    child
        .stdin
        .take()
        .context("rustfmt stdin unavailable")?
        .write_all(source.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        bail!(
            "rustfmt failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    String::from_utf8(output.stdout).context("rustfmt output is not UTF-8")
}

fn render_rust(
    contract: &Value,
    pins: &Pins,
    model: &Model,
    digest: &str,
    output_path: &str,
    edition: &str,
) -> Result<String> {
    let headers = object(
        path(contract, "/mcpTransport/requiredHeaders")?,
        "requiredHeaders",
    )?;
    let order = array(path(contract, "/toolsList/order")?, "toolsList.order")?;
    let tool_errors = object(path(contract, "/errors/toolErrors")?, "toolErrors")?
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let transport = object(path(contract, "/errors/transport")?, "errors.transport")?;
    let mut lines = vec![
        banner(output_path, digest),
        String::new(),
        "#![allow(dead_code)]".into(),
        String::new(),
    ];
    lines.extend([
        "use serde::de::{Error as DeError, Unexpected};".into(),
        "use serde::{Deserialize, Deserializer, Serialize, Serializer};".into(),
        String::new(),
        "pub type JsonObject = serde_json::Map<String, serde_json::Value>;".into(),
        String::new(),
        "/// A JSON `true` that cannot encode anything else, for contract `{\"const\": true}` fields.".into(),
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]".into(),
        "pub struct LiteralTrue;".into(),
        String::new(),
        "impl Serialize for LiteralTrue {".into(),
        "    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {".into(),
        "        serializer.serialize_bool(true)".into(),
        "    }".into(),
        "}".into(),
        String::new(),
        "impl<'de> Deserialize<'de> for LiteralTrue {".into(),
        "    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {".into(),
        "        match bool::deserialize(deserializer)? {".into(),
        "            true => Ok(LiteralTrue),".into(),
        "            false => Err(D::Error::invalid_value(Unexpected::Bool(false), &\"true\")),".into(),
        "        }".into(),
        "    }".into(),
        "}".into(),
        String::new(),
        "/// A JSON `false` that cannot encode anything else, for contract `{\"const\": false}` fields.".into(),
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]".into(),
        "pub struct LiteralFalse;".into(),
        String::new(),
        "impl Serialize for LiteralFalse {".into(),
        "    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {".into(),
        "        serializer.serialize_bool(false)".into(),
        "    }".into(),
        "}".into(),
        String::new(),
        "impl<'de> Deserialize<'de> for LiteralFalse {".into(),
        "    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {".into(),
        "        match bool::deserialize(deserializer)? {".into(),
        "            false => Ok(LiteralFalse),".into(),
        "            true => Err(D::Error::invalid_value(Unexpected::Bool(true), &\"false\")),".into(),
        "        }".into(),
        "    }".into(),
        "}".into(),
        String::new(),
    ]);
    let q = |value: &Value| serde_json::to_string(value).map_err(anyhow::Error::from);
    lines.push(format!(
        "pub const CONTRACT_SHA256: &str = {};",
        serde_json::to_string(digest)?
    ));
    lines.push(format!(
        "pub const RELEASE_VERSION: &str = {};",
        q(path(contract, "/version")?)?
    ));
    lines.push(format!(
        "pub const MCP_REVISION: &str = {};",
        q(path(contract, "/mcpRevision")?)?
    ));
    lines.push("pub const CONTRACT_HEADER: &str = \"x-developer-contract-sha256\";".into());
    lines.push(format!(
        "pub const GITNEXUS_ACCEPTANCE_RELEASE: &str = {};",
        serde_json::to_string(&pins.gitnexus_acceptance_release)?
    ));
    lines.push(format!(
        "pub const NODE_BUILD_VERSION: &str = {};",
        serde_json::to_string(&pins.node_build)?
    ));
    lines.push(format!(
        "pub const RUST_BUILD_VERSION: &str = {};",
        serde_json::to_string(&pins.rust)?
    ));
    lines.push(format!(
        "pub const SERVER_NAME: &str = {};",
        q(path(contract, "/constants/serverName")?)?
    ));
    lines.push(
        "pub const SERVER_INFO_META_KEY: &str = \"io.modelcontextprotocol/serverInfo\";".into(),
    );
    lines.push(format!(
        "pub const SLUG_PATTERN: &str = {};",
        q(path(contract, "/slug/pattern")?)?
    ));
    lines.push(format!(
        "pub const RESULT_TYPE_COMPLETE: &str = {};",
        q(path(contract, "/toolsList/resultType")?)?
    ));
    for header in headers.keys() {
        lines.push(format!(
            "pub const {}: &str = {};",
            header_constant(header),
            serde_json::to_string(header)?
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "pub const PUBLIC_TOOL_ORDER: [&str; {}] = [{}];",
        order.len(),
        order.iter().map(&q).collect::<Result<Vec<_>>>()?.join(", ")
    ));
    lines.push(format!(
        "pub const TOOL_ERROR_CODES: [&str; {}] = [{}];",
        tool_errors.len(),
        tool_errors
            .iter()
            .map(|value| serde_json::to_string(value).map_err(anyhow::Error::from))
            .collect::<Result<Vec<_>>>()?
            .join(", ")
    ));
    lines.push(String::new());
    lines.extend([
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)]".into(),
        "pub struct TransportError {".into(),
        "    pub name: &'static str,".into(),
        "    pub http: u16,".into(),
        "    pub json_rpc_code: i32,".into(),
        "}".into(),
        String::new(),
    ]);
    let mut entries = Vec::new();
    for (name, value) in transport {
        entries.push(format!(
            "TransportError {{ name: {}, http: {}, json_rpc_code: {} }}",
            serde_json::to_string(name)?,
            value
                .get("http")
                .and_then(Value::as_u64)
                .context("transport http missing")?,
            value
                .get("jsonRpcCode")
                .and_then(Value::as_i64)
                .context("transport jsonRpcCode missing")?
        ));
    }
    lines.push(format!(
        "pub const TRANSPORT_ERRORS: [TransportError; {}] = [{}];",
        entries.len(),
        entries.join(", ")
    ));
    lines.push(String::new());
    lines.push(format!("pub const REPOSITORY_GIT_GUIDANCE: &str = {};", q(path(contract, "/repositoryGit/normalWorkflow")?)?));
    lines.push(format!("pub const GITHUB_SERVICE_GUIDANCE: &str = {};", q(path(contract, "/repositoryGit/githubGuidance")?)?));
    lines.push(format!(
        "pub const CAPABILITY_TAXONOMY_JSON: &str = {};",
        rust_raw(path(contract, "/capabilityTaxonomy")?)?
    ));
    lines.push(format!(
        "pub const SERVER_DISCOVER_RESULT_JSON: &str = {};",
        rust_raw(&discover_result(contract, digest)?)?
    ));
    lines.push(format!(
        "pub const MCP_EVENT_DEFINITIONS_JSON: &str = {};",
        rust_raw(path(contract, "/mcpEvents/definitions")?)?
    ));
    lines.push(String::new());
    lines.push(format!(
        "pub const PUBLIC_TOOLS_JSON: &str = {};",
        rust_raw(&tool_descriptors(
            contract,
            "/toolsList/order",
            "toolsList.order",
            false,
        )?)?
    ));
    lines.push(String::new());
    lines.push(format!(
        "pub const RUNNER_CONTROL_TOOLS_JSON: &str = {};",
        rust_raw(&tool_descriptors(
            contract,
            "/toolsList/runnerControlOrder",
            "toolsList.runnerControlOrder",
            false
        )?)?
    ));
    for decl in rust_decls(model)? {
        lines.push(decl);
        lines.push(String::new());
    }
    rustfmt(&(lines.join("\n").trim_end().to_string() + "\n"), edition)
}

fn workspace_edition(root: &Path) -> Result<String> {
    let cargo = fs::read_to_string(root.join("Cargo.toml"))?;
    cargo
        .lines()
        .find_map(|line| {
            let line = line.trim();
            line.strip_prefix("edition = \"")
                .and_then(|value| value.strip_suffix('"'))
                .map(ToOwned::to_owned)
        })
        .context("Cargo.toml does not declare workspace.package.edition")
}

pub fn sync(root: &Path, pins: &Pins, write: bool) -> Result<String> {
    let contract_path = root.join("CONTRACT.json");
    let bytes = fs::read(&contract_path)?;
    let contract: Value = serde_json::from_slice(&bytes).context("CONTRACT.json is invalid")?;
    for pointer in ["/version", "/constants/serverVersion", "/versionEndpoint/schema/properties/release_version/const"] {
        if path(&contract, pointer)?.as_str() != Some(pins.version.as_str()) {
            bail!("CONTRACT.json {pointer} must match release.toml release.version {}", pins.version);
        }
    }
    let digest = contract_digest(&bytes)?;
    let model = make_model(&contract)?;
    let edition = workspace_edition(root)?;
    let artifacts = [
        (
            "ui/src/types/contract.ts",
            render_ts(&contract, pins, &model, &digest, "ui/src/types/contract.ts")?,
        ),
        (
            "edge/src/contract.ts",
            render_ts(&contract, pins, &model, &digest, "edge/src/contract.ts")?,
        ),
        (
            "runner/src/contract.rs",
            render_rust(
                &contract,
                pins,
                &model,
                &digest,
                "runner/src/contract.rs",
                &edition,
            )?,
        ),
    ];
    let mut drifted = Vec::new();
    for (relative, expected) in artifacts {
        let absolute = root.join(relative);
        let actual = fs::read_to_string(&absolute).ok();
        if actual.as_deref() == Some(expected.as_str()) {
            continue;
        }
        if write {
            if let Some(parent) = absolute.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&absolute, expected)?;
            println!("wrote {relative}");
        } else {
            drifted.push(if actual.is_some() {
                format!("{relative} differs from CONTRACT.json")
            } else {
                format!("{relative} is missing")
            });
        }
    }
    if !drifted.is_empty() {
        bail!(
            "contract verification failed:\n  - {}\nrun `cargo xtask sync` and commit the regenerated files",
            drifted.join("\n  - ")
        );
    }
    println!(
        "contract ok sha256={digest} types={} tools={}",
        model.decls.len(),
        array(path(&contract, "/toolsList/order")?, "toolsList.order")?.len()
    );
    Ok(digest)
}

#[cfg(test)]
mod naming_tests {
    #[test]
    fn contract_identity_is_independent_of_checkout_formatting_but_changes_with_semantics() {
        assert_eq!(
            super::contract_digest(b"{\r\n \"b\":2, \"a\":1\r\n}").unwrap(),
            super::contract_digest(br#"{"a":1,"b":2}"#).unwrap()
        );
        assert_ne!(
            super::contract_digest(br#"{"a":1}"#).unwrap(),
            super::contract_digest(br#"{"a":2}"#).unwrap()
        );
    }
    #[test]
    fn runtime_aliases_cannot_reintroduce_independent_semantic_schemas() {
        let mut contract: serde_json::Value =
            serde_json::from_str(include_str!("../../CONTRACT.json")).unwrap();
        super::make_model(&contract).unwrap();
        contract["runtimeOperations"]["open_repository"] =
            contract["publicTools"]["open_repository"].clone();
        let error = super::make_model(&contract)
            .err()
            .expect("duplicate semantic authority must fail generation");
        assert!(error.to_string().contains("must reference"));
    }

    #[test]
    fn edge_projection_preserves_all_canonical_repository_semantics() {
        let contract: serde_json::Value =
            serde_json::from_str(include_str!("../../CONTRACT.json")).unwrap();
        let definition = contract["publicTools"]["open_repository"]
            .as_object()
            .unwrap();
        let canonical = super::descriptor_input_schema(definition, false).unwrap();
        let mut projected = super::descriptor_input_schema(definition, true).unwrap();
        projected["properties"]["runner"]
            .as_object_mut()
            .unwrap()
            .remove("x-mcp-header");
        projected["required"]
            .as_array_mut()
            .unwrap()
            .retain(|field| field != "runner");
        assert_eq!(projected, canonical);
        assert!(
            canonical["required"]
                .as_array()
                .unwrap()
                .iter()
                .any(|field| field == "user_prompt")
        );
    }

    #[test]
    fn wire_enum_names_preserve_wire_values_and_use_rust_identifiers() {
        assert_eq!(super::variant_ident("OWNER_BOUND"), "OwnerBound");
        assert_eq!(super::variant_ident("NOT_APPLICABLE"), "NotApplicable");
        assert_eq!(super::variant_ident("readOnlyHint"), "ReadOnlyHint");
        assert_eq!(super::variant_ident("2026-07-28"), "V20260728");
    }
}
