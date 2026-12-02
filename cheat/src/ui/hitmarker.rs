use std::time::Instant;

use crate::{audio::HitmarkerAudio, config::hud::HitmarkerConfig};

const MAX_SOUNDS_PER_FRAME: u64 = 4;

pub struct HitmarkerState {
    pub audio: HitmarkerAudio,
    last_hit_sequence: u64,
    last_kill_sequence: u64,
    pub started: Option<Instant>,
    pub kill: bool,
}

impl HitmarkerState {
    pub fn new(config: &HitmarkerConfig) -> Self {
        Self {
            audio: HitmarkerAudio::new(config),
            last_hit_sequence: 0,
            last_kill_sequence: 0,
            started: None,
            kill: false,
        }
    }

    pub fn update(
        &mut self,
        config: &HitmarkerConfig,
        in_game: bool,
        hit_sequence: u64,
        kill_sequence: u64,
    ) {
        self.audio.try_recover();
        let hit_count = hit_sequence.saturating_sub(self.last_hit_sequence);
        let kill_count = kill_sequence.saturating_sub(self.last_kill_sequence);
        self.last_hit_sequence = hit_sequence;
        self.last_kill_sequence = kill_sequence;

        if !in_game {
            self.started = None;
            self.kill = false;
            return;
        }
        if hit_count == 0 && kill_count == 0 {
            return;
        }
        self.started = Some(Instant::now());
        self.kill = kill_count > 0;

        if config.hit_sound_enabled && !self.kill {
            self.audio
                .play(false, hit_count.min(MAX_SOUNDS_PER_FRAME), config);
        }
        if config.kill_sound_enabled {
            self.audio
                .play(true, kill_count.min(MAX_SOUNDS_PER_FRAME), config);
        }
    }
}
