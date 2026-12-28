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

use crate::{
    ConnectionMethods, Error, Operation, ParamNone, Parameter, Result, Session, SessionOpenResult,
    Uuid, raw, teec_check,
};
use std::{
    ptr,
    sync::{Arc, Mutex},
};

pub struct InnerContext(pub raw::TEEC_Context);

impl Drop for InnerContext {
    fn drop(&mut self) {
        unsafe {
            raw::TEEC_FinalizeContext(&mut self.0);
        }
    }
}

/// An abstraction of the logical connection between a client application and a
/// TEE.
pub struct Context {
    // Sessions keep an `Arc` clone so the OP-TEE context outlives them. The
    // mutex serializes access to the shared handle and makes it `Send + Sync`:
    // `raw::TEEC_Context` contains only scalars, so `Arc<Mutex<InnerContext>>`
    // gets both traits automatically, without any `unsafe impl`.
    raw: Arc<Mutex<InnerContext>>,
}

impl Context {
    /// Creates a TEE client context object.
    ///
    /// # Examples
    ///
    /// ``` no_run
    /// # use optee_teec::Context;
    /// # fn main() -> optee_teec::Result<()> {
    /// let _ctx = Context::new()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn new() -> Result<Context> {
        // SAFETY:
        // raw_ctx is a C struct(TEEC_Context), which zero value is valid.
        let mut raw_ctx = unsafe { std::mem::zeroed() };
        teec_check(unsafe { raw::TEEC_InitializeContext(ptr::null_mut(), &mut raw_ctx) })?;
        Ok(Self {
            raw: Arc::new(Mutex::new(InnerContext(raw_ctx))),
        })
    }

    /// Opens a new session with the specified trusted application.
    ///
    /// This is a convenience wrapper around
    /// [`Context::open_session_with_operation`] using
    /// `ConnectionMethods::LoginPublic` and no initial operation.
    ///
    /// The target trusted application is specified by `uuid`.
    ///
    /// # Examples
    ///
    /// ``` no_run
    /// use optee_teec::{Context, ErrorKind, Uuid};
    ///
    /// fn main() -> optee_teec::Result<()> {
    ///     let ctx = Context::new()?;
    ///     let uuid = Uuid::parse_str("8abcf200-2450-11e4-abe2-0002a5d5c51b").map_err(|err| {
    ///         println!("bad uuid: {:?}", err);
    ///         ErrorKind::BadParameters
    ///     })?;
    ///     let session = ctx.open_session(uuid)?;
    ///     Ok(())
    /// }
    /// ```
    pub fn open_session(&self, uuid: Uuid) -> Result<Session> {
        self.open_session_with_operation(
            uuid,
            ConnectionMethods::LoginPublic,
            Operation::new(ParamNone, ParamNone, ParamNone, ParamNone),
        )
        .map(|(session, _)| session)
        .map_err(Error::from)
    }

    /// Opens a new session with the specified trusted application using the
    /// given login method and operation parameters.
    ///
    /// The target trusted application is specified by `uuid`.
    ///
    /// # Examples
    ///
    /// ``` no_run
    /// use optee_teec::{
    ///     ConnectionMethods, Context, ErrorKind, Operation, ParamNone, ParamValueInout, Uuid,
    /// };
    ///
    /// fn main() -> optee_teec::Result<()> {
    ///     let ctx = Context::new()?;
    ///     let uuid = Uuid::parse_str("8abcf200-2450-11e4-abe2-0002a5d5c51b").map_err(|err| {
    ///         println!("bad uuid: {:?}", err);
    ///         ErrorKind::BadParameters
    ///     })?;
    ///     let p0 = ParamValueInout::new(42, 0);
    ///     let operation = Operation::new(p0, ParamNone, ParamNone, ParamNone);
    ///     let (_session, _outputs) =
    ///         ctx.open_session_with_operation(uuid, ConnectionMethods::LoginPublic, operation)?;
    ///     Ok(())
    /// }
    /// ```
    pub fn open_session_with_operation<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
        &self,
        uuid: Uuid,
        login: ConnectionMethods,
        operation: Operation<A, B, C, D>,
    ) -> SessionOpenResult<A, B, C, D> {
        Session::open_with_operation(self, uuid, login, operation)
    }
}

// Internal usage only
impl Context {
    // Sessions clone the shared handle; the mutex inside serializes access, so
    // sharing a `&Context` is enough.
    pub(crate) fn inner_context(&self) -> Arc<Mutex<InnerContext>> {
        self.raw.clone()
    }
}
