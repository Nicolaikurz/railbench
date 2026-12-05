use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Converts days since Unix epoch (1970-01-01) to `(year, month, day)` in the proleptic Gregorian calendar.
/// Algorithm by Howard Hinnant (`civil_from_days`).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u32, d as u32)
}

fn current_utc_year_month() -> (i32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let (year, month, _day) = civil_from_days(days);
    (year, month)
}

fn main() {
    let version = if let Some(explicit) = env::var("RAILBENCH_VERSION")
        .ok()
        .map(|s| s.trim().trim_start_matches(['v', 'V']).to_string())
        .filter(|s| !s.is_empty())
    {
        explicit
    } else {
        let (year, month) = current_utc_year_month();
        let yy = year.rem_euclid(100);
        let patch = env::var("RAILBENCH_PATCH")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                env::var("CARGO_PKG_VERSION_PATCH").unwrap_or_else(|_| "1".to_string())
            });
        format!("{yy:02}.{month:02}.{patch}")
    };

    println!("cargo:rustc-env=RAILBENCH_APP_VERSION={version}");
    println!("cargo:rustc-env=RAILBENCH_APP_VERSION_TAG=v{version}");
    println!("cargo:rerun-if-env-changed=RAILBENCH_VERSION");
    println!("cargo:rerun-if-env-changed=RAILBENCH_PATCH");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=../Cargo.toml");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../build/icon.ico");
    println!("cargo:rerun-if-changed=../../build/icon.png");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon();
    }
}

struct IcoEntry<'a> {
    dir_header_12: [u8; 12],
    image_data: &'a [u8],
}

fn parse_ico(ico: &[u8]) -> Result<(Vec<IcoEntry<'_>>, Vec<u8>), String> {
    if ico.len() < 6 {
        return Err("icon.ico header truncated".to_string());
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 {
        return Err(format!(
            "invalid icon.ico header: reserved={reserved}, type={ico_type}, count={count}"
        ));
    }
    let dir_end = 6 + count * 16;
    if ico.len() < dir_end {
        return Err("icon.ico directory truncated".to_string());
    }

    let mut entries = Vec::with_capacity(count);
    let mut grp_icon_dir = Vec::with_capacity(6 + count * 14);
    grp_icon_dir.extend_from_slice(&0u16.to_le_bytes());
    grp_icon_dir.extend_from_slice(&1u16.to_le_bytes());
    grp_icon_dir.extend_from_slice(&(count as u16).to_le_bytes());

    for i in 0..count {
        let base = 6 + i * 16;
        let mut dir_header_12 = [0u8; 12];
        dir_header_12.copy_from_slice(&ico[base..base + 12]);
        let size = u32::from_le_bytes([ico[base + 8], ico[base + 9], ico[base + 10], ico[base + 11]])
            as usize;
        let offset = u32::from_le_bytes([
            ico[base + 12],
            ico[base + 13],
            ico[base + 14],
            ico[base + 15],
        ]) as usize;
        let end = offset
            .checked_add(size)
            .ok_or_else(|| format!("icon.ico entry {i} offset overflow"))?;
        if end > ico.len() || size == 0 {
            return Err(format!(
                "icon.ico entry {i} out of bounds: offset={offset}, size={size}, len={}",
                ico.len()
            ));
        }
        grp_icon_dir.extend_from_slice(&dir_header_12);
        grp_icon_dir.extend_from_slice(&((i + 1) as u16).to_le_bytes());
        entries.push(IcoEntry {
            dir_header_12,
            image_data: &ico[offset..end],
        });
    }

    Ok((entries, grp_icon_dir))
}

fn push_pad4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn push_res_record(buf: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8], flags: u16, lang: u16) {
    buf.extend_from_slice(&(data.len() as u32).to_le_bytes()); // DataSize
    buf.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    buf.extend_from_slice(&0xFFFFu16.to_le_bytes()); // TYPE ordinal marker
    buf.extend_from_slice(&res_type.to_le_bytes());
    buf.extend_from_slice(&0xFFFFu16.to_le_bytes()); // NAME ordinal marker
    buf.extend_from_slice(&res_id.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    buf.extend_from_slice(&flags.to_le_bytes()); // MemoryFlags
    buf.extend_from_slice(&lang.to_le_bytes()); // LanguageId
    buf.extend_from_slice(&0u32.to_le_bytes()); // Version
    buf.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    buf.extend_from_slice(data);
    push_pad4(buf);
}

fn build_win32_res(entries: &[IcoEntry<'_>], grp_icon_dir: &[u8]) -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    const LANG_EN_US: u16 = 0x0409;
    const MEM_MOVEABLE_PURE: u16 = 0x1030;

    let mut out = Vec::new();
    // Standard 32-byte null resource header at start of every .res file.
    push_res_record(&mut out, 0, 0, &[], 0, 0);
    for (idx, entry) in entries.iter().enumerate() {
        let _ = entry.dir_header_12;
        push_res_record(
            &mut out,
            RT_ICON,
            (idx + 1) as u16,
            entry.image_data,
            MEM_MOVEABLE_PURE,
            LANG_EN_US,
        );
    }
    push_res_record(
        &mut out,
        RT_GROUP_ICON,
        1,
        grp_icon_dir,
        MEM_MOVEABLE_PURE,
        LANG_EN_US,
    );
    out
}

fn push_rsrc_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
    buf.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    buf.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    buf.extend_from_slice(&0u16.to_le_bytes()); // MajorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // MinorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries
    buf.extend_from_slice(&id_entries.to_le_bytes()); // NumberOfIdEntries
}

fn push_rsrc_dir_entry(buf: &mut Vec<u8>, id: u16, offset_to_data: u32) {
    buf.extend_from_slice(&(id as u32).to_le_bytes());
    buf.extend_from_slice(&offset_to_data.to_le_bytes());
}

fn build_win32_coff_obj(entries: &[IcoEntry<'_>], grp_icon_dir: &[u8], arch: &str) -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    const LANG_EN_US: u16 = 0x0409;

    let (machine, reloc_type): (u16, u16) = match arch {
        "x86_64" => (0x8664, 0x0003),  // IMAGE_REL_AMD64_ADDR32NB
        "aarch64" => (0xAA64, 0x0002), // IMAGE_REL_ARM64_ADDR32NB
        _ => (0x014C, 0x0007),         // IMAGE_REL_I386_DIR32NB
    };

    let n_icons = entries.len();
    let n_leaves = n_icons + 1;

    // Resource directory tree layout inside `.rsrc` (IDs strictly ascending at each level):
    // 1. Root dir: 16 + 2*8 = 32 bytes (types 3, 14)
    let root_size = 16 + 2 * 8;
    // 2. RT_ICON dir: 16 + n_icons*8 bytes (IDs 1..=n_icons)
    let icon_type_dir_off = root_size;
    let icon_type_dir_size = 16 + n_icons * 8;
    // 3. RT_GROUP_ICON dir: 16 + 8 = 24 bytes (ID 1)
    let group_type_dir_off = icon_type_dir_off + icon_type_dir_size;
    let group_type_dir_size = 16 + 8;
    // 4. Language dirs: n_leaves * 24 bytes
    let lang_dirs_off = group_type_dir_off + group_type_dir_size;
    let lang_dirs_size = n_leaves * 24;
    // 5. Data entries: n_leaves * 16 bytes
    let data_entries_off = lang_dirs_off + lang_dirs_size;
    let data_entries_size = n_leaves * 16;
    // 6. Data blobs (each 4-byte aligned)
    let mut rsrc = Vec::new();

    // Root directory
    push_rsrc_dir_header(&mut rsrc, 2);
    push_rsrc_dir_entry(&mut rsrc, RT_ICON, 0x8000_0000 | icon_type_dir_off as u32);
    push_rsrc_dir_entry(&mut rsrc, RT_GROUP_ICON, 0x8000_0000 | group_type_dir_off as u32);

    // RT_ICON name directory
    push_rsrc_dir_header(&mut rsrc, n_icons as u16);
    for i in 0..n_icons {
        let lang_off = lang_dirs_off + i * 24;
        push_rsrc_dir_entry(&mut rsrc, (i + 1) as u16, 0x8000_0000 | lang_off as u32);
    }

    // RT_GROUP_ICON name directory
    push_rsrc_dir_header(&mut rsrc, 1);
    let group_lang_off = lang_dirs_off + n_icons * 24;
    push_rsrc_dir_entry(&mut rsrc, 1, 0x8000_0000 | group_lang_off as u32);

    // Language directories
    for leaf_idx in 0..n_leaves {
        let data_entry_off = data_entries_off + leaf_idx * 16;
        push_rsrc_dir_header(&mut rsrc, 1);
        push_rsrc_dir_entry(&mut rsrc, LANG_EN_US, data_entry_off as u32);
    }

    // Reserve space for data entries, then write aligned blobs and patch offsets + relocations
    rsrc.resize(data_entries_off + data_entries_size, 0);
    let mut relocs = Vec::with_capacity(n_leaves);
    let mut blobs: Vec<&[u8]> = entries.iter().map(|e| e.image_data).collect();
    blobs.push(grp_icon_dir);

    for (leaf_idx, blob) in blobs.iter().enumerate() {
        push_pad4(&mut rsrc);
        let blob_off = rsrc.len() as u32;
        rsrc.extend_from_slice(blob);
        push_pad4(&mut rsrc);

        let entry_off = data_entries_off + leaf_idx * 16;
        rsrc[entry_off..entry_off + 4].copy_from_slice(&blob_off.to_le_bytes());
        rsrc[entry_off + 4..entry_off + 8].copy_from_slice(&(blob.len() as u32).to_le_bytes());
        relocs.push(entry_off as u32);
    }

    // Assemble COFF object file: header (20B) + section (40B) + .rsrc + relocs + symtab + strtab
    let rsrc_file_off = 20 + 40;
    let reloc_file_off = rsrc_file_off + rsrc.len();
    let sym_file_off = reloc_file_off + relocs.len() * 10;
    let mut coff = Vec::with_capacity(sym_file_off + 18 + 4);

    // IMAGE_FILE_HEADER
    coff.extend_from_slice(&machine.to_le_bytes());
    coff.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    coff.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    coff.extend_from_slice(&(sym_file_off as u32).to_le_bytes());
    coff.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSymbols
    coff.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    coff.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // IMAGE_SECTION_HEADER (.rsrc)
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    coff.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    coff.extend_from_slice(&(rsrc.len() as u32).to_le_bytes());
    coff.extend_from_slice(&(rsrc_file_off as u32).to_le_bytes());
    coff.extend_from_slice(&(reloc_file_off as u32).to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    coff.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    coff.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // INITIALIZED_DATA | MEM_READ

    coff.extend_from_slice(&rsrc);

    // Relocations pointing to symbol 0 (.rsrc)
    for rel_rva in relocs {
        coff.extend_from_slice(&rel_rva.to_le_bytes());
        coff.extend_from_slice(&0u32.to_le_bytes()); // SymbolTableIndex 0
        coff.extend_from_slice(&reloc_type.to_le_bytes());
    }

    // Symbol table entry 0: static `.rsrc` section symbol
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes()); // Value
    coff.extend_from_slice(&1i16.to_le_bytes()); // SectionNumber (1-based)
    coff.extend_from_slice(&0u16.to_le_bytes()); // Type
    coff.push(3); // IMAGE_SYM_CLASS_STATIC
    coff.push(0); // NumberOfAuxSymbols

    // Empty COFF string table (4-byte size = 4)
    coff.extend_from_slice(&4u32.to_le_bytes());
    coff
}

fn embed_windows_icon() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());
    let icon_path = Path::new(&manifest_dir).join("../../build/icon.ico");
    if !icon_path.exists() {
        println!("cargo:warning=build/icon.ico not found; Windows executable will not have an embedded icon");
        return;
    }
    let ico_bytes = match fs::read(&icon_path) {
        Ok(b) => b,
        Err(err) => {
            println!("cargo:warning=failed to read build/icon.ico ({err}); skipping Windows icon");
            return;
        }
    };
    let (entries, grp_icon_dir) = match parse_ico(&ico_bytes) {
        Ok(parsed) => parsed,
        Err(err) => {
            println!("cargo:warning=failed to parse build/icon.ico ({err}); skipping Windows icon");
            return;
        }
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set by Cargo"));
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    let (artifact_path, payload) = if target_env == "gnu" {
        (
            out_dir.join("railbench_icon.o"),
            build_win32_coff_obj(&entries, &grp_icon_dir, &target_arch),
        )
    } else {
        (
            out_dir.join("railbench_icon.res"),
            build_win32_res(&entries, &grp_icon_dir),
        )
    };

    if let Err(err) = fs::write(&artifact_path, payload) {
        println!(
            "cargo:warning=failed to write Windows icon resource {}: {err}",
            artifact_path.display()
        );
        return;
    }
    println!(
        "cargo:rustc-link-arg-bin=railbench-app={}",
        artifact_path.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_repo_ico() -> Vec<u8> {
        let mut candidates = vec![PathBuf::from("../../build/icon.ico"), PathBuf::from("build/icon.ico")];
        if let Ok(dir) = env::var("CARGO_MANIFEST_DIR") {
            candidates.push(PathBuf::from(dir).join("../../build/icon.ico"));
        }
        for path in candidates {
            if path.exists() {
                return fs::read(&path).expect("read icon.ico");
            }
        }
        panic!("could not locate build/icon.ico for build.rs test");
    }

    #[test]
    fn builds_valid_win32_res_from_repo_ico() {
        let ico = load_repo_ico();
        let (entries, grp) = parse_ico(&ico).expect("parse icon.ico");
        assert_eq!(entries.len(), 7);
        assert_eq!(grp.len(), 6 + 7 * 14);

        let res = build_win32_res(&entries, &grp);
        // 32-byte null header
        assert_eq!(&res[0..8], &[0, 0, 0, 0, 32, 0, 0, 0]);
        assert_eq!(&res[8..16], &[0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);

        // Walk all resource records
        let mut pos = 0usize;
        let mut rt_icons = 0usize;
        let mut rt_groups = 0usize;
        while pos < res.len() {
            let data_size = u32::from_le_bytes(res[pos..pos + 4].try_into().unwrap()) as usize;
            let hdr_size = u32::from_le_bytes(res[pos + 4..pos + 8].try_into().unwrap()) as usize;
            assert_eq!(hdr_size, 32);
            let res_type = u16::from_le_bytes(res[pos + 10..pos + 12].try_into().unwrap());
            let payload = &res[pos + hdr_size..pos + hdr_size + data_size];
            if res_type == 3 {
                rt_icons += 1;
                assert_eq!(&payload[0..4], b"\x89PNG");
            } else if res_type == 14 {
                rt_groups += 1;
                assert_eq!(payload, grp.as_slice());
            }
            pos += hdr_size + data_size;
            pos = (pos + 3) & !3;
        }
        assert_eq!(pos, res.len());
        assert_eq!(rt_icons, 7);
        assert_eq!(rt_groups, 1);
    }

    #[test]
    fn builds_valid_coff_obj_from_repo_ico() {
        let ico = load_repo_ico();
        let (entries, grp) = parse_ico(&ico).expect("parse icon.ico");
        for (arch, expected_machine, expected_reloc) in [
            ("x86_64", 0x8664u16, 0x0003u16),
            ("aarch64", 0xAA64u16, 0x0002u16),
        ] {
            let obj = build_win32_coff_obj(&entries, &grp, arch);
            let machine = u16::from_le_bytes(obj[0..2].try_into().unwrap());
            let num_sections = u16::from_le_bytes(obj[2..4].try_into().unwrap());
            let sym_off = u32::from_le_bytes(obj[8..12].try_into().unwrap()) as usize;
            let num_syms = u32::from_le_bytes(obj[12..16].try_into().unwrap());
            assert_eq!(machine, expected_machine);
            assert_eq!(num_sections, 1);
            assert_eq!(num_syms, 1);
            assert_eq!(&obj[20..28], b".rsrc\0\0\0");

            let reloc_off = u32::from_le_bytes(obj[44..48].try_into().unwrap()) as usize;
            let n_relocs = u16::from_le_bytes(obj[52..54].try_into().unwrap()) as usize;
            assert_eq!(n_relocs, 8);
            assert_eq!(sym_off, reloc_off + n_relocs * 10);
            for r in 0..n_relocs {
                let r_type = u16::from_le_bytes(
                    obj[reloc_off + r * 10 + 8..reloc_off + r * 10 + 10]
                        .try_into()
                        .unwrap(),
                );
                assert_eq!(r_type, expected_reloc);
            }
        }
    }
}
