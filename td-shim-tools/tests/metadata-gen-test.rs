// Copyright (c) 2026 Intel Corporation
//
// SPDX-License-Identifier: BSD-2-Clause-Patent

//! Integration tests for td-shim-metadata-gen binary.

use std::path::PathBuf;
use std::process::Command;

fn bin_path() -> PathBuf {
    // The integration test binary is built alongside the workspace binaries.
    let mut path = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    path.push("td-shim-metadata-gen");
    path
}

/// Create a temporary layout JSON for testing.
fn write_layout(dir: &std::path::Path, content: &str) -> PathBuf {
    let path = dir.join("layout.json");
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn test_metadata_gen_with_layout() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "TdInfo": "0x1000",
            "TdParams": "0x1000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x78000"
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success(), "td-shim-metadata-gen should succeed");
    assert!(output_path.exists(), "output file should be created");

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // Should have: TdParams, BFV, TempMem, Payload, TdInfo
    assert_eq!(sections.len(), 5);
    assert_eq!(sections[0]["Type"], "TdParams");
    assert_eq!(sections[1]["Type"], "BFV");
    assert_eq!(sections[2]["Type"], "TempMem");
    assert_eq!(sections[3]["Type"], "Payload");
    assert_eq!(sections[4]["Type"], "TdInfo");
}

/// Create a temporary memory layout JSON for testing.
fn write_memory_layout(dir: &std::path::Path, content: &str) -> PathBuf {
    let path = dir.join("memory_layout.json");
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn test_metadata_gen_with_perm_mem() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "TdInfo": "0x1000",
            "TdParams": "0x1000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x78000"
        }"#,
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "PermMem": [
                { "address": "0x0", "size": "0x2000000" }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success(), "td-shim-metadata-gen should succeed");

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // Should have: TdParams, BFV, TempMem, Payload, PermMem, TdInfo
    assert_eq!(sections.len(), 6);
    assert_eq!(sections[4]["Type"], "PermMem");
    assert_eq!(sections[4]["Attributes"], "0x2");
    assert_eq!(sections[4]["MemoryAddress"], "0x0");
    assert_eq!(sections[4]["MemoryDataSize"], "0x2000000");
    assert_eq!(sections[4]["DataOffset"], "0x0");
    assert_eq!(sections[4]["RawDataSize"], "0x0");
    assert_eq!(sections[5]["Type"], "TdInfo");
}

#[test]
fn test_metadata_gen_with_multiple_perm_mem() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "PermMem": [
                { "address": "0x0", "size": "0x2000000" },
                { "address": "0x100000000", "size": "0x800000000" }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success());

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // BFV, TempMem, Payload + 2x PermMem = 5
    assert_eq!(sections.len(), 5);
    assert_eq!(sections[3]["Type"], "PermMem");
    assert_eq!(sections[3]["MemoryDataSize"], "0x2000000");
    assert_eq!(sections[4]["Type"], "PermMem");
    assert_eq!(sections[4]["MemoryDataSize"], "0x800000000");
}

#[test]
fn test_metadata_gen_with_additional_temp_mem() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "PermMem": [
                { "address": "0x0", "size": "0x2000000" }
            ],
            "TempMem": [
                { "address": "0x10000000", "size": "0x1000000" }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success());

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // BFV, TempMem (from layout), TempMem (from memory-layout), Payload, PermMem = 5
    assert_eq!(sections.len(), 5);
    // First TempMem from image layout (TempStack + TempHeap)
    assert_eq!(sections[1]["Type"], "TempMem");
    // Second TempMem from memory layout
    assert_eq!(sections[2]["Type"], "TempMem");
    assert_eq!(sections[2]["MemoryAddress"], "0x10000000");
    assert_eq!(sections[2]["MemoryDataSize"], "0x1000000");
    // PermMem
    assert_eq!(sections[4]["Type"], "PermMem");
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_temp_mem_shared_and_thread_attributes() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "TempMem": [
                { "address": "0x800010000000", "size": "0x1000", "shared": true },
                { "address": "0x10200000", "size": "0x1000", "thread": true },
                { "address": "0x800010200000", "size": "0x1000", "shared": true, "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success());

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // BFV, TempMem (from layout), 3x TempMem (from memory-layout), Payload = 6
    assert_eq!(sections.len(), 6);
    assert_eq!(sections[1]["Attributes"], "0x0");
    assert_eq!(sections[2]["Attributes"], "0x4");
    assert_eq!(sections[3]["Attributes"], "0x8");
    assert_eq!(sections[4]["Attributes"], "0xC");
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_shared_flag_rejected_for_perm_mem() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "PermMem": [
                { "address": "0x0", "size": "0x2000000", "shared": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(!status.success(), "shared is only valid for TempMem");
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_per_thread_requires_2mb_alignment() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    // Per-Thread Private TempMem must be 2MB aligned.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "TempMem": [
                { "address": "0x10001000", "size": "0x1000", "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        !status.success(),
        "a private per-thread TempMem GPA must be 2MB aligned"
    );

    // Per-Thread Shared TempMem must also be 2MB aligned.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "TempMem": [
                { "address": "0x800010001000", "size": "0x1000", "shared": true, "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        !status.success(),
        "a shared per-thread TempMem GPA must be 2MB aligned"
    );
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_per_thread_requires_1gb_alignment_for_large_range() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    // Private per-thread: 0x10000000 * 4 vCPUs = 1GB total, so the GPA must be 1GB aligned.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 4,
            "TempMem": [
                { "address": "0x20200000", "size": "0x10000000", "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        !status.success(),
        "a 1GB private per-thread range must be 1GB aligned"
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 4,
            "TempMem": [
                { "address": "0x40000000", "size": "0x10000000", "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        status.success(),
        "a 1GB aligned private per-thread GPA is accepted"
    );

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    assert_eq!(sections[2]["Attributes"], "0x8");
    assert_eq!(sections[2]["MemoryAddress"], "0x40000000");

    // Shared per-thread: 0x10000000 * 4 vCPUs = 1GB total, must be 1GB aligned + shared bit set.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 4,
            "TempMem": [
                { "address": "0x800020200000", "size": "0x10000000", "shared": true, "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        !status.success(),
        "a 1GB shared per-thread range must be 1GB aligned"
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 4,
            "TempMem": [
                { "address": "0x800040000000", "size": "0x10000000", "shared": true, "thread": true }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        status.success(),
        "a 1GB aligned shared per-thread GPA is accepted"
    );

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    assert_eq!(sections[2]["Attributes"], "0xC");
    assert_eq!(sections[2]["MemoryAddress"], "0x800040000000");
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_shared_requires_shared_gpa_bit() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    // Global Shared without shared bit must fail.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "TempMem": [
                { "address": "0x10000000", "size": "0x1000", "shared": true }
            ]
        }"#,
    );
    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");
    assert!(
        !status.success(),
        "Global Shared TempMem must have the shared GPA bit set"
    );

    // Per-Thread Shared without shared bit must fail even if 2MB aligned.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "TempMem": [
                { "address": "0x10200000", "size": "0x1000", "shared": true, "thread": true }
            ]
        }"#,
    );
    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");
    assert!(
        !status.success(),
        "Per-Thread Shared TempMem must have the shared GPA bit set"
    );

    // 48-bit shared bit rejected when Gpaw is explicitly 52.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "Gpaw": 52,
            "TempMem": [
                { "address": "0x800010000000", "size": "0x1000", "shared": true }
            ]
        }"#,
    );
    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");
    assert!(
        !status.success(),
        "bit 47 is not the shared bit for Gpaw=52"
    );

    // 52-bit shared bit accepted when Gpaw is 52.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "Gpaw": 52,
            "TempMem": [
                { "address": "0x8000010000000", "size": "0x1000", "shared": true }
            ]
        }"#,
    );
    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");
    assert!(status.success(), "bit 51 is valid for Gpaw=52");
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_temp_mem_max_threads_512() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    // 513 threads rejected for Per-Thread Private, Global Shared, and Per-Thread Shared.
    for entry in [
        r#"{ "address": "0x10200000", "size": "0x1000", "thread": true }"#,
        r#"{ "address": "0x800010000000", "size": "0x1000", "shared": true }"#,
        r#"{ "address": "0x800010200000", "size": "0x1000", "shared": true, "thread": true }"#,
    ] {
        let mem_layout = write_memory_layout(
            output_dir.path(),
            &format!(r#"{{ "MaxVcpus": 513, "TempMem": [ {entry} ] }}"#),
        );
        let status = Command::new(bin_path())
            .args([
                "--layout",
                layout.to_str().unwrap(),
                "--memory-layout",
                mem_layout.to_str().unwrap(),
                "--out",
                output_path.to_str().unwrap(),
            ])
            .status()
            .expect("failed to run td-shim-metadata-gen");
        assert!(
            !status.success(),
            "MaxVcpus > 512 must be rejected for {}",
            entry
        );
    }

    // 512 threads accepted for all three restricted combinations.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 512,
            "TempMem": [
                { "address": "0x10200000", "size": "0x1000", "thread": true },
                { "address": "0x800010000000", "size": "0x1000", "shared": true },
                { "address": "0x800010400000", "size": "0x1000", "shared": true, "thread": true }
            ]
        }"#,
    );
    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");
    assert!(status.success(), "MaxVcpus == 512 should be accepted");

    // Global Private has no 512-thread restriction.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 513,
            "TempMem": [
                { "address": "0x10000000", "size": "0x1000" }
            ]
        }"#,
    );
    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");
    assert!(
        status.success(),
        "Global Private TempMem is not restricted to 512 threads"
    );
}

#[test]
#[cfg(feature = "nrx-support")]
fn test_metadata_gen_per_thread_range_overflow() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    // 2^62 bytes for each of 8 threads does not fit in a u64 range.
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "MaxVcpus": 8,
            "TempMem": [
                { "address": "0x40000000", "size": "0x4000000000000000", "thread": true }
            ]
        }"#,
    );
    let output = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run td-shim-metadata-gen");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("overflows u64"));
}

#[test]
fn test_metadata_gen_overlap_detection() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    // PermMem overlaps with itself (two regions at the same address)
    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "PermMem": [
                { "address": "0x0", "size": "0x2000000" },
                { "address": "0x1000000", "size": "0x2000000" }
            ],
            "TempMem": []
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(!status.success(), "should fail when memory regions overlap");
}

#[test]
fn test_metadata_gen_layout_without_tdparams() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    // Layout without TdParams or TdInfo
    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "Payload": "0x17000",
            "Metadata": "0x1000",
            "Ipl": "0x16000",
            "ResetVector": "0x8000",
            "ImageSize": "0x70000"
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success(), "should succeed without TdParams/TdInfo");

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // Should have: BFV, TempMem, Payload (no TdParams, no TdInfo)
    assert_eq!(sections.len(), 3);
    assert_eq!(sections[0]["Type"], "BFV");
    assert_eq!(sections[1]["Type"], "TempMem");
    assert_eq!(sections[2]["Type"], "Payload");
}

#[test]
fn test_metadata_gen_sample_nrx_image_template() {
    // Verify the tool handles an NRX-style layout with a separate memory layout.
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(
        output_dir.path(),
        r#"{
            "TdParams": "0x1000",
            "TempStack": "0x20000",
            "TempHeap": "0x20000",
            "TdInfo": "0x1000",
            "Metadata": "0x1000",
            "Payload": "0x10000",
            "Ipl": "0x10000",
            "ResetVector": "0x8000",
            "ImageSize": "0x6C000"
        }"#,
    );

    let mem_layout = write_memory_layout(
        output_dir.path(),
        r#"{
            "PermMem": [
                { "address": "0x0", "size": "0x2000000" }
            ]
        }"#,
    );

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--memory-layout",
            mem_layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(status.success());

    let content = std::fs::read_to_string(&output_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let sections = parsed["Sections"].as_array().unwrap();
    // TdParams, BFV, TempMem, Payload, PermMem, TdInfo
    assert_eq!(sections.len(), 6);
    assert_eq!(sections[4]["Type"], "PermMem");
    assert_eq!(sections[5]["Type"], "TdInfo");
}

#[test]
fn test_metadata_gen_missing_args() {
    let status = Command::new(bin_path())
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(!status.success(), "should fail with no arguments");
}

#[test]
fn test_metadata_gen_missing_layout_file() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let status = Command::new(bin_path())
        .args([
            "--layout",
            "/nonexistent/path/layout.json",
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(
        !status.success(),
        "should fail when layout file does not exist"
    );
}

#[test]
fn test_metadata_gen_duplicate_args() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_path = output_dir.path().join("metadata_output.json");

    let layout = write_layout(output_dir.path(), r#"{"ImageSize": "0x10000"}"#);

    let status = Command::new(bin_path())
        .args([
            "--layout",
            layout.to_str().unwrap(),
            "--layout",
            layout.to_str().unwrap(),
            "--out",
            output_path.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run td-shim-metadata-gen");

    assert!(!status.success(), "should fail with duplicate --layout");
}
