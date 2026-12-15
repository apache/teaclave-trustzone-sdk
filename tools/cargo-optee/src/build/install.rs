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

//! Artifact installation.

use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

use super::artifact::{Artifact, publish_tempfile, tempfile_in};

pub fn publish_install(pending: Vec<Artifact>, target_dir: &Path) -> Result<()> {
    let mut staged = Vec::with_capacity(pending.len());
    for item in &pending {
        let tmp = tempfile_in(target_dir, &format!("{}.", item.dest_name), ".partial")?;
        fs::copy(&item.path, tmp.path())
            .with_context(|| format!("copy {} to {}", item.path.display(), tmp.path().display()))?;
        staged.push((tmp, target_dir.join(&item.dest_name)));
    }
    for (tmp, dest) in staged {
        publish_tempfile(tmp, &dest)?;
        println!("installed to: {dest:?}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarantee: publish_install copies every artifact to its destination name with original bytes.
    #[test]
    fn publish_install_copies_artifacts_to_destination_names() {
        let src_dir = tempfile::tempdir().unwrap();
        let dest_dir = tempfile::tempdir().unwrap();
        let source = src_dir.path().join("input.bin");
        std::fs::write(&source, b"payload").unwrap();
        let pending = vec![Artifact {
            path: source,
            dest_name: "uuid.ta".into(),
        }];
        publish_install(pending, dest_dir.path()).unwrap();
        assert_eq!(
            std::fs::read(dest_dir.path().join("uuid.ta")).unwrap(),
            b"payload"
        );
    }
}
