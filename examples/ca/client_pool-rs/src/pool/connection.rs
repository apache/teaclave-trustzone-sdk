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

use optee_teec::{
    ConnectionMethods, Context, Error, ErrorKind, ErrorOrigin, Operation, Parameter, Session, Uuid,
};
use optee_teec::{ParamNone, ParamTmpRefOutput, ParamValueInput};
use proto::client_pool::Command;

pub struct Connection {
    session: Session,
    identity: [u8; proto::client_pool::IDENTITY_SIZE],
    last_err: Option<Error>,
}

impl Connection {
    pub fn new(ctx: &Context, uuid: Uuid) -> optee_teec::Result<Self> {
        let mut identity = [0_u8; proto::client_pool::IDENTITY_SIZE];
        let (session, _) = {
            let operation = Operation::new(
                ParamTmpRefOutput::new(&mut identity),
                ParamNone,
                ParamNone,
                ParamNone,
            );
            ctx.open_session_with_operation(uuid, ConnectionMethods::LoginPublic, operation)?
        };
        Ok(Connection {
            session,
            identity,
            last_err: None,
        })
    }

    pub fn invoke_command<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
        &mut self,
        command_id: impl Into<u32>,
        operation: Operation<A, B, C, D>,
    ) -> optee_teec::Result<()> {
        let result = self.session.invoke(command_id, operation).map(|_| ());
        self.last_err = result.clone().err();
        result
    }

    pub fn identity(&self) -> &[u8] {
        &self.identity
    }

    // Check if this session still valid.
    // We currently consider the session valid unless it is marked as dead.
    // So if the command returns ErrorKind::TargetDead and ErrorOrigin is not
    // the TA, the session is not valid anymore.
    //
    // One of the scenario is:
    // Refer to "TEE Internal Core API Specification – Public Release v1.3.1"
    // - From the client’s point of view, when a Trusted Application
    //   panics, the client commands SHALL return the error
    //   TEE_ERROR_TARGET_DEAD with an origin value of TEE_ORIGIN_TEE
    //   until the session is closed.
    pub fn valid(&self) -> optee_teec::Result<()> {
        if let Some(err) = self.last_err.as_ref() {
            if err.kind() == ErrorKind::TargetDead
                && err.origin().is_some_and(|x| x != ErrorOrigin::TA)
            {
                return Err(err.clone());
            }
        }
        Ok(())
    }
}

pub fn tee_wait(session: &mut Connection, milliseconds: u32) -> optee_teec::Result<()> {
    let operation = Operation::new(
        ParamValueInput::new(milliseconds, 0),
        ParamNone,
        ParamNone,
        ParamNone,
    );
    session.invoke_command(Command::Sleep, operation)
}
