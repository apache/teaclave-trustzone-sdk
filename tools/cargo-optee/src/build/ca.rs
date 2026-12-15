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

//! CA and plugin builds.

use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

use crate::elf_uuid;
use crate::plan::{Group, Shape};

use super::artifact::{Artifact, publish_tempfile, strip_ca_binary, tempfile_in};
use super::command::{build_command, collect_group_artifacts, manifest};

pub fn build_ca_group(
    group: &Group,
    workspace_root: &Path,
    shape: Shape,
    profile: &str,
) -> Result<Vec<Artifact>> {
    let kind = shape.artifact_kind();
    let (mut cmd, _temp_dir) = build_command(group, workspace_root, profile)?;
    let manifests: Vec<PathBuf> = group.members.iter().map(manifest).collect();
    let description = format!("Building {shape} group artifacts");
    let paths = collect_group_artifacts(&mut cmd, &manifests, kind, &description)?;

    let mut artifacts = Vec::with_capacity(group.members.len());
    for path in paths {
        let artifact = if shape == Shape::Plugin {
            let uuid = elf_uuid::read_plugin_uuid(&path)?;
            let dest_name = format!("{uuid}.plugin.so");
            let dest = path.with_file_name(&dest_name);
            let path = copy_plugin(&path, uuid, &dest)?;
            Artifact { path, dest_name }
        } else {
            let dest_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .expect("cargo artifact path has a file name")
                .to_owned();
            let path = strip_ca_binary(&group.config.cross_prefix, &path)?;
            Artifact { path, dest_name }
        };
        artifacts.push(artifact);
    }
    Ok(artifacts)
}

fn copy_plugin(src: &Path, uuid: uuid::Uuid, dest: &Path) -> Result<PathBuf> {
    println!("Processing plugin...");
    let parent = src.parent().expect("plugin artifact path has a parent");
    let tmp = tempfile_in(parent, &format!("{uuid}.plugin.so."), "")?;
    fs::copy(src, tmp.path())?;
    publish_tempfile(tmp, dest)?;
    Ok(dest.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: copy_plugin publishes source bytes to the UUID-named destination.
    #[test]
    fn copy_plugin_copies_contents_to_destination() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("plugin.so");
        std::fs::write(&src, b"plugin-bytes").unwrap();
        let uuid = uuid::Uuid::from_u128(1);
        let dest = dir.path().join(format!("{uuid}.plugin.so"));
        let result = copy_plugin(&src, uuid, &dest).unwrap();
        assert_eq!(result, dest);
        assert_eq!(std::fs::read(&dest).unwrap(), b"plugin-bytes");
        assert_eq!(std::fs::read(&src).unwrap(), b"plugin-bytes");
    }
}
