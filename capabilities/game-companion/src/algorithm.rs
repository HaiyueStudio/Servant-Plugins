//! Import-free game programs. Only typed opcodes and fixed-size operands
//! reach the emitter. Games and search workers retain their own legal moves.
use crate::{arcade, planner};
use anyhow::{Result, ensure};

pub fn source(code: &str) -> Result<String> {
    if crate::mine::valid(code) {
        return crate::mine::source(code);
    }
    if arcade::program(code) {
        return Ok(tactics(code));
    }
    ensure!(planner::valid(code), "未知策略程序");
    let (expr, plan) = code.split_once('Z').unwrap_or((code, ""));
    let mut body = String::new();
    for op in expr.bytes().skip(3) {
        match op {
            b'a'..=b'h' => body.push_str(&format!("local.get {}\n", op - b'a')),
            b'0'..=b'9' => body.push_str(&format!("f64.const {}\n", op - b'0')),
            _ => {
                body.push_str(match op {
                    b'A' => "f64.add",
                    b'S' => "f64.sub",
                    b'M' => "f64.mul",
                    b'X' => "f64.max",
                    b'N' => "f64.min",
                    b'Q' => "local.tee 8 local.get 8 f64.mul",
                    b'R' => "f64.abs f64.const 1 f64.add f64.div",
                    b'T' => "f64.gt f64.convert_i32_u",
                    _ => unreachable!(),
                });
                body.push_str("\nf64.const -1000000 f64.max f64.const 1000000 f64.min\n");
            }
        }
    }
    let (width, weight, branch) = if plan.is_empty() {
        (0, 0, 0)
    } else {
        let p = plan.as_bytes();
        (p[0] - 48, p[1] - 48, p[2] - 48)
    };
    let mode = expr.as_bytes()[2];
    // Stack the candidate frontier according to a synthesized rule. A zero
    // width/discount uses the game's original, versioned search defaults.
    let expand = match branch {
        1 => "local.get 1 i32.const 3 i32.le_u if i32.const 1 return end",
        2 => "local.get 0 i32.eqz if i32.const 1 return end",
        3 => "local.get 1 i32.const 8 i32.gt_u if local.get 0 i32.const 2 i32.lt_u return end",
        _ => "",
    };
    Ok(format!(
        r#"(module
        (func (export "score") (param f64 f64 f64 f64 f64 f64 f64 f64)(result f64)(local f64)
          {body})
        (func (export "mode")(result i32) i32.const {mode})
        (func (export "expand")(param i32 i32 i32)(result i32)
          {expand}
          local.get 0 i32.const {width} local.get 2 i32.const {width} select i32.lt_u)
        (func (export "combine")(param f64 f64 f64)(result f64)
          local.get 0 local.get 1 f64.const 0.{weight} local.get 2 i32.const {weight} select f64.mul f64.add))"#
    ))
}

fn tactics(code: &str) -> String {
    let b = code.as_bytes();
    let mut body = String::new();
    // Style selects an independent subtree. Extended programs also search
    // four learned board prototypes; the original tree breaks distance ties.
    let test = |i: usize| format!("(i32.and (local.get 0)(i32.const {}))", 1 << (b[i] - 48));
    let leaf = format!(
        "(select (select (i32.const 0)(i32.const 1){}) (select (i32.const 2)(i32.const 3){}) {})",
        test(1),
        test(2),
        test(0)
    );
    for i in 0..4 {
        let value = b[3 + i] - 48;
        if b.len() == 7 {
            body.push_str(&format!(
                "(if(i32.eq(local.get 1)(i32.const {i}))(then(return(i32.const {value}))))\n"
            ));
        } else {
            let (anchor, penalty, style) = (b[8 + i] - 48, b[12] - 48, usize::from(i < 2));
            body.push_str(&format!(r#"
              (local.set 3 (i32.add
                (i32.mul (i32.const 2) (i32.add
                  (i32.popcnt(i32.xor (i32.shr_u(local.get 0)(i32.const 1))(i32.const {anchor})))
                  (i32.mul(i32.const {penalty})(i32.ne(i32.and(local.get 0)(i32.const 1))(i32.const {style})))))
                (i32.ne(local.get 1)(i32.const {i}))))
              (if(i32.lt_u(local.get 3)(local.get 2))(then
                (local.set 2(local.get 3))(local.set 4(i32.const {value}))))"#));
        }
    }
    format!(
        r#"(module(func(export "choose")(param i32)(result i32)(local i32 i32 i32 i32)
      (local.set 1 {leaf})(local.set 2(i32.const 100)){body}(local.get 4)))"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validated_modules() -> Result<()> {
        for code in [
            "0121230",
            "0111132K23452",
            "P2BabQTcdRAZ361",
            "P1Laf2MA",
            "W1D0000",
        ] {
            let b = wat::parse_str(source(code)?)?;
            let module = wasmi::Module::new(&wasmi::Engine::default(), b.as_slice())?;
            assert_eq!(module.imports().count(), 0);
        }
        for code in [
            "0121230K00004",
            "P2BaZ991",
            "P2GaZ421Z421",
            "0111234",
            "P1Ga../",
        ] {
            assert!(source(code).is_err());
        }
        Ok(())
    }
}
