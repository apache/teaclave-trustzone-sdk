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

//! Grouping and plan validation.

use anyhow::{Result, bail};
use std::path::Path;

use super::resolve::ResolvedMember;
use super::{Group, Mode, Shape};

pub fn validate(groups: &[Group], shape: Shape, mode: &Mode) -> Result<()> {
    if let Mode::Install { target_dir } = mode
        && !target_dir.is_dir()
    {
        bail!("Install directory does not exist: {target_dir:?}");
    }
    if groups.iter().any(|g| g.config.std) {
        match std::env::var("__CARGO_TESTS_ONLY_SRC_ROOT") {
            Ok(root) if Path::new(&root).exists() => {}
            Ok(root) => {
                bail!("__CARGO_TESTS_ONLY_SRC_ROOT points to a non-existent path: {root:?}")
            }
            Err(_) => bail!(
                "__CARGO_TESTS_ONLY_SRC_ROOT is not set (required by std TA builds); \
                 set it to the Rust library source directory"
            ),
        }
    }
    if shape == Shape::Ta && !mode.is_lint() {
        for group in groups {
            let dev_kit = Path::new(
                group
                    .config
                    .env
                    .get("TA_DEV_KIT_DIR")
                    .expect("TA dev kit resolved"),
            );
            let script = dev_kit.join("scripts").join("sign_encrypt.py");
            if !script.exists() {
                bail!("sign script does not exist: {script:?}");
            }
            for member in &group.members {
                let key = member
                    .ta_signing_key
                    .as_ref()
                    .expect("signing key resolved for non-lint TA builds");
                if !key.is_file() {
                    bail!(
                        "package {}: signing key does not exist: {key:?}",
                        member.package_name
                    );
                }
            }
        }
    }
    Ok(())
}

pub fn group_members(resolved: Vec<ResolvedMember>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for ResolvedMember { config, member } in resolved {
        match groups.iter_mut().find(|group| group.config == config) {
            Some(group) => group.members.push(member),
            None => groups.push(Group {
                config,
                members: vec![member],
            }),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::super::Member;
    use super::*;
    use crate::plan::GroupConfig;
    use optee_tool_common::Arch;
    use std::collections::{BTreeMap, BTreeSet};
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    fn resolved(name: &str, arch: Arch, std: bool) -> ResolvedMember {
        ResolvedMember {
            config: GroupConfig {
                arch,
                std,
                target: "target".into(),
                cross_prefix: "prefix-".into(),
                no_default_features: false,
                features: BTreeSet::new(),
                env: BTreeMap::from([("CUSTOM".to_string(), OsString::from("1"))]),
            },
            member: Member {
                package_name: name.into(),
                manifest_dir: PathBuf::from("/workspace").join(name),
                ta_signing_key: None,
            },
        }
    }

    /// Guarantee: members sharing arch/std/features/env are merged and differing configs form separate groups.
    #[test]
    fn groups_members_with_matching_configuration() {
        let groups = group_members(vec![
            resolved("a", Arch::Aarch64, false),
            resolved("b", Arch::Aarch64, false),
            resolved("c", Arch::Arm, false),
            resolved("d", Arch::Aarch64, true),
        ]);
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].members.len(), 2);
        assert_eq!(groups[0].members[0].package_name, "a");
        assert_eq!(groups[0].members[1].package_name, "b");
        assert_eq!(groups[1].members[0].package_name, "c");
        assert_eq!(groups[2].members[0].package_name, "d");
    }

    /// Guarantee: install mode requires the target directory to exist.
    #[test]
    fn validate_install_requires_existing_directory() {
        let dir = tempfile::tempdir().unwrap();
        validate(
            &[],
            Shape::Ca,
            &Mode::Install {
                target_dir: dir.path().to_path_buf(),
            },
        )
        .unwrap();
        let err = validate(
            &[],
            Shape::Ca,
            &Mode::Install {
                target_dir: dir.path().join("missing"),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("Install directory does not exist"));
    }

    /// Guarantee: non-lint TA validation requires both the sign script and every member signing key.
    #[test]
    fn validate_ta_requires_sign_script_and_key() {
        let dir = tempfile::tempdir().unwrap();
        let dev_kit = dir.path();
        fs::create_dir_all(dev_kit.join("scripts")).unwrap();
        let key = dev_kit.join("ta.pem");
        fs::write(&key, "").unwrap();
        let group = Group {
            config: GroupConfig {
                arch: Arch::Aarch64,
                std: false,
                target: "target".into(),
                cross_prefix: "prefix-".into(),
                no_default_features: false,
                features: BTreeSet::new(),
                env: BTreeMap::from([(
                    "TA_DEV_KIT_DIR".to_string(),
                    dev_kit.as_os_str().to_os_string(),
                )]),
            },
            members: vec![Member {
                package_name: "ta".into(),
                manifest_dir: dev_kit.join("ta"),
                ta_signing_key: Some(key.clone()),
            }],
        };
        let err = validate(std::slice::from_ref(&group), Shape::Ta, &Mode::Build).unwrap_err();
        assert!(err.to_string().contains("sign script does not exist"));

        fs::write(dev_kit.join("scripts/sign_encrypt.py"), "").unwrap();
        validate(std::slice::from_ref(&group), Shape::Ta, &Mode::Build).unwrap();

        fs::remove_file(&key).unwrap();
        let err = validate(std::slice::from_ref(&group), Shape::Ta, &Mode::Build).unwrap_err();
        assert!(err.to_string().contains("signing key does not exist"));
    }
}
