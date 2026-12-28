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

mod build;
mod cli;
mod elf_uuid;
mod plan;
#[cfg(test)]
mod test_support;

use clap::Parser;
use std::env;
use std::process;

use cli::{
    CABuildArgs, Command, CommonBuildArgs, ComponentCommand, InstallCommand, TABuildArgs, UuidKind,
};
use plan::{Mode, Options, Shape};

fn std_override(std: bool, no_std: bool) -> Option<bool> {
    if std {
        Some(true)
    } else if no_std {
        Some(false)
    } else {
        None
    }
}

fn options(
    common: CommonBuildArgs,
    std: Option<bool>,
    ta_dev_kit_dir: Option<std::path::PathBuf>,
    optee_client_export: Option<std::path::PathBuf>,
    ta_signing_key: Option<std::path::PathBuf>,
) -> Options {
    let features = cli::parse_features(common.features.as_deref());
    Options {
        manifest_path: common.manifest_path,
        arch: common.arch,
        profile: common.profile,
        env: common.env,
        no_default_features: common.no_default_features,
        features,
        packages: common.packages,
        workspace: common.workspace,
        exclude: common.exclude,
        std,
        ta_dev_kit_dir,
        optee_client_export,
        ta_signing_key,
    }
}

fn ta_options(args: TABuildArgs) -> Options {
    let TABuildArgs {
        common,
        std,
        no_std,
        ta_dev_kit_dir,
        signing_key,
    } = args;
    options(
        common,
        std_override(std, no_std),
        ta_dev_kit_dir,
        None,
        signing_key,
    )
}

fn ca_options(args: CABuildArgs) -> Options {
    let CABuildArgs {
        common,
        optee_client_export,
    } = args;
    options(common, None, None, optee_client_export, None)
}

fn component_request(mode: Mode, command: ComponentCommand) -> (Shape, Mode, Options) {
    match command {
        ComponentCommand::Ta { build_cmd } => (Shape::Ta, mode, ta_options(build_cmd)),
        ComponentCommand::Ca { build_cmd } => (Shape::Ca, mode, ca_options(build_cmd)),
        ComponentCommand::Plugin { build_cmd } => (Shape::Plugin, mode, ca_options(build_cmd)),
    }
}

fn execute(cmd: Command) -> anyhow::Result<()> {
    let (shape, mode, options) = match cmd {
        Command::InspectUuid { kind, elf } => {
            let uuid = match kind {
                UuidKind::Ta => elf_uuid::read_ta_uuid(&elf)?,
                UuidKind::Plugin => elf_uuid::read_plugin_uuid(&elf)?,
            };
            println!("{uuid}");
            return Ok(());
        }
        Command::Build(cmd) => component_request(Mode::Build, cmd),
        Command::Clippy(cmd) => component_request(Mode::Lint, cmd),
        Command::Install(cmd) => match cmd {
            InstallCommand::Ta(args) => (
                Shape::Ta,
                Mode::Install {
                    target_dir: args.target.target_dir,
                },
                ta_options(args.build_cmd),
            ),
            InstallCommand::Ca(args) => (
                Shape::Ca,
                Mode::Install {
                    target_dir: args.target.target_dir,
                },
                ca_options(args.build_cmd),
            ),
            InstallCommand::Plugin(args) => (
                Shape::Plugin,
                Mode::Install {
                    target_dir: args.target.target_dir,
                },
                ca_options(args.build_cmd),
            ),
        },
    };
    let plan = plan::make(shape, mode, options)?;
    build::execute(&plan)
}

fn main() {
    let mut args: Vec<std::ffi::OsString> = env::args_os().collect();
    if args.get(1).is_some_and(|a| a.to_str() == Some("optee")) {
        args.remove(1);
    }
    let cli = cli::Cli::parse_from(args);
    if let Err(e) = execute(cli.cmd) {
        eprintln!("Error: {e:#}");
        process::exit(1);
    }
}
