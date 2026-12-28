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

//! Helpers shared by `cargo-optee` unit tests.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Writes an executable shell script through a short-lived child process.
///
/// On Linux, executing a file fails with `ETXTBSY` while another process holds
/// a writable descriptor to it. If the test process opens the script for
/// writing, a child forked by another test thread can inherit that descriptor
/// and keep it open until its own `exec`. Writing from a child process means
/// the test process never holds a writable descriptor to the script.
/// See <https://github.com/rust-lang/rust/issues/114554>.
pub fn write_script(path: &Path, contents: &str) {
    // Pass the contents through stdin so quotes, newlines, and other shell
    // metacharacters in the script are never parsed as shell arguments.
    let mut writer = Command::new("/bin/sh")
        .args([
            "-c",
            "cat > \"$1\" && chmod 755 \"$1\"",
            "write-test-script",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", path.display()));
    let mut stdin = writer.stdin.take().unwrap();
    stdin
        .write_all(contents.as_bytes())
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", path.display()));
    drop(stdin);
    let status = writer
        .wait()
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", path.display()));
    assert!(status.success(), "failed to write {}", path.display());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Guarantee: write_script preserves complex script text and creates an executable file.
    #[test]
    fn write_script_preserves_complex_contents() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("script with spaces.sh");
        let contents = "#!/bin/sh\nprintf '%s\\n' \"double quotes\" 'single quotes' \"$HOME\" `echo nope` 100% %s \\\\\n";

        write_script(&script, contents);

        assert_eq!(std::fs::read_to_string(&script).unwrap(), contents);
        assert_eq!(
            std::fs::metadata(&script).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
}
