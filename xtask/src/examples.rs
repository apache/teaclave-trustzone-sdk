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

//! The `examples` command: build, install, lint and clean the examples.
//!
//! Example categories and package membership come from
//! `metadata.json`; the actual per-package work is delegated
//! to `cargo-optee` workspace invocations.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use optee_tool_common::Arch;
use serde::Deserialize;

use crate::repo;

#[derive(Debug, Deserialize)]
struct Metadata {
    examples: BTreeMap<String, Example>,
}

#[derive(Debug, Deserialize)]
struct Example {
    category: Category,
    #[serde(default)]
    tas: Vec<String>,
    #[serde(default)]
    cas: Vec<String>,
    #[serde(default)]
    plugins: Vec<String>,
}

impl Example {
    fn packages(&self, kind: PackageKind) -> &[String] {
        match kind {
            PackageKind::Ta => &self.tas,
            PackageKind::Ca => &self.cas,
            PackageKind::Plugin => &self.plugins,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Category {
    StdOnly,
    NoStdOnly,
    Common,
}

#[derive(Debug, Clone, Copy, strum::Display, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
enum PackageKind {
    Ta,
    Ca,
    Plugin,
}

#[derive(Debug, Clone, Copy, strum::Display, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
enum CargoAction {
    Build,
    Clippy,
    Install,
}

#[derive(clap::Args)]
pub(crate) struct Args {
    #[command(subcommand)]
    command: ExamplesCommand,
}

#[derive(clap::Subcommand)]
enum ExamplesCommand {
    /// Build all examples for the selected mode.
    Build(BuildArgs),
    /// Lint all examples for the selected mode (cargo fmt --check + clippy).
    Lint(BuildArgs),
    /// Build and install all examples for the selected mode.
    Install(InstallArgs),
    /// Clean the examples' cargo target directories.
    Clean,
}

#[derive(clap::Args)]
struct BuildArgs {
    /// Select std examples (default: no-std).
    #[arg(long)]
    std: bool,
    /// Target architecture for TAs.
    #[arg(long, default_value_t = Arch::Aarch64)]
    ta_arch: Arch,
    /// Target architecture for CAs and plugins.
    #[arg(long, default_value_t = Arch::Aarch64)]
    host_arch: Arch,
    /// Cross-compile prefix for TAs (default: cargo-optee's CROSS_COMPILE/arch default).
    #[arg(long)]
    ta_cross_compile: Option<String>,
    /// Cross-compile prefix for CAs and plugins.
    #[arg(long)]
    host_cross_compile: Option<String>,
}

#[derive(clap::Args)]
struct InstallArgs {
    #[command(flatten)]
    build: BuildArgs,
    /// Output root directory.
    #[arg(long, default_value = "out")]
    out_dir: PathBuf,
    /// Directory below the output root for CA binaries.
    #[arg(long, default_value = "/usr/bin")]
    bindir: PathBuf,
    /// Directory below the output root for libraries (plugins).
    #[arg(long, default_value = "/usr/lib")]
    libdir: PathBuf,
}

pub(crate) fn run(args: Args) -> Result<(), Box<dyn Error>> {
    match args.command {
        ExamplesCommand::Build(args) => build(&args),
        ExamplesCommand::Lint(args) => lint(&args),
        ExamplesCommand::Install(args) => install(&args),
        ExamplesCommand::Clean => clean(),
    }
}

struct Component<'a> {
    kind: PackageKind,
    manifest: &'a str,
    arch: &'a str,
    cross_compile: Option<&'a str>,
    std: bool,
    install_dir: Option<&'a Path>,
}

struct InstallDirs<'a> {
    ta: &'a Path,
    ca: &'a Path,
    plugin: &'a Path,
}

fn build(args: &BuildArgs) -> Result<(), Box<dyn Error>> {
    run_components(args, CargoAction::Build, None)
}

fn lint(args: &BuildArgs) -> Result<(), Box<dyn Error>> {
    run_components(args, CargoAction::Clippy, None)
}

fn run_components(
    args: &BuildArgs,
    action: CargoAction,
    dirs: Option<InstallDirs<'_>>,
) -> Result<(), Box<dyn Error>> {
    let root = repo::root();
    let metadata: Metadata = serde_json::from_str(&fs::read_to_string(root.join("metadata.json"))?)
        .map_err(|e| format!("metadata.json: {e}"))?;
    let excluded = match args.std {
        true => Category::NoStdOnly,
        false => Category::StdOnly,
    };
    let arch = args.ta_arch.to_string();
    let host_arch = args.host_arch.to_string();
    let (ta_dir, ca_dir, plugin_dir) = match dirs {
        Some(dirs) => (Some(dirs.ta), Some(dirs.ca), Some(dirs.plugin)),
        None => (None, None, None),
    };
    let components = [
        Component {
            kind: PackageKind::Ta,
            manifest: "examples/ta/Cargo.toml",
            arch: arch.as_str(),
            cross_compile: args.ta_cross_compile.as_deref(),
            std: args.std,
            install_dir: ta_dir,
        },
        Component {
            kind: PackageKind::Ca,
            manifest: "examples/ca/Cargo.toml",
            arch: host_arch.as_str(),
            cross_compile: args.host_cross_compile.as_deref(),
            std: false,
            install_dir: ca_dir,
        },
        Component {
            kind: PackageKind::Plugin,
            manifest: "examples/ca/Cargo.toml",
            arch: host_arch.as_str(),
            cross_compile: args.host_cross_compile.as_deref(),
            std: false,
            install_dir: plugin_dir,
        },
    ];
    for component in &components {
        let excludes = excluded_packages(&metadata.examples, excluded, component.kind);
        cargo_optee(root, action, component, &excludes)?;
    }
    Ok(())
}

fn install(args: &InstallArgs) -> Result<(), Box<dyn Error>> {
    let root = repo::root();
    let out_dir = root.join(&args.out_dir);
    let bindir = args.bindir.strip_prefix("/").unwrap_or(&args.bindir);
    let libdir = args.libdir.strip_prefix("/").unwrap_or(&args.libdir);
    let ta_dir = out_dir.join("lib/optee_armtz");
    let ca_dir = out_dir.join(bindir);
    let plugin_dir = out_dir.join(libdir).join("tee-supplicant").join("plugins");
    for dir in [&ta_dir, &ca_dir, &plugin_dir] {
        fs::create_dir_all(dir)?;
    }
    run_components(
        &args.build,
        CargoAction::Install,
        Some(InstallDirs {
            ta: &ta_dir,
            ca: &ca_dir,
            plugin: &plugin_dir,
        }),
    )
}

fn clean() -> Result<(), Box<dyn Error>> {
    let root = repo::root();
    for manifest in ["examples/ta/Cargo.toml", "examples/ca/Cargo.toml"] {
        let mut cmd = optee_tool_common::cargo_command();
        cmd.current_dir(root)
            .args(["clean", "--manifest-path", manifest]);
        let status = cmd.status()?;
        if !status.success() {
            return Err(format!("cargo clean failed for {manifest}").into());
        }
    }
    Ok(())
}

fn excluded_packages(
    examples: &BTreeMap<String, Example>,
    category: Category,
    kind: PackageKind,
) -> BTreeSet<String> {
    examples
        .values()
        .filter(|example| example.category == category)
        .flat_map(|example| example.packages(kind).iter().cloned())
        .collect()
}

fn cargo_optee(
    root: &Path,
    action: CargoAction,
    component: &Component<'_>,
    excludes: &BTreeSet<String>,
) -> Result<(), Box<dyn Error>> {
    let action: &'static str = action.into();
    let shape: &'static str = component.kind.into();
    let mut cmd = optee_tool_common::cargo_command();
    cmd.current_dir(root);
    cmd.args([
        "run",
        "--manifest-path",
        "tools/Cargo.toml",
        "-q",
        "-p",
        "cargo-optee",
        "--",
        action,
        shape,
        "--workspace",
    ]);
    if component.std {
        cmd.arg("--std");
    }
    cmd.args(["--arch", component.arch]);
    if let Some(prefix) = component.cross_compile {
        cmd.env("CROSS_COMPILE", prefix);
    }
    for package in excludes {
        cmd.arg("--exclude").arg(package);
    }
    cmd.args(["--manifest-path", component.manifest]);
    if let Some(dir) = component.install_dir {
        cmd.arg("--target-dir").arg(dir);
    }
    let status = cmd.status()?;
    if !status.success() {
        return Err(format!("cargo-optee {action} {shape} failed").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata() -> Metadata {
        serde_json::from_str(
            r#"{
                "examples": {
                    "std-example": {
                        "category": "std-only",
                        "tas": ["std-ta"],
                        "cas": ["std-ca"]
                    },
                    "common-example": {
                        "category": "common",
                        "tas": ["ta-a", "ta-b"],
                        "cas": ["ca-a"],
                        "plugins": ["plugin-a"]
                    }
                }
            }"#,
        )
        .unwrap()
    }

    /// Guarantee: metadata parsing resolves string categories into typed variants.
    #[test]
    fn metadata_parses_categories_into_enum() {
        let metadata = metadata();
        assert_eq!(metadata.examples["std-example"].category, Category::StdOnly);
        assert_eq!(
            metadata.examples["common-example"].category,
            Category::Common
        );
    }

    /// Guarantee: excluded_packages collects packages for the matching category and kind.
    #[test]
    fn excluded_packages_selects_matching_category_and_kind() {
        let metadata = metadata();
        let tas = excluded_packages(&metadata.examples, Category::StdOnly, PackageKind::Ta);
        assert_eq!(tas, BTreeSet::from(["std-ta".to_string()]));
        let plugins = excluded_packages(&metadata.examples, Category::Common, PackageKind::Plugin);
        assert_eq!(plugins, BTreeSet::from(["plugin-a".to_string()]));
    }

    /// Guarantee: unknown metadata categories fail deserialization instead of being ignored.
    #[test]
    fn metadata_rejects_unknown_category() {
        let result: Result<Metadata, _> =
            serde_json::from_str(r#"{"examples":{"bad":{"category":"unknown"}}}"#);
        assert!(result.is_err());
    }
}
