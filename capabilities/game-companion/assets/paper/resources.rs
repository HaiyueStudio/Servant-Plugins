match path {
"/index.html"=>("text/html; charset=utf-8",include_bytes!("index.html") as &[u8]),
"/assets/notebook-paper.png"=>("image/png",include_bytes!("assets/notebook-paper.png") as &[u8]),
"/assets/star-bumper.png"=>("image/png",include_bytes!("assets/star-bumper.png") as &[u8]),
"/style.css"=>("text/css",include_bytes!("style.css") as &[u8]),
"/assets/mushroom-bumper.png"=>("image/png",include_bytes!("assets/mushroom-bumper.png") as &[u8]),
"/assets/pinwheel.png"=>("image/png",include_bytes!("assets/pinwheel.png") as &[u8]),
_=>return None,
}