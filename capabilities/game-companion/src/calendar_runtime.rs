//! Trusted local game kit. Only validated integer rankers cross the program boundary.
#![allow(dead_code)]
#[path = "../../../games/triangle-calendar-puzzle/src/calendar_solver.rs"]
mod calendar_solver;
mod package_files;
mod policy_lab;
mod protocol;
mod service;
include!("../../../games/triangle-calendar-puzzle/src/runtime.rs");
