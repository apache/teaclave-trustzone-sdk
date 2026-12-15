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

//! Cargo workspace discovery.

use anyhow::{Result, anyhow};
use cargo_metadata::{MetadataCommand, Package};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct PackageInfo {
    pub name: String,
    pub manifest_dir: PathBuf,
    pub metadata: Value,
    pub has_bin: bool,
    pub has_cdylib: bool,
    pub has_std_feature: bool,
}

impl PackageInfo {
    fn from_package(pkg: &Package) -> Self {
        let manifest_path = pkg.manifest_path.clone().into_std_path_buf();
        let manifest_dir = manifest_path
            .parent()
            .expect("cargo metadata manifest path has a parent")
            .to_path_buf();
        let has_target = |kind: &str| pkg.targets.iter().any(|t| t.kind.iter().any(|k| k == kind));
        PackageInfo {
            name: pkg.name.clone(),
            manifest_dir,
            metadata: pkg.metadata.clone(),
            has_bin: has_target("bin"),
            has_cdylib: has_target("cdylib"),
            has_std_feature: pkg.features.contains_key("std"),
        }
    }
}

pub struct Workspace {
    pub root: PathBuf,
    pub packages: Vec<PackageInfo>,
    pub default_packages: Vec<String>,
}

impl Workspace {
    pub fn load(manifest_path: Option<&Path>) -> Result<Self> {
        let mut metadata_cmd = MetadataCommand::new();
        if let Some(manifest) = manifest_path {
            metadata_cmd.manifest_path(manifest);
        }
        let metadata = metadata_cmd
            .exec()
            .map_err(|e| anyhow!("failed to query cargo metadata: {e}"))?;
        let packages = metadata
            .workspace_packages()
            .into_iter()
            .map(PackageInfo::from_package)
            .collect();
        let default_packages = metadata
            .workspace_default_packages()
            .into_iter()
            .map(|pkg| pkg.name.clone())
            .collect();
        Ok(Self {
            root: metadata.workspace_root.into_std_path_buf(),
            packages,
            default_packages,
        })
    }
}

#[cfg(test)]
pub fn temp_workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("app/src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"app\"]\n",
    )
    .unwrap();
    std::fs::write(
        root.join("app/Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[features]\nstd = []\n",
    )
    .unwrap();
    std::fs::write(root.join("app/src/main.rs"), "fn main() {}\n").unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: workspace loading exposes root, default members, target kinds, and std feature detection.
    #[test]
    fn loads_workspace_packages_and_defaults() {
        let dir = temp_workspace();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let workspace = Workspace::load(Some(&root.join("Cargo.toml"))).unwrap();
        assert_eq!(workspace.root, root);
        assert_eq!(workspace.default_packages, vec!["app".to_string()]);
        assert_eq!(workspace.packages.len(), 1);
        let package = &workspace.packages[0];
        assert_eq!(package.name, "app");
        assert_eq!(package.manifest_dir, root.join("app"));
        assert!(package.has_bin);
        assert!(!package.has_cdylib);
        assert!(package.has_std_feature);
    }
}
