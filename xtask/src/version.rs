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

//! The `version` command: show the repository's version numbers and update the
//! SDK version in the workspace manifests.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use semver::Version;
use toml_edit::{DocumentMut, Item, value};

use crate::repo;

const CRATES_MANIFEST: &str = "crates/Cargo.toml";
const TOOLS_MANIFEST: &str = "tools/Cargo.toml";
const MANIFESTS: &[&str] = &[CRATES_MANIFEST, TOOLS_MANIFEST];

const OPTEE_VERSION_FILE: &str = "optee-version.txt";

/// Workspaces with a tracked `Cargo.lock` that pins the local SDK crates.
const LOCKFILE_WORKSPACES: &[&str] = &["examples/ca", "examples/ta", "projects/web3/eth_wallet/ta"];

#[derive(clap::Args)]
#[command(arg_required_else_help = true)]
pub(crate) struct Args {
    #[command(subcommand)]
    command: VersionCommand,
}

#[derive(clap::Subcommand)]
enum VersionCommand {
    /// Print the SDK and OP-TEE versions.
    Show,
    /// Update the SDK and OP-TEE versions.
    ///
    /// Use `--dry-run` to preview the changes.
    Bump(BumpArgs),
}

#[derive(clap::Args)]
struct BumpArgs {
    /// New SDK version, for example `0.11.0`.
    sdk: Version,
    /// OP-TEE version written to `optee-version.txt`.
    #[arg(long)]
    optee: Version,
    /// Preview the changes without writing them.
    #[arg(long)]
    dry_run: bool,
}

pub(crate) fn run(args: Args) -> Result<(), Box<dyn Error>> {
    match args.command {
        VersionCommand::Show => show(),
        VersionCommand::Bump(args) => bump(args),
    }
}

fn show() -> Result<(), Box<dyn Error>> {
    let root = repo::root();
    let crates = read_workspace_version(&root.join(CRATES_MANIFEST))?;
    let tools = read_workspace_version(&root.join(TOOLS_MANIFEST))?;
    let optee = read_file(&root.join(OPTEE_VERSION_FILE))?;

    println!("{:<18}{crates}", "SDK (crates/)");
    println!("{:<18}{tools}", "SDK (tools/)");
    println!("{:<18}{}", "OP-TEE", optee.trim());
    Ok(())
}

fn bump(args: BumpArgs) -> Result<(), Box<dyn Error>> {
    let BumpArgs {
        sdk,
        optee,
        dry_run,
    } = args;

    let root = repo::root();
    let sdk = sdk.to_string();
    let optee = optee.to_string();

    // Plan: compute the new contents and print what will change.
    let mut changes: Vec<(PathBuf, String)> = Vec::new();
    let mut optee_changed = false;

    for &relative in MANIFESTS {
        let path = root.join(relative);
        let old = read_file(&path)?;
        let (new, old_version) =
            set_manifest_version(&old, &sdk).map_err(|err| format!("{relative}: {err}"))?;
        if new != old {
            println!("{relative}: {old_version} -> {sdk}");
            changes.push((path, new));
        }
    }

    {
        let path = root.join(OPTEE_VERSION_FILE);
        let old = read_file(&path)?;
        let new = format!("{optee}\n");
        if new != old {
            println!("{OPTEE_VERSION_FILE}: {} -> {optee}", old.trim());
            changes.push((path, new));
            optee_changed = true;
        }
    }

    if changes.is_empty() {
        println!("nothing to update");
    }

    if dry_run {
        println!();
        println!(
            "would refresh lockfiles with cargo metadata: {}",
            LOCKFILE_WORKSPACES.join(", ")
        );
        println!();
        println!("dry run; no files written");
        return Ok(());
    }

    // Apply: write the new contents, then refresh the lockfiles.
    for (path, new) in &changes {
        fs::write(path, new).map_err(|err| format!("{}: {err}", path.display()))?;
    }

    refresh_lockfiles(root)?;
    println!(
        "refreshed lockfiles with cargo metadata: {}",
        LOCKFILE_WORKSPACES.join(", ")
    );

    if !changes.is_empty() {
        println!();
        println!("updated {} file(s)", changes.len());
    }

    if optee_changed {
        println!();
        println!("regenerate the bindings against the new TA dev kit and client export:");
        println!("  cargo xtask generate-bindings all");
    }

    Ok(())
}

fn read_workspace_version(path: &Path) -> Result<String, Box<dyn Error>> {
    let text = read_file(path)?;
    let document = text.parse::<DocumentMut>()?;
    let version =
        workspace_version(&document).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(version.to_owned())
}

fn read_file(path: &Path) -> Result<String, Box<dyn Error>> {
    fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()).into())
}

fn workspace_version(document: &DocumentMut) -> Result<&str, String> {
    document
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(Item::as_str)
        .ok_or_else(|| "no [workspace.package] version".to_string())
}

fn set_manifest_version(text: &str, new_version: &str) -> Result<(String, String), Box<dyn Error>> {
    let mut document = text.parse::<DocumentMut>()?;
    let old = workspace_version(&document)?.to_owned();

    let workspace = document
        .get_mut("workspace")
        .ok_or("no [workspace] table")?;
    {
        let package = workspace
            .get_mut("package")
            .and_then(Item::as_table_like_mut)
            .ok_or("no [workspace.package] table")?;
        *package
            .get_mut("version")
            .ok_or("no [workspace.package] version")? = value(new_version);
    }

    if let Some(dependencies) = workspace
        .get_mut("dependencies")
        .and_then(Item::as_table_like_mut)
    {
        for (name, dependency) in dependencies.iter_mut() {
            if !name.starts_with("optee-") {
                continue;
            }
            let dependency = dependency
                .as_table_like_mut()
                .ok_or_else(|| format!("{name} is not a table"))?;
            *dependency
                .get_mut("version")
                .ok_or_else(|| format!("{name} has no version"))? = value(new_version);
        }
    }

    Ok((document.to_string(), old))
}

/// Invoke Cargo, honoring the `CARGO` environment variable.
fn cargo_command() -> Command {
    const ENV_CARGO: &str = "CARGO";
    Command::new(std::env::var_os(ENV_CARGO).unwrap_or_else(|| "cargo".into()))
}

fn refresh_lockfiles(root: &Path) -> Result<(), Box<dyn Error>> {
    for &relative in LOCKFILE_WORKSPACES {
        let directory = root.join(relative);
        let status = cargo_command()
            .args(["metadata", "--format-version", "1", "--quiet"])
            .current_dir(&directory)
            .stdout(Stdio::null())
            .status()
            .map_err(|err| format!("{}: failed to run cargo: {err}", directory.display()))?;
        if !status.success() {
            return Err(format!("{}: cargo metadata failed", directory.display()).into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"# keep this comment
[workspace.package]
version = "0.10.0"
edition = "2024"

[workspace.dependencies]
optee-teec = { version = "0.10.0", path = "optee-teec" }
optee-utee-sys = { version = "0.10.0", path = "optee-utee-sys" }
serde_json = { version = "1.0.154" }
"#;

    // Guarantee: only the `[workspace.package]` version and the `optee-*`
    // workspace dependency versions change; unrelated comments and non-optee
    // dependencies keep their formatting, and re-running is idempotent.
    #[test]
    fn set_manifest_version_updates_only_the_workspace_versions() {
        let (updated, old) = set_manifest_version(MANIFEST, "0.11.0").unwrap();

        assert_eq!(old, "0.10.0");
        assert!(updated.starts_with("# keep this comment\n"));
        assert!(updated.contains("[workspace.package]\nversion = \"0.11.0\""));
        assert!(updated.contains("optee-teec = { version = \"0.11.0\""));
        assert!(updated.contains("optee-utee-sys = { version = \"0.11.0\""));
        assert!(updated.contains("serde_json = { version = \"1.0.154\" }"));

        let (unchanged, _) = set_manifest_version(MANIFEST, "0.10.0").unwrap();
        assert_eq!(unchanged, MANIFEST);
    }
}
