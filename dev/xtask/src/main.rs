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

mod doc_check;
mod parity_matrix;
mod release_check;
mod verify_deps;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "xtask", about = "Workspace governance tasks")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Verify workspace DAG boundaries, zero-unsafe policy, Cargo.toml style, and repository hygiene.
    VerifyDeps,
    /// Generate docs/compatibility/parity-matrix.md from tests/contracts fixtures.
    ParityMatrix,
    /// Build rustdoc with -D warnings and execute workspace doctests.
    DocCheck,
    /// Verify ASF release artifacts, license/notice files, and release scripts.
    ReleaseCheck,
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::VerifyDeps => verify_deps::run(),
        Command::ParityMatrix => parity_matrix::run(),
        Command::DocCheck => doc_check::run(),
        Command::ReleaseCheck => release_check::run(),
    };
    if let Err(err) = result {
        eprintln!("xtask failed: {err}");
        std::process::exit(1);
    }
}
