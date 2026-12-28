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

mod memref;
mod none;
mod types;
mod value;

pub use self::memref::{ParamTmpRefInout, ParamTmpRefInput, ParamTmpRefOutput, ReportedSize};
pub use self::none::ParamNone;
pub use self::types::ParamType;
pub use self::value::{ParamValueInout, ParamValueInput, ParamValueOutput};

use crate::raw;

/// A typed TEE operation parameter.
///
/// Each parameter type defines how it is encoded into the raw
/// [`raw::TEEC_Parameter`] union and how the value written back by the TEE is
/// decoded into its [`Parameter::Output`] type.
///
/// Decoding through [`Parameter::from_raw`] is infallible. Values that refer
/// to lengths or indices returned by the TEE are trusted outputs; callers may
/// still add defensive validation before use if desired.
///
/// [`Parameter::from_raw_on_error`] is a best-effort decoder used when an
/// operation-bearing call returns an error. Its [`Parameter::ErrorOutput`] is
/// typically `()`; implementations that can provide meaningful error-time data
/// may choose a richer type.
///
/// # Safety
///
/// Implementations must uphold these invariants:
///
/// - The [`ParamType`] returned by [`Parameter::encode`] must match the active
///   union member of the returned [`raw::TEEC_Parameter`].
/// - Any memory pointer encoded in the raw parameter must remain valid for the
///   duration of the TEE operation, be properly aligned, and have the correct
///   length and access permissions for its direction.
/// - Input memory references are read-only for the TEE. Although the C ABI
///   models `TEEC_TempMemoryReference::buffer` as `*mut c_void`, matching that
///   ABI must not be used to write through an input parameter's pointer; doing
///   so would mutate memory behind a Rust shared reference. Input parameter
///   implementations may cast `&[u8]` to `*mut _` only when the TEE side is
///   guaranteed not to write through it.
/// - Pointer values must not point into fields of the parameter descriptor that
///   can become invalid when the descriptor is moved inside an `Operation`.
/// - [`Parameter::from_raw`] and [`Parameter::from_raw_on_error`] must only
///   read the union member corresponding to this parameter's own
///   [`Parameter::encode`] output. They must not fabricate references; outputs
///   must remain valid after the `Operation` is dropped and must not borrow
///   shared or raw operation memory.
///
/// Because `Operation` construction and operation-bearing `Session`/`Context`
/// methods are safe APIs that call into these methods, implementing this trait
/// is `unsafe`.
pub unsafe trait Parameter {
    /// The value extracted after a successful TEE operation.
    type Output;

    /// The best-effort value extracted from the raw parameter when an
    /// operation-bearing call returns an error.
    ///
    /// The `error` argument to [`Parameter::from_raw_on_error`] is available
    /// for implementations whose error-time output depends on the failure
    /// kind: for example, a parameter might expose a reported size on
    /// `ShortBuffer` but suppress it on local communication errors. Most
    /// parameters use `()` and ignore the error argument.
    type ErrorOutput;

    /// Encodes this parameter into the wire-level parameter type and union
    /// value passed to libteec.
    ///
    /// Takes `&mut self` so output parameters holding `&mut [u8]` can derive a
    /// mutable raw pointer with correct provenance.
    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter);

    /// Decodes the parameter value written back by a successful TEE
    /// operation.
    ///
    /// # Safety
    ///
    /// - `raw` must come from a successfully completed TEE operation.
    /// - `raw` must be the result of the operation slot for which this object's
    ///   [`Parameter::encode`] was called.
    /// - Implementations may only read the union member corresponding to their
    ///   own encoded parameter type.
    #[allow(clippy::wrong_self_convention)]
    unsafe fn from_raw(&self, raw: &raw::TEEC_Parameter) -> Self::Output;

    /// Decodes the best-effort parameter value after an operation-bearing call
    /// returned an error.
    ///
    /// The raw parameter may contain a TEE-written value, a partially written
    /// value, or the original encoded value if the TEE did not run (for
    /// example when libteec parameter preprocessing or the ioctl failed).
    ///
    /// The `error` argument is kept for implementations that need to tailor
    /// their error-time output to the failure type: for example, returning a
    /// value when the error is `ShortBuffer` but suppressing it for local
    /// communication errors. It can be inspected via [`crate::Error::kind`]
    /// and [`crate::Error::origin`]. Implementations that do not need this
    /// distinction may ignore it.
    ///
    /// # Safety
    ///
    /// - `raw` must be the operation slot for which this object's
    ///   [`Parameter::encode`] was called; it may be post-processed by libteec
    ///   or still be the original encoded value.
    /// - `raw` must not be assumed to contain fully validated output data, and
    ///   implementations must only read the union member they initialized in
    ///   [`Parameter::encode`] so this remains valid when the TEE did not run.
    /// - Implementations must not return references into shared or raw
    ///   operation memory.
    #[allow(clippy::wrong_self_convention)]
    unsafe fn from_raw_on_error(
        &self,
        raw: &raw::TEEC_Parameter,
        error: &crate::Error,
    ) -> Self::ErrorOutput;
}
