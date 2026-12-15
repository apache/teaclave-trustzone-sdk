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

//! Build, lint and install execution.

mod artifact;
mod ca;
mod cargo;
mod command;
mod install;
mod lint;
mod ta;

use anyhow::Result;

use crate::plan::{Group, Mode, Plan, Shape};

pub fn execute(plan: &Plan) -> Result<()> {
    print_plan(plan);
    match &plan.mode {
        Mode::Lint => lint::lint(plan),
        Mode::Build | Mode::Install { .. } => build(plan),
    }
}

fn print_plan(plan: &Plan) {
    let members = plan.groups.iter().map(|g| g.members.len()).sum::<usize>();
    println!(
        "Plan: shape={} mode={} profile={} members={} groups={}",
        plan.shape,
        plan.mode,
        plan.profile,
        members,
        plan.groups.len()
    );
    for (index, group) in plan.groups.iter().enumerate() {
        print_group(index, plan.groups.len(), group);
    }
}

fn print_group(index: usize, total: usize, group: &Group) {
    let names: Vec<&str> = group
        .members
        .iter()
        .map(|m| m.package_name.as_str())
        .collect();
    println!(
        "[group {}/{}] arch={} std={} members=[{}]",
        index + 1,
        total,
        group.config.arch,
        group.config.std,
        names.join(", ")
    );
}

fn build(plan: &Plan) -> Result<()> {
    let install = plan.mode.install_dir().is_some();
    let mut pending = Vec::new();
    for group in &plan.groups {
        match plan.shape {
            Shape::Ta => {
                let artifacts = ta::build_ta_group(group, &plan.workspace_root, &plan.profile)?;
                if install {
                    pending.extend(artifacts);
                }
            }
            Shape::Ca | Shape::Plugin => {
                let artifacts =
                    ca::build_ca_group(group, &plan.workspace_root, plan.shape, &plan.profile)?;
                if install {
                    pending.extend(artifacts);
                }
            }
        }
    }
    if let Some(target_dir) = plan.mode.install_dir() {
        install::publish_install(pending, target_dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: a build plan with no groups succeeds without invoking external tools.
    #[test]
    fn build_with_empty_plan_succeeds() {
        let plan = Plan {
            shape: Shape::Ca,
            mode: Mode::Build,
            profile: "release".into(),
            workspace_root: "/workspace".into(),
            groups: Vec::new(),
        };
        build(&plan).unwrap();
    }
}
