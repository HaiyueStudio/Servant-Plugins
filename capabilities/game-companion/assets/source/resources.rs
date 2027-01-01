match path {
"/index.html"=>("text/html; charset=utf-8",include_bytes!("index.html") as &[u8]),
"/hya-import.worker.js"=>("text/javascript",include_bytes!("hya-import.worker.js") as &[u8]),
"/assets/alpine-lake.svg"=>("image/svg+xml",include_bytes!("assets/alpine-lake.svg") as &[u8]),
"/assets/jovian-storm.hya"=>("application/octet-stream",include_bytes!("assets/jovian-storm.hya") as &[u8]),
"/assets/wood-ui.png"=>("image/png",include_bytes!("assets/wood-ui.png") as &[u8]),
"/assets/crystal-ui.png"=>("image/png",include_bytes!("assets/crystal-ui.png") as &[u8]),
"/assets/audio/ui-click.wav"=>("audio/wav",include_bytes!("assets/audio/ui-click.wav") as &[u8]),
"/assets/audio/piece-click.wav"=>("audio/wav",include_bytes!("assets/audio/piece-click.wav") as &[u8]),
"/assets/audio/snap.wav"=>("audio/wav",include_bytes!("assets/audio/snap.wav") as &[u8]),
"/assets/audio/complete.wav"=>("audio/wav",include_bytes!("assets/audio/complete.wav") as &[u8]),
_=>return None,
}