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

//! Cargo command setup and artifact collection helpers.

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

use crate::plan::{ArtifactKind, Group, Member};

use super::cargo::{group_cargo_command, run_and_collect_artifacts, unique_cargo_artifact};

const AARCH64_TARGET_JSON: &str = include_str!("../../aarch64-unknown-optee.json");
const ARM_TARGET_JSON: &str = include_str!("../../arm-unknown-optee.json");

pub fn manifest(member: &Member) -> PathBuf {
    member.manifest_dir.join("Cargo.toml")
}

pub fn run_streaming_command(cmd: &mut Command, name: &str) -> Result<()> {
    let status = cmd
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("failed to run {name}"))?;
    if !status.success() {
        bail!("{name} failed with exit code: {:?}", status.code());
    }
    Ok(())
}

pub fn setup_group_command(
    group: &Group,
    command: &str,
    workspace_root: &Path,
) -> Result<(Command, Option<TempDir>)> {
    let temp_dir = if group.config.std {
        Some(setup_custom_targets()?)
    } else {
        None
    };
    let features = group
        .config
        .features
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(",");
    let mut cmd = group_cargo_command(
        workspace_root,
        command,
        group.members.iter().map(|m| m.package_name.as_str()),
        &group.config.target,
        (!features.is_empty()).then_some(features.as_str()),
        &group.config.env,
    );
    if group.config.no_default_features {
        cmd.arg("--no-default-features");
    }
    if let Some(dir) = &temp_dir {
        cmd.arg("-Z").arg("build-std=std,panic_abort");
        cmd.arg("-Z").arg("json-target-spec");
        cmd.env("RUST_TARGET_PATH", dir.path());
    }
    Ok((cmd, temp_dir))
}

fn setup_custom_targets() -> Result<TempDir> {
    let dir = TempDir::new()?;
    fs::write(
        dir.path().join("aarch64-unknown-optee.json"),
        AARCH64_TARGET_JSON,
    )?;
    fs::write(dir.path().join("arm-unknown-optee.json"), ARM_TARGET_JSON)?;
    Ok(dir)
}

pub fn collect_group_artifacts(
    cmd: &mut Command,
    manifests: &[PathBuf],
    kind: ArtifactKind,
    description: &str,
) -> Result<Vec<PathBuf>> {
    let mut by_manifest = run_and_collect_artifacts(cmd, manifests, kind, description)?;
    manifests
        .iter()
        .map(|manifest| {
            unique_cargo_artifact(
                by_manifest
                    .remove(manifest)
                    .expect("artifact map contains every expected manifest"),
                manifest,
                kind,
            )
        })
        .collect()
}

pub fn build_command(
    group: &Group,
    workspace_root: &Path,
    profile: &str,
) -> Result<(Command, Option<TempDir>)> {
    let (mut cmd, temp_dir) = setup_group_command(group, "build", workspace_root)?;
    cmd.arg("--profile").arg(profile);
    cmd.arg("--config").arg(format!(
        "target.{}.linker=\"{}gcc\"",
        group.config.target, group.config.cross_prefix
    ));
    Ok((cmd, temp_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::GroupConfig;
    use optee_tool_common::Arch;
    use std::collections::{BTreeMap, BTreeSet};
    use std::ffi::OsString;

    fn group(std: bool) -> Group {
        Group {
            config: GroupConfig {
                arch: Arch::Aarch64,
                std,
                target: "aarch64-unknown-linux-gnu".into(),
                cross_prefix: "aarch64-linux-gnu-".into(),
                no_default_features: false,
                features: BTreeSet::from(["std".to_string()]),
                env: BTreeMap::from([("TA_DEV_KIT_DIR".to_string(), OsString::from("/kit"))]),
            },
            members: vec![Member {
                package_name: "app".into(),
                manifest_dir: PathBuf::from("/workspace/app"),
                ta_signing_key: None,
            }],
        }
    }

    fn args(cmd: &Command) -> Vec<String> {
        cmd.get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    fn has_pair(args: &[String], key: &str, value: &str) -> bool {
        args.windows(2)
            .any(|pair| pair[0] == key && pair[1] == value)
    }

    /// Guarantee: manifest resolves Cargo.toml under the member manifest directory.
    #[test]
    fn manifest_uses_member_manifest_dir() {
        let member = Member {
            package_name: "app".into(),
            manifest_dir: PathBuf::from("/workspace/app"),
            ta_signing_key: None,
        };
        assert_eq!(
            manifest(&member),
            PathBuf::from("/workspace/app/Cargo.toml")
        );
    }

    /// Guarantee: a non-std group command carries packages, target, features, and group env.
    #[test]
    fn setup_group_command_passes_group_configuration() {
        let (cmd, temp_dir) =
            setup_group_command(&group(false), "build", Path::new("/workspace")).unwrap();
        assert!(temp_dir.is_none());
        assert_eq!(cmd.get_current_dir(), Some(Path::new("/workspace")));
        let args = args(&cmd);
        assert!(has_pair(&args, "build", "-p"));
        assert!(has_pair(&args, "--target", "aarch64-unknown-linux-gnu"));
        assert!(has_pair(&args, "--features", "std"));
        let kit = cmd
            .get_envs()
            .find(|(key, _)| key.to_str() == Some("TA_DEV_KIT_DIR"))
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned());
        assert_eq!(kit.as_deref(), Some("/kit"));
    }

    /// Guarantee: empty feature lists do not add a --features argument.
    #[test]
    fn setup_group_command_omits_empty_features() {
        let mut group = group(false);
        group.config.features.clear();
        let (cmd, _temp_dir) =
            setup_group_command(&group, "build", Path::new("/workspace")).unwrap();
        let args = args(&cmd);
        assert!(!args.iter().any(|arg| arg == "--features"));
    }

    /// Guarantee: a group with no_default_features set passes --no-default-features.
    #[test]
    fn setup_group_command_passes_no_default_features() {
        let mut group = group(false);
        group.config.no_default_features = true;
        let (cmd, _temp_dir) =
            setup_group_command(&group, "build", Path::new("/workspace")).unwrap();
        let args = args(&cmd);
        assert!(args.iter().any(|arg| arg == "--no-default-features"));
    }

    /// Guarantee: a std group command enables build-std, custom target JSONs, and RUST_TARGET_PATH.
    #[test]
    fn setup_group_command_enables_std_targets() {
        let (cmd, temp_dir) =
            setup_group_command(&group(true), "clippy", Path::new("/workspace")).unwrap();
        let temp_dir = temp_dir.expect("std build creates custom target dir");
        assert!(temp_dir.path().join("aarch64-unknown-optee.json").is_file());
        assert!(temp_dir.path().join("arm-unknown-optee.json").is_file());
        let args = args(&cmd);
        assert!(has_pair(&args, "-Z", "build-std=std,panic_abort"));
        assert!(has_pair(&args, "-Z", "json-target-spec"));
        let rust_target_path = cmd
            .get_envs()
            .find(|(key, _)| key.to_str() == Some("RUST_TARGET_PATH"))
            .and_then(|(_, value)| value)
            .map(PathBuf::from);
        assert_eq!(rust_target_path, Some(temp_dir.path().to_path_buf()));
    }

    /// Guarantee: run_streaming_command succeeds for a zero exit status.
    #[test]
    fn run_streaming_command_succeeds_on_success() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "exit 0"]);
        run_streaming_command(&mut cmd, "sh").unwrap();
    }

    /// Guarantee: run_streaming_command reports non-zero exit status with the command name.
    #[test]
    fn run_streaming_command_reports_failure() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "exit 1"]);
        let err = run_streaming_command(&mut cmd, "sh").unwrap_err();
        assert!(
            err.to_string()
                .contains("sh failed with exit code: Some(1)")
        );
    }

    /// Guarantee: build commands carry the requested profile and target linker configuration.
    #[test]
    fn build_command_sets_profile_and_linker() {
        let (cmd, _temp_dir) =
            build_command(&group(false), Path::new("/workspace"), "dev").unwrap();
        let args = args(&cmd);
        assert!(has_pair(&args, "--profile", "dev"));
        assert!(has_pair(
            &args,
            "--config",
            "target.aarch64-unknown-linux-gnu.linker=\"aarch64-linux-gnu-gcc\""
        ));
    }
}
