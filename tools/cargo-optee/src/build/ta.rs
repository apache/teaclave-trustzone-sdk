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

//! Trusted Application builds.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::elf_uuid;
use crate::plan::{ArtifactKind, Group, Member};

use super::artifact::{Artifact, publish_tempfile, strip_binary, tempfile_in};
use super::command::{build_command, collect_group_artifacts, manifest, run_streaming_command};

pub fn build_ta_group(
    group: &Group,
    workspace_root: &Path,
    profile: &str,
) -> Result<Vec<Artifact>> {
    let (mut cmd, _temp_dir) = build_command(group, workspace_root, profile)?;
    let manifests: Vec<PathBuf> = group.members.iter().map(manifest).collect();
    let paths = collect_group_artifacts(
        &mut cmd,
        &manifests,
        ArtifactKind::Bin,
        "Building TA group binaries",
    )?;

    let mut artifacts = Vec::with_capacity(group.members.len());
    for (member, path) in group.members.iter().zip(paths) {
        let stripped = strip_binary(&group.config.cross_prefix, &path)?;
        let uuid = elf_uuid::read_ta_uuid(stripped.path())?;
        artifacts.push(sign_ta(group, member, stripped.path(), uuid)?);
    }
    Ok(artifacts)
}

fn sign_command(script: &Path, uuid: &str, key: &Path, stripped: &Path, out: &Path) -> Command {
    let mut cmd = Command::new("python3");
    cmd.arg(script)
        .arg("--uuid")
        .arg(uuid)
        .arg("--key")
        .arg(key)
        .arg("--in")
        .arg(stripped)
        .arg("--out")
        .arg(out);
    cmd
}

fn set_ta_file_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o644))
        .with_context(|| format!("set permissions on {}", path.display()))
}

fn sign_ta(group: &Group, member: &Member, stripped: &Path, uuid: uuid::Uuid) -> Result<Artifact> {
    println!("Signing TA with signing key {:?}...", member.ta_signing_key);
    let uuid_str = uuid.to_string();
    let dev_kit = Path::new(
        group
            .config
            .env
            .get("TA_DEV_KIT_DIR")
            .expect("TA dev kit resolved"),
    );
    let script = dev_kit.join("scripts").join("sign_encrypt.py");
    let parent = stripped
        .parent()
        .expect("stripped artifact path has a parent");
    let output = parent.join(format!("{uuid_str}.ta"));
    let tmp = tempfile_in(parent, &format!("{uuid_str}.ta."), ".partial")?;
    let key = member
        .ta_signing_key
        .as_ref()
        .expect("signing key resolved for non-lint TA builds");
    let mut cmd = sign_command(&script, &uuid_str, key, stripped, tmp.path());
    run_streaming_command(&mut cmd, "python3")?;
    set_ta_file_permissions(tmp.path())?;
    publish_tempfile(tmp, &output)?;
    println!("SIGN => {uuid_str}");
    println!("TA signed and saved to: {output:?}");
    Ok(Artifact {
        path: output,
        dest_name: format!("{uuid_str}.ta"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: set_ta_file_permissions makes TA signing output world-readable as 0o644.
    #[test]
    fn set_ta_file_permissions_sets_readable_mode() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ta.partial");
        std::fs::write(&file, b"ta").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        set_ta_file_permissions(&file).unwrap();
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o644
        );
    }

    /// Guarantee: the signing command passes script, UUID, key, input, and output paths to python3.
    #[test]
    fn sign_command_passes_expected_arguments() {
        let cmd = sign_command(
            Path::new("/kit/scripts/sign_encrypt.py"),
            "uuid-1",
            Path::new("/keys/ta.pem"),
            Path::new("/out/ta"),
            Path::new("/out/uuid-1.ta.partial"),
        );
        assert_eq!(cmd.get_program().to_string_lossy(), "python3");
        let args: Vec<_> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            vec![
                "/kit/scripts/sign_encrypt.py",
                "--uuid",
                "uuid-1",
                "--key",
                "/keys/ta.pem",
                "--in",
                "/out/ta",
                "--out",
                "/out/uuid-1.ta.partial"
            ]
        );
    }
}
