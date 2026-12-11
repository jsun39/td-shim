// Copyright (c) 2020 Intel Corporation
//
// SPDX-License-Identifier: BSD-2-Clause-Patent

extern crate alloc;

use crate::td_uefi_pi::pi::guid::Guid;
use alloc::string::String;
use core::{ptr::slice_from_raw_parts, str::FromStr};
use scroll::{Pread, Pwrite};

/// TDX Metadata GUID defined in td-shim specification
pub const TDX_METADATA_GUID_STR: &str = "E9EAF9F3-168E-44D5-A8EB-7F4D8738F6AE";
pub const TDX_METADATA_GUID: Guid = Guid::from_fields(
    0xE9EAF9F3,
    0x168E,
    0x44D5,
    [0xA8, 0xEB, 0x7F, 0x4D, 0x87, 0x38, 0xF6, 0xAE],
);

/// 'TDVF' signature
pub const TDX_METADATA_SIGNATURE: u32 = 0x46564454;
/// Version of the `TdxMetadataDescriptor` structure. It must be 1.
pub const TDX_METADATA_VERSION: u32 = 1;
/// TdxMetadata Offset
pub const TDX_METADATA_OFFSET: u32 = 0x20;
/// TdxMetadata guid length
pub const TDX_METADATA_GUID_LEN: u32 = 16;
/// TdxMetadata description length
pub const TDX_METADATA_DESCRIPTOR_LEN: u32 = 16;
/// TdxMetadata section length
pub const TDX_METADATA_SECTION_LEN: u32 = 32;

/// Section type for EFI Boot Firmware Volume.
pub const TDX_METADATA_SECTION_TYPE_BFV: u32 = 0;
/// Section type for EFI Boot Configuration Volume.
pub const TDX_METADATA_SECTION_TYPE_CFV: u32 = 1;
/// Section type for EFI Hand-off Blob.
pub const TDX_METADATA_SECTION_TYPE_TD_HOB: u32 = 2;
/// Section type for stack and heap.
pub const TDX_METADATA_SECTION_TYPE_TEMP_MEM: u32 = 3;
/// Section type for PermMem
pub const TDX_METADATA_SECTION_TYPE_PERM_MEM: u32 = 4;
/// Section type for kernel image.
pub const TDX_METADATA_SECTION_TYPE_PAYLOAD: u32 = 5;
/// Section type for kernel parameters.
pub const TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM: u32 = 6;
/// Section type for td info.
pub const TDX_METADATA_SECTION_TYPE_TD_INFO: u32 = 7;
/// Section type for TD Params.
pub const TDX_METADATA_SECTION_TYPE_TD_PARAMS: u32 = 8;
/// Max Section type
pub const TDX_METADATA_SECTION_TYPE_MAX: u32 = 9;

pub const TDX_METADATA_SECTION_TYPE_STRS: [&str; TDX_METADATA_SECTION_TYPE_MAX as usize] = [
    "BFV",
    "CFV",
    "TD_HOB",
    "TempMem",
    "PermMem",
    "Payload",
    "PayloadParam",
    "TdInfo",
    "TdParams",
];

/// Attribute flags for BFV.
pub const TDX_METADATA_ATTRIBUTES_EXTENDMR: u32 = 0x00000001;
pub const TDX_METADATA_ATTRIBUTES_PAGE_AUG: u32 = 0x00000002;

#[cfg(feature = "nrx-support")]
/// The section GPA is mapped as shared instead of private. Only valid for TempMem.
pub const TDX_METADATA_ATTRIBUTES_SHARED: u32 = 0x00000004;

#[cfg(feature = "nrx-support")]
/// The section GPA is mapped per thread instead of globally. Only valid for TempMem.
pub const TDX_METADATA_ATTRIBUTES_THREAD: u32 = 0x00000008;

#[cfg(feature = "nrx-support")]
/// Attribute bits interpreted for a TempMem section.
pub const TDX_METADATA_ATTRIBUTES_TEMP_MEM_MASK: u32 =
    TDX_METADATA_ATTRIBUTES_SHARED | TDX_METADATA_ATTRIBUTES_THREAD;

#[cfg(feature = "nrx-support")]
/// 2MB alignment required for a per-thread TempMem GPA.
pub const TDX_METADATA_TEMP_MEM_ALIGNMENT_2MB: u64 = 0x20_0000;

#[cfg(feature = "nrx-support")]
/// 1GB alignment required for a large per-thread TempMem GPA.
pub const TDX_METADATA_TEMP_MEM_ALIGNMENT_1GB: u64 = 0x4000_0000;

#[cfg(feature = "nrx-support")]
/// Maximum thread count supported for TempMem sections with SHARED or THREAD set.
pub const TDX_METADATA_TEMP_MEM_MAX_THREADS: u32 = 512;

#[cfg(feature = "nrx-support")]
/// Shared GPA bit for 48-bit GPAW (bit 47).
pub const TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW48: u64 = 1u64 << 47;

#[cfg(feature = "nrx-support")]
/// Shared GPA bit for 52-bit GPAW (bit 51).
pub const TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW52: u64 = 1u64 << 51;

#[cfg(feature = "nrx-support")]
/// Alignment required for a per-thread TempMem GPA (private or shared).
///
/// The mapped range spans `memory_data_size * max_vcpus`, so a total range reaching
/// 1GB must be 1GB aligned and a smaller one must be 2MB aligned.
pub fn temp_mem_thread_alignment(memory_data_size: u64, max_vcpus: u32) -> u64 {
    let total = memory_data_size.saturating_mul(core::cmp::max(max_vcpus, 1) as u64);
    if total >= TDX_METADATA_TEMP_MEM_ALIGNMENT_1GB {
        TDX_METADATA_TEMP_MEM_ALIGNMENT_1GB
    } else {
        TDX_METADATA_TEMP_MEM_ALIGNMENT_2MB
    }
}

#[cfg(feature = "nrx-support")]
/// Check whether a shared TempMem GPA range has the TDX shared bit set within GPAW.
///
/// When `gpaw` is `None`, accepts either 48-bit GPAW (bit 47) or 52-bit GPAW (bit 51).
pub fn temp_mem_shared_gpa_valid(
    memory_address: u64,
    memory_data_size: u64,
    gpaw: Option<u8>,
) -> bool {
    let check_gpaw = |bits: u8| -> bool {
        let shared_bit = 1u64 << (bits - 1);
        let limit = 1u64 << bits;
        (memory_address & shared_bit) != 0
            && memory_address < limit
            && memory_address
                .checked_add(memory_data_size)
                .is_some_and(|end| end <= limit)
    };

    match gpaw {
        Some(48) => check_gpaw(48),
        Some(52) => check_gpaw(52),
        Some(_) => false,
        None => check_gpaw(48) || check_gpaw(52),
    }
}

#[cfg(feature = "nrx-support")]
/// Attribute bits ignored by NRX metadata consumers for the other sections.
pub const TDX_METADATA_ATTRIBUTES_NRX_IGNORED_MASK: u32 =
    TDX_METADATA_ATTRIBUTES_EXTENDMR | TDX_METADATA_ATTRIBUTES_PAGE_AUG;

#[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
fn nrx_non_temp_attributes_valid(attributes: u32) -> bool {
    attributes & !TDX_METADATA_ATTRIBUTES_NRX_IGNORED_MASK == 0
}

#[repr(C)]
#[derive(Debug, Pread, Pwrite)]
pub struct TdxMetadataDescriptor {
    pub signature: u32,
    pub length: u32,
    pub version: u32,
    pub number_of_section_entry: u32,
}

impl Default for TdxMetadataDescriptor {
    fn default() -> Self {
        TdxMetadataDescriptor {
            signature: TDX_METADATA_SIGNATURE,
            length: 16,
            version: 1,
            number_of_section_entry: 0,
        }
    }
}

impl TdxMetadataDescriptor {
    pub fn set_sections(&mut self, sections: u32) {
        // TdxMetadataDescriptor.length does not include TdxMetadata.guid, so "16 + 32 * sections"
        // instead of "32 + 32 * sections".
        assert!(sections < 0x10000);
        self.number_of_section_entry = sections;
        self.length = 16 + sections * 32;
    }

    pub fn is_valid(&self) -> bool {
        #[cfg(not(feature = "no-metadata-checks"))]
        if self.signature != TDX_METADATA_SIGNATURE {
            return false;
        }

        let len = self.length;
        if self.version != 1
            || self.number_of_section_entry == 0
            || len < 16
            || (len - 16) % 32 != 0
            || (len - 16) / 32 != self.number_of_section_entry
        {
            return false;
        }

        true
    }

    pub fn as_bytes(&self) -> &[u8] {
        unsafe {
            core::slice::from_raw_parts(
                self as *const TdxMetadataDescriptor as *const u8,
                core::mem::size_of::<Self>(),
            )
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pwrite, Pread)]
pub struct TdxMetadataSection {
    pub data_offset: u32,
    pub raw_data_size: u32,
    pub memory_address: u64,
    pub memory_data_size: u64,
    pub r#type: u32,
    pub attributes: u32,
}

impl TdxMetadataSection {
    pub fn get_type_name(r#type: u32) -> Option<String> {
        if r#type >= TDX_METADATA_SECTION_TYPE_MAX {
            None
        } else {
            Some(String::from(
                TDX_METADATA_SECTION_TYPE_STRS[r#type as usize],
            ))
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        unsafe {
            core::slice::from_raw_parts(
                self as *const TdxMetadataSection as *const u8,
                core::mem::size_of::<Self>(),
            )
        }
    }

    #[cfg(feature = "nrx-support")]
    /// The section GPA is mapped in the shared EPT.
    pub fn is_shared(&self) -> bool {
        self.r#type == TDX_METADATA_SECTION_TYPE_TEMP_MEM
            && self.attributes & TDX_METADATA_ATTRIBUTES_SHARED != 0
    }

    #[cfg(feature = "nrx-support")]
    /// The section GPA is mapped once per thread.
    pub fn is_per_thread(&self) -> bool {
        self.r#type == TDX_METADATA_SECTION_TYPE_TEMP_MEM
            && self.attributes & TDX_METADATA_ATTRIBUTES_THREAD != 0
    }

    #[cfg(feature = "nrx-support")]
    /// Alignment required for a per-thread TempMem GPA (private or shared).
    pub fn thread_alignment(&self, max_vcpus: u32) -> u64 {
        temp_mem_thread_alignment(self.memory_data_size, max_vcpus)
    }

    #[cfg(feature = "nrx-support")]
    /// A per-thread TempMem GPA (private or shared) must be 2MB or 1GB aligned.
    pub fn is_thread_alignment_valid(&self, max_vcpus: u32) -> bool {
        if !self.is_per_thread() {
            return true;
        }
        self.memory_address
            .is_multiple_of(self.thread_alignment(max_vcpus))
    }

    #[cfg(feature = "nrx-support")]
    /// A shared TempMem GPA must be provided with the TDX shared bit set.
    pub fn is_shared_gpa_valid(&self, gpaw: Option<u8>) -> bool {
        if !self.is_shared() {
            return true;
        }
        temp_mem_shared_gpa_valid(self.memory_address, self.memory_data_size, gpaw)
    }

    #[cfg(feature = "nrx-support")]
    /// TempMem sections with SHARED or THREAD are restricted to 512 threads.
    pub fn is_thread_count_valid(&self, max_vcpus: u32) -> bool {
        if !(self.is_shared() || self.is_per_thread()) {
            return true;
        }
        (1..=TDX_METADATA_TEMP_MEM_MAX_THREADS).contains(&max_vcpus)
    }
}

#[repr(C)]
#[derive(Pwrite, Pread)]
pub struct TdxMetadataGuid {
    pub guid: Guid,
}

impl TdxMetadataGuid {
    /// Check whether it's a valid
    pub fn is_valid(&self) -> bool {
        let metadata_guid = Guid::from_str(TDX_METADATA_GUID_STR).unwrap();
        metadata_guid == self.guid
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        self.guid.as_bytes()
    }

    /// Return TdxMetadataGuid based on the input buffer
    ///
    /// # Arguments
    ///
    /// * `buffer` - A buffer contains TdxMetadata guid.
    pub fn from_bytes(buffer: &[u8; 16]) -> Option<TdxMetadataGuid> {
        let guid = Guid::from_bytes(buffer);
        let metadata_guid = TdxMetadataGuid { guid };
        if metadata_guid.is_valid() {
            Some(metadata_guid)
        } else {
            None
        }
    }
}

impl Default for TdxMetadataGuid {
    fn default() -> Self {
        TdxMetadataGuid {
            guid: Guid::from_str(TDX_METADATA_GUID_STR).unwrap(),
        }
    }
}

#[derive(Debug)]
pub enum TdxMetadataError {
    InvalidSection,
}

pub fn validate_sections(sections: &[TdxMetadataSection]) -> Result<(), TdxMetadataError> {
    let mut bfv_cnt = 0;
    let mut hob_cnt = 0;
    let mut perm_mem_cnt = 0;
    let mut payload_cnt = 0;
    let mut payload_param_cnt = 0;
    let mut td_info_cnt = 0;
    let mut td_info_start = 0;
    let mut td_info_end = 0;
    let mut td_params_cnt = 0;
    let mut td_params_start = 0;
    let mut td_params_end = 0;
    let check_data_memory_fields =
        |data_offset: u32, data_size: u32, memory_address: u64, memory_size: u64| -> bool {
            if data_size == 0 && data_offset != 0 {
                return false;
            }
            if data_size != 0 && memory_size < data_size as u64 {
                return false;
            }
            if (memory_address & 0xfff) != 0 {
                return false;
            }
            true
        };
    for section in sections.iter() {
        match section.r#type {
            TDX_METADATA_SECTION_TYPE_BFV => {
                // A TD-Shim shall include at least one BFV and the reset vector shall be inside
                // of BFV. The RawDataSize of BFV must be non-zero.
                if bfv_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                bfv_cnt += 1;
                if section.raw_data_size == 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(feature = "no-metadata-checks"))]
                if section.attributes != TDX_METADATA_ATTRIBUTES_EXTENDMR {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_CFV => {
                // A TD-Shim may have zero, one or multiple CFVs. The RawDataSize of CFV must be
                // non-zero.
                if section.raw_data_size == 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(all(feature = "no-metadata-checks", feature = "nrx-support")))]
                if section.attributes != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_TD_HOB => {
                // A TD-Shim may have zero or one TD_HOB section. The RawDataSize of TD_HOB must
                // be zero. If TD-Shim reports zero TD_HOB section, then TD-Shim shall report
                // all required memory in PermMem section.
                if hob_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                hob_cnt += 1;
                if hob_cnt > 1 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if section.raw_data_size != 0 || section.data_offset != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(all(feature = "no-metadata-checks", feature = "nrx-support")))]
                if section.attributes != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_TEMP_MEM => {
                // The RawDataSize of TempMem must be zero.
                if section.raw_data_size != 0 || section.data_offset != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                // Only SHARED and THREAD are interpreted, the other bits are MBZ.
                #[cfg(not(feature = "nrx-support"))]
                {
                    if section.attributes != 0 {
                        return Err(TdxMetadataError::InvalidSection);
                    }
                }
                #[cfg(feature = "nrx-support")]
                {
                    #[cfg(not(feature = "no-metadata-checks"))]
                    if section.attributes & !TDX_METADATA_ATTRIBUTES_TEMP_MEM_MASK != 0 {
                        return Err(TdxMetadataError::InvalidSection);
                    }
                    #[cfg(feature = "no-metadata-checks")]
                    if section.attributes
                        & !(TDX_METADATA_ATTRIBUTES_TEMP_MEM_MASK
                            | TDX_METADATA_ATTRIBUTES_NRX_IGNORED_MASK)
                        != 0
                    {
                        return Err(TdxMetadataError::InvalidSection);
                    }
                    if !section.is_shared_gpa_valid(None) {
                        return Err(TdxMetadataError::InvalidSection);
                    }
                    // The thread number is unknown here, so check the minimum required alignment.
                    if !section.is_thread_alignment_valid(1) {
                        return Err(TdxMetadataError::InvalidSection);
                    }
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_PERM_MEM => {
                // A TD-Shim may have zero, one or multiple PermMem section. The RawDataSize of
                // PermMem must be zero. If a TD provides PermMem section, that means the TD
                // will own the memory allocation. VMM shall allocate the permanent memory for
                // this TD. TD will NOT use the system memory information in the TD HOB. Even if
                // VMM adds system memory information in the TD HOB, it will ne ignored.
                if perm_mem_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                perm_mem_cnt += 1;
                if section.raw_data_size != 0 || section.data_offset != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(feature = "no-metadata-checks"))]
                if section.attributes != TDX_METADATA_ATTRIBUTES_PAGE_AUG {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_PAYLOAD => {
                // A TD-Shim may have zero or one Payload. The RawDataSize of Payload must be
                // non-zero, if the whole image includes the Payload. Otherwise the RawDataSize
                // must be zero.
                if payload_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                payload_cnt += 1;
                if payload_cnt > 1 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(feature = "no-metadata-checks"))]
                if section.attributes & (!TDX_METADATA_ATTRIBUTES_EXTENDMR) != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM => {
                // A TD-Shim may have zero or one PayloadParam. PayloadParam is present only if
                // the Payload is present.
                if payload_param_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                payload_param_cnt += 1;
                if payload_param_cnt > 1 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(all(feature = "no-metadata-checks", feature = "nrx-support")))]
                if section.attributes != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if !check_data_memory_fields(
                    section.data_offset,
                    section.raw_data_size,
                    section.memory_address,
                    section.memory_data_size,
                ) {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_TD_INFO => {
                // A TD-Shim may have zero or one TdInfo. If present, it shall be included in BFV section.
                if td_info_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                td_info_cnt += 1;
                if td_info_cnt > 1 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(all(feature = "no-metadata-checks", feature = "nrx-support")))]
                if section.attributes != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if section.raw_data_size == 0 {
                    return Err(TdxMetadataError::InvalidSection);
                } else {
                    td_info_start = section.data_offset;
                    td_info_end = td_info_start + section.raw_data_size;
                }

                // MemoryAddress and MemoryDataSize shall be zero.
                if section.memory_address != 0 || section.memory_data_size != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            TDX_METADATA_SECTION_TYPE_TD_PARAMS => {
                // A TD-Shim may have zero or one TdParams. If present, it shall be included in BFV section.
                if td_params_cnt == i32::MAX {
                    return Err(TdxMetadataError::InvalidSection);
                }
                td_params_cnt += 1;
                if td_params_cnt > 1 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(not(all(feature = "no-metadata-checks", feature = "nrx-support")))]
                if section.attributes != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
                #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
                if !nrx_non_temp_attributes_valid(section.attributes) {
                    return Err(TdxMetadataError::InvalidSection);
                }
                if section.raw_data_size == 0 {
                    return Err(TdxMetadataError::InvalidSection);
                } else {
                    td_params_start = section.data_offset;
                    td_params_end = td_params_start + section.raw_data_size;
                }

                // MemoryAddress and MemoryDataSize shall be zero.
                if section.memory_address != 0 || section.memory_data_size != 0 {
                    return Err(TdxMetadataError::InvalidSection);
                }
            }

            _ => {
                return Err(TdxMetadataError::InvalidSection);
            }
        }
    }

    // A TD-Shim shall include at least one BFV
    if bfv_cnt == 0 {
        return Err(TdxMetadataError::InvalidSection);
    }
    // If TD-Shim reports zero TD_HOB section, then TD-Shim shall report
    // all required memory in PermMem section.
    if hob_cnt == 0 && perm_mem_cnt == 0 {
        return Err(TdxMetadataError::InvalidSection);
    }
    // PayloadParam is present only if the Payload is present.
    if payload_cnt == 0 && payload_param_cnt != 0 {
        return Err(TdxMetadataError::InvalidSection);
    }

    // TdInfo and TdParams. If present, each shall be included in a BFV section.
    let in_some_bfv = |start: u32, end: u32| {
        sections.iter().any(|s| {
            let bfv_start = s.data_offset as u64;
            let bfv_end = bfv_start + s.raw_data_size as u64;
            s.r#type == TDX_METADATA_SECTION_TYPE_BFV
                && start as u64 >= bfv_start
                && (start as u64) < bfv_end
                && end as u64 <= bfv_end
        })
    };
    if td_info_cnt != 0 && !in_some_bfv(td_info_start, td_info_end) {
        return Err(TdxMetadataError::InvalidSection);
    }
    if td_params_cnt != 0 && !in_some_bfv(td_params_start, td_params_end) {
        return Err(TdxMetadataError::InvalidSection);
    }

    Ok(())
}

#[repr(C)]
#[derive(Default, Pwrite, Pread)]
pub struct TdxMetadataPtr {
    pub ptr: u32,
}

impl TdxMetadataPtr {
    pub fn as_bytes(&self) -> &[u8] {
        unsafe {
            &*slice_from_raw_parts(
                self as *const TdxMetadataPtr as *const u8,
                core::mem::size_of::<Self>(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scroll::export::mem::size_of;

    fn assert_invalid_in_strict_mode(sections: &[TdxMetadataSection]) {
        #[cfg(not(all(feature = "no-metadata-checks", feature = "nrx-support")))]
        assert!(!validate_sections(sections).is_ok());
        #[cfg(all(feature = "no-metadata-checks", feature = "nrx-support"))]
        assert!(validate_sections(sections).is_ok());
    }

    #[test]
    fn ensure_data_struct_size() {
        assert_eq!(size_of::<TdxMetadataDescriptor>(), 16);
        assert_eq!(size_of::<TdxMetadataSection>(), 32);
        assert_eq!(size_of::<TdxMetadataGuid>(), 16);
        assert_eq!(size_of::<TdxMetadataPtr>(), 4);
    }

    #[test]
    fn test_tdx_metadata_descriptor() {
        let mut desc = TdxMetadataDescriptor::default();

        assert_eq!(desc.signature, TDX_METADATA_SIGNATURE);
        assert_eq!(desc.length, 16);
        assert_eq!(desc.version, 1);
        assert_eq!(desc.number_of_section_entry, 0);
        assert_eq!(desc.is_valid(), false);

        desc.set_sections(1);
        assert_eq!(desc.signature, TDX_METADATA_SIGNATURE);
        assert_eq!(desc.length, 48);
        assert_eq!(desc.version, 1);
        assert_eq!(desc.number_of_section_entry, 1);
        assert_eq!(desc.is_valid(), true);
    }

    #[test]
    fn test_tdx_metadata_guid() {
        let tdx_metadata_guid: [u8; 16] = [
            0xF3, 0xF9, 0xEA, 0xE9, 0x8e, 0x16, 0xD5, 0x44, 0xA8, 0xEB, 0x7F, 0x4D, 0x87, 0x38,
            0xF6, 0xAE,
        ];
        let invalid_tdx_metadata_guid: [u8; 16] = [
            0xE9, 0xEA, 0xF9, 0xF3, 0x16, 0x8e, 0x44, 0xD5, 0xA8, 0xEB, 0x7F, 0x4D, 0x87, 0x38,
            0xF6, 0xAE,
        ];
        let guid = TdxMetadataGuid::default();

        assert_eq!(&tdx_metadata_guid, guid.as_bytes());
        assert_eq!(&tdx_metadata_guid, TDX_METADATA_GUID.as_bytes());
        assert_eq!(guid.is_valid(), true);

        let guid_pread: TdxMetadataGuid = tdx_metadata_guid.pread(0).unwrap();
        assert_eq!(guid_pread.as_bytes(), guid.as_bytes());

        let guid = TdxMetadataGuid::from_bytes(&tdx_metadata_guid).unwrap();
        assert_eq!(guid.as_bytes(), &tdx_metadata_guid);

        assert!(TdxMetadataGuid::from_bytes(&invalid_tdx_metadata_guid).is_none());
    }

    #[test]
    fn test_tdx_metadata_section() {
        assert_eq!(TdxMetadataSection::get_type_name(0).unwrap(), "BFV");
        assert_eq!(TdxMetadataSection::get_type_name(1).unwrap(), "CFV");
        assert_eq!(TdxMetadataSection::get_type_name(2).unwrap(), "TD_HOB");
        assert_eq!(TdxMetadataSection::get_type_name(3).unwrap(), "TempMem");
        assert_eq!(TdxMetadataSection::get_type_name(4).unwrap(), "PermMem");
        assert_eq!(TdxMetadataSection::get_type_name(5).unwrap(), "Payload");
        assert_eq!(
            TdxMetadataSection::get_type_name(6).unwrap(),
            "PayloadParam"
        );
        assert_eq!(TdxMetadataSection::get_type_name(7).unwrap(), "TdInfo");
        assert_eq!(TdxMetadataSection::get_type_name(8).unwrap(), "TdParams");

        assert!(TdxMetadataSection::get_type_name(9).is_none());
    }

    #[test]
    fn test_validate_sections_td_info_in_any_bfv() {
        let bfv = |data_offset: u32, raw_data_size: u32, memory_address: u64| TdxMetadataSection {
            data_offset,
            raw_data_size,
            memory_address,
            memory_data_size: raw_data_size as u64,
            attributes: TDX_METADATA_ATTRIBUTES_EXTENDMR,
            r#type: TDX_METADATA_SECTION_TYPE_BFV,
        };
        let td_hob = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0,
            memory_address: 0x820000,
            memory_data_size: 0x20000,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_TD_HOB,
        };
        let td_info = |data_offset: u32| TdxMetadataSection {
            data_offset,
            raw_data_size: 0x100,
            memory_address: 0,
            memory_data_size: 0,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_TD_INFO,
        };

        // TdInfo inside the first of two BFVs is valid, whatever the BFV order.
        let main_bfv = bfv(0x82000, 0xf7e000, 0xff082000);
        let mailbox_bfv = bfv(0x40000, 0x1000, 0xff040000);
        let sections = [main_bfv, mailbox_bfv, td_hob, td_info(0x82000)];
        assert!(validate_sections(&sections).is_ok());
        let sections = [mailbox_bfv, main_bfv, td_hob, td_info(0x82000)];
        assert!(validate_sections(&sections).is_ok());

        // TdInfo outside every BFV is rejected.
        let sections = [main_bfv, mailbox_bfv, td_hob, td_info(0x50000)];
        assert!(validate_sections(&sections).is_err());
        // TdInfo straddling the end of a BFV is rejected.
        let sections = [main_bfv, mailbox_bfv, td_hob, td_info(0x40f80)];
        assert!(validate_sections(&sections).is_err());
    }

    #[test]
    fn test_validate_sections() {
        // empty sections at leaset one bfv section
        let sections = [];
        assert!(!validate_sections(&sections).is_ok());

        // init sections include all types
        let mut sections: [TdxMetadataSection; 7] = [TdxMetadataSection::default(); 7];
        // BFV
        sections[0] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0xf7e000,
            memory_address: 0xff082000,
            memory_data_size: 0xf7e000,
            attributes: 1,
            r#type: TDX_METADATA_SECTION_TYPE_BFV,
        };
        // CFV
        sections[1] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0x40000,
            memory_address: 0xff000000,
            memory_data_size: 0x40000,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_CFV,
        };
        // TD HOB
        sections[2] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0,
            memory_address: 0x820000,
            memory_data_size: 0x20000,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_TD_HOB,
        };
        // Temp memory
        sections[3] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0,
            memory_address: 0xFF040000,
            memory_data_size: 0x1000,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_TEMP_MEM,
        };
        // Payload
        sections[4] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0,
            memory_address: 0x1200000,
            memory_data_size: 0x8000000,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_PAYLOAD,
        };
        // PayloadParam
        sections[5] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0,
            memory_address: 0x1100000,
            memory_data_size: 0x100000,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM,
        };
        // TdInfo
        sections[6] = TdxMetadataSection {
            data_offset: 0,
            raw_data_size: 0x1000,
            memory_address: 0,
            memory_data_size: 0,
            attributes: 0,
            r#type: TDX_METADATA_SECTION_TYPE_TD_INFO,
        };

        assert!(validate_sections(&sections).is_ok());

        // test BFV
        // section.raw_data_size == 0
        sections[0].raw_data_size = 0;
        assert!(!validate_sections(&sections).is_ok());
        sections[0].raw_data_size = 0xf7e000;
        // section.attributes != TDX_METADATA_ATTRIBUTES_EXTENDMR
        sections[0].attributes = 0;
        assert_invalid_in_strict_mode(&sections);
        sections[0].attributes = TDX_METADATA_ATTRIBUTES_EXTENDMR;
        // memory_data_size < raw_data_size
        sections[0].memory_data_size = sections[0].raw_data_size as u64 - 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[0].memory_data_size += 1;
        // memory_address is not 4K align
        sections[0].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[0].memory_address -= 1;
        // multiple CFV
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_BFV;
        sections[3].attributes = TDX_METADATA_ATTRIBUTES_EXTENDMR;
        sections[3].raw_data_size = sections[3].memory_data_size as u32;
        assert!(validate_sections(&sections).is_ok());
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        sections[3].attributes = 0;
        sections[3].raw_data_size = 0;

        // test CFV
        // no CFV
        sections[1].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        sections[1].raw_data_size = 0;
        assert!(validate_sections(&sections).is_ok());
        sections[1].r#type = TDX_METADATA_SECTION_TYPE_CFV;
        // section.raw_data_size == 0
        assert!(!validate_sections(&sections).is_ok());
        sections[1].raw_data_size = 0x40000;
        // section.attributes != 0
        sections[1].attributes = 1;
        assert_invalid_in_strict_mode(&sections);
        sections[1].attributes = 0x4;
        assert!(!validate_sections(&sections).is_ok());
        sections[1].attributes = 0;
        // memory_data_size < raw_data_size
        sections[1].memory_data_size = sections[1].raw_data_size as u64 - 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[1].memory_data_size += 1;
        // memory_address is not 4K align
        sections[1].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[1].memory_address -= 1;
        // multiple CFV
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_CFV;
        sections[3].raw_data_size = sections[3].memory_data_size as u32;
        assert!(validate_sections(&sections).is_ok());
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        sections[3].raw_data_size = 0;

        // test TD HOB
        // no TD HOB and no PermMem
        sections[2].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].r#type = TDX_METADATA_SECTION_TYPE_TD_HOB;
        // raw_data_size != 0
        sections[2].raw_data_size = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].raw_data_size = 0;
        // data_offset != 0
        sections[2].data_offset = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].data_offset = 0;
        // section.attributes != 0
        sections[2].attributes = 1;
        assert_invalid_in_strict_mode(&sections);
        sections[2].attributes = 0x8;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].attributes = 0;
        // memory_address is not 4K align
        sections[2].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].memory_address -= 1;
        // multiple TD HOB
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TD_HOB;
        assert!(!validate_sections(&sections).is_ok());
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;

        // test TEMP MEM
        // no TEMP MEM already covered by upon test case

        // raw_data_size != 0
        sections[3].raw_data_size = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[3].raw_data_size = 0;
        // data_offset != 0
        sections[3].data_offset = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[3].data_offset = 0;
        // Bits 1:0 are MBZ, but ignored by NRX metadata consumers
        sections[3].attributes = 1;
        assert_invalid_in_strict_mode(&sections);
        sections[3].attributes = 2;
        assert_invalid_in_strict_mode(&sections);
        // section.attributes has a reserved bit set
        sections[3].attributes = 0x10;
        assert!(!validate_sections(&sections).is_ok());
        // SHARED and THREAD are rejected without nrx-support
        #[cfg(not(feature = "nrx-support"))]
        for attributes in [0x4, 0x8, 0xC] {
            sections[3].attributes = attributes;
            assert!(!validate_sections(&sections).is_ok());
        }
        #[cfg(feature = "nrx-support")]
        {
            // Global Private TempMem has no thread-count restriction
            sections[3].attributes = 0;
            assert!(sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS + 1));

            // Global Shared TempMem requires the shared GPA bit (48-bit or 52-bit GPAW)
            sections[3].attributes = TDX_METADATA_ATTRIBUTES_SHARED;
            assert!(!validate_sections(&sections).is_ok());
            sections[3].memory_address = TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW48 | 0xFF04_0000;
            assert!(validate_sections(&sections).is_ok());
            assert!(sections[3].is_shared());
            assert!(!sections[3].is_per_thread());
            assert!(sections[3].is_shared_gpa_valid(Some(48)));
            assert!(!sections[3].is_shared_gpa_valid(Some(52)));
            sections[3].memory_address = TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW52 | 0xFF04_0000;
            assert!(validate_sections(&sections).is_ok());
            assert!(!sections[3].is_shared_gpa_valid(Some(48)));
            assert!(sections[3].is_shared_gpa_valid(Some(52)));
            assert!(sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS));
            assert!(!sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS + 1));

            // Per-Thread Private TempMem requires a 2MB or 1GB aligned GPA
            sections[3].memory_address = 0xFF04_0000;
            sections[3].attributes = TDX_METADATA_ATTRIBUTES_THREAD;
            assert!(!validate_sections(&sections).is_ok());
            sections[3].memory_address = 0xFF00_0000;
            assert!(validate_sections(&sections).is_ok());
            assert!(!sections[3].is_shared());
            assert!(sections[3].is_per_thread());
            assert_eq!(
                sections[3].thread_alignment(1),
                TDX_METADATA_TEMP_MEM_ALIGNMENT_2MB
            );
            sections[3].memory_data_size = 0x1000_0000;
            assert_eq!(
                sections[3].thread_alignment(4),
                TDX_METADATA_TEMP_MEM_ALIGNMENT_1GB
            );
            assert!(!sections[3].is_thread_alignment_valid(4));
            sections[3].memory_address = 0xC000_0000;
            assert!(sections[3].is_thread_alignment_valid(4));
            assert!(sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS));
            assert!(!sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS + 1));

            // Per-Thread Shared TempMem requires both the shared GPA bit and 2MB/1GB alignment
            sections[3].memory_data_size = 0x1000;
            sections[3].attributes =
                TDX_METADATA_ATTRIBUTES_SHARED | TDX_METADATA_ATTRIBUTES_THREAD;
            // Missing shared bit even though 2MB aligned
            sections[3].memory_address = 0xFF00_0000;
            assert!(!validate_sections(&sections).is_ok());
            // Shared bit set but not 2MB aligned
            sections[3].memory_address = TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW48 | 0xFF04_0000;
            assert!(!validate_sections(&sections).is_ok());
            // Shared bit set and 2MB aligned
            sections[3].memory_address = TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW48 | 0xFF00_0000;
            assert!(validate_sections(&sections).is_ok());
            // Total range of 1GB or more must be 1GB aligned
            sections[3].memory_data_size = 0x1000_0000;
            assert!(!sections[3].is_thread_alignment_valid(4));
            sections[3].memory_address = TDX_METADATA_TEMP_MEM_SHARED_BIT_GPAW48 | 0xC000_0000;
            assert!(sections[3].is_thread_alignment_valid(4));
            assert!(sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS));
            assert!(!sections[3].is_thread_count_valid(TDX_METADATA_TEMP_MEM_MAX_THREADS + 1));

            sections[3].memory_data_size = 0x1000;
            sections[3].memory_address = 0xFF04_0000;
        }
        sections[3].attributes = 0;
        // memory_address is not 4K align
        sections[3].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[3].memory_address -= 1;
        // multiple TEMP MEM already covered by CFV test

        // test PERM MEM
        // no TD HOB  one PERM MEM
        sections[2].r#type = TDX_METADATA_SECTION_TYPE_PERM_MEM;
        sections[2].attributes = TDX_METADATA_ATTRIBUTES_PAGE_AUG;
        assert!(validate_sections(&sections).is_ok());
        // raw_data_size != 0
        sections[2].raw_data_size = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].raw_data_size = 0;
        // data_offset != 0
        sections[2].data_offset = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].data_offset = 0;
        // section.attributes != 2
        sections[2].attributes = 0;
        assert_invalid_in_strict_mode(&sections);
        sections[2].attributes = TDX_METADATA_ATTRIBUTES_EXTENDMR;
        assert_invalid_in_strict_mode(&sections);
        sections[2].attributes = 0x4;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].attributes = TDX_METADATA_ATTRIBUTES_PAGE_AUG;
        // memory_address is not 4K align
        sections[2].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[2].memory_address -= 1;
        // both have TD HOB and PERM MEM
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TD_HOB;
        assert!(validate_sections(&sections).is_ok());
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        // multiple PERM MEM
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_PERM_MEM;
        sections[3].attributes = TDX_METADATA_ATTRIBUTES_PAGE_AUG;
        assert!(validate_sections(&sections).is_ok());
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        sections[3].attributes = 0;

        // test PAYLAOD
        // no PAYLOAD but has PAYLOAD_PARAM
        sections[4].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        assert!(!validate_sections(&sections).is_ok());
        // no PAYLOAD and PAYLOAD_PARAM
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        assert!(validate_sections(&sections).is_ok());
        sections[4].r#type = TDX_METADATA_SECTION_TYPE_PAYLOAD;
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM;
        // section.attributes == 1 means it is extended into MRTD
        sections[4].attributes = 1;
        assert!(validate_sections(&sections).is_ok());
        // section.attributes != 0 or 1
        sections[4].attributes = 2;
        assert_invalid_in_strict_mode(&sections);
        sections[4].attributes = 0x4;
        assert!(!validate_sections(&sections).is_ok());
        sections[4].attributes = 0;
        // raw_data_size == 0 but data_offset != 0
        sections[4].data_offset = 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[4].data_offset = 0;
        // memory_address is not 4K align
        sections[4].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[4].memory_address -= 1;
        // multiple PAYLOAD
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_PAYLOAD;
        assert!(!validate_sections(&sections).is_ok());
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM;

        // test PAYLOAD_PARAM
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_TEMP_MEM;
        assert!(validate_sections(&sections).is_ok());
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM;
        // section.attributes != 0
        sections[5].attributes = 1;
        assert_invalid_in_strict_mode(&sections);
        sections[5].attributes = 0x8;
        assert!(!validate_sections(&sections).is_ok());
        sections[5].attributes = 0;
        // memory_address is not 4K align
        sections[5].memory_address += 1;
        assert!(!validate_sections(&sections).is_ok());
        sections[5].memory_address -= 1;
        // multiple PAYLOAD_PARAM
        sections[3].r#type = TDX_METADATA_SECTION_TYPE_PAYLOAD_PARAM;
        assert!(!validate_sections(&sections).is_ok());

        // Invalid seciton type
        sections[5].r#type = TDX_METADATA_SECTION_TYPE_MAX;
        assert!(!validate_sections(&sections).is_ok());
    }

    #[test]
    fn test_tdxmetadataptr() {
        let ptr = TdxMetadataPtr { ptr: 0x1000 };

        assert_eq!(ptr.as_bytes(), 0x1000_i32.to_le_bytes())
    }
}
