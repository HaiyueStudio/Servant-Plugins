use super::*;
use crate::companion::Command;
use std::sync::atomic::AtomicBool;

#[test]
fn catalog_and_consent() {
    for &game in CATALOG {
        let cmd = Command::parse(&format!("Rust开发算法 {}", game.name)).unwrap();
        assert_eq!(cmd, Command::Rust(game));
        assert!(cmd.confirmation().unwrap().contains("3 次"));
        assert!(prompt(game).contains("fn play"));
    }
    assert_eq!(
        Command::parse("自主开发算法 2048"),
        Some(Command::Rust(MERGE))
    );
    assert!(!id(&format!("R{}", "/".repeat(64))));
}

#[test]
fn no_host_source_access() {
    for source in [
        "mod leak;",
        "fn f(){ unsafe{} }",
        "use std::include_bytes as b;",
        "fn f(){vec![r#env!(\"PATH\")];}",
        "fn f(){let _=include_str!(\"test\");}",
        "#[path=\"root.rs\"] mod m;",
        "macro_rules! leak {()=>{}}",
        "extern crate test;",
        "fn f(){let _=option_env!(\"KEY\");}",
        "}\nfn x(){",
    ] {
        assert!(compiler::check(source).is_err(), "{source}");
    }
    compiler::check(include_str!("../../brain/rust-2048.rs")).unwrap();
}
#[test]
fn trap_import_memory_and_fuel() -> Result<()> {
    assert!(
        runtime::Solver::new(
            MERGE,
            &wat::parse_str("(module(import \"x\" \"y\"(func)))")?
        )
        .is_err()
    );
    for (pages, body) in [
        (1, "loop br 0 end i32.const 1"),
        (1, "unreachable"),
        (257, "i32.const 1"),
        (1, "i32.const 513"),
    ] {
        let bytes = wat::parse_str(format!(
            "(module(memory(export \"memory\"){pages})(func(export \"input\")(result i32)i32.const 0)(func(export \"run\")(param i32)(result i32){body}))"
        ))?;
        let solver = runtime::Solver::new(MERGE, &bytes)?;
        assert!(solver.play(&[1, 2]).is_err());
    }
    Ok(())
}
fn result(job: &Job, code: &str) -> Report {
    Report {
        game: job.game.id.into(),
        round: job.round,
        previous: job.previous.clone(),
        code: code.into(),
        train: [vec![10; 10], vec![10; 10]],
        test: [vec![1; 10], vec![2; 10], vec![2; 10]],
        safe: Some(true),
        audit: None,
        faults: None,
        reason: None,
    }
}
#[test]
fn strict_paired_gate() -> Result<()> {
    let job = Job {
        game: MERGE,
        previous: String::new(),
        round: 1,
        donor: None,
    };
    let code = runtime::digest(MERGE, b"sample");
    let mut r = result(&job, &code);
    assert!(r.assess(&job, &code)?.passed);
    r.test[2][1] = 1;
    r.test[2][0] = 3;
    assert!(!r.assess(&job, &code)?.passed);
    r.test[2] = r.test[1].clone();
    r.safe = Some(false);
    assert!(!r.assess(&job, &code)?.passed);
    r.safe = Some(true);
    r.train[1][0] = 8;
    assert!(!r.assess(&job, &code)?.passed);
    r.train[1][0] = 10;
    r.test[0] = r.test[1].clone();
    assert!(!r.assess(&job, &code)?.passed);
    r.test[0].clear();
    assert!(r.assess(&job, &code).is_err());
    Ok(())
}
#[test]
fn state_reset_digest_and_stale_revision() -> Result<()> {
    let dir = std::env::temp_dir().join(format!(
        "Pet-rust-gate-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut store = Store::open(&dir)?;
    let job = store.job(MERGE)?;
    let wasm = wat::parse_str(
        r#"(module(memory(export "memory")1)(func(export "input")(result i32)i32.const 0)(func(export "run")(param i32)(result i32)i32.const 1))"#,
    )?;
    let code = runtime::stage(&dir, MERGE, &wasm, "fixture")?;
    let report = result(&job, &code);
    assert!(store.rust_result(&job, &code, &report)?.passed);
    assert!(store.rust_result(&job, &code, &report).is_err());
    assert_eq!(store.code(MERGE)?, code);
    let path = dir.join("rust").join(MERGE.id).join(format!("{code}.wasm"));
    std::fs::write(path, b"changed")?;
    assert!(runtime::load(&dir, MERGE, &code).is_err());
    store.rollback(MERGE)?;
    assert_eq!(store.code(MERGE)?, "");
    drop(store);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn native_toolchain_and_search() -> Result<()> {
    let rustc = compiler::compiler()?;
    let bytes = compiler::build(
        &rustc,
        include_str!("../../brain/rust-2048.rs"),
        &AtomicBool::new(false),
    )?;
    let p = runtime::Solver::new(MERGE, &bytes)?;
    let mut board = vec![6, 6, 2, 2];
    board.resize(38, 0);
    board.extend([1, 0, 1, 1]);
    let move1 = p.play(&board)?;
    assert!(matches!(move1.as_slice(), [0 | 2 | 3]));
    assert_eq!(p.play(&board)?, move1);
    Ok(())
}
