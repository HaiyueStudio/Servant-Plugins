use super::id;
use crate::arcade::Game;
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};

pub fn digest(game: Game, bytes: &[u8]) -> String {
    format!(
        "R{:x}",
        Sha256::new()
            .chain_update(game.id)
            .chain_update(bytes)
            .finalize()
    )
}
pub struct Solver {
    engine: Engine,
    module: Module,
    pub table: Option<Vec<u8>>,
}
impl Solver {
    pub fn new(game: Game, bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 1_048_576);
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes)?;
        ensure!(module.imports().next().is_none(), "禁止 WASM 导入");
        let mut solver = Self {
            engine,
            module,
            table: None,
        };
        if !game.plans() {
            // Exhaust the *entire* four-bit public interface in the sandbox.
            // Only the resulting pure 16-entry function reaches the render thread.
            let mut packed = 0u32;
            for mask in 0..16 {
                let out = solver.play(&[mask & 1, (mask >> 1) & 1, (mask >> 2) & 1, mask >> 3])?;
                ensure!(
                    out.len() == 1 && (0..4).contains(&out[0]),
                    "战术 {mask} 必须恰好返回 0..3 之一"
                );
                packed |= (out[0] as u32) << (2 * mask);
            }
            solver.table = Some(wat::parse_str(format!(
                r#"(module (func (export "choose")(param i32)(result i32)
              i32.const {packed} local.get 0 i32.const 2 i32.mul i32.shr_u i32.const 3 i32.and))"#
            ))?);
        }
        Ok(solver)
    }
    pub fn play(&self, data: &[i32]) -> Result<Vec<i32>> {
        ensure!((1..=16384).contains(&data.len()), "输入过长");
        let limits = StoreLimitsBuilder::new()
            .instances(1)
            .memories(1)
            .memory_size(16 << 20)
            .tables(1)
            .table_elements(4096)
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(&self.engine, limits);
        store.limiter(|l| l);
        store.set_fuel(12_000_000)?;
        let instance = Linker::new(&self.engine).instantiate_and_start(&mut store, &self.module)?;
        let memory = instance
            .get_memory(&store, "memory")
            .context("缺少 memory")?;
        let addr = instance
            .get_typed_func::<(), i32>(&store, "input")?
            .call(&mut store, ())? as usize;
        memory.write(&mut store, addr, bytemuck::cast_slice(data))?;
        let len = instance
            .get_typed_func::<i32, i32>(&store, "run")?
            .call(&mut store, data.len() as i32)?;
        ensure!((1..=512).contains(&len), "输出必须有 1 至 512 个动作");
        let mut out = vec![0; len as usize];
        memory.read(&store, addr, bytemuck::cast_slice_mut(&mut out))?;
        Ok(out)
    }
}
pub fn stage(root: &Path, g: Game, bytes: &[u8], source: &str) -> Result<String> {
    let code = digest(g, bytes);
    Solver::new(g, bytes)?;
    let path = root.join("rust").join(g.id);
    fs::create_dir_all(&path)?;
    fs::write(path.join(format!("{code}.rs")), source)?;
    let file = path.join(format!("{code}.wasm"));
    if !file.exists() {
        fs::write(file, bytes)?;
    }
    Ok(code)
}
pub fn load(root: &Path, g: Game, code: &str) -> Result<Solver> {
    ensure!(id(code));
    let file = root.join("rust").join(g.id).join(format!("{code}.wasm"));
    ensure!(fs::metadata(&file)?.len() <= 1_048_576);
    let bytes = fs::read(file)?;
    ensure!(digest(g, &bytes) == code, "Rust 插件摘要不匹配，请回滚");
    Solver::new(g, &bytes)
}
pub fn open(profile: Option<&Path>, game: Game, location: &str) -> Result<HashMap<String, Solver>> {
    let mut plugins = HashMap::new();
    for (key, code) in url::Url::parse(location)?.query_pairs() {
        if matches!(&*key, "policy" | "rust" | "previous") && id(&code) {
            let solver = load(profile.context("没有算法目录")?, game, &code)?;
            plugins.insert(code.into_owned(), solver);
        }
    }
    Ok(plugins)
}
pub fn respond(solver: &Solver, body: &[u8]) -> Result<String> {
    ensure!(body.len() <= 196608);
    let input: Vec<i32> = serde_json::from_slice(body)?;
    Ok(serde_json::to_string(&solver.play(&input)?)?)
}
