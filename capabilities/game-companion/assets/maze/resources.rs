match path {
"/index.html"=>("text/html; charset=utf-8",include_bytes!("index.html") as &[u8]),
"/assets/hya-victory.json"=>("application/json",include_bytes!("assets/hya-victory.json") as &[u8]),
"/assets/hya-victory.otf"=>("font/otf",include_bytes!("assets/hya-victory.otf") as &[u8]),
"/assets/HYA-FONT-LICENSE.txt"=>("text/plain",include_bytes!("assets/HYA-FONT-LICENSE.txt") as &[u8]),
"/assets/hya-victory-provenance.json"=>("application/json",include_bytes!("assets/hya-victory-provenance.json") as &[u8]),
_=>return None,
}