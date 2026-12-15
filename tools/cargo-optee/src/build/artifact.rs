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

//! Build artifact representation and filesystem helpers.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::command::run_streaming_command;

pub struct Artifact {
    pub path: PathBuf,
    pub dest_name: String,
}

pub fn tempfile_in(parent: &Path, prefix: &str, suffix: &str) -> Result<tempfile::NamedTempFile> {
    tempfile::Builder::new()
        .prefix(prefix)
        .suffix(suffix)
        .tempfile_in(parent)
        .with_context(|| format!("create temp in {}", parent.display()))
}

pub fn publish_tempfile(tmp: tempfile::NamedTempFile, dest: &Path) -> Result<()> {
    tmp.persist(dest)
        .map_err(|e| e.error)
        .map(|_| ())
        .with_context(|| format!("failed to publish tempfile to {}", dest.display()))
}

pub fn strip_to_tempfile(objcopy: &str, binary_path: &Path) -> Result<tempfile::NamedTempFile> {
    let file_name = binary_path
        .file_name()
        .and_then(|n| n.to_str())
        .expect("cargo artifact path has a file name");
    let parent = binary_path
        .parent()
        .expect("cargo artifact path has a parent");
    let stripped = tempfile_in(parent, &format!("stripped_{file_name}."), "")?;
    let mut cmd = Command::new(objcopy);
    cmd.arg("--strip-unneeded")
        .arg(binary_path)
        .arg(stripped.path());
    run_streaming_command(&mut cmd, objcopy)?;
    Ok(stripped)
}

pub fn strip_binary(cross_prefix: &str, path: &Path) -> Result<tempfile::NamedTempFile> {
    println!("Stripping binary...");
    strip_to_tempfile(&format!("{cross_prefix}objcopy"), path)
}

pub fn strip_ca_binary(cross_prefix: &str, path: &Path) -> Result<PathBuf> {
    let tmp = strip_binary(cross_prefix, path)?;
    fs::set_permissions(tmp.path(), fs::metadata(path)?.permissions())?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .expect("cargo artifact path has a file name");
    let stripped = path.with_file_name(format!("{file_name}.stripped"));
    publish_tempfile(tmp, &stripped)?;
    Ok(stripped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fake_objcopy(dir: &Path) -> String {
        let script = dir.join("tool-objcopy");
        std::fs::write(&script, "#!/bin/sh\ncp \"$2\" \"$3\"\n").unwrap();
        let mut permissions = std::fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&script, permissions).unwrap();
        format!("{}/tool-", dir.display())
    }

    /// Guarantee: publish_tempfile atomically replaces the destination with tempfile contents.
    #[test]
    fn publish_tempfile_replaces_destination() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("artifact");
        std::fs::write(&dest, b"old").unwrap();
        let tmp = tempfile_in(dir.path(), "artifact.", ".partial").unwrap();
        std::fs::write(tmp.path(), b"new").unwrap();

        publish_tempfile(tmp, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
    }

    /// Guarantee: strip_binary runs the prefix objcopy and leaves the original binary intact.
    #[test]
    fn strip_binary_uses_prefix_objcopy() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("binary");
        std::fs::write(&source, b"binary-bytes").unwrap();
        let prefix = fake_objcopy(dir.path());

        let stripped = strip_binary(&prefix, &source).unwrap();
        assert_eq!(std::fs::read(stripped.path()).unwrap(), b"binary-bytes");
        assert_eq!(std::fs::read(&source).unwrap(), b"binary-bytes");
    }

    /// Guarantee: strip_ca_binary publishes a sibling .stripped file and preserves source permissions.
    #[test]
    fn strip_ca_binary_publishes_stripped_file_with_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("binary");
        std::fs::write(&source, b"binary-bytes").unwrap();
        let mut permissions = std::fs::metadata(&source).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&source, permissions).unwrap();
        let prefix = fake_objcopy(dir.path());

        let stripped = strip_ca_binary(&prefix, &source).unwrap();
        assert_eq!(stripped, dir.path().join("binary.stripped"));
        assert_eq!(std::fs::read(&stripped).unwrap(), b"binary-bytes");
        assert_eq!(
            std::fs::metadata(&stripped).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
}
