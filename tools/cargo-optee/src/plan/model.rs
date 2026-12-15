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

//! Public plan data model.

use optee_tool_common::Arch;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::Display, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum ArtifactKind {
    Bin,
    Cdylib,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::Display, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum Shape {
    Ta,
    Ca,
    Plugin,
}

impl Shape {
    pub fn artifact_kind(self) -> ArtifactKind {
        match self {
            Shape::Plugin => ArtifactKind::Cdylib,
            Shape::Ta | Shape::Ca => ArtifactKind::Bin,
        }
    }
}

#[derive(Debug, Clone, strum::Display)]
#[strum(serialize_all = "lowercase")]
pub enum Mode {
    Build,
    Install { target_dir: PathBuf },
    Lint,
}

impl Mode {
    pub fn is_lint(&self) -> bool {
        matches!(self, Mode::Lint)
    }

    pub fn install_dir(&self) -> Option<&Path> {
        match self {
            Mode::Install { target_dir } => Some(target_dir),
            _ => None,
        }
    }
}

pub struct Options {
    pub manifest_path: Option<PathBuf>,
    pub arch: Option<Arch>,
    pub profile: String,
    pub env: Vec<(String, String)>,
    pub no_default_features: bool,
    pub features: BTreeSet<String>,
    pub packages: Vec<String>,
    pub workspace: bool,
    pub exclude: Vec<String>,
    pub std: Option<bool>,
    pub ta_dev_kit_dir: Option<PathBuf>,
    pub optee_client_export: Option<PathBuf>,
    pub ta_signing_key: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            manifest_path: None,
            arch: None,
            profile: "release".into(),
            env: Vec::new(),
            no_default_features: false,
            features: BTreeSet::new(),
            packages: Vec::new(),
            workspace: false,
            exclude: Vec::new(),
            std: None,
            ta_dev_kit_dir: None,
            optee_client_export: None,
            ta_signing_key: None,
        }
    }
}

/// One package inside a build group.
#[derive(Debug)]
pub struct Member {
    pub package_name: String,
    pub manifest_dir: PathBuf,
    pub ta_signing_key: Option<PathBuf>,
}

/// Configuration shared by all members of a group.
#[derive(Debug, PartialEq, Eq)]
pub struct GroupConfig {
    pub arch: Arch,
    pub std: bool,
    pub target: String,
    pub cross_prefix: String,
    pub no_default_features: bool,
    pub features: BTreeSet<String>,
    pub env: BTreeMap<String, OsString>,
}

/// Members sharing one cargo invocation configuration.
#[derive(Debug)]
pub struct Group {
    pub config: GroupConfig,
    pub members: Vec<Member>,
}

pub struct Plan {
    pub shape: Shape,
    pub mode: Mode,
    pub profile: String,
    pub workspace_root: PathBuf,
    pub groups: Vec<Group>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: shape display names are lowercase and map to expected artifact kinds.
    #[test]
    fn shape_display_and_artifact_kind() {
        assert_eq!(Shape::Ta.to_string(), "ta");
        assert_eq!(Shape::Ca.to_string(), "ca");
        assert_eq!(Shape::Plugin.to_string(), "plugin");
        assert_eq!(Shape::Plugin.artifact_kind(), ArtifactKind::Cdylib);
        assert_eq!(Shape::Ta.artifact_kind(), ArtifactKind::Bin);
    }

    /// Guarantee: artifact kind display names match Cargo target kinds.
    #[test]
    fn artifact_kind_display_matches_cargo_kinds() {
        assert_eq!(ArtifactKind::Bin.to_string(), "bin");
        assert_eq!(ArtifactKind::Cdylib.to_string(), "cdylib");
    }

    /// Guarantee: mode display names and lint/install helpers reflect the variant.
    #[test]
    fn mode_display_and_helpers() {
        assert_eq!(Mode::Build.to_string(), "build");
        assert_eq!(Mode::Lint.to_string(), "lint");
        assert!(Mode::Lint.is_lint());
        let mode = Mode::Install {
            target_dir: "/install".into(),
        };
        assert_eq!(mode.to_string(), "install");
        assert_eq!(mode.install_dir(), Some(std::path::Path::new("/install")));
    }
}
