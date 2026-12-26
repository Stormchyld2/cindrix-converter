//! ICC profile header parsing and validation (ICC.1 header, 128 bytes + tag table).
//! Only inspects; never modifies profile bytes.

use crate::types::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IccInfo {
    pub size: u64,
    pub sha256: String,
    pub version: String,
    /// Device class signature: prtr, mntr, scnr, spac, abst, link, nmcl.
    pub class: String,
    /// Data colour space signature trimmed, e.g. "CMYK", "RGB", "GRAY".
    pub color_space: String,
    pub components: u8,
    pub pcs: String,
    pub description: String,
    /// Rendering intent recorded in the header (0 perceptual .. 3 absolute).
    pub header_intent: u32,
    pub tag_count: u32,
    pub warnings: Vec<String>,
}

pub fn sha256_hex(b: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b);
    h.finalize().iter().map(|x| format!("{:02x}", x)).collect()
}

pub fn sha256_file(p: &Path) -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|x| format!("{:02x}", x)).collect())
}

fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn sig(b: &[u8], o: usize) -> String {
    String::from_utf8_lossy(&b[o..o + 4]).to_string()
}

fn components_for(cs: &str) -> Option<u8> {
    Some(match cs {
        "GRAY" => 1,
        "RGB " | "Lab " | "XYZ " | "YCbr" | "Luv " | "Yxy " | "HSV " | "HLS " | "CMY " => 3,
        "CMYK" => 4,
        "2CLR" => 2,
        "3CLR" => 3,
        "4CLR" => 4,
        "5CLR" => 5,
        "6CLR" => 6,
        "7CLR" => 7,
        "8CLR" => 8,
        _ => return None,
    })
}

/// Parse and sanity check a profile. Returns Err for data that is not a usable ICC profile.
pub fn parse(bytes: &[u8]) -> Result<IccInfo> {
    if bytes.len() < 132 {
        return Err("Not an ICC profile: file shorter than the 128 byte header and tag count.".into());
    }
    if &bytes[36..40] != b"acsp" {
        return Err("Not an ICC profile: missing 'acsp' signature.".into());
    }
    let declared = be32(bytes, 0) as usize;
    let mut warnings = Vec::new();
    if declared != bytes.len() {
        if declared > bytes.len() {
            return Err(format!(
                "ICC profile truncated: header declares {} bytes but file has {}.",
                declared,
                bytes.len()
            ));
        }
        warnings.push(format!("Profile has {} trailing bytes beyond declared size.", bytes.len() - declared));
    }
    let major = bytes[8];
    let minor = bytes[9] >> 4;
    let bugfix = bytes[9] & 0x0f;
    let class = sig(bytes, 12);
    let cs = sig(bytes, 16);
    let pcs = sig(bytes, 20).trim().to_string();
    let components = components_for(&cs).ok_or_else(|| format!("Unsupported ICC data colour space '{}'.", cs.trim()))?;
    if !matches!(class.as_str(), "prtr" | "mntr" | "scnr" | "spac" | "abst" | "link" | "nmcl") {
        return Err(format!("Unknown ICC device class '{}'.", class));
    }
    if !(pcs == "XYZ" || pcs == "Lab") && class != "link" {
        return Err(format!("Invalid ICC profile connection space '{}'.", pcs));
    }
    let tag_count = be32(bytes, 128);
    if tag_count == 0 || tag_count > 1000 {
        return Err(format!("Implausible ICC tag count {}.", tag_count));
    }
    let table_end = 132 + tag_count as usize * 12;
    if table_end > bytes.len() {
        return Err("ICC tag table extends beyond the file.".into());
    }
    let mut description = String::new();
    for i in 0..tag_count as usize {
        let o = 132 + i * 12;
        let tsig = sig(bytes, o);
        let off = be32(bytes, o + 4) as usize;
        let sz = be32(bytes, o + 8) as usize;
        if off.checked_add(sz).is_none_or(|e| e > bytes.len()) {
            return Err(format!("ICC tag '{}' lies outside the file.", tsig));
        }
        if tsig == "desc" && sz >= 12 {
            description = parse_desc(&bytes[off..off + sz]);
        }
    }
    if class == "prtr" && cs.trim() == "CMYK" {
        // fine
    } else if class == "link" || class == "abst" {
        warnings.push(format!("Device class '{}' is unusual for an output profile.", class));
    }
    Ok(IccInfo {
        size: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        version: format!("{}.{}.{}", major, minor, bugfix),
        class,
        color_space: cs.trim().to_string(),
        components,
        pcs,
        description,
        header_intent: be32(bytes, 64),
        tag_count,
        warnings,
    })
}

fn parse_desc(t: &[u8]) -> String {
    match &t[0..4] {
        b"desc" => {
            // textDescriptionType (v2): len at 8, ASCII follows at 12
            let n = u32::from_be_bytes([t[8], t[9], t[10], t[11]]) as usize;
            let end = (12 + n).min(t.len());
            String::from_utf8_lossy(&t[12..end]).trim_end_matches('\0').to_string()
        }
        b"mluc" => {
            // multiLocalizedUnicodeType (v4): take the first record (UTF-16BE)
            if t.len() < 28 {
                return String::new();
            }
            let len = u32::from_be_bytes([t[20], t[21], t[22], t[23]]) as usize;
            let off = u32::from_be_bytes([t[24], t[25], t[26], t[27]]) as usize;
            if off + len > t.len() {
                return String::new();
            }
            let u: Vec<u16> = t[off..off + len].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        }
        _ => String::new(),
    }
}

pub fn parse_file(p: &Path) -> Result<IccInfo> {
    let meta = std::fs::metadata(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    if meta.len() > 64 * 1024 * 1024 {
        return Err("File too large to be a plausible ICC profile.".into());
    }
    let b = std::fs::read(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    parse(&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_garbage() {
        assert!(parse(b"hello").is_err());
        assert!(parse(&vec![0u8; 200]).is_err());
    }
}
