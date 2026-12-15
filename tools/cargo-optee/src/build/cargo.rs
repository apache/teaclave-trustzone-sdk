// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

//! Cargo command construction and Cargo JSON artifact collection.

use anyhow::{Context, Result, bail};
use cargo_metadata::Message;
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::plan::ArtifactKind;

pub fn cargo_command_in(dir: &Path) -> Command {
    let mut cmd = optee_tool_common::cargo_command();
    cmd.current_dir(dir);
    cmd
}

pub fn group_cargo_command<'a>(
    workspace_root: &Path,
    subcommand: &str,
    package_names: impl IntoIterator<Item = &'a str>,
    target: &str,
    features: Option<&str>,
    env: &BTreeMap<String, OsString>,
) -> Command {
    let mut cmd = cargo_command_in(workspace_root);
    cmd.arg(subcommand);
    for package in package_names {
        cmd.arg("-p").arg(package);
    }
    cmd.arg("--target").arg(target);
    if let Some(features) = features {
        cmd.arg("--features").arg(features);
    }
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd
}

fn print_command(cmd: &Command, description: &str) {
    println!("{description}...");
    if let Some(dir) = cmd.get_current_dir() {
        println!("  cwd: {}", dir.display());
    }
    let env_keys: Vec<&str> = cmd.get_envs().filter_map(|(k, _)| k.to_str()).collect();
    if !env_keys.is_empty() {
        println!("  env keys: {}", env_keys.join(" "));
    }
    let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy()).collect();
    println!(
        "  {} {}",
        cmd.get_program().to_string_lossy(),
        args.join(" ")
    );
}

fn canonical(path: &Path) -> Result<PathBuf> {
    fs::canonicalize(path).with_context(|| format!("canonicalize {}", path.display()))
}

fn collect_cargo_artifacts<R: BufRead>(
    reader: R,
    expected_manifests: &[PathBuf],
    kind: ArtifactKind,
) -> Result<HashMap<PathBuf, Vec<PathBuf>>> {
    let mut by_canonical: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut canonical_cache: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut artifacts: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for expected in expected_manifests {
        by_canonical.insert(canonical(expected)?, expected.clone());
        artifacts.entry(expected.clone()).or_default();
    }

    let mut parse_err: Option<anyhow::Error> = None;
    for message in Message::parse_stream(reader) {
        let message = match message {
            Ok(m) => m,
            Err(e) => {
                if parse_err.is_none() {
                    parse_err = Some(anyhow::Error::new(e));
                }
                continue;
            }
        };
        match message {
            Message::CompilerMessage(msg) => {
                if let Some(rendered) = &msg.message.rendered {
                    eprint!("{rendered}");
                }
            }
            Message::TextLine(line) => eprintln!("{line}"),
            Message::CompilerArtifact(artifact) => {
                let raw_manifest = artifact.manifest_path.into_std_path_buf();
                let artifact_manifest = match canonical_cache.get(&raw_manifest) {
                    Some(c) => c.clone(),
                    None => {
                        let c = canonical(&raw_manifest)?;
                        canonical_cache.insert(raw_manifest, c.clone());
                        c
                    }
                };
                let Some(expected) = by_canonical.get(&artifact_manifest) else {
                    continue;
                };
                let target_kind: &'static str = kind.into();
                if !artifact.target.kind.iter().any(|k| k == target_kind) {
                    continue;
                }
                let Some(bucket) = artifacts.get_mut(expected) else {
                    continue;
                };
                match kind {
                    ArtifactKind::Bin => {
                        if let Some(path) = artifact.executable {
                            bucket.push(path.into_std_path_buf());
                        }
                    }
                    ArtifactKind::Cdylib => {
                        for path in artifact.filenames {
                            if path.as_str().ends_with(".so") {
                                bucket.push(path.into_std_path_buf());
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if let Some(err) = parse_err {
        return Err(err);
    }
    Ok(artifacts)
}

pub fn run_and_collect_artifacts(
    cmd: &mut Command,
    expected_manifests: &[PathBuf],
    kind: ArtifactKind,
    description: &str,
) -> Result<HashMap<PathBuf, Vec<PathBuf>>> {
    cmd.arg("--message-format=json");
    print_command(cmd, description);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::inherit());

    let mut child = cmd
        .spawn()
        .with_context(|| format!("failed to run {:?}", cmd.get_program()))?;
    let stdout = child.stdout.take().expect("stdout piped above");
    let artifacts = collect_cargo_artifacts(BufReader::new(stdout), expected_manifests, kind);
    let status = child.wait().context("failed to wait for cargo build")?;
    if !status.success() {
        bail!("build failed with exit code: {:?}", status.code());
    }
    artifacts
}

pub fn unique_cargo_artifact(
    mut artifacts: Vec<PathBuf>,
    manifest: &Path,
    kind: ArtifactKind,
) -> Result<PathBuf> {
    artifacts.sort();
    artifacts.dedup();
    match artifacts.len() {
        1 => Ok(artifacts[0].clone()),
        0 => bail!(
            "Cargo produced no {:?} artifact for {}",
            kind,
            manifest.display()
        ),
        _ => bail!(
            "Cargo produced multiple {:?} artifacts for {}: {:?}. Use a single bin/cdylib target.",
            kind,
            manifest.display(),
            artifacts
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn args(cmd: &Command) -> Vec<String> {
        cmd.get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    fn has_pair(args: &[String], key: &str, value: &str) -> bool {
        args.windows(2)
            .any(|pair| pair[0] == key && pair[1] == value)
    }

    /// Guarantee: cargo_command_in sets the command working directory.
    #[test]
    fn cargo_command_in_sets_working_directory() {
        let cmd = cargo_command_in(Path::new("/workspace"));
        assert_eq!(cmd.get_current_dir(), Some(Path::new("/workspace")));
    }

    /// Guarantee: group_cargo_command passes package selection, target, features, and env.
    #[test]
    fn group_cargo_command_passes_group_configuration() {
        let env = BTreeMap::from([("TA_DEV_KIT_DIR".to_string(), OsString::from("/kit"))]);
        let cmd = group_cargo_command(
            Path::new("/workspace"),
            "build",
            ["app"],
            "aarch64-unknown-linux-gnu",
            Some("std"),
            &env,
        );
        assert_eq!(cmd.get_current_dir(), Some(Path::new("/workspace")));
        let args = args(&cmd);
        assert!(has_pair(&args, "build", "-p"));
        assert!(has_pair(&args, "-p", "app"));
        assert!(has_pair(&args, "--target", "aarch64-unknown-linux-gnu"));
        assert!(has_pair(&args, "--features", "std"));
        let kit = cmd
            .get_envs()
            .find(|(key, _)| key.to_str() == Some("TA_DEV_KIT_DIR"))
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned());
        assert_eq!(kit.as_deref(), Some("/kit"));
    }

    /// Guarantee: unique_cargo_artifact deduplicates identical paths and returns the single artifact.
    #[test]
    fn unique_cargo_artifact_deduplicates_single_artifact() {
        let manifest = Path::new("/workspace/Cargo.toml");
        let artifact = PathBuf::from("/out/app");
        let result = unique_cargo_artifact(
            vec![artifact.clone(), artifact.clone()],
            manifest,
            ArtifactKind::Bin,
        )
        .unwrap();
        assert_eq!(result, artifact);
    }

    /// Guarantee: unique_cargo_artifact rejects a missing artifact.
    #[test]
    fn unique_cargo_artifact_rejects_missing_artifact() {
        let err = unique_cargo_artifact(
            Vec::new(),
            Path::new("/workspace/Cargo.toml"),
            ArtifactKind::Bin,
        )
        .unwrap_err();
        assert!(err.to_string().contains("Cargo produced no Bin artifact"));
    }

    /// Guarantee: unique_cargo_artifact rejects multiple distinct artifacts.
    #[test]
    fn unique_cargo_artifact_rejects_multiple_artifacts() {
        let err = unique_cargo_artifact(
            vec![PathBuf::from("/out/a"), PathBuf::from("/out/b")],
            Path::new("/workspace/Cargo.toml"),
            ArtifactKind::Bin,
        )
        .unwrap_err();
        assert!(err.to_string().contains("Cargo produced multiple"));
    }

    fn artifact_message(
        manifest: &Path,
        kind: &str,
        executable: Option<&str>,
        filenames: &[&str],
    ) -> String {
        let target = serde_json::json!({
            "name": "app",
            "kind": [kind],
            "src_path": "/workspace/app/src/main.rs"
        });
        let executable = executable
            .map(serde_json::Value::from)
            .unwrap_or(serde_json::Value::Null);
        serde_json::json!({
            "reason": "compiler-artifact",
            "package_id": "path+file:///workspace/app#0.1.0",
            "manifest_path": manifest,
            "target": target,
            "profile": {
                "opt_level": "3",
                "debug_assertions": false,
                "overflow_checks": false,
                "test": false
            },
            "features": [],
            "filenames": filenames,
            "executable": executable,
            "fresh": false
        })
        .to_string()
    }

    /// Guarantee: collect_cargo_artifacts keeps only bin executables matching expected manifests.
    #[test]
    fn collect_cargo_artifacts_selects_bin_executables() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("Cargo.toml");
        fs::write(&manifest, "").unwrap();
        let lines = [
            artifact_message(&manifest, "bin", Some("/out/app"), &["/out/app"]),
            artifact_message(&manifest, "cdylib", None, &["/out/libapp.so"]),
        ]
        .join("\n");
        let artifacts = collect_cargo_artifacts(
            Cursor::new(lines),
            std::slice::from_ref(&manifest),
            ArtifactKind::Bin,
        )
        .unwrap();
        assert_eq!(artifacts[&manifest], vec![PathBuf::from("/out/app")]);
    }

    /// Guarantee: collect_cargo_artifacts keeps only .so outputs for cdylib artifacts.
    #[test]
    fn collect_cargo_artifacts_selects_cdylib_shared_libraries() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("Cargo.toml");
        fs::write(&manifest, "").unwrap();
        let lines = artifact_message(
            &manifest,
            "cdylib",
            None,
            &["/out/libapp.so", "/out/libapp.rlib"],
        );
        let artifacts = collect_cargo_artifacts(
            Cursor::new(lines),
            std::slice::from_ref(&manifest),
            ArtifactKind::Cdylib,
        )
        .unwrap();
        assert_eq!(artifacts[&manifest], vec![PathBuf::from("/out/libapp.so")]);
    }
}
