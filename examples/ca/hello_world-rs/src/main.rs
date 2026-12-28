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

use optee_teec::ParamNone;
use optee_teec::{Context, Operation, ParamValueInout, Session, Uuid};
use proto::hello_world::{Command, UUID};

fn hello_world(session: &mut Session) -> optee_teec::Result<()> {
    let initial_value = 29;
    let operation = Operation::new(
        ParamValueInout::new(initial_value, 0),
        ParamNone,
        ParamNone,
        ParamNone,
    );

    println!("original value is {:?}", initial_value);

    let ((inc_value, inc_b), _, _, _) = session.invoke(Command::IncValue, operation)?;
    println!("inc value is {:?}", inc_value);

    let operation = Operation::new(
        ParamValueInout::new(inc_value, inc_b),
        ParamNone,
        ParamNone,
        ParamNone,
    );
    let ((dec_value, _), _, _, _) = session.invoke(Command::DecValue, operation)?;
    println!("dec value is {:?}", dec_value);
    Ok(())
}

fn main() -> optee_teec::Result<()> {
    let ctx = Context::new()?;
    let uuid = Uuid::parse_str(UUID)?;
    let mut session = ctx.open_session(uuid)?;

    hello_world(&mut session)?;

    println!("Success");
    Ok(())
}
