use anyhow::{Context, Result, ensure};

use policy_lab::Program;
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::RefCell,
    num::NonZeroIsize,
    ptr::{null, null_mut},
    rc::Rc,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
    core::w,
};
use wry::{
    NewWindowResponse, PermissionResponse, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, http::Response,
};

struct Host(HWND);
impl HasWindowHandle for Host {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        let raw = Win32WindowHandle::new(
            NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?,
        );
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(raw)) })
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

fn asset(path: &str, compiler: bool) -> Option<(&'static str, &'static [u8])> {
    if compiler {
        return match path {
            "/index.html"=>Some(("text/html; charset=utf-8",br#"<!doctype html><script src="/ts.js"></script><script src="/compiler.js"></script>"#)),
            "/ts.js"=>Some(("text/javascript",include_bytes!("../assets/source/typescript.js"))),
            "/compiler.js"=>Some(("text/javascript",COMPILER)),
            _=>None
        };
    }
    if path == "/bundle.js" {
        return Some(("text/javascript", BUNDLE));
    }
    resource(path)
}
struct Board {
    view: WebView,
    host: Host,
    _context: WebContext,
    rx: Receiver<Value>,
    state: Value,
    error: Option<String>,
    weights: Vec<i16>,
}
impl Board {
    fn open(compiler: bool, rehearsal: bool, init: String) -> Result<Self> {
        // A just-closed WebView2 renderer can briefly retain its user-data folder.
        // Switch to a bounded pool of incognito fallback profiles on ERROR_BUSY.
        // Never restart a board once a game session has been created.
        for (slot,delay) in [160,320,640,1000].into_iter().enumerate() {
            match Self::open_once(compiler,rehearsal,&init,slot) {
                Err(e) if format!("{e:?}").contains("0x800700AA")=>{
                    std::thread::sleep(Duration::from_millis(delay));
                }
                v=>return v,
            }
        }
        Self::open_once(compiler,rehearsal,&init,4)
    }
    fn open_once(compiler:bool,rehearsal:bool,init:&str,slot:usize)->Result<Self>{
        let init = format!(
            "window.addEventListener('error',e=>window.ipc.postMessage(JSON.stringify({{error:e.message||e.target?.src||'load failed'}})),true);\n{init}"
        );
        let host = unsafe {
            let class = WNDCLASSW {
                hInstance: GetModuleHandleW(null()),
                lpszClassName: w!("Haiyue.Source.Game"),
                lpfnWndProc: Some(DefWindowProcW),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            RegisterClassW(&class);
            Host(CreateWindowExW(
                0,
                class.lpszClassName,
                title(),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                36,
                24,
                (GetSystemMetrics(SM_CXSCREEN) - 110).clamp(720, 1200),
                (GetSystemMetrics(SM_CYSCREEN) - 110).clamp(520, 820),
                null_mut(),
                null_mut(),
                class.hInstance,
                null(),
            ))
        };
        ensure!(!host.0.is_null());
        let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").context("profile")?)
            .join(PROFILE);
        let folder=if slot==0 {folder} else {folder.with_file_name(format!("WebView-busy-{slot}"))};
        std::fs::create_dir_all(&folder)?;
        let mut context = WebContext::new(Some(folder));
        let (tx, rx) = mpsc::sync_channel(64);
        let view=WebViewBuilder::new_with_web_context(&mut context).with_incognito(true).with_https_scheme(true).with_devtools(false)
            .with_new_window_req_handler(|_,_|NewWindowResponse::Deny)
            .with_download_started_handler(|_,_|false)
            .with_permission_handler(|_|PermissionResponse::Deny)
            .with_navigation_handler(|u|matches!(u.as_str(),"https://puzzle.localhost/index.html"|"puzzle://localhost/index.html"))
            .with_initialization_script(&init)
            .with_custom_protocol("puzzle".into(),move |_,r|{
                let Some((mime,bytes))=asset(r.uri().path(),compiler) else{return Response::builder().status(404).body(Cow::Borrowed(&[] as &[u8])).unwrap()};
                Response::builder().header("Content-Type",mime).header("Content-Security-Policy",if matches!(GAME,"gravity-maze"|"ink-pinball"|"pinball")&&!compiler{"default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; frame-src 'none'; object-src 'none'"}else{"default-src 'self'; connect-src 'self'; media-src 'self' blob:; worker-src 'self' blob:; img-src 'self' data: blob:; style-src 'unsafe-inline'; object-src 'none'; frame-src 'none'"}).body(Cow::Borrowed(bytes)).unwrap()
            }).with_ipc_handler(move|r|{
                if r.body().len()<240*1024&&let Ok(v)=serde_json::from_str(r.body()){let _=tx.try_send(v);}
            }).with_url("puzzle://localhost/index.html").build(&host)?;
        unsafe {
            if !rehearsal {
                ShowWindow(host.0, SW_SHOW);
            }
        }
        if !rehearsal {
            view.focus()?;
        }
        Ok(Self {
            view,
            host,
            _context: context,
            rx,
            state: Value::Null,

            error: None,
            weights: vec![],
        })
    }
    fn game(stage: &str, artifact: &Value, p: &Program, base: &Program) -> Result<Self> {
        verified(artifact)?;
        let config = json!({"graph":artifact["graph"],"stage":stage,"weights":p.weights,"base":base.weights});
        let seed = if stage != "live" || std::env::var_os(SEED_VAR).is_some() {
            "history.replaceState(null,'','?seed=7281');"
        } else {
            ""
        };
        let init = format!(
            "{seed}window.petConfig={config};\n{}\n{}",
            BRIDGE,
            artifact["js"].as_str().context("js")?
        );
        let mut b = Self::open(false, stage != "live", init)?;
        b.weights = p.weights.clone();
        b.wait(|s| !s.is_null())?;
        Ok(b)
    }
    fn wait(&mut self, done: impl Fn(&Value) -> bool) -> Result<()> {
        self.wait_for(12, done)
    }
    fn wait_for(&mut self, limit: u64, done: impl Fn(&Value) -> bool) -> Result<()> {
        let start = Instant::now();
        let mut log = Instant::now();
        while !done(&self.state) {
            ensure!(
                start.elapsed() < Duration::from_secs(limit),
                "等待游戏响应超时，动作 {} 帧 {} 计时 {} 暂停 {}",
                self.state["moves"],
                self.state["frames"],
                self.state["elapsed"],
                self.state["paused"]
            );
            self.pump()?;
            if limit > 12
                && log.elapsed().as_secs() >= 3
                && std::env::args().nth(1).as_deref() == Some("--selftest")
            {
                eprintln!(
                    "{} pos {} auto {} profile {}",
                    notice(self),
                    self.state["pos"],
                    self.state["auto"],
                    self.state["profile"]
                );
                log = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        Ok(())
    }
    fn control(&mut self, op: &str) -> Result<()> {
        if matches!(
            op,
            "takeover" | "lock" | "pause" | "resume" | "help" | "player" | "next"
        ) {
            self.view
                .evaluate_script(&format!("window.petBoard?.('{op}')"))?;
        }
        Ok(())
    }
    fn pump(&mut self) -> Result<()> {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.hwnd == self.host.0 && msg.message == WM_KEYDOWN {
                    let op = match msg.wParam {
                        72 => "help",
                        78 => "next",
                        74 => "player",
                        113 => "takeover",
                        114 => "lock",
                        _ => "",
                    };
                    if !op.is_empty() {
                        self.control(op)?;
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        while let Ok(v) = self.rx.try_recv() {
            if let Some(e) = v["error"].as_str() {
                anyhow::bail!("{e}")
            }

            self.state = v;
        }
        Ok(())
    }
}
fn verified(a: &Value) -> Result<()> {
    let expected: Value = serde_json::from_str(EXPECTED)?;
    ensure!(a == &expected, "适配器与发行版审核的编译结果不一致");
    Ok(())
}
fn craft(source: &Value) -> Result<Value> {
    compile_binding(source, None, &Value::Null)
}
fn compile_binding(source: &Value, patch: Option<&Value>, options: &Value) -> Result<Value> {
    let kit: Value = serde_json::from_str(KIT)?;
    ensure!(source == &kit["source"], "未批准的源码");
    let artifact = {
        let mut page=Board::open(true,true,"window.addEventListener('DOMContentLoaded',()=>window.ipc.postMessage('{\"ready\":true}'))".into())?;
        page.wait(|v| v["ready"] == true)?;
        page.view.evaluate_script(&format!("try{{window.ipc.postMessage(JSON.stringify((globalThis.SkillCompiler||globalThis.AdapterCompiler).compile(ts,{},{})))}}catch(e){{window.ipc.postMessage(JSON.stringify({{error:String(e)}}))}}",source,patch.cloned().unwrap_or(json!({}))))?;
        page.wait(|v| !v["js"].is_null())?;
        page.state
    };
    if patch.is_some() {
        let expected: Value = serde_json::from_str(EXPECTED)?;
        ensure!(expected["graph"]["world"] == 1 && artifact["repairs"] == json!([]));
        for field in ["js", "source", "graph", "compiler", "diagnostics"] {
            ensure!(artifact[field] == expected[field], "重编译产物未通过校验");
        }
        return Ok(artifact);
    }
    verified(&artifact)?;
    let zero = Program {
        weights: vec![0; 3],
    };
    let board=if matches!(GAME,"neon-circuit"|"fruit-ninja"|"ak47-range"|"rubiks-cube"|"pinball") && options.is_object() {
        let incumbent:Program=serde_json::from_value(options["incumbent"].clone())?;
        incumbent.validate(3)?;
        let signal:Program=serde_json::from_value(options["signal"].clone())?;
        signal.validate(3)?;
        Board::game("sample",&artifact,&incumbent,&signal)?
    }else{Board::game("sample", &artifact, &zero, &zero)?};
    Ok(
        json!({"artifact":artifact,"data":board.state["data"],"calibration":board.state["calibration"]}),
    )
}
fn main() -> Result<()> {
    if std::env::args().nth(2).as_deref() == Some("--source-build") {
        return service::serve_manifest(
            protocol::compiler_manifest(),
            false,
            |p| {
                if p["op"] == "repair" {
                    return compile_binding(&p["source"], Some(&p["patch"]), &Value::Null);
                }
                ensure!(p["op"] == "craft");
                compile_binding(&p["source"],None,&p["race"])
            },
            || {},
        );
    }
    if std::env::args().nth(1).as_deref() == Some("--selftest") {
        let kit: Value = serde_json::from_str(KIT)?;
        let result = craft(&kit["source"])?;
        let data: policy_lab::Curriculum = serde_json::from_value(result["data"].clone())?;
        data.validate()?;
        let r = if matches!(GAME,"neon-circuit"|"fruit-ninja"|"ak47-range"|"rubiks-cube"|"pinball"){serde_json::from_value(result["calibration"]["score"].clone())?}else{data.fit(&Program {
            weights: vec![0; 3],
        })?};
        println!("{} {}", result["artifact"]["graph"], json!(r));
        ensure!(r.passed);
        println!("{}", replay(&result["artifact"], &r.program, &r.program)?);
        return Ok(());
    }
    let manifest: Value = serde_json::from_slice(&std::fs::read(
        std::env::current_exe()?.with_file_name("plugin.json"),
    )?)?;
    let artifact = manifest["ranker"]["adapter"].clone();
    verified(&artifact)?;
    let program: Program = serde_json::from_value(manifest["ranker"]["program"].clone())?;
    let base: Program = serde_json::from_value(manifest["ranker"]["base"].clone())?;
    program.validate(3)?;
    base.validate(3)?;
    let board = Rc::new(RefCell::new(None::<Board>));
    let events = board.clone();
    let (mut session, mut seq, mut id, mut last, mut reply) =
        (String::new(), 0u64, 0u64, Value::Null, Value::Null);
    service::serve_manifest(
        manifest,
        true,
        move |p| {
            let op = p["op"].as_str().context("op")?;
            if op == "catalog" {
                return Ok(catalog());
            }
            if op == "rehearse" {
                return replay(&artifact, &program, &base);
            }
            if op == "rank" {
                let rows: Vec<Vec<Vec<i16>>> = serde_json::from_value(p["actions"].clone())?;
                return Ok(json!(
                    rows.iter()
                        .map(|a| [program.choose(a), base.choose(a), 0])
                        .collect::<Vec<_>>()
                ));
            }
            let mut guard = board.borrow_mut();
            let s = p["session"].as_str().context("session")?;
            if op == "start" && s != session {
                ensure!(guard.is_none() && p["game"] == GAME);
                *guard = Some(Board::game(
                    "live",
                    &artifact,
                    &if p["personal"].is_null() {
                        base.clone()
                    } else {
                        let custom: Program = serde_json::from_value(p["personal"].clone())?;
                        custom.validate(3)?;
                        custom
                    },
                    &base,
                )?);
                session = s.to_owned();
                id = 0;
                seq = 0;
            }
            ensure!(session == s && !s.is_empty());
            if op != "poll" && op != "feedback" {
                let command = p["command_id"].as_u64().context("command")?;
                if id == command {
                    ensure!(p == &last);
                    return Ok(reply.clone());
                }
                ensure!(command > id);
                id = command;
                last = p.clone();
            }
            let b = guard.as_mut().context("game")?;
            if let Some(e) = &b.error {
                anyhow::bail!("{e}")
            }
            if op == "feedback" {
                return Ok(b.state["feedback"].clone());
            }
            if matches!(op, "takeover" | "lock" | "pause" | "resume") {
                let mode = b.state["mode"].as_str().unwrap_or("").to_owned();
                b.control(op)?;
                b.wait(|s| match op {
                    "pause" => s["paused"] == true,
                    "resume" => s["paused"] == false,
                    "lock" => {
                        s["mode"]
                            == if mode == "locked" {
                                "playing"
                            } else {
                                "locked"
                            }
                    }
                    _ => {
                        s["mode"]
                            == if mode == "manual" {
                                "playing"
                            } else {
                                "manual"
                            }
                    }
                })?;
            }
            let open = op != "stop" && unsafe { IsWindow(b.host.0) != 0 };
            let ended = b.state["complete"] == true;
            let paused = b.state["paused"] == true;
            let mode = b.state["mode"].as_str().unwrap_or("loading");
            let phase = if !open {
                "closed"
            } else if paused {
                "paused"
            } else if ended {
                "ended"
            } else if b.state.is_null() {
                "loading"
            } else {
                mode
            };
            let msg = (op == "scene").then(|| notice(b));
            seq += 1;
            let out = json!({"session":session,"seq":seq,"round":1,"open":open,"phase":phase,"playing":open&&phase!="loading"&&!ended&&!paused&&mode!="manual","training":false,"ended":ended,"done":ended,"seeded":false,
        "target":[b.host.0 as usize,{"kind":"tap","x":b.state["target"][0],"y":b.state["target"][1],"left":b.state["target"][0].as_f64().unwrap_or(0.5)<0.5}],"notice":msg,"experience":if mode=="playing"&&b.state["feedback"].is_object(){json!({"details":b.state["experience"],"auto":b.state["auto"],"score":b.state["count"],"falls":b.state["falls"],"feedback":b.state["feedback"],"lives":b.state["total"]})}else{Value::Null}});
            if !open {
                *guard = None;
            }
            if op != "poll" {
                reply = out.clone();
            }
            Ok(out)
        },
        move || {
            if let Some(b) = events.borrow_mut().as_mut()
                && b.error.is_none()
                && let Err(e) = b.pump()
            {
                b.error = Some(e.to_string());
            }
        },
    )
}
