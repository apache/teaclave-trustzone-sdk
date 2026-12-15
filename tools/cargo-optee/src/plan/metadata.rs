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

//! Cargo package metadata parsing.

use anyhow::{Result, anyhow};
use optee_tool_common::Arch;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::cli::parse_env_var;

#[derive(Debug, Default)]
pub struct MetadataConfig {
    pub arch: Option<Arch>,
    pub std: bool,
    pub ta_dev_kit_dir: Option<ArchPath>,
    pub optee_client_export: Option<ArchPath>,
    pub signing_key: Option<PathBuf>,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum ArchPath {
    Path(PathBuf),
    PerArch(BTreeMap<String, PathBuf>),
}

impl ArchPath {
    pub fn resolve(self, arch: Arch) -> Option<PathBuf> {
        match self {
            ArchPath::Path(path) => Some(path),
            ArchPath::PerArch(paths) => paths.get(&arch.to_string()).cloned(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
struct RawMetadataConfig {
    arch: Option<String>,
    std: bool,
    ta_dev_kit_dir: Option<ArchPath>,
    optee_client_export: Option<ArchPath>,
    signing_key: Option<PathBuf>,
    env: Vec<String>,
}

pub fn extract_build_config(component_metadata: &Value) -> Result<MetadataConfig> {
    let RawMetadataConfig {
        arch,
        std,
        ta_dev_kit_dir,
        optee_client_export,
        signing_key,
        env,
    } = RawMetadataConfig::deserialize(component_metadata)
        .map_err(|e| anyhow!("invalid metadata: {e}"))?;
    let arch = arch
        .map(|s| {
            s.parse::<Arch>()
                .map_err(|e| anyhow!("invalid metadata arch {s:?}: {e}"))
        })
        .transpose()?;
    let env = env
        .into_iter()
        .filter_map(|raw| match parse_env_var(&raw) {
            Ok(pair) => Some(pair),
            Err(message) => {
                eprintln!("Warning: {message}");
                None
            }
        })
        .collect();
    Ok(MetadataConfig {
        arch,
        std,
        ta_dev_kit_dir,
        optee_client_export,
        signing_key,
        env,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Guarantee: missing `std` in metadata is false (no-std).
    #[test]
    fn std_defaults_false() {
        let cfg = extract_build_config(&json!({})).unwrap();
        assert!(!cfg.std);
    }

    /// Guarantee: a non-boolean `std` value is an error, not a silent
    /// `false` that keeps `--no-std`.
    #[test]
    fn std_rejects_non_bool() {
        let err = extract_build_config(&json!({ "std": 1 })).unwrap_err();
        assert!(err.to_string().contains("boolean"));
    }

    /// Guarantee: arch, plain/per-arch paths, signing key, and env entries parse into typed config.
    #[test]
    fn parses_arch_paths_and_env() {
        let cfg = extract_build_config(&json!({
            "arch": "arm",
            "std": true,
            "ta-dev-kit-dir": { "aarch64": "/kit/aarch64", "arm": "/kit/arm" },
            "optee-client-export": "/client",
            "signing-key": "/key.pem",
            "env": ["A=1", "B=2=3"]
        }))
        .unwrap();
        assert_eq!(cfg.arch, Some(Arch::Arm));
        assert!(cfg.std);
        assert_eq!(
            cfg.ta_dev_kit_dir.unwrap().resolve(Arch::Arm),
            Some(PathBuf::from("/kit/arm"))
        );
        assert_eq!(
            cfg.optee_client_export.unwrap().resolve(Arch::Aarch64),
            Some(PathBuf::from("/client"))
        );
        assert_eq!(cfg.signing_key, Some(PathBuf::from("/key.pem")));
        assert_eq!(
            cfg.env,
            vec![
                ("A".to_string(), "1".to_string()),
                ("B".to_string(), "2=3".to_string())
            ]
        );
    }

    /// Guarantee: an invalid metadata arch fails with an explicit error.
    #[test]
    fn invalid_arch_is_reported() {
        let err = extract_build_config(&json!({ "arch": "mips" })).unwrap_err();
        assert!(err.to_string().contains("invalid metadata arch"));
    }

    /// Guarantee: ArchPath resolves a plain path for any arch and per-arch maps by arch name.
    #[test]
    fn arch_path_resolves_plain_and_per_arch() {
        let plain = ArchPath::Path(PathBuf::from("/kit"));
        assert_eq!(plain.resolve(Arch::Arm), Some(PathBuf::from("/kit")));

        let per_arch = ArchPath::PerArch(BTreeMap::from([
            ("aarch64".to_string(), PathBuf::from("/kit/aarch64")),
            ("arm".to_string(), PathBuf::from("/kit/arm")),
        ]));
        assert_eq!(per_arch.resolve(Arch::Arm), Some(PathBuf::from("/kit/arm")));
    }

    /// Guarantee: a per-arch path map missing the selected arch falls back to None.
    #[test]
    fn missing_per_arch_path_resolves_to_none() {
        let cfg = extract_build_config(&json!({
            "ta-dev-kit-dir": { "arm": "/kit/arm" }
        }))
        .unwrap();
        assert_eq!(cfg.ta_dev_kit_dir.unwrap().resolve(Arch::Aarch64), None);
    }
}
