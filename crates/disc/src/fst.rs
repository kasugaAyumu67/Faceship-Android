//! The partition's boot header and file-system table (FST).

use crate::wii::PartitionReader;
use crate::{Error, Result};

fn be32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes(b[off..off + 4].try_into().unwrap())
}

/// Offsets from the partition's boot header (`boot.bin`). All are partition-relative bytes.
#[derive(Debug, Clone, Copy)]
pub struct BootInfo {
    pub dol_offset: u64,
    pub fst_offset: u64,
    pub fst_size: u64,
}

impl BootInfo {
    pub fn read(part: &mut PartitionReader) -> Result<BootInfo> {
        let b = part.read_vec(0x420, 12)?;
        // On Wii discs these three fields are stored shifted right by two.
        Ok(BootInfo {
            dol_offset: (be32(&b, 0) as u64) << 2,
            fst_offset: (be32(&b, 4) as u64) << 2,
            fst_size: (be32(&b, 8) as u64) << 2,
        })
    }
}

#[derive(Debug, Clone)]
pub struct FstFile {
    /// Forward-slash path relative to the disc's file root.
    pub path: String,
    pub offset: u64,
    pub size: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Fst {
    pub dirs: Vec<String>,
    pub files: Vec<FstFile>,
}

impl Fst {
    pub fn read(part: &mut PartitionReader, boot: &BootInfo) -> Result<Fst> {
        if boot.fst_size < 12 || boot.fst_size > 64 << 20 {
            return Err(Error::Format(format!("implausible FST size {:#x}", boot.fst_size)));
        }
        let data = part.read_vec(boot.fst_offset, boot.fst_size as usize)?;
        Fst::parse(&data)
    }

    /// Parses a Wii FST: 12-byte entries (type, 24-bit name offset, offset/parent, size/next)
    /// followed by the name string table. Entry 0 is the root; its size is the entry count.
    pub fn parse(data: &[u8]) -> Result<Fst> {
        if data.len() < 12 {
            return Err(Error::Format("FST too small".into()));
        }
        let total = be32(data, 8) as usize;
        let names = total.checked_mul(12).filter(|&n| n <= data.len()).ok_or_else(|| {
            Error::Format(format!("FST entry count {total} does not fit in {} bytes", data.len()))
        })?;
        let name_at = |off: usize| -> Result<String> {
            let start = names + off;
            let rest = data.get(start..).ok_or_else(|| Error::Format("FST name out of range".into()))?;
            let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
            Ok(sanitize(&String::from_utf8_lossy(&rest[..end])))
        };

        let mut fst = Fst::default();
        // (path, index one past the directory's last entry)
        let mut stack: Vec<(String, usize)> = Vec::new();
        for i in 1..total {
            while stack.last().is_some_and(|&(_, end)| i >= end) {
                stack.pop();
            }
            let e = &data[i * 12..i * 12 + 12];
            let name = name_at((be32(e, 0) & 0x00FF_FFFF) as usize)?;
            let parent = stack.last().map(|(p, _)| p.as_str()).unwrap_or("");
            let path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
            if e[0] != 0 {
                let end = be32(e, 8) as usize;
                if end <= i || end > total {
                    return Err(Error::Format(format!("FST directory {path} has bad extent")));
                }
                fst.dirs.push(path.clone());
                stack.push((path, end));
            } else {
                fst.files.push(FstFile { path, offset: (be32(e, 4) as u64) << 2, size: be32(e, 8) });
            }
        }
        Ok(fst)
    }
}

/// Makes one path component safe to create on the host (no separators, no traversal).
fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    match cleaned.as_str() {
        "" | "." | ".." => "_".into(),
        _ => cleaned,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(is_dir: bool, name: u32, a: u32, b: u32) -> Vec<u8> {
        let mut v = (((is_dir as u32) << 24) | name).to_be_bytes().to_vec();
        v.extend(a.to_be_bytes());
        v.extend(b.to_be_bytes());
        v
    }

    #[test]
    fn parses_nested_tree() {
        // root, dir "a" [2..4), file "a/x", file "a/y", file "z"
        let strings = b"\0a\0x\0y\0z\0";
        let mut data = Vec::new();
        data.extend(entry(true, 0, 0, 5));
        data.extend(entry(true, 1, 0, 4));
        data.extend(entry(false, 3, 0x100, 10));
        data.extend(entry(false, 5, 0x200, 20));
        data.extend(entry(false, 7, 0x300, 30));
        data.extend_from_slice(strings);
        let fst = Fst::parse(&data).unwrap();
        assert_eq!(fst.dirs, vec!["a"]);
        let paths: Vec<_> = fst.files.iter().map(|f| (f.path.as_str(), f.offset, f.size)).collect();
        assert_eq!(paths, vec![("a/x", 0x400, 10), ("a/y", 0x800, 20), ("z", 0xC00, 30)]);
    }

    #[test]
    fn sanitizes_traversal() {
        assert_eq!(sanitize(".."), "_");
        assert_eq!(sanitize("a/b"), "a_b");
        assert_eq!(sanitize("ok.arc"), "ok.arc");
    }
}
