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

//! Per-package build configuration resolution.

use anyhow::{Result, anyhow};
use optee_tool_common::Arch;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::metadata::{MetadataConfig, extract_build_config};
use super::workspace::PackageInfo;
use super::{GroupConfig, Member, Mode, Options, Shape};

#[derive(Debug)]
pub struct ResolvedMember {
    pub config: GroupConfig,
    pub member: Member,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn target_and_default_prefix(arch: Arch, std_ta: bool) -> (&'static str, &'static str) {
    match (arch, std_ta) {
        (Arch::Arm, true) => ("arm-unknown-optee", "arm-linux-gnueabihf-"),
        (Arch::Aarch64, true) => ("aarch64-unknown-optee", "aarch64-linux-gnu-"),
        (Arch::Arm, false) => ("arm-unknown-linux-gnueabihf", "arm-linux-gnueabihf-"),
        (Arch::Aarch64, false) => ("aarch64-unknown-linux-gnu", "aarch64-linux-gnu-"),
    }
}

fn resolve_target(arch: Arch, std_ta: bool) -> (String, String) {
    let (target, default_prefix) = target_and_default_prefix(arch, std_ta);
    let prefix = std::env::var("CROSS_COMPILE").unwrap_or_else(|_| default_prefix.to_string());
    (target.to_string(), prefix)
}

pub fn resolve_member(
    info: &PackageInfo,
    shape: Shape,
    mode: &Mode,
    options: &Options,
) -> Result<ResolvedMember> {
    let shape_key: &'static str = shape.into();
    let meta = info
        .metadata
        .get("optee")
        .and_then(|o| o.get(shape_key))
        .map(extract_build_config)
        .transpose()?
        .unwrap_or_default();
    let MetadataConfig {
        arch: meta_arch,
        std: meta_std,
        ta_dev_kit_dir,
        optee_client_export,
        signing_key,
        env: meta_env,
    } = meta;

    let arch = options.arch.or(meta_arch).unwrap_or(Arch::Aarch64);
    let ta_dev_kit_dir = ta_dev_kit_dir.and_then(|path| path.resolve(arch));
    let optee_client_export = optee_client_export.and_then(|path| path.resolve(arch));
    let std_mode = shape == Shape::Ta && options.std.unwrap_or(meta_std);
    let mut member_env = meta_env;
    member_env.extend(options.env.iter().cloned());

    let (target, cross_prefix) = resolve_target(arch, std_mode);

    let required_dir = match shape {
        Shape::Ta => options
            .ta_dev_kit_dir
            .clone()
            .or(ta_dev_kit_dir)
            .or_else(|| env_path("TA_DEV_KIT_DIR")),
        Shape::Ca | Shape::Plugin => options
            .optee_client_export
            .clone()
            .or(optee_client_export)
            .or_else(|| env_path("OPTEE_CLIENT_EXPORT")),
    }
    .ok_or_else(|| required_dir_error(shape))?;

    let ta_signing_key = (shape == Shape::Ta && !mode.is_lint()).then(|| {
        options
            .ta_signing_key
            .clone()
            .or(signing_key)
            .or_else(|| env_path("TA_SIGN_KEY"))
            .unwrap_or_else(|| required_dir.join("keys").join("default_ta.pem"))
    });

    let mut features = options.features.clone();
    if std_mode && info.has_std_feature {
        features.insert("std".to_string());
    }
    let env = effective_env(shape, std_mode, &required_dir, &cross_prefix, &member_env);
    Ok(ResolvedMember {
        config: GroupConfig {
            arch,
            std: std_mode,
            target,
            cross_prefix,
            no_default_features: options.no_default_features,
            features,
            env,
        },
        member: Member {
            package_name: info.name.clone(),
            manifest_dir: info.manifest_dir.clone(),
            ta_signing_key,
        },
    })
}

fn required_rustflags(mut rustflags: String, std_mode: bool) -> String {
    fn has_flag(tokens: &[&str], group: &str, value: &str) -> bool {
        tokens
            .iter()
            .any(|token| token.strip_prefix(group) == Some(value))
            || tokens
                .windows(2)
                .any(|pair| pair[0] == group && pair[1] == value)
    }

    let tokens: Vec<&str> = rustflags
        .split(' ')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    let panic_abort = !has_flag(&tokens, "-C", "panic=abort");
    let unstable_options = std_mode && !has_flag(&tokens, "-Z", "unstable-options");
    if panic_abort {
        rustflags.push_str(" -C panic=abort");
    }
    if unstable_options {
        rustflags.push_str(" -Z unstable-options");
    }
    rustflags
}

fn effective_env(
    shape: Shape,
    std_mode: bool,
    required_dir: &Path,
    cross_prefix: &str,
    member_env: &[(String, String)],
) -> BTreeMap<String, OsString> {
    let mut env: BTreeMap<String, OsString> = member_env
        .iter()
        .map(|(k, v)| (k.clone(), v.clone().into()))
        .collect();
    env.insert("CROSS_COMPILE".to_string(), cross_prefix.to_string().into());
    match shape {
        Shape::Ta => {
            if !member_env.iter().any(|(key, _)| key == "RUSTFLAGS") {
                let rustflags = std::env::var("RUSTFLAGS").unwrap_or_default();
                env.insert(
                    "RUSTFLAGS".to_string(),
                    required_rustflags(rustflags, std_mode).into(),
                );
            }
            env.insert(
                "TA_DEV_KIT_DIR".to_string(),
                required_dir.as_os_str().to_os_string(),
            );
        }
        Shape::Ca | Shape::Plugin => {
            env.insert(
                "OPTEE_CLIENT_EXPORT".to_string(),
                required_dir.as_os_str().to_os_string(),
            );
        }
    }
    env
}

fn required_dir_error(shape: Shape) -> anyhow::Error {
    match shape {
        Shape::Ta => anyhow!(
            "ta-dev-kit-dir is MANDATORY but not configured.\n\
             Please set it via:\n\
             1. Command line: --ta-dev-kit-dir <path>\n\
             2. Cargo.toml metadata: [package.metadata.optee.ta] section\n\
             3. Environment variable: TA_DEV_KIT_DIR"
        ),
        Shape::Ca | Shape::Plugin => anyhow!(
            "optee-client-export is MANDATORY but not configured.\n\
             Please set it via:\n\
             1. Command line: --optee-client-export <path>\n\
             2. Cargo.toml metadata: [package.metadata.optee.ca] or [package.metadata.optee.plugin] section\n\
             3. Environment variable: OPTEE_CLIENT_EXPORT"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeSet;

    fn package(name: &str, metadata: serde_json::Value) -> PackageInfo {
        PackageInfo {
            name: name.into(),
            manifest_dir: PathBuf::from("/workspace").join(name),
            metadata,
            has_bin: true,
            has_cdylib: false,
            has_std_feature: false,
        }
    }

    /// Guarantee: target mapping selects OP-TEE custom targets only for std TAs.
    #[test]
    fn target_mapping_matches_arch_and_std_mode() {
        assert_eq!(
            target_and_default_prefix(Arch::Aarch64, false),
            ("aarch64-unknown-linux-gnu", "aarch64-linux-gnu-")
        );
        assert_eq!(
            target_and_default_prefix(Arch::Aarch64, true),
            ("aarch64-unknown-optee", "aarch64-linux-gnu-")
        );
        assert_eq!(
            target_and_default_prefix(Arch::Arm, false),
            ("arm-unknown-linux-gnueabihf", "arm-linux-gnueabihf-")
        );
        assert_eq!(
            target_and_default_prefix(Arch::Arm, true),
            ("arm-unknown-optee", "arm-linux-gnueabihf-")
        );
    }

    /// Guarantee: CLI feature flags merge with std into a sorted set and preserve --no-default-features.
    #[test]
    fn resolve_member_applies_cli_feature_flags() {
        let mut info = package("ta", json!({ "optee": { "ta": { "std": true } } }));
        info.has_std_feature = true;
        let options = Options {
            ta_dev_kit_dir: Some("/kit".into()),
            features: BTreeSet::from(["foo".to_string(), "bar".to_string()]),
            no_default_features: true,
            ..Default::default()
        };
        let resolved = resolve_member(&info, Shape::Ta, &Mode::Lint, &options).unwrap();
        assert_eq!(
            resolved.config.features,
            BTreeSet::from(["bar".to_string(), "foo".to_string(), "std".to_string()])
        );
        assert!(resolved.config.no_default_features);
    }

    /// Guarantee: metadata path maps use the final arch after CLI arch overrides.
    #[test]
    fn resolve_member_uses_final_arch_for_metadata_paths() {
        let info = package(
            "ta",
            json!({
                "optee": {
                    "ta": {
                        "arch": "aarch64",
                        "ta-dev-kit-dir": {
                            "aarch64": "/kit/aarch64",
                            "arm": "/kit/arm"
                        }
                    }
                }
            }),
        );
        let options = Options {
            arch: Some(Arch::Arm),
            ..Default::default()
        };
        let resolved = resolve_member(&info, Shape::Ta, &Mode::Lint, &options).unwrap();
        assert_eq!(resolved.config.arch, Arch::Arm);
        assert_eq!(resolved.config.target, "arm-unknown-linux-gnueabihf");
        assert_eq!(
            resolved.config.env["TA_DEV_KIT_DIR"],
            OsString::from("/kit/arm")
        );
    }

    /// Guarantee: no explicit arch defaults to aarch64 when selecting metadata path map entries.
    #[test]
    fn resolve_member_defaults_arch_and_uses_metadata_path() {
        let info = package(
            "ta",
            json!({
                "optee": {
                    "ta": {
                        "ta-dev-kit-dir": {
                            "aarch64": "/kit/aarch64",
                            "arm": "/kit/arm"
                        }
                    }
                }
            }),
        );
        let resolved = resolve_member(&info, Shape::Ta, &Mode::Lint, &Options::default()).unwrap();
        assert_eq!(resolved.config.arch, Arch::Aarch64);
        assert_eq!(
            resolved.config.env["TA_DEV_KIT_DIR"],
            OsString::from("/kit/aarch64")
        );
    }

    /// Guarantee: std mode uses the custom std triple and enables --features std only when the package defines it.
    #[test]
    fn resolve_member_enables_std_feature_only_when_defined() {
        let mut info = package("ta", json!({ "optee": { "ta": { "std": true } } }));
        info.has_std_feature = true;
        let options = Options {
            ta_dev_kit_dir: Some("/kit".into()),
            ..Default::default()
        };
        let resolved = resolve_member(&info, Shape::Ta, &Mode::Lint, &options).unwrap();
        assert!(resolved.config.std);
        assert_eq!(
            resolved.config.features,
            BTreeSet::from(["std".to_string()])
        );
        assert_eq!(resolved.config.target, "aarch64-unknown-optee");

        info.has_std_feature = false;
        let resolved = resolve_member(&info, Shape::Ta, &Mode::Lint, &options).unwrap();
        assert!(resolved.config.std);
        assert!(resolved.config.features.is_empty());
    }

    /// Guarantee: CLI required dir overrides metadata while metadata signing key remains available.
    #[test]
    fn resolve_member_uses_cli_required_dir_before_metadata() {
        let info = package(
            "ta",
            json!({
                "optee": {
                    "ta": {
                        "ta-dev-kit-dir": "/meta-kit",
                        "signing-key": "/meta-key.pem"
                    }
                }
            }),
        );
        let options = Options {
            ta_dev_kit_dir: Some("/cli-kit".into()),
            ..Default::default()
        };
        let resolved = resolve_member(&info, Shape::Ta, &Mode::Build, &options).unwrap();
        assert_eq!(
            resolved.config.env["TA_DEV_KIT_DIR"],
            OsString::from("/cli-kit")
        );
        assert_eq!(
            resolved.member.ta_signing_key,
            Some(PathBuf::from("/meta-key.pem"))
        );
    }

    /// Guarantee: CA resolution exports only OPTEE_CLIENT_EXPORT and does not inject TA env or RUSTFLAGS.
    #[test]
    fn resolve_member_ca_sets_only_client_export() {
        let info = package("ca", serde_json::Value::Null);
        let options = Options {
            optee_client_export: Some("/client".into()),
            ..Default::default()
        };
        let resolved = resolve_member(&info, Shape::Ca, &Mode::Lint, &options).unwrap();
        assert_eq!(
            resolved.config.env["OPTEE_CLIENT_EXPORT"],
            OsString::from("/client")
        );
        assert!(!resolved.config.env.contains_key("TA_DEV_KIT_DIR"));
        assert!(!resolved.config.env.contains_key("RUSTFLAGS"));
    }

    /// Guarantee: TA env preserves member RUSTFLAGS while forcibly overriding kit dir and CROSS_COMPILE.
    #[test]
    fn effective_env_ta_keeps_member_rustflags_and_forces_kit_dir() {
        let env = effective_env(
            Shape::Ta,
            true,
            Path::new("/devkit"),
            "aarch64-linux-gnu-",
            &[
                ("RUSTFLAGS".into(), "-C panic=abort".into()),
                ("TA_DEV_KIT_DIR".into(), "/ignored".into()),
                ("CUSTOM".into(), "1".into()),
            ],
        );
        assert_eq!(env["RUSTFLAGS"], OsString::from("-C panic=abort"));
        assert_eq!(env["TA_DEV_KIT_DIR"], OsString::from("/devkit"));
        assert_eq!(env["CROSS_COMPILE"], OsString::from("aarch64-linux-gnu-"));
        assert_eq!(env["CUSTOM"], OsString::from("1"));
    }

    /// Guarantee: required TA RUSTFLAGS are appended once and existing flags are not duplicated.
    #[test]
    fn required_rustflags_appends_missing_flags_once() {
        assert_eq!(required_rustflags(String::new(), false), " -C panic=abort");
        assert_eq!(
            required_rustflags(String::new(), true),
            " -C panic=abort -Z unstable-options"
        );
        assert_eq!(
            required_rustflags("-Cpanic=abort -Zunstable-options".into(), true),
            "-Cpanic=abort -Zunstable-options"
        );
        assert_eq!(
            required_rustflags("-C panic=abort".into(), true),
            "-C panic=abort -Z unstable-options"
        );
    }

    /// Guarantee: missing required dir errors point to the CLI flag, metadata, and environment source.
    #[test]
    fn required_dir_error_names_expected_source() {
        let err = required_dir_error(Shape::Ta).to_string();
        assert!(err.contains("ta-dev-kit-dir"));
        assert!(err.contains("TA_DEV_KIT_DIR"));
        let err = required_dir_error(Shape::Ca).to_string();
        assert!(err.contains("optee-client-export"));
        assert!(err.contains("OPTEE_CLIENT_EXPORT"));
    }
}
