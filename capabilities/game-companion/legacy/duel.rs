//! Short-lived, non-activating end-of-match feedback. No chat or memory writes.
use crate::{
    daily::{Action, Library, Lines},
    game_session::{Tools, Winner},
    hya::Pose,
    presentation::Bubble,
};
use anyhow::{Result, ensure};
use std::time::Instant;
use windows_sys::Win32::Foundation::HWND;

pub struct Feedback {
    popup: Bubble,
    lines: Lines,
    current: Option<(Action, Instant)>,
}
impl Feedback {
    pub fn new(owner: HWND) -> Result<Self> {
        Ok(Self {
            popup: Bubble::result_bubble(owner)?,
            lines: Lines::default(),
            current: None,
        })
    }
    pub fn update(
        &mut self,
        game: &crate::game_session::Display,
        role: &str,
        library: &Library,
        now: Instant,
        amplitude: f32,
    ) -> Option<(Action, Pose)> {
        if let Some(winner) = game.winner {
            let (action, line) = self.lines.choose(winner, role);
            self.current = Some((action, now));
            self.popup.cheer(line);
        }
        let (action, start) = self.current?;
        let elapsed = now.duration_since(start).as_secs_f32();
        if elapsed >= library.clip(action).duration || !game.ended {
            self.current = None;
            self.popup.hide();
            return None;
        }
        self.popup.tick(false);
        Some((action, library.duel_pose(action, elapsed, amplitude)))
    }
}

// Offline WebView fixture. Let the game calculate each score and wait for real GPU
// presentations, a visible click-through bubble and automatic dismissal before restart.
#[derive(Default)]
pub struct Probe {
    round: usize,
    started: bool,
    seen: u8,
    deadline: Option<Instant>,
}
impl Probe {
    pub fn step(&mut self, tools: &mut Tools, feedback: &Feedback, role: &str) -> Result<bool> {
        let begin = *self.deadline.get_or_insert_with(Instant::now);
        ensure!(
            begin.elapsed().as_secs() < 45,
            "duel timeout round={} seen={}",
            self.round,
            self.seen
        );
        if !self.started {
            self.started = tools.seed_duel(if self.round == 0 {
                Winner::Pet
            } else {
                Winner::Player
            })?;
        } else if self.seen != 0 && feedback.current.is_none() {
            ensure!(!feedback.popup.showing(), "result bubble stayed visible");
            ensure!(
                self.seen == 0b111111
                    || self.seen == (if self.round == 0 { 0b011011 } else { 0b100101 }),
                "missing duel poses {}",
                self.seen
            );
            self.round += 1;
            self.seen = 0;
            self.started = false;
            if self.round == 2 {
                println!("PASS duel role={role} jump praise bubbles restart");
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub fn present(
        &mut self,
        feedback: &Feedback,
        role: &str,
        action: Action,
        pose: Pose,
    ) -> Result<()> {
        if !matches!(action, Action::Win | Action::Praise) {
            return Ok(());
        }
        let expected = if self.round == 0 {
            Action::Win
        } else {
            Action::Praise
        };
        ensure!(
            action == expected && feedback.popup.showing(),
            "wrong reaction or hidden bubble"
        );
        let cell = (pose.uv[0] * 3.).round() as u8 + 3 * (pose.uv[1] * 2.).round() as u8;
        if self.seen == 0 {
            let text = feedback.popup.text();
            ensure!(!text.is_empty() && (text.contains("主人") == (action == Action::Praise)));
            println!("duel {action:?} role={role} {text}");
        }
        self.seen |= 1 << cell;
        Ok(())
    }
}
