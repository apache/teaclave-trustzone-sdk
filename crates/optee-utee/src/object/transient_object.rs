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

use optee_utee_sys as raw;

use super::{Attribute, GenericObject, ObjectHandle, raw_slice_ptr};
use crate::{Result, tee_check};

/// Define types of [TransientObject](crate::TransientObject) with
/// predefined maximum sizes.
#[derive(Clone, Copy, strum::Display)]
#[repr(u32)]
pub enum TransientObjectType {
    /// 128, 192, or 256 bits
    Aes = raw::TEE_TYPE_AES,
    /// Always 64 bits including the parity bits. This gives an effective key
    /// size of 56 bits
    Des = raw::TEE_TYPE_DES,
    /// 128 or 192 bits including the parity bits. This gives effective key
    /// sizes of 112 or 168 bits
    Des3 = raw::TEE_TYPE_DES3,
    /// Between 64 and 512 bits, multiple of 8 bits
    HmacMd5 = raw::TEE_TYPE_HMAC_MD5,
    /// Between 80 and 512 bits, multiple of 8 bits
    HmacSha1 = raw::TEE_TYPE_HMAC_SHA1,
    /// Between 112 and 512 bits, multiple of 8 bits
    HmacSha224 = raw::TEE_TYPE_HMAC_SHA224,
    /// Between 192 and 1024 bits, multiple of 8 bits
    HmacSha256 = raw::TEE_TYPE_HMAC_SHA256,
    /// Between 256 and 1024 bits, multiple of 8 bits
    HmacSha384 = raw::TEE_TYPE_HMAC_SHA384,
    /// Between 256 and 1024 bits, multiple of 8 bits
    HmacSha512 = raw::TEE_TYPE_HMAC_SHA512,
    /// The number of bits in the modulus. 256, 512, 768, 1024, 1536 and
    /// 2048-bit keys SHALL be supported.
    /// Support for other key sizes including bigger key sizes is
    /// implementation-dependent. Minimum key size is 256 bits
    RsaPublicKey = raw::TEE_TYPE_RSA_PUBLIC_KEY,
    /// Same as [RsaPublicKey](crate::TransientObjectType::RsaPublicKey) key
    /// size.
    RsaKeypair = raw::TEE_TYPE_RSA_KEYPAIR,
    /// Depends on Algorithm:
    /// 1) [DsaSha1](crate::AlgorithmId::DsaSha1):
    ///    Between 512 and 1024 bits, multiple of 64 bits
    /// 2) [DsaSha224](crate::AlgorithmId::DsaSha224): 2048 bits
    /// 3) [DsaSha256](crate::AlgorithmId::DsaSha256): 2048 or 3072 bits
    DsaPublicKey = raw::TEE_TYPE_DSA_PUBLIC_KEY,
    /// Same as [DsaPublicKey](crate::TransientObjectType::DsaPublicKey) key
    /// size.
    DsaKeypair = raw::TEE_TYPE_DSA_KEYPAIR,
    /// From 256 to 2048 bits, multiple of 8 bits.
    DhKeypair = raw::TEE_TYPE_DH_KEYPAIR,
    /// Password for PBKDF2 key derivation. Size in bits, multiple of 8 bits.
    Pbkdf2Password = raw::TEE_TYPE_PBKDF2_PASSWORD,
    /// Between 160 and 521 bits. Conditional: Available only if at least
    /// one of the ECC the curves defined in Table 6-14 with "generic"
    /// equal to "Y" is supported.
    EcdsaPublicKey = raw::TEE_TYPE_ECDSA_PUBLIC_KEY,
    /// Between 160 and 521 bits. Conditional: Available only if at least
    /// one of the ECC curves defined in Table 6-14 with "generic" equal to
    /// "Y" is supported. SHALL be same value as for ECDSA public key size.
    EcdsaKeypair = raw::TEE_TYPE_ECDSA_KEYPAIR,
    /// Between 160 and 521 bits. Conditional: Available only if at least
    /// one of the ECC curves defined in Table 6-14 with "generic" equal to
    /// "Y" is supported.
    EcdhPublicKey = raw::TEE_TYPE_ECDH_PUBLIC_KEY,
    /// Between 160 and 521 bits. Conditional: Available only if at least
    /// one of the ECC curves defined in Table 6-14 with "generic" equal to
    /// "Y" is supported. SHALL be same value as for ECDH public key size
    EcdhKeypair = raw::TEE_TYPE_ECDH_KEYPAIR,
    /// 256 bits. Conditional: Available only if TEE_ECC_CURVE_25519
    /// defined in Table 6-14 is supported.
    Ed25519PublicKey = raw::TEE_TYPE_ED25519_PUBLIC_KEY,
    /// 256 bits. Conditional: Available only if TEE_ECC_CURVE_25519
    /// defined in Table 6-14 is supported.
    Ed25519Keypair = raw::TEE_TYPE_ED25519_KEYPAIR,
    /// 256 bits. Conditional: Available only if TEE_ECC_CURVE_25519
    /// defined in Table 6-14 is supported.
    X25519PublicKey = raw::TEE_TYPE_X25519_PUBLIC_KEY,
    /// 256 bits. Conditional: Available only if TEE_ECC_CURVE_25519
    /// defined in Table 6-14 is supported.
    X25519Keypair = raw::TEE_TYPE_X25519_KEYPAIR,
    /// Multiple of 8 bits, up to 4096 bits. This type is intended for secret
    /// data that has been derived from a key derivation scheme.
    GenericSecret = raw::TEE_TYPE_GENERIC_SECRET,
    /// Object is corrupted.
    CorruptedObject = raw::TEE_TYPE_CORRUPTED_OBJECT,
    /// 0 – All data is in the associated data stream.
    Data = raw::TEE_TYPE_DATA,
}

/// An object containing attributes but no data stream, which is reclaimed
/// when closed or when the TA instance is destroyed.
/// Transient objects are used to hold a cryptographic object (key or key-pair).
///
/// Contrast [PersistentObject](crate::PersistentObject).
#[derive(Debug)]
pub struct TransientObject(ObjectHandle);

impl TransientObject {
    /// Create an object with a null handle which points to nothing.
    //
    // TODO: This function is only used in examples and should be removed when
    // TransientObject is fully refactored in the future. Keep it for now and
    // leave it for future PR.
    pub fn null_object() -> Self {
        Self(ObjectHandle::new_null())
    }

    /// Check if current object is created with null handle.
    ///
    /// # See Also
    ///
    /// - [Self::null_object](Self::null_object).
    pub fn is_null_object(&self) -> bool {
        self.0.is_null()
    }

    /// Allocate an uninitialized object, i.e. a container for attributes.
    ///
    /// As allocated, the object is uninitialized.
    /// It can be initialized by subsequently importing the object material,
    /// generating an object, deriving an object, or loading an object from the
    /// Trusted Storage.
    ///
    /// # Parameters
    ///
    /// 1) `object_type`: Type of uninitialized object container to be created
    ///    as defined in [TransientObjectType](crate::TransientObjectType).
    /// 2) `max_object_size`: Key Size of the object. Valid values depend on the
    ///    object type and are defined in
    ///    [TransientObjectType](crate::TransientObjectType).
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// # use optee_utee::{TransientObject, TransientObjectType};
    /// # fn main() -> optee_utee::Result<()> {
    /// match TransientObject::allocate(TransientObjectType::Aes, 128) {
    ///     Ok(object) =>
    ///     {
    ///         // ...
    ///         Ok(())
    ///     }
    ///     Err(e) => Err(e),
    /// }
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// 1) `OutOfMemory`: If not enough resources are available to allocate the
    ///    object handle.
    /// 2) `NotSupported`: If the key size is not supported or the object type
    ///    is not supported.
    ///
    /// # Panics
    ///
    /// 1) If the Implementation detects any error associated with this function
    ///    which is not explicitly associated with a defined return code for
    ///    this function.
    pub fn allocate(object_type: TransientObjectType, max_object_size: usize) -> Result<Self> {
        let mut handle: raw::TEE_ObjectHandle = core::ptr::null_mut();
        // Move as much code as possible out of unsafe blocks to maximize Rust’s
        // safety checks.
        let handle_mut = &mut handle;
        tee_check(unsafe {
            raw::TEE_AllocateTransientObject(object_type as u32, max_object_size as u32, handle_mut)
        })?;
        Ok(Self(ObjectHandle::from_raw(handle)?))
    }

    /// Reset the object to its initial state after allocation.
    /// If the object is currently initialized, the function clears the object
    /// of all its material.
    /// The object is then uninitialized again.
    pub fn reset(&mut self) {
        unsafe {
            raw::TEE_ResetTransientObject(*self.as_raw_ref());
        }
    }

    /// Populate an uninitialized object container with object attributes passed
    /// by the TA in the `attrs` parameter.
    /// When this function is called, the object SHALL be uninitialized.
    /// If the object is initialized, the caller SHALL first clear it using the
    /// function reset.
    /// Note that if the object type is a key-pair, then this function sets both
    /// the private and public attributes of the keypair.
    ///
    /// # Parameters
    ///
    /// 1) `attrs`: Array of object attributes.
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// # use optee_utee::{
    /// #     TransientObject,
    /// #     TransientObjectType,
    /// #     Attribute,
    /// #     AttributeId,
    /// # };
    /// # fn main() -> optee_utee::Result<()> {
    /// match TransientObject::allocate(TransientObjectType::Aes, 128) {
    ///     Ok(mut object) =>
    ///     {
    ///         let attrs = [Attribute::from_ref(AttributeId::SecretValue, &[0u8;1])];
    ///         object.populate(&attrs)?;
    ///         Ok(())
    ///     }
    ///     Err(e) => Err(e),
    /// }
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// 1) `BadParameters`: If an incorrect or inconsistent attribute value is
    ///    detected. In this case, the content of the object SHALL remain
    ///    uninitialized.
    ///
    /// # Panics
    ///
    /// 1) If object is not a valid opened object that is transient and
    ///    uninitialized.
    /// 2) If some mandatory attribute is missing.
    /// 3) If an attribute which is not defined for the object’s type is
    ///    present in attrs.
    /// 4) If an attribute value is too big to fit within the maximum object
    ///    size specified when the object was created.
    /// 5) If the Implementation detects any other error associated with this
    ///    function which is not explicitly associated with a defined return
    ///    code for this function.
    pub fn populate(&mut self, attrs: &[Attribute<'_>]) -> Result<()> {
        tee_check(unsafe {
            raw::TEE_PopulateTransientObject(
                *self.0.as_raw_ref(),
                raw_slice_ptr(attrs),
                attrs.len() as u32,
            )
        })
    }

    /// Populates an uninitialized object handle with the attributes of another
    /// object handle;
    /// that is, it populates the attributes of this handle with the attributes
    /// of src_handle.
    /// It is most useful in the following situations:
    /// 1) To extract the public key attributes from a key-pair object.
    /// 2) To copy the attributes from a
    ///    [PersistentObject](crate::PersistentObject) into a
    ///    [TransientObject](crate::TransientObject).
    ///
    /// # Parameters
    ///
    /// 1) `src_object`: Can be either a
    ///    [TransientObject](crate::TransientObject) or
    ///    [PersistentObject](crate::PersistentObject).
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// # use optee_utee::{TransientObject, TransientObjectType};
    /// # fn main() -> optee_utee::Result<()> {
    /// match TransientObject::allocate(TransientObjectType::Aes, 128) {
    ///     Ok(mut object1) =>
    ///     {
    ///         match TransientObject::allocate(TransientObjectType::Aes, 256) {
    ///             Ok(object2) => {
    ///                 object1.copy_attribute_from(&object2);
    ///                 Ok(())
    ///             }
    ///             Err(e) => Err(e),
    ///         }
    ///     }
    ///     Err(e) => Err(e),
    /// }
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// 1) `CorruptObject`: If the persistent object is corrupt. The object
    ///    handle SHALL behave based on the
    ///    `gpd.ta.doesNotCloseHandleOnCorruptObject` property.
    /// 2) `StorageNotAvailable`: If the persistent object is stored in a
    ///    storage area which is currently inaccessible.
    ///
    /// # Panics
    ///
    /// 1) If src_object is not initialized.
    /// 2) If self is initialized.
    /// 3) If the type and size of src_object and self are not compatible.
    /// 4) If the Implementation detects any other error associated with this
    ///    function which is not explicitly associated with a defined return
    ///    code for this function.
    pub fn copy_attribute_from<T: GenericObject>(&mut self, src_object: &T) -> Result<()> {
        tee_check(unsafe {
            raw::TEE_CopyObjectAttributes1(*self.as_raw_ref(), *src_object.as_raw_ref())
        })
    }

    /// Generates a random key or a key-pair and populates a transient key
    /// object with the generated key material.
    ///
    /// # Parameters
    ///
    /// 1) `key_size`: the size of the desired key. It SHALL be less than or
    ///    equal to the maximum key size specified when the transient object
    ///    was created.
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// # use optee_utee::{TransientObject, TransientObjectType};
    /// # fn main() -> optee_utee::Result<()> {
    /// match TransientObject::allocate(TransientObjectType::Aes, 128) {
    ///     Ok(object) =>
    ///     {
    ///         object.generate_key(128, &[])?;
    ///         Ok(())
    ///     }
    ///     Err(e) => Err(e),
    /// }
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// 1) `BadParameters`: If an incorrect or inconsistent attribute value is detected. In this
    ///    case, the content of the object SHALL remain uninitialized.
    ///
    /// # Panics
    ///
    /// 1) If object is not a valid opened object.
    /// 2) If some mandatory attribute is missing.
    /// 3) If an attribute which is not defined for the object’s type is present
    ///    in attrs.
    /// 4) If an attribute value is too big to fit within the maximum object
    ///    size specified when the object was created.
    /// 5) If the Implementation detects any other error associated with this
    ///    function which is not explicitly associated with a defined return
    ///    code for this function.
    pub fn generate_key(&self, key_size: usize, params: &[Attribute<'_>]) -> Result<()> {
        tee_check(unsafe {
            raw::TEE_GenerateKey(
                *self.as_raw_ref(),
                key_size as u32,
                raw_slice_ptr(params),
                params.len() as u32,
            )
        })
    }
}

impl GenericObject for TransientObject {
    unsafe fn as_raw_ref(&self) -> &optee_utee_sys::TEE_ObjectHandle {
        unsafe { self.0.as_raw_ref() }
    }
}

#[cfg(test)]
mod tests {
    use optee_utee_sys::{
        mock_api,
        mock_utils::{SERIAL_TEST_LOCK, object::MockHandle},
    };

    use super::*;

    #[test]
    // If a transient object is successfully allocated, TEE_CloseObject will be
    // called when it is dropped.
    //
    // According to `GPD_TEE_Internal_Core_API_Specification_v1.3.1`:
    // At 5.5.5 TEE_CloseObject:
    // The `TEE_CloseObject` function closes an opened object handle. The object
    // can be persistent or transient.
    // For transient objects, `TEE_CloseObject` is equivalent to
    // `TEE_FreeTransientObject`.
    fn test_allocate_and_drop() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        let mut raw_handle = MockHandle::new();
        let handle = raw_handle.as_handle();
        let fn1 = mock_api::TEE_AllocateTransientObject_context();
        let fn2 = mock_api::TEE_CloseObject_context();

        fn1.expect().return_once_st(move |_, _, obj| {
            unsafe { *obj = handle.clone() };
            raw::TEE_SUCCESS
        });
        fn2.expect().return_once_st(move |obj| {
            debug_assert_eq!(obj, handle.clone());
        });

        let _obj =
            TransientObject::allocate(TransientObjectType::Aes, 128).expect("it should be ok");
    }

    #[test]
    fn test_allocate_fail() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        static RETURN_CODE: raw::TEE_Result = raw::TEE_ERROR_BAD_STATE;
        let fn1 = mock_api::TEE_AllocateTransientObject_context();

        fn1.expect().return_const(RETURN_CODE);

        let err =
            TransientObject::allocate(TransientObjectType::Aes, 128).expect_err("it should be err");

        assert_eq!(err.raw_code(), RETURN_CODE);
    }
    fn raw_value_attribute(id: u32, a: u32, b: u32) -> raw::TEE_Attribute {
        raw::TEE_Attribute {
            attributeID: id,
            content: raw::TEE_Attribute__bindgen_ty_1 {
                value: raw::TEE_Attribute__bindgen_ty_1__bindgen_ty_2 { a, b },
            },
        }
    }

    /// Guarantee: `populate` passes the Attribute slice's descriptor pointer and
    /// element count directly to TEE_PopulateTransientObject.
    #[test]
    fn populate_passes_attribute_slice_pointer_and_count() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        let attrs: [crate::Attribute<'static>; 2] = [
            unsafe {
                crate::Attribute::from_raw(raw_value_attribute(
                    crate::AttributeId::DhPrime as u32,
                    1,
                    2,
                ))
            },
            unsafe {
                crate::Attribute::from_raw(raw_value_attribute(
                    crate::AttributeId::RsaPssSaltLength as u32,
                    3,
                    4,
                ))
            },
        ];
        let expected_ptr = attrs.as_ptr() as usize;
        let expected_len = attrs.len() as u32;

        let mut raw_handle = MockHandle::new();
        let handle = raw_handle.as_handle();
        let populate = mock_api::TEE_PopulateTransientObject_context();
        populate
            .expect()
            .times(1)
            .return_once_st(move |obj, ptr, count| {
                debug_assert_eq!(obj, handle.clone());
                assert_eq!(ptr as usize, expected_ptr);
                assert_eq!(count, expected_len);
                raw::TEE_SUCCESS
            });
        let close = mock_api::TEE_CloseObject_context();
        close.expect().times(1).return_once_st(|_| {});

        let mut object = TransientObject(ObjectHandle::from_raw(handle).unwrap());
        object.populate(&attrs).expect("populate should succeed");
    }

    /// Guarantee: `generate_key` passes the Attribute slice's descriptor pointer
    /// and element count directly to TEE_GenerateKey.
    #[test]
    fn generate_key_passes_attribute_slice_pointer_and_count() {
        let _lock = SERIAL_TEST_LOCK.lock().expect("should get the lock");

        let attrs: [crate::Attribute<'static>; 1] = [unsafe {
            crate::Attribute::from_raw(raw_value_attribute(
                crate::AttributeId::DhXBits as u32,
                256,
                0,
            ))
        }];
        let expected_ptr = attrs.as_ptr() as usize;
        let expected_len = attrs.len() as u32;

        let mut raw_handle = MockHandle::new();
        let handle = raw_handle.as_handle();
        let generate = mock_api::TEE_GenerateKey_context();
        generate
            .expect()
            .times(1)
            .return_once_st(move |obj, key_size, params, count| {
                debug_assert_eq!(obj, handle.clone());
                assert_eq!(key_size, 2048);
                assert_eq!(params as usize, expected_ptr);
                assert_eq!(count, expected_len);
                raw::TEE_SUCCESS
            });
        let close = mock_api::TEE_CloseObject_context();
        close.expect().times(1).return_once_st(|_| {});

        let object = TransientObject(ObjectHandle::from_raw(handle).unwrap());
        object
            .generate_key(2048, &attrs)
            .expect("generate_key should succeed");
    }
}
