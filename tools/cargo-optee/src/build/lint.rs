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

//! Formatting and clippy execution.

use anyhow::Result;
use std::path::Path;
use std::process::Command;

use crate::plan::{Group, Plan, Shape};

use super::cargo::cargo_command_in;
use super::command::{run_streaming_command, setup_group_command};

pub fn lint(plan: &Plan) -> Result<()> {
    let mut fmt = cargo_command_in(&plan.workspace_root);
    fmt.arg("fmt").arg("--check");
    for member in plan.groups.iter().flat_map(|g| &g.members) {
        fmt.arg("-p").arg(&member.package_name);
    }
    run_streaming_command(&mut fmt, "cargo fmt")?;

    for group in &plan.groups {
        clippy_group(group, plan.shape, &plan.workspace_root, &plan.profile)?;
    }
    Ok(())
}

fn clippy_group(group: &Group, shape: Shape, workspace_root: &Path, profile: &str) -> Result<()> {
    println!("Running clippy for {shape} group...");
    let (mut cmd, _temp_dir) = setup_group_command(group, "clippy", workspace_root)?;
    cmd.arg("--profile").arg(profile);
    apply_clippy_lints(&mut cmd);
    run_streaming_command(&mut cmd, "cargo clippy")
}

fn apply_clippy_lints(cmd: &mut Command) {
    cmd.args([
        "--",
        "-D",
        "warnings",
        "-D",
        "clippy::unwrap_used",
        "-D",
        "clippy::expect_used",
        "-D",
        "clippy::panic",
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: clippy lint flags are appended after `--` exactly once.
    #[test]
    fn apply_clippy_lints_appends_deny_flags() {
        let mut cmd = Command::new("cargo");
        apply_clippy_lints(&mut cmd);
        let args: Vec<_> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            vec![
                "--",
                "-D",
                "warnings",
                "-D",
                "clippy::unwrap_used",
                "-D",
                "clippy::expect_used",
                "-D",
                "clippy::panic"
            ]
        );
    }
}
