use anyhow::{Result, ensure};
use std::{fs, io::Read, os::windows::fs::MetadataExt, path::Path};
pub(crate) fn regular(path: &Path, dir: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.file_attributes() & 0x400 == 0 && if dir { meta.is_dir() } else { meta.is_file() },
        "不能使用链接或特殊文件"
    );
    Ok(())
}
pub(crate) fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    regular(path, false)?;
    let mut data = Vec::new();
    fs::File::open(path)?.take(max + 1).read_to_end(&mut data)?;
    ensure!((1..=max as usize).contains(&data.len()), "素材尺寸错误");
    Ok(data)
}
