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

use super::context::InnerContext;
use crate::operation::{
    Operation, OperationError, OperationOutputs, OperationResult, decode, decode_error,
    decode_success,
};
use crate::{Context, Error, Parameter, Result, Uuid, raw, teec_check_with_origin};
use num_enum::{FromPrimitive, IntoPrimitive};
use std::{
    ptr,
    sync::{Arc, Mutex},
};

/// Session login methods.
#[derive(Copy, Clone, Debug, PartialEq, FromPrimitive, IntoPrimitive)]
#[repr(u32)]
pub enum ConnectionMethods {
    /// No login data is provided.
    LoginPublic = raw::TEEC_LOGIN_PUBLIC,
    /// Login data about the user running the Client Application process is provided.
    LoginUser = raw::TEEC_LOGIN_USER,
    /// Login data about the group running the Client Application process is provided.
    LoginGroup = raw::TEEC_LOGIN_GROUP,
    /// Login data about the running Client Application itself is provided.
    LoginApplication = raw::TEEC_LOGIN_APPLICATION,
    /// Login data about the user and the running Client Application itself is provided.
    LoginUserApplication = raw::TEEC_LOGIN_USER_APPLICATION,
    /// Login data about the group and the running Client Application itself is provided.
    LoginGroupApplication = raw::TEEC_LOGIN_GROUP_APPLICATION,
    /// An unnamed or implementation-defined login type.
    #[num_enum(catch_all)]
    Unknown(u32),
}

/// An opaque, thread-movable OP-TEE session handle.
///
/// `raw::TEEC_Session` mirrors a C struct containing a `*mut`, so Rust cannot
/// infer `Send`. libteec treats the handle as plain data: `TEEC_InvokeCommand`
/// and `TEEC_CloseSession` read `session->imp.session_id` / `session->imp.ctx`
/// and perform an ioctl, with no thread affinity (see `tee_client_api.c` in
/// optee_client). The handle is kept opaque here; the binding does not rely on
/// its layout.
struct RawTeecSession(raw::TEEC_Session);

// SAFETY: `RawTeecSession` is the sole owner of the handle and only ever hands
// it out as `&mut` (see `get_mut`), so callers cannot alias it. Moving it
// between threads is allowed by the libteec API contract: the handle is not
// thread-affine, and the owning `Context` (which owns the underlying fd) is
// kept alive separately by `Session::_ctx`. This assertion covers ownership
// transfer only; it does not imply `Sync`, and `Session` is deliberately not
// `Sync`.
unsafe impl Send for RawTeecSession {}

impl RawTeecSession {
    fn new(raw: raw::TEEC_Session) -> Self {
        Self(raw)
    }

    fn get_mut(&mut self) -> &mut raw::TEEC_Session {
        &mut self.0
    }
}

/// Represents a connection between a client application and a trusted application.
pub struct Session {
    raw: RawTeecSession,

    // Just a holder to ensure InnerContext is not dropped and to eliminate the
    // lifetime constraint, never use it.
    _ctx: Arc<Mutex<InnerContext>>,
}

/// Result of opening a session with an operation.
///
/// On success contains the opened session and decoded operation outputs; on
/// failure contains the error and best-effort error-time parameter outputs.
pub type SessionOpenResult<A, B, C, D> =
    core::result::Result<(Session, OperationOutputs<A, B, C, D>), OperationError<A, B, C, D>>;

impl Session {
    fn from_raw_session(context: &Context, raw_session: raw::TEEC_Session) -> Self {
        Self {
            raw: RawTeecSession::new(raw_session),
            _ctx: context.inner_context(),
        }
    }

    fn open_raw_session(
        context: &Context,
        uuid: Uuid,
        login: ConnectionMethods,
        raw_operation: &mut raw::TEEC_Operation,
    ) -> Result<raw::TEEC_Session> {
        // SAFETY: raw_session is a C struct(TEEC_Session), which zero value is valid.
        let mut raw_session = unsafe { std::mem::zeroed() };
        let mut err_origin: u32 = 0;
        let inner_ctx = context.inner_context();
        let mut guard = match inner_ctx.lock() {
            Ok(guard) => guard,
            // A poisoned lock only records that another thread panicked while
            // holding the context. The underlying `TEEC_Context` is still
            // usable, so recover it rather than failing this unrelated call.
            Err(poisoned) => poisoned.into_inner(),
        };
        let raw_ctx = &mut guard.0;
        let raw_uuid = uuid.as_raw_ptr();
        teec_check_with_origin(
            unsafe {
                raw::TEEC_OpenSession(
                    raw_ctx,
                    &mut raw_session,
                    raw_uuid,
                    u32::from(login),
                    ptr::null(),
                    raw_operation,
                    &mut err_origin,
                )
            },
            err_origin,
        )?;
        Ok(raw_session)
    }

    /// Opens a session with a context, UUID, login method and operation,
    /// returning the decoded outputs (or the error and best-effort error-time
    /// outputs).
    pub(crate) fn open_with_operation<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
        context: &Context,
        uuid: Uuid,
        login: ConnectionMethods,
        mut operation: Operation<A, B, C, D>,
    ) -> SessionOpenResult<A, B, C, D> {
        let mut raw_op = operation.build_raw();
        match Self::open_raw_session(context, uuid, login, &mut raw_op) {
            Ok(raw_session) => {
                // Construct the owning session before decoding so a panic in
                // `Parameter::from_raw` drops and closes it.
                let session = Self::from_raw_session(context, raw_session);
                let outputs = decode_success(&operation, &raw_op.params);
                Ok((session, outputs))
            }
            Err(error) => Err(decode_error(&operation, &raw_op.params, error)),
        }
    }

    /// Invokes `command_id` and returns the decoded outputs.
    ///
    /// # Errors
    ///
    /// Returns the underlying TEE client error.
    pub fn invoke<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
        &mut self,
        command_id: impl Into<u32>,
        operation: Operation<A, B, C, D>,
    ) -> Result<OperationOutputs<A, B, C, D>> {
        self.invoke_with_error_outputs(command_id, operation)
            .map_err(Error::from)
    }

    /// Invokes `command_id` and returns the decoded outputs, or on failure the
    /// error with best-effort error-time parameter outputs attached.
    pub fn invoke_with_error_outputs<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
        &mut self,
        command_id: impl Into<u32>,
        mut operation: Operation<A, B, C, D>,
    ) -> OperationResult<A, B, C, D> {
        let command_id = command_id.into();
        let raw_session = self.raw.get_mut();
        let mut raw_op = operation.build_raw();
        let mut err_origin: u32 = 0;
        let result = teec_check_with_origin(
            unsafe {
                raw::TEEC_InvokeCommand(raw_session, command_id, &mut raw_op, &mut err_origin)
            },
            err_origin,
        );
        decode(&operation, &raw_op.params, result)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            raw::TEEC_CloseSession(self.raw.get_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectionMethods, raw};

    /// Guarantee: every `ConnectionMethods` variant converts to the matching
    /// `TEEC_LOGIN_*` constant and the conversion round-trips through the
    /// primitive login code, so a wrong discriminant can never be sent to
    /// `TEEC_OpenSession`.
    #[test]
    fn connection_methods_round_trip_to_tee_constants() {
        let cases = [
            (ConnectionMethods::LoginPublic, raw::TEEC_LOGIN_PUBLIC),
            (ConnectionMethods::LoginUser, raw::TEEC_LOGIN_USER),
            (ConnectionMethods::LoginGroup, raw::TEEC_LOGIN_GROUP),
            (
                ConnectionMethods::LoginApplication,
                raw::TEEC_LOGIN_APPLICATION,
            ),
            (
                ConnectionMethods::LoginUserApplication,
                raw::TEEC_LOGIN_USER_APPLICATION,
            ),
            (
                ConnectionMethods::LoginGroupApplication,
                raw::TEEC_LOGIN_GROUP_APPLICATION,
            ),
        ];

        for (method, expected) in cases {
            let code = u32::from(method);
            assert_eq!(code, expected, "variant {method:?} has wrong TEEC code");

            let round_tripped = ConnectionMethods::from(code);
            assert_eq!(round_tripped, method);
        }
    }
}
