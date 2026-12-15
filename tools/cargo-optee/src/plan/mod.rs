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

//! Workspace discovery, member selection, metadata config, and grouping.

mod group;
mod metadata;
mod model;
mod resolve;
mod selection;
mod workspace;

use anyhow::Result;

use group::{group_members, validate};
use selection::{Packages, resolve_members};
use workspace::Workspace;

pub use model::{ArtifactKind, Group, GroupConfig, Member, Mode, Options, Plan, Shape};

pub fn make(shape: Shape, mode: Mode, options: Options) -> Result<Plan> {
    let workspace = Workspace::load(options.manifest_path.as_deref())?;
    let selection = Packages::from_options(&options)?;
    let resolved = resolve_members(&workspace, &selection, shape, &mode, &options)?;
    let groups = group_members(resolved);
    validate(&groups, shape, &mode)?;
    Ok(Plan {
        shape,
        mode,
        profile: options.profile,
        workspace_root: workspace.root,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: make orchestrates workspace load, selection, resolution, grouping, and validation into a plan.
    #[test]
    fn make_plans_selected_members() {
        let dir = super::workspace::temp_workspace();
        let options = Options {
            manifest_path: Some(dir.path().join("Cargo.toml")),
            packages: vec!["app".into()],
            optee_client_export: Some("/client".into()),
            ..Default::default()
        };
        let plan = make(Shape::Ca, Mode::Lint, options).unwrap();
        assert_eq!(plan.shape, Shape::Ca);
        assert!(matches!(&plan.mode, Mode::Lint));
        assert_eq!(plan.profile, "release");
        assert_eq!(plan.groups.len(), 1);
        assert_eq!(plan.groups[0].members[0].package_name, "app");
    }
}
