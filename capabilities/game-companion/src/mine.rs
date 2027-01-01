//! Compile a bounded search tree into a standalone, import-free WASM module.
//! Only grammar symbols and single decimal constants reach this compiler.
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};
pub fn valid(code: &str) -> bool {
    let b = code.as_bytes();
    (7..=11).contains(&b.len())
        && b.starts_with(b"W1D")
        && b[3..b.len() - 4]
            .iter()
            .all(|c| matches!(c, b'S' | b'H' | b'C'))
        && b[b.len() - 4..].iter().all(u8::is_ascii_digit)
}
pub fn source(code: &str) -> Result<String> {
    ensure!(valid(code), "无效的搜索程序");
    let (ops, parameters) = code[3..].split_at(code.len() - 7);
    let [depth, blend, bias, gate] = parameters
        .as_bytes()
        .first_chunk::<4>()
        .unwrap()
        .map(|n| n - b'0');
    let mut branches = String::new();
    let mut condition = false;
    for (i, op) in ops.bytes().enumerate() {
        if op == b'C' {
            condition = true;
            continue;
        }
        let (value, offset) = if op == b'H' { (1, 1) } else { (2, 257) };
        let limit = (2 + usize::from(depth) + i).min(12);
        let search = if gate >= 5 { "split" } else { "contradiction" };
        let check = format!(
            "(if (call ${search} (local.get $i)(i32.const {value})(i32.const {limit}))(then(return(i32.add(local.get $i)(i32.const {offset})))))"
        );
        if condition {
            branches.push_str(&format!(
                "(if (i32.ge_u(local.get $degree)(i32.const {}))(then {check}))\n",
                2 + gate % 3
            ));
        } else {
            branches.push_str(&check)
        }
        condition = false;
    }
    let estimator = match blend % 5 {
        0 => "(local.get $risk)",
        1 => "(local.get $min)",
        2 => "(local.get $max)",
        3 => "(i32.div_u(i32.add(local.get $risk)(local.get $min))(i32.const 2))",
        _ => "(i32.div_u(i32.add(local.get $max)(local.get $min))(i32.const 2))",
    };
    let estimate = format!("(local.set $risk {estimator})");
    let op = if blend >= 5 { "add" } else { "sub" };
    let score = format!(
        "(i32.{op} (i32.mul(local.get $risk)(i32.const 8))(i32.mul(local.get $degree)(i32.const {})))",
        bias * 12
    );
    Ok(include_str!("../brain/mine.wat")
        .replace("@BRANCHES@", &branches)
        .replace("@ESTIMATE@", &estimate)
        .replace("@SCORE@", &score))
}
pub fn compile(code: &str) -> Result<Vec<u8>> {
    Ok(wat::parse_str(crate::algorithm::source(code)?)?)
}
pub fn path(root: &Path, id: &str, code: &str) -> PathBuf {
    root.join("wasm").join(id).join(format!("{code}.wasm"))
}
pub fn install(root: &Path, id: &str, code: &str) -> Result<()> {
    let bytes = compile(code)?;
    let target = path(root, id, code);
    std::fs::create_dir_all(target.parent().unwrap())?;
    std::fs::write(
        target.with_extension("wat"),
        crate::algorithm::source(code)?,
    )?;
    std::fs::write(&target, &bytes)?;
    ensure!(std::fs::read(target)? == bytes);
    Ok(())
}
pub fn load(root: &Path, id: &str, code: &str) -> Result<Vec<u8>> {
    let expected = compile(code)?;
    let bytes = std::fs::read(path(root, id, code))?;
    ensure!(bytes == expected, "WASM 插件不匹配，请回滚算法。");
    Ok(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_replaced_plugin() -> Result<()> {
        let root = std::env::temp_dir().join(format!("pet-wasm-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let code = "W1DHS4328";
        install(&root, "mine-v1", code)?;
        assert_eq!(load(&root, "mine-v1", code)?, compile(code)?);
        std::fs::write(path(&root, "mine-v1", code), compile("W1D0000")?)?;
        assert!(load(&root, "mine-v1", code).is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn standalone() -> Result<()> {
        for code in ["W1D0000", "W1DHCS0029", "W1DSCHH9999"] {
            let module = wasmi::Module::new(&wasmi::Engine::default(), compile(code)?.as_slice())?;
            assert_eq!(module.imports().count(), 0);
        }
        for code in ["W1", "W1D9999Z", "W1D../1234", "W1DSHHSS1245"] {
            assert!(!valid(code))
        }
        Ok(())
    }
}
