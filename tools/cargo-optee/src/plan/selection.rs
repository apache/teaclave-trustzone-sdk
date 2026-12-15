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

//! Package selection and member resolution.

use anyhow::{Result, bail};

use super::resolve::{ResolvedMember, resolve_member};
use super::workspace::{PackageInfo, Workspace};
use super::{Mode, Options, Shape};

fn has_target(shape: Shape, info: &PackageInfo) -> bool {
    match shape {
        Shape::Ta | Shape::Ca => info.has_bin,
        Shape::Plugin => info.has_cdylib,
    }
}

/// Cargo's `Packages` selection, kept in sync with its flag semantics.
#[allow(clippy::enum_variant_names)] // variant `Packages` mirrors Cargo.
pub enum Packages {
    Default,
    All(Vec<String>),
    OptOut(Vec<String>),
    Packages(Vec<String>),
}

impl Packages {
    pub fn from_options(options: &Options) -> Result<Self> {
        Ok(
            match (
                options.workspace,
                options.exclude.len(),
                options.packages.len(),
            ) {
                (false, 0, 0) => Packages::Default,
                (false, 0, _) => Packages::Packages(options.packages.clone()),
                (false, _, _) => bail!("--exclude can only be used together with --workspace"),
                (true, 0, _) => Packages::All(options.packages.clone()),
                (true, _, _) => Packages::OptOut(options.exclude.clone()),
            },
        )
    }

    fn matches(&self, name: &str, defaults: &[String]) -> bool {
        match self {
            Packages::Default => defaults.iter().any(|n| n == name),
            Packages::All(_) => true,
            Packages::OptOut(excluded) => !excluded.iter().any(|n| n == name),
            Packages::Packages(packages) => packages.iter().any(|n| n == name),
        }
    }

    fn explicit_packages(&self) -> bool {
        matches!(self, Packages::Packages(_))
    }
}

pub fn resolve_members(
    workspace: &Workspace,
    selection: &Packages,
    shape: Shape,
    mode: &Mode,
    options: &Options,
) -> Result<Vec<ResolvedMember>> {
    if let Packages::All(packages) = selection {
        for name in packages {
            if !workspace.packages.iter().any(|info| &info.name == name) {
                bail!("package `{name}` not found in workspace (from -p)");
            }
        }
    }
    let explicit = selection.explicit_packages();
    let mut resolved = Vec::new();
    for info in &workspace.packages {
        if !selection.matches(&info.name, &workspace.default_packages) {
            continue;
        }
        if !has_target(shape, info) {
            if explicit {
                bail!(
                    "package `{}` has no {} target to build as {}",
                    info.name,
                    shape.artifact_kind(),
                    shape
                );
            }
            continue;
        }
        resolved.push(resolve_member(info, shape, mode, options)?);
    }
    if resolved.is_empty() {
        bail!(
            "no {} members selected; workspace members: {}",
            shape,
            workspace
                .packages
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn package(name: &str, has_bin: bool, has_cdylib: bool) -> PackageInfo {
        PackageInfo {
            name: name.into(),
            manifest_dir: PathBuf::from("/workspace").join(name),
            metadata: serde_json::Value::Null,
            has_bin,
            has_cdylib,
            has_std_feature: false,
        }
    }

    fn workspace(packages: Vec<PackageInfo>, defaults: &[&str]) -> Workspace {
        Workspace {
            root: PathBuf::from("/workspace"),
            packages,
            default_packages: defaults.iter().map(|name| name.to_string()).collect(),
        }
    }

    /// Guarantee: CLI selection flags map to Cargo Packages modes and reject exclude without workspace.
    #[test]
    fn from_options_maps_cargo_selection_flags() {
        let mut options = Options::default();
        assert!(matches!(
            Packages::from_options(&options).unwrap(),
            Packages::Default
        ));

        options.packages = vec!["app".into()];
        let selection = Packages::from_options(&options).unwrap();
        assert!(matches!(
            selection,
            Packages::Packages(ref names) if names == &["app".to_string()]
        ));

        options.exclude = vec!["lib".into()];
        assert!(Packages::from_options(&options).is_err());

        options.workspace = true;
        options.exclude.clear();
        let selection = Packages::from_options(&options).unwrap();
        assert!(matches!(
            selection,
            Packages::All(ref names) if names == &["app".to_string()]
        ));

        options.exclude = vec!["lib".into()];
        let selection = Packages::from_options(&options).unwrap();
        assert!(matches!(
            selection,
            Packages::OptOut(ref names) if names == &["lib".to_string()]
        ));
    }

    /// Guarantee: each selection mode matches only the packages it should include.
    #[test]
    fn matches_honors_selection_mode() {
        let defaults = vec!["app".to_string()];
        assert!(Packages::Default.matches("app", &defaults));
        assert!(!Packages::Default.matches("lib", &defaults));
        assert!(Packages::All(Vec::new()).matches("lib", &defaults));
        assert!(!Packages::OptOut(vec!["app".into()]).matches("app", &defaults));
        assert!(Packages::OptOut(vec!["app".into()]).matches("lib", &defaults));
        assert!(Packages::Packages(vec!["lib".into()]).matches("lib", &defaults));
    }

    /// Guarantee: only -p package selection counts as explicit packages.
    #[test]
    fn explicit_packages_only_for_package_list() {
        assert!(Packages::Packages(Vec::new()).explicit_packages());
        assert!(!Packages::All(Vec::new()).explicit_packages());
        assert!(!Packages::OptOut(Vec::new()).explicit_packages());
        assert!(!Packages::Default.explicit_packages());
    }

    /// Guarantee: default selection silently skips packages without a target for the requested shape.
    #[test]
    fn resolve_members_skips_packages_without_shape_target() {
        let workspace = workspace(
            vec![package("app", true, false), package("plugin", false, true)],
            &["app", "plugin"],
        );
        let options = Options {
            optee_client_export: Some("/client".into()),
            ..Default::default()
        };
        let resolved = resolve_members(
            &workspace,
            &Packages::Default,
            Shape::Ca,
            &Mode::Lint,
            &options,
        )
        .unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].member.package_name, "app");
    }

    /// Guarantee: an explicit -p package without a matching target is an error.
    #[test]
    fn resolve_members_rejects_explicit_package_without_target() {
        let workspace = workspace(vec![package("plugin", false, true)], &[]);
        let options = Options {
            optee_client_export: Some("/client".into()),
            ..Default::default()
        };
        let err = resolve_members(
            &workspace,
            &Packages::Packages(vec!["plugin".into()]),
            Shape::Ca,
            &Mode::Lint,
            &options,
        )
        .unwrap_err();
        assert!(err.to_string().contains("has no bin target to build as ca"));
    }

    /// Guarantee: --workspace validates -p names against workspace members.
    #[test]
    fn resolve_members_validates_all_package_names() {
        let workspace = workspace(vec![package("app", true, false)], &["app"]);
        let err = resolve_members(
            &workspace,
            &Packages::All(vec!["missing".into()]),
            Shape::Ca,
            &Mode::Lint,
            &Options::default(),
        )
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("package `missing` not found in workspace (from -p)")
        );
    }

    /// Guarantee: an empty resolved member list reports the selected shape and workspace members.
    #[test]
    fn resolve_members_errors_when_selection_is_empty() {
        let workspace = workspace(vec![package("lib", false, true)], &["lib"]);
        let options = Options {
            optee_client_export: Some("/client".into()),
            ..Default::default()
        };
        let err = resolve_members(
            &workspace,
            &Packages::Default,
            Shape::Ca,
            &Mode::Lint,
            &options,
        )
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("no ca members selected; workspace members: lib")
        );
    }
}
