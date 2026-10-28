use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

#[cfg(windows)]
fn set_executable(path: &Path) -> Result<()> {
    if !path.is_file() {
        bail!("checkpoint artifact is missing: {}", path.display());
    }
    Ok(())
}

use anyhow::{Context, Result, bail};
use reqwest::StatusCode;
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ARTIFACT_REPOSITORY: &str = "Celloshaa/remote-compute-artifacts";
const API_VERSION: &str = "2022-11-28";
const ACCEPT_JSON: &str = "application/vnd.github+json";
const ACCEPT_BINARY: &str = "application/octet-stream";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restore {
    Missing,
    Restored,
}

#[derive(Debug, Clone)]
struct Asset {
    url: String,
}

pub struct Store {
    client: Client,
    token: String,
    release_id: u64,
}

fn sha256_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn sha256_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(sha256_bytes(&bytes))
}

fn checkpoint_key(provenance: &Value) -> Result<String> {
    let encoded = serde_json::to_vec(provenance).context("cannot encode checkpoint provenance")?;
    Ok(sha256_bytes(&encoded))
}

fn metadata_name(provenance: &Value) -> Result<String> {
    Ok(format!(
        "repository-runtime-checkpoint-{}.json",
        checkpoint_key(provenance)?
    ))
}

fn binary_name(provenance: &Value, output_sha256: &str) -> Result<String> {
    Ok(format!(
        "repository-runtime-checkpoint-{}-{output_sha256}.bin",
        checkpoint_key(provenance)?
    ))
}

fn metadata(provenance: &Value, output: &Path) -> Result<Value> {
    Ok(json!({
        "schema": 1,
        "provenance": provenance,
        "output": {
            "bytes": fs::metadata(output)?.len(),
            "sha256": sha256_file(output)?,
        },
    }))
}

pub fn validate_metadata(expected: &Value, metadata: &Value, output: &[u8]) -> Result<()> {
    if metadata.get("schema").and_then(Value::as_u64) != Some(1) {
        bail!("checkpoint metadata schema is unsupported");
    }
    if metadata.get("provenance") != Some(expected) {
        bail!("checkpoint provenance does not match the exact requested source/stage");
    }
    let recorded = metadata
        .get("output")
        .and_then(Value::as_object)
        .context("checkpoint output metadata is missing")?;
    let expected_bytes = recorded
        .get("bytes")
        .and_then(Value::as_u64)
        .context("checkpoint output byte length is missing")?;
    let expected_sha = recorded
        .get("sha256")
        .and_then(Value::as_str)
        .context("checkpoint output SHA-256 is missing")?;
    if expected_bytes != output.len() as u64 || expected_sha != sha256_bytes(output) {
        bail!("checkpoint output bytes do not match recorded provenance");
    }
    Ok(())
}

impl Store {
    pub fn open(version: &str, token: String) -> Result<Self> {
        let client = Client::builder()
            .user_agent("repository-runtime-xtask")
            .build()
            .context("cannot create checkpoint GitHub client")?;
        let tag = format!("repository-runtime-checkpoints-{version}");
        let release_id = resolve_release(&client, &token, &tag, version)?;
        Ok(Self {
            client,
            token,
            release_id,
        })
    }

    fn request(
        &self,
        request: reqwest::blocking::RequestBuilder,
    ) -> reqwest::blocking::RequestBuilder {
        request
            .bearer_auth(&self.token)
            .header("X-GitHub-Api-Version", API_VERSION)
    }

    fn assets(&self, wanted: &[&str]) -> Result<BTreeMap<String, Asset>> {
        let mut found = BTreeMap::new();
        let mut page = 1u32;
        loop {
            let url = format!(
                "https://api.github.com/repos/{ARTIFACT_REPOSITORY}/releases/{}/assets?per_page=100&page={page}",
                self.release_id
            );
            let response = self
                .request(self.client.get(url))
                .header(ACCEPT, ACCEPT_JSON)
                .send()
                .context("cannot list release checkpoint assets")?;
            let status = response.status();
            if !status.is_success() {
                bail!("GitHub checkpoint asset listing failed with HTTP {status}");
            }
            let values: Vec<Value> = response
                .json()
                .context("checkpoint asset listing is invalid JSON")?;
            let count = values.len();
            for value in values {
                let Some(name) = value.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if !wanted.contains(&name) {
                    continue;
                }
                let url = value
                    .get("url")
                    .and_then(Value::as_str)
                    .context("checkpoint asset API URL is missing")?;
                found.insert(
                    name.to_string(),
                    Asset {
                        url: url.to_string(),
                    },
                );
            }
            if found.len() == wanted.len() || count < 100 {
                break;
            }
            page = page
                .checked_add(1)
                .context("GitHub checkpoint pagination overflowed u32")?;
        }
        Ok(found)
    }

    fn download(&self, asset: &Asset) -> Result<Vec<u8>> {
        let response = self
            .request(self.client.get(&asset.url))
            .header(ACCEPT, ACCEPT_BINARY)
            .send()
            .context("cannot download release checkpoint asset")?;
        let status = response.status();
        if !status.is_success() {
            bail!("GitHub checkpoint download failed with HTTP {status}");
        }
        Ok(response.bytes()?.to_vec())
    }

    pub fn restore(&self, provenance: &Value, destination: &Path) -> Result<Restore> {
        let metadata_name = metadata_name(provenance)?;
        let records = self.assets(&[&metadata_name])?;
        let Some(record_asset) = records.get(&metadata_name) else {
            return Ok(Restore::Missing);
        };
        let record: Value = serde_json::from_slice(&self.download(record_asset)?)
            .context("checkpoint metadata asset is invalid JSON")?;
        if record.get("schema").and_then(Value::as_u64) != Some(1)
            || record.get("provenance") != Some(provenance)
        {
            bail!("checkpoint metadata does not match exact requested provenance");
        }
        let output = record
            .get("output")
            .and_then(Value::as_object)
            .context("checkpoint output metadata is missing")?;
        let output_sha = output
            .get("sha256")
            .and_then(Value::as_str)
            .context("checkpoint output SHA-256 is missing")?;
        let binary_name = binary_name(provenance, output_sha)?;
        let binaries = self.assets(&[&binary_name])?;
        let Some(binary_asset) = binaries.get(&binary_name) else {
            // Metadata is a durable expectation. A VM can disappear before the matching binary
            // upload; rebuild is allowed, but publish will require byte-for-byte equality.
            return Ok(Restore::Missing);
        };
        let bytes = self.download(binary_asset)?;
        validate_metadata(provenance, &record, &bytes)?;
        fs::create_dir_all(
            destination
                .parent()
                .context("checkpoint destination has no parent")?,
        )?;
        let temporary = destination.with_extension("checkpoint.tmp");
        {
            let mut file = File::create(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        fs::rename(&temporary, destination)?;
        set_executable(destination)?;
        Ok(Restore::Restored)
    }

    fn upload(&self, name: &str, content_type: &str, bytes: Vec<u8>) -> Result<()> {
        let url = format!(
            "https://uploads.github.com/repos/{ARTIFACT_REPOSITORY}/releases/{}/assets",
            self.release_id
        );
        let response = self
            .request(self.client.post(url).query(&[("name", name)]))
            .header(CONTENT_TYPE, content_type)
            .body(bytes)
            .send()
            .with_context(|| format!("cannot upload checkpoint asset {name}"))?;
        let status = response.status();
        if !status.is_success() {
            bail!("GitHub checkpoint upload for {name} failed with HTTP {status}");
        }
        Ok(())
    }

    pub fn publish(&self, provenance: &Value, output: &Path) -> Result<()> {
        let record = metadata(provenance, output)?;
        let metadata_name = metadata_name(provenance)?;
        let output_sha = record
            .pointer("/output/sha256")
            .and_then(Value::as_str)
            .context("new checkpoint output SHA-256 is missing")?;
        let binary_name = binary_name(provenance, output_sha)?;
        let bytes = fs::read(output)?;

        let existing_record = self.assets(&[&metadata_name])?;
        if let Some(asset) = existing_record.get(&metadata_name) {
            let durable: Value = serde_json::from_slice(&self.download(asset)?)
                .context("existing checkpoint metadata asset is invalid JSON")?;
            validate_metadata(provenance, &durable, &bytes)?;
        } else {
            // Metadata is uploaded first. It records the exact expected output, so a later VM
            // can safely finish a missing binary only when a rebuilt output matches exactly.
            self.upload(
                &metadata_name,
                "application/json",
                serde_json::to_vec_pretty(&record)?,
            )?;
        }

        let existing_binary = self.assets(&[&binary_name])?;
        if let Some(asset) = existing_binary.get(&binary_name) {
            let durable = self.download(asset)?;
            validate_metadata(provenance, &record, &durable)?;
        } else {
            self.upload(&binary_name, ACCEPT_BINARY, bytes)?;
        }
        Ok(())
    }
}

fn resolve_release(client: &Client, token: &str, tag: &str, version: &str) -> Result<u64> {
    let get_url = format!("https://api.github.com/repos/{ARTIFACT_REPOSITORY}/releases/tags/{tag}");
    let response = client
        .get(&get_url)
        .bearer_auth(token)
        .header("X-GitHub-Api-Version", API_VERSION)
        .header(ACCEPT, ACCEPT_JSON)
        .send()
        .context("cannot resolve durable checkpoint release")?;
    let value = if response.status() == StatusCode::NOT_FOUND {
        let create_url = format!("https://api.github.com/repos/{ARTIFACT_REPOSITORY}/releases");
        let created = client
            .post(create_url)
            .bearer_auth(token)
            .header("X-GitHub-Api-Version", API_VERSION)
            .header(ACCEPT, ACCEPT_JSON)
            .json(&json!({
                "tag_name": tag,
                "name": format!("Repository Runtime {version} build checkpoints"),
                "body": "xtask-owned immutable build checkpoints; not a product release authority",
                "draft": false,
                "prerelease": true,
            }))
            .send()
            .context("cannot create durable checkpoint release")?;
        let status = created.status();
        if !status.is_success() {
            bail!("GitHub checkpoint release creation failed with HTTP {status}");
        }
        created.json::<Value>()?
    } else {
        let status = response.status();
        if !status.is_success() {
            bail!("GitHub checkpoint release lookup failed with HTTP {status}");
        }
        response.json::<Value>()?
    };
    value
        .get("id")
        .and_then(Value::as_u64)
        .context("checkpoint release ID is missing")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provenance() -> Value {
        json!({
            "schema": 1,
            "stage": "runner",
            "source_commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "source_tree": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "contract_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "target": "x86_64-unknown-linux-gnu",
            "input_sha256": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        })
    }

    #[test]
    fn checkpoint_metadata_accepts_exact_provenance_and_output() {
        let expected = provenance();
        let bytes = b"verified-output";
        let metadata = json!({
            "schema": 1,
            "provenance": expected,
            "output": { "bytes": bytes.len(), "sha256": sha256_bytes(bytes) },
        });
        validate_metadata(&provenance(), &metadata, bytes).unwrap();
    }

    #[test]
    fn checkpoint_metadata_rejects_every_required_dimension_and_output_drift() {
        let expected = provenance();
        let bytes = b"verified-output";
        let base = json!({
            "schema": 1,
            "provenance": expected,
            "output": { "bytes": bytes.len(), "sha256": sha256_bytes(bytes) },
        });
        for dimension in [
            "source_commit",
            "source_tree",
            "contract_sha256",
            "target",
            "input_sha256",
        ] {
            let mut changed = provenance();
            changed[dimension] = Value::String(format!("wrong-{dimension}"));
            assert!(
                validate_metadata(&changed, &base, bytes).is_err(),
                "{dimension} drift was accepted"
            );
        }
        assert!(validate_metadata(&provenance(), &base, b"different-output").is_err());
    }
}
