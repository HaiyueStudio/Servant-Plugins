//! Offline source compiler and runtime. Only release-verified bindings reach the WebView.
#![allow(dead_code)]

mod package_files;
mod policy_lab;
mod protocol;
mod service;
include!("../../../games/jigsaw-puzzle/src/runtime.rs");
