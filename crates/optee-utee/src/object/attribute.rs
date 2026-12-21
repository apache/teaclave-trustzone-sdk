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

use core::marker;

use optee_utee_sys as raw;

/// A general attribute (buffer or value) that can be used to populate an object or to specify
/// operation parameters.
///
/// The `'a` lifetime tracks the buffer borrowed by reference attributes created with
/// [`Attribute::from_ref`]. Value attributes created with [`Attribute::from_value`] do not
/// borrow any memory.
///
/// Reference and value attributes can be mixed in the same `&[Attribute<'_>]` slice:
///
/// ```no_run
/// use optee_utee::{Attribute, AttributeId};
///
/// # fn demo(prime: &[u8], public: &[u8], x_bits: u32) {
/// let attrs = [
///     Attribute::from_ref(AttributeId::DhPrime, prime),
///     Attribute::from_ref(AttributeId::DhPublicValue, public),
///     Attribute::from_value(AttributeId::DhXBits, x_bits, 0),
/// ];
/// # let _ = attrs;
/// # }
/// ```
///
/// An `Attribute` created from a borrowed buffer cannot outlive that buffer:
///
/// ```compile_fail
/// use optee_utee::{Attribute, AttributeId};
///
/// fn escape_buffer() -> Attribute<'static> {
///     let buffer = [0u8; 4];
///     Attribute::from_ref(AttributeId::SecretValue, &buffer)
/// }
/// ```
#[repr(transparent)]
pub struct Attribute<'a> {
    raw: raw::TEE_Attribute,
    _marker: marker::PhantomData<&'a [u8]>,
}

const _: () = {
    assert!(
        core::mem::size_of::<Attribute<'static>>() == core::mem::size_of::<raw::TEE_Attribute>()
    );
    assert!(
        core::mem::align_of::<Attribute<'static>>() == core::mem::align_of::<raw::TEE_Attribute>()
    );
};

impl<'a> Attribute<'a> {
    /// Populate a single attribute with a reference to a buffer.
    ///
    /// This corresponds to the GP `TEE_InitRefAttribute` function.
    ///
    /// # Parameters
    ///
    /// 1) `id`: The [AttributeId](crate::AttributeId) is an identifier of the
    ///    attribute to populate.
    /// 2) `buffer`: Read-only input buffer that holds the content of the
    ///    attribute. The underlying `TEE_InitRefAttribute` call defines the
    ///    GP validation for the attribute descriptor.
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// # use optee_utee::{Attribute, AttributeId};
    /// let attr = Attribute::from_ref(AttributeId::SecretValue, &[0u8; 1]);
    /// ```
    pub fn from_ref(id: AttributeId, buffer: &'a [u8]) -> Self {
        // SAFETY: `TEE_Attribute` is a plain C struct whose zero value is valid.
        let mut raw = unsafe { core::mem::zeroed() };
        // SAFETY: `raw` is a valid, writable TEE_Attribute and `buffer` is a
        // readable slice for the lifetime `'a` enforced by PhantomData.
        unsafe {
            raw::TEE_InitRefAttribute(&mut raw, id as u32, buffer.as_ptr().cast(), buffer.len());
        }
        Self {
            raw,
            _marker: marker::PhantomData,
        }
    }

    /// Populate a single attribute with two u32 values.
    ///
    /// This corresponds to the GP `TEE_InitValueAttribute` function.
    ///
    /// # Parameters
    ///
    /// 1) `id`: The [AttributeId](crate::AttributeId) is an identifier of the
    ///    attribute to populate.
    /// 2) `a`, `b`: u32 values to assign to the members of the value attribute.
    ///    The underlying `TEE_InitValueAttribute` call defines the GP validation
    ///    for the attribute descriptor.
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// # use optee_utee::{Attribute, AttributeId};
    /// let attr = Attribute::from_value(AttributeId::RsaPssSaltLength, 32, 0);
    /// ```
    pub fn from_value(id: AttributeId, a: u32, b: u32) -> Self {
        // SAFETY: `TEE_Attribute` is a plain C struct whose zero value is valid.
        let mut raw = unsafe { core::mem::zeroed() };
        // SAFETY: `raw` is a valid, writable TEE_Attribute.
        unsafe {
            raw::TEE_InitValueAttribute(&mut raw, id as u32, a, b);
        }
        Self {
            raw,
            _marker: marker::PhantomData,
        }
    }

    /// Wrap a raw `TEE_Attribute` received from C or other FFI code.
    ///
    /// # Safety
    ///
    /// The caller must ensure `raw` is a valid `TEE_Attribute` initialized
    /// according to GP semantics:
    ///
    /// - `attributeID` and the active member of `content` correspond;
    /// - if it is a reference attribute, `content.ref.buffer` points to an
    ///   initialized buffer that is valid for reading `content.ref.length`
    ///   bytes for the entire lifetime `'a`;
    /// - for the entire lifetime `'a`, the reference buffer is not written
    ///   through any alias, including outside the TEE call itself;
    /// - `content.ref.buffer` is not null unless `content.ref.length` is zero
    ///   and the underlying GP API permits that combination.
    ///
    /// The lifetime `'a` is inferred from the use site or chosen explicitly by
    /// the caller; it must not outlive the actual validity of the reference
    /// buffer. Do not annotate the result as `Attribute<'static>` unless the
    /// buffer is truly valid for `'static`.
    ///
    /// This constructor does not inspect `attributeID` to infer the attribute
    /// kind; the caller is responsible for the GP-supported layout.
    pub unsafe fn from_raw(raw: raw::TEE_Attribute) -> Self {
        Self {
            raw,
            _marker: marker::PhantomData,
        }
    }

    /// Return a pointer to the raw `TEE_Attribute`.
    ///
    /// The pointer is valid only while `self` is alive and borrowed, and must
    /// not be used after a mutation through [`as_raw_mut`](Self::as_raw_mut).
    /// Passing it to a C function requires an `unsafe` FFI call at the call
    /// site.
    pub fn as_raw(&self) -> *const raw::TEE_Attribute {
        &self.raw
    }

    /// Return a mutable pointer to the raw `TEE_Attribute`.
    ///
    /// The pointer is valid only while `self` is alive. Modifying the
    /// attribute through this pointer requires `unsafe`. The caller must
    /// preserve the `Attribute<'a>` invariants: a reference attribute must
    /// still point to a valid buffer that remains readable for the lifetime
    /// `'a`, `attributeID`/`content` must remain consistent, and the buffer
    /// must not be replaced with a shorter-lived or dangling buffer. Do not
    /// keep or dereference a pointer previously obtained from
    /// [`as_raw`](Self::as_raw) across a mutation through this pointer, and do
    /// not create overlapping mutable aliases while using it.
    pub fn as_raw_mut(&mut self) -> *mut raw::TEE_Attribute {
        &mut self.raw
    }
}

/// Return a pointer to the embedded raw descriptors in an `Attribute` slice.
///
/// `Attribute` is `#[repr(transparent)]` over `TEE_Attribute`, so the slice
/// has the same element layout as a C array of `TEE_Attribute`.
///
/// The returned pointer is valid only while `attrs` is alive and borrowed,
/// and must only be used for synchronous read-only FFI calls during that
/// borrow.
pub(crate) fn raw_slice_ptr(attrs: &[Attribute<'_>]) -> *const raw::TEE_Attribute {
    attrs.as_ptr().cast()
}

#[derive(Clone, Copy, strum::Display)]
#[repr(u32)]
pub enum AttributeId {
    /// Used for all secret keys for symmetric ciphers, MACs, and HMACs
    SecretValue = raw::TEE_ATTR_SECRET_VALUE,
    /// RSA modulus: `n`
    RsaModulus = raw::TEE_ATTR_RSA_MODULUS,
    /// RSA public key exponent: `e`
    RsaPublicExponent = raw::TEE_ATTR_RSA_PUBLIC_EXPONENT,
    /// RSA private key exponent: `d`
    RsaPrivateExponent = raw::TEE_ATTR_RSA_PRIVATE_EXPONENT,
    /// RSA prime number: `p`
    RsaPrime1 = raw::TEE_ATTR_RSA_PRIME1,
    /// RSA prime number: `q`
    RsaPrime2 = raw::TEE_ATTR_RSA_PRIME2,
    /// RSA exponent: `dp`
    RsaExponent1 = raw::TEE_ATTR_RSA_EXPONENT1,
    /// RSA exponent: `dq`
    RsaExponent2 = raw::TEE_ATTR_RSA_EXPONENT2,
    /// RSA coefficient: `iq`
    RsaCoefficient = raw::TEE_ATTR_RSA_COEFFICIENT,
    /// DSA prime number: `p`
    DsaPrime = raw::TEE_ATTR_DSA_PRIME,
    /// DSA sub prime number: `q`
    DsaSubprime = raw::TEE_ATTR_DSA_SUBPRIME,
    /// DSA base: `g`
    DsaBase = raw::TEE_ATTR_DSA_BASE,
    /// DSA public value: `y`
    DsaPublicValue = raw::TEE_ATTR_DSA_PUBLIC_VALUE,
    /// DSA private value: `x`
    DsaPrivateValue = raw::TEE_ATTR_DSA_PRIVATE_VALUE,
    /// Diffie-Hellman prime number: `p`
    DhPrime = raw::TEE_ATTR_DH_PRIME,
    /// Diffie-Hellman subprime number: `q`
    DhSubprime = raw::TEE_ATTR_DH_SUBPRIME,
    /// Diffie-Hellman base: `g`
    DhBase = raw::TEE_ATTR_DH_BASE,
    /// Diffie-Hellman x bits: `l`
    DhXBits = raw::TEE_ATTR_DH_X_BITS,
    /// Diffie-Hellman public value: `y`
    DhPublicValue = raw::TEE_ATTR_DH_PUBLIC_VALUE,
    /// Diffie-Hellman public value: `x`
    DhPrivateValue = raw::TEE_ATTR_DH_PRIVATE_VALUE,
    /// PBKDF2 password, bytes of the password
    Pbkdf2Password = raw::TEE_ATTR_PBKDF2_PASSWORD,
    /// PBKDF2 salt, bytes of the salt
    Pbkdf2Salt = raw::TEE_ATTR_PBKDF2_SALT,
    /// PBKDF2 iteration count
    Pbkdf2IterationCount = raw::TEE_ATTR_PBKDF2_ITERATION_COUNT,
    /// PBKDF2 derived key material length in bytes
    Pbkdf2DkmLength = raw::TEE_ATTR_PBKDF2_DKM_LENGTH,
    RsaOaepLabel = raw::TEE_ATTR_RSA_OAEP_LABEL,
    RsaOaepMgf1Hash = raw::TEE_ATTR_RSA_OAEP_MGF_HASH,
    RsaPssSaltLength = raw::TEE_ATTR_RSA_PSS_SALT_LENGTH,
    /// ECC public value: `x`
    EccPublicValueX = raw::TEE_ATTR_ECC_PUBLIC_VALUE_X,
    /// ECC public value: `y`
    EccPublicValueY = raw::TEE_ATTR_ECC_PUBLIC_VALUE_Y,
    /// ECC private value: `d`
    EccPrivateValue = raw::TEE_ATTR_ECC_PRIVATE_VALUE,
    /// Ed25519 public value
    Ed25519PublicValue = raw::TEE_ATTR_ED25519_PUBLIC_VALUE,
    /// Ed25519 private value
    Ed25519PrivateValue = raw::TEE_ATTR_ED25519_PRIVATE_VALUE,
    /// X25519 public value
    X25519PublicValue = raw::TEE_ATTR_X25519_PUBLIC_VALUE,
    /// X25519 private value
    X25519PrivateValue = raw::TEE_ATTR_X25519_PRIVATE_VALUE,
    /// ECC Curve algorithm
    EccCurve = raw::TEE_ATTR_ECC_CURVE,
    BitProtected = raw::TEE_ATTR_BIT_PROTECTED,
    BitValue = raw::TEE_ATTR_BIT_VALUE,
}

#[cfg(test)]
mod tests {
    use super::*;
    use optee_utee_sys::{mock_api, mock_utils::SERIAL_TEST_LOCK};

    fn raw_value_attribute(id: AttributeId, a: u32, b: u32) -> raw::TEE_Attribute {
        raw::TEE_Attribute {
            attributeID: id as u32,
            content: raw::TEE_Attribute__bindgen_ty_1 {
                value: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_2 { a, b },
            },
        }
    }

    /// Guarantee: `from_ref` delegates initialization to TEE_InitRefAttribute
    /// with the expected ID, buffer pointer, and buffer length.
    #[test]
    fn from_ref_initializes_with_raw_ffi() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        let buffer = [1u8, 2, 3, 4];
        let expected_ptr = buffer.as_ptr() as usize;
        let expected_id = AttributeId::DhPrime as u32;
        let init = mock_api::TEE_InitRefAttribute_context();
        init.expect()
            .times(1)
            .return_once_st(move |attr, id, ptr, len| {
                assert_eq!(id, expected_id);
                assert_eq!(ptr as usize, expected_ptr);
                assert_eq!(len, buffer.len());
                assert!(!attr.is_null());
                // SAFETY: the wrapper passes a valid pointer to its local raw struct.
                unsafe {
                    *attr = raw::TEE_Attribute {
                        attributeID: id,
                        content: raw::TEE_Attribute__bindgen_ty_1 {
                            ref_: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_1 {
                                buffer: ptr.cast_mut(),
                                length: len,
                            },
                        },
                    };
                }
            });

        let attr = Attribute::from_ref(AttributeId::DhPrime, &buffer);
        let raw_attr = attr.as_raw();
        // SAFETY: raw_attr points to the live descriptor inside `attr`.
        unsafe {
            assert_eq!((*raw_attr).attributeID, expected_id);
            assert_eq!((*raw_attr).content.ref_.buffer as usize, expected_ptr);
            assert_eq!((*raw_attr).content.ref_.length, buffer.len());
        }
    }

    /// Guarantee: `from_value` delegates initialization to TEE_InitValueAttribute
    /// with the expected ID and values.
    #[test]
    fn from_value_initializes_with_raw_ffi() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        let expected_id = AttributeId::RsaPssSaltLength as u32;
        let init = mock_api::TEE_InitValueAttribute_context();
        init.expect()
            .times(1)
            .return_once_st(move |attr, id, a, b| {
                assert_eq!(id, expected_id);
                assert_eq!(a, 32);
                assert_eq!(b, 7);
                assert!(!attr.is_null());
                // SAFETY: the wrapper passes a valid pointer to its local raw struct.
                unsafe {
                    *attr = raw::TEE_Attribute {
                        attributeID: id,
                        content: raw::TEE_Attribute__bindgen_ty_1 {
                            value: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_2 { a, b },
                        },
                    };
                }
            });

        let attr = Attribute::from_value(AttributeId::RsaPssSaltLength, 32, 7);
        let raw_attr = attr.as_raw();
        // SAFETY: raw_attr points to the live descriptor inside `attr`.
        unsafe {
            assert_eq!((*raw_attr).attributeID, expected_id);
            assert_eq!((*raw_attr).content.value.a, 32);
            assert_eq!((*raw_attr).content.value.b, 7);
        }
    }

    /// Guarantee: `from_raw` preserves the raw descriptor and `as_raw` /
    /// `as_raw_mut` expose pointers to the live embedded descriptor.
    #[test]
    fn raw_access_round_trips_descriptor() {
        let raw_attr = raw_value_attribute(AttributeId::RsaPssSaltLength, 16, 0);
        let mut attr = unsafe { Attribute::from_raw(raw_attr) };

        let before = attr.as_raw();
        assert!(!before.is_null());
        assert_eq!(before, attr.as_raw());
        // SAFETY: `before` points to the live descriptor inside `attr`.
        unsafe {
            assert_eq!((*before).attributeID, AttributeId::RsaPssSaltLength as u32);
            assert_eq!((*before).content.value.a, 16);
        }

        let new_id = AttributeId::EccCurve as u32;
        // SAFETY: `attr` is alive and the new descriptor remains a valid value
        // attribute; only the attribute ID is changed in this test.
        unsafe {
            (*attr.as_raw_mut()).attributeID = new_id;
        }
        // SAFETY: `attr` is still alive.
        unsafe {
            assert_eq!((*attr.as_raw()).attributeID, new_id);
        }
    }
    /// Guarantee: `from_raw` preserves a reference descriptor's buffer pointer
    /// and length.
    #[test]
    fn from_raw_preserves_reference_descriptor() {
        let buffer = [0x11u8, 0x22, 0x33, 0x44];
        let raw_attr = raw::TEE_Attribute {
            attributeID: AttributeId::SecretValue as u32,
            content: raw::TEE_Attribute__bindgen_ty_1 {
                ref_: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_1 {
                    buffer: buffer.as_ptr().cast_mut().cast(),
                    length: buffer.len(),
                },
            },
        };
        let attr = unsafe { Attribute::from_raw(raw_attr) };
        let raw_ptr = attr.as_raw();
        // SAFETY: raw_ptr points to the live descriptor inside `attr`.
        unsafe {
            assert_eq!((*raw_ptr).attributeID, AttributeId::SecretValue as u32);
            assert_eq!((*raw_ptr).content.ref_.buffer as *const u8, buffer.as_ptr());
            assert_eq!((*raw_ptr).content.ref_.length, buffer.len());
        }
    }

    /// Guarantee: `raw_slice_ptr` preserves the transparent array layout for a
    /// mixed ref/value slice, including pointer stride between elements.
    #[test]
    fn raw_slice_ptr_preserves_mixed_descriptor_layout() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        let buffer = [1u8, 2, 3];
        let expected_buffer_ptr = buffer.as_ptr() as usize;
        let init_ref = mock_api::TEE_InitRefAttribute_context();
        init_ref
            .expect()
            .times(1)
            .return_once_st(move |attr, id, ptr, len| {
                assert_eq!(id, AttributeId::DhPrime as u32);
                assert_eq!(ptr as usize, expected_buffer_ptr);
                assert_eq!(len, buffer.len());
                // SAFETY: the wrapper passes a valid pointer to its local raw struct.
                unsafe {
                    *attr = raw::TEE_Attribute {
                        attributeID: id,
                        content: raw::TEE_Attribute__bindgen_ty_1 {
                            ref_: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_1 {
                                buffer: ptr.cast_mut(),
                                length: len,
                            },
                        },
                    };
                }
            });

        let init_value = mock_api::TEE_InitValueAttribute_context();
        init_value
            .expect()
            .times(1)
            .return_once_st(move |attr, id, a, b| {
                assert_eq!(id, AttributeId::RsaPssSaltLength as u32);
                assert_eq!(a, 32);
                assert_eq!(b, 7);
                // SAFETY: the wrapper passes a valid pointer to its local raw struct.
                unsafe {
                    *attr = raw::TEE_Attribute {
                        attributeID: id,
                        content: raw::TEE_Attribute__bindgen_ty_1 {
                            value: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_2 { a, b },
                        },
                    };
                }
            });

        let attrs = [
            Attribute::from_ref(AttributeId::DhPrime, &buffer),
            Attribute::from_value(AttributeId::RsaPssSaltLength, 32, 7),
        ];

        assert_eq!(
            core::mem::size_of::<Attribute<'static>>(),
            core::mem::size_of::<raw::TEE_Attribute>()
        );
        assert_eq!(
            core::mem::align_of::<Attribute<'static>>(),
            core::mem::align_of::<raw::TEE_Attribute>()
        );

        let ptr = raw_slice_ptr(&attrs);
        assert_eq!(ptr, attrs.as_ptr().cast::<raw::TEE_Attribute>());
        assert_eq!(ptr, attrs[0].as_raw());
        // SAFETY: ptr points to the two contiguous descriptors in `attrs`.
        unsafe {
            assert_eq!((*ptr).attributeID, AttributeId::DhPrime as u32);
            assert_eq!((*ptr).content.ref_.buffer as usize, expected_buffer_ptr);
            assert_eq!((*ptr).content.ref_.length, buffer.len());

            let second = ptr.add(1);
            assert_eq!((*second).attributeID, AttributeId::RsaPssSaltLength as u32);
            assert_eq!((*second).content.value.a, 32);
            assert_eq!((*second).content.value.b, 7);
            assert_eq!(second, attrs[1].as_raw());
        }
    }
}
