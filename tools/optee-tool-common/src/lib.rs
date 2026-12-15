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

//! Types shared by the host-side developer tools.

use std::process::Command;
use strum::{Display, EnumString};

/// Target architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumString)]
#[strum(ascii_case_insensitive)]
pub enum Arch {
    /// ARM 64-bit architecture
    #[strum(serialize = "arm64", to_string = "aarch64")]
    Aarch64,
    /// ARM 32-bit architecture
    #[strum(serialize = "arm32", to_string = "arm")]
    Arm,
}

/// A `cargo` command honoring `$CARGO`.
pub fn cargo_command() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

#[cfg(test)]
mod tests {
    use super::Arch;

    /// Guarantee: Display always renders canonical architecture names.
    #[test]
    fn arch_display_uses_canonical_names() {
        assert_eq!(Arch::Aarch64.to_string(), "aarch64");
        assert_eq!(Arch::Arm.to_string(), "arm");
    }

    /// Guarantee: FromStr accepts canonical names and legacy aliases.
    #[test]
    fn arch_parsing_accepts_aliases() {
        assert_eq!("aarch64".parse::<Arch>().unwrap(), Arch::Aarch64);
        assert_eq!("arm64".parse::<Arch>().unwrap(), Arch::Aarch64);
        assert_eq!("arm".parse::<Arch>().unwrap(), Arch::Arm);
        assert_eq!("arm32".parse::<Arch>().unwrap(), Arch::Arm);
    }
}
