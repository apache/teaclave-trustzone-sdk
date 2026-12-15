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

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::collections::BTreeSet;
use std::path::PathBuf;

use optee_tool_common::Arch;

/// Kind of ELF whose UUID should be parsed.
#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
pub enum UuidKind {
    Ta,
    Plugin,
}

#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Build OP-TEE components
    #[command(subcommand)]
    Build(ComponentCommand),
    /// Install OP-TEE components
    #[command(subcommand)]
    Install(InstallCommand),
    /// Parse a UUID from an unsigned TA ELF or plugin shared library
    InspectUuid {
        /// Artifact kind: `ta` or `plugin`
        #[arg(long)]
        kind: UuidKind,
        /// Path to the unsigned TA ELF or plugin `.so`
        #[arg(long)]
        elf: PathBuf,
    },
    /// Lint OP-TEE components (cargo fmt --check + clippy). Does not build, strip, or sign.
    #[command(subcommand)]
    Clippy(ComponentCommand),
}

#[derive(Debug, Subcommand)]
pub enum ComponentCommand {
    /// Trusted Application (TA)
    Ta {
        #[command(flatten)]
        build_cmd: TABuildArgs,
    },
    /// Client Application (Host)
    Ca {
        #[command(flatten)]
        build_cmd: CABuildArgs,
    },
    /// Plugin (Shared Library)
    Plugin {
        #[command(flatten)]
        build_cmd: CABuildArgs,
    },
}

#[derive(Debug, Args)]
pub struct InstallTargetArgs {
    /// Target directory to install the binary (default: "shared")
    #[arg(long, default_value = "shared")]
    pub target_dir: PathBuf,
}

#[derive(Debug, Args)]
pub struct InstallTAArgs {
    #[command(flatten)]
    pub build_cmd: TABuildArgs,
    #[command(flatten)]
    pub target: InstallTargetArgs,
}

#[derive(Debug, Args)]
pub struct InstallCAArgs {
    #[command(flatten)]
    pub build_cmd: CABuildArgs,
    #[command(flatten)]
    pub target: InstallTargetArgs,
}

#[derive(Debug, Subcommand)]
pub enum InstallCommand {
    /// Install a Trusted Application (TA)
    Ta(InstallTAArgs),
    /// Install a Client Application (Host)
    Ca(InstallCAArgs),
    /// Install a Plugin (Shared Library)
    Plugin(InstallCAArgs),
}

/// Common build command arguments shared across TA, CA, and Plugin builds
#[derive(Debug, Args)]
pub struct CommonBuildArgs {
    /// Path to the Cargo.toml manifest file
    #[arg(long)]
    pub manifest_path: Option<PathBuf>,

    /// Target architecture (default: aarch64). CROSS_COMPILE overrides the derived prefix.
    #[arg(long)]
    pub arch: Option<Arch>,

    /// Cargo profile (default: release).
    #[arg(long, default_value = "release")]
    pub profile: String,

    /// Environment overrides in the form of `"KEY=VALUE"` strings. This flag can be repeated.
    ///
    /// This is generally not needed to be used explicitly during regular development.
    ///
    /// This makes sense to be used to specify custom var e.g. `RUSTFLAGS`.
    #[arg(long, value_parser = parse_env_var, action = clap::ArgAction::Append)]
    pub env: Vec<(String, String)>,

    /// Disable default features (appends --no-default-features to cargo).
    #[arg(long)]
    pub no_default_features: bool,

    /// Comma-separated custom features to enable.
    #[arg(long)]
    pub features: Option<String>,

    /// Package to build (repeatable). With --workspace, names are
    /// validated but the whole workspace is built (mirrors Cargo).
    #[arg(long = "package", short = 'p', action = clap::ArgAction::Append)]
    pub packages: Vec<String>,

    /// Build all workspace members (mirrors Cargo --workspace,
    /// ignoring default-members).
    #[arg(long)]
    pub workspace: bool,

    /// Exclude packages from a --workspace build (repeatable).
    #[arg(long, action = clap::ArgAction::Append, requires = "workspace")]
    pub exclude: Vec<String>,
}

/// TA-specific build arguments
#[derive(Debug, Args)]
pub struct TABuildArgs {
    #[command(flatten)]
    pub common: CommonBuildArgs,

    /// Enable std feature for the TA
    /// If neither --std nor --no-std is specified, the value will be read from Cargo.toml metadata
    #[arg(long, conflicts_with = "no_std")]
    pub std: bool,

    /// Disable std feature for the TA (use no-std mode)
    /// If neither --std nor --no-std is specified, the value will be read from Cargo.toml metadata
    #[arg(long, conflicts_with = "std")]
    pub no_std: bool,

    /// OP-TEE TA development kit export directory (fallback: TA_DEV_KIT_DIR)
    #[arg(long)]
    pub ta_dev_kit_dir: Option<PathBuf>,

    /// TA signing key path (fallback: metadata, then TA_SIGN_KEY, then TA_DEV_KIT_DIR/keys/default_ta.pem)
    #[arg(long)]
    pub signing_key: Option<PathBuf>,
}

/// CA-specific build arguments
#[derive(Debug, Args)]
pub struct CABuildArgs {
    #[command(flatten)]
    pub common: CommonBuildArgs,

    /// OP-TEE client export directory (fallback: OPTEE_CLIENT_EXPORT)
    #[arg(long)]
    pub optee_client_export: Option<PathBuf>,
}

/// Parse comma-separated feature names into a sorted, deduplicated set.
pub fn parse_features(features: Option<&str>) -> BTreeSet<String> {
    features
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|feature| !feature.is_empty())
        .map(str::to_string)
        .collect()
}

/// Parse environment variable in KEY=VALUE format
pub fn parse_env_var(s: &str) -> Result<(String, String), String> {
    s.split_once('=')
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .ok_or_else(|| {
            format!(
                "Invalid environment variable format: '{}'. Expected 'KEY=VALUE'",
                s
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: features are split on commas, trimmed, sorted, and deduplicated.
    #[test]
    fn parse_features_normalizes_feature_list() {
        assert_eq!(
            parse_features(Some(" foo, bar ,, foo ")),
            BTreeSet::from(["bar".to_string(), "foo".to_string()])
        );
        assert!(parse_features(None).is_empty());
    }
}
