use std::{
    io::Cursor,
    sync::Arc,
    time::{Duration, Instant},
};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};

use crate::{
    config::hud::{HitmarkerConfig, HitmarkerSound},
    error::{self, AppError},
};

pub struct Audio {
    sink: MixerDeviceSink,
}

impl Audio {
    pub fn new() -> Result<Self, String> {
        let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        sink.log_on_drop(false);
        Ok(Self { sink })
    }

    pub fn play(&self, bytes: impl AsRef<[u8]> + Send + Sync + 'static, volume: f32) {
        let Ok(source) = Decoder::try_from(Cursor::new(bytes)) else {
            utils::warn!("failed to decode hitmarker sound");
            return;
        };
        self.sink
            .mixer()
            .add(source.amplify(volume.clamp(0.0, 10.0)));
    }

    pub fn validate(bytes: Arc<[u8]>) -> Result<(), String> {
        Decoder::try_from(Cursor::new(bytes))
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

pub fn builtin_sound(sound: HitmarkerSound) -> &'static [u8] {
    match sound {
        HitmarkerSound::Beep => include_bytes!("../assets/audio/beep.wav"),
        HitmarkerSound::Bell => include_bytes!("../assets/audio/bell.wav"),
        HitmarkerSound::BulletCasing => include_bytes!("../assets/audio/bullet_casing.wav"),
        HitmarkerSound::Click => include_bytes!("../assets/audio/click.wav"),
        HitmarkerSound::Clink => include_bytes!("../assets/audio/clink.mp3"),
        HitmarkerSound::KnifeImpact => include_bytes!("../assets/audio/knife_impact.wav"),
        HitmarkerSound::RubberTire => include_bytes!("../assets/audio/rubber_tire.wav"),
        HitmarkerSound::WaterDrip => include_bytes!("../assets/audio/water_drip.wav"),
        HitmarkerSound::Wood => include_bytes!("../assets/audio/wood.mp3"),
        HitmarkerSound::Custom => include_bytes!("../assets/audio/water_drip.wav"),
    }
}

#[derive(Default)]
struct CustomSound {
    bytes: Option<Arc<[u8]>>,
    warning: Option<String>,
}

impl CustomSound {
    fn load(selected: HitmarkerSound, path: &str) -> Self {
        if selected != HitmarkerSound::Custom {
            return Self::default();
        }
        let bytes: Arc<[u8]> = match std::fs::read(path) {
            Ok(bytes) => bytes.into(),
            Err(error) => {
                return Self {
                    bytes: None,
                    warning: Some(format!("Custom sound could not be loaded: {error}")),
                };
            }
        };
        match Audio::validate(bytes.clone()) {
            Ok(()) => Self {
                bytes: Some(bytes),
                warning: None,
            },
            Err(error) => Self {
                bytes: None,
                warning: Some(format!("Custom sound could not be decoded: {error}")),
            },
        }
    }
}

pub struct HitmarkerAudio {
    audio: Option<Audio>,
    last_attempt: Instant,
    hit: CustomSound,
    kill: CustomSound,
}

impl HitmarkerAudio {
    pub fn new(config: &HitmarkerConfig) -> Self {
        let mut audio = Self {
            audio: open_audio(),
            last_attempt: Instant::now(),
            hit: CustomSound::default(),
            kill: CustomSound::default(),
        };
        audio.reload(config);
        audio
    }

    pub fn try_recover(&mut self) {
        if self.audio.is_some() || self.last_attempt.elapsed() < AUDIO_RETRY_INTERVAL {
            return;
        }
        self.last_attempt = Instant::now();
        self.audio = open_audio();
    }

    pub fn reload(&mut self, config: &HitmarkerConfig) {
        self.hit = CustomSound::load(config.hit_sound, &config.hit_custom_sound_path);
        self.kill = CustomSound::load(config.kill_sound, &config.kill_custom_sound_path);
    }

    pub fn hit_warning(&self) -> Option<&str> {
        self.hit.warning.as_deref()
    }

    pub fn kill_warning(&self) -> Option<&str> {
        self.kill.warning.as_deref()
    }

    pub fn play(&self, kill: bool, count: u64, config: &HitmarkerConfig) {
        let Some(audio) = &self.audio else {
            return;
        };
        let (custom, sound, volume) = if kill {
            (&self.kill, config.kill_sound, config.kill_volume)
        } else {
            (&self.hit, config.hit_sound, config.hit_volume)
        };
        for _ in 0..count {
            match &custom.bytes {
                Some(bytes) => audio.play(bytes.clone(), volume),
                None => audio.play(builtin_sound(sound), volume),
            }
        }
    }
}

// avoid repeatedly opening the system audio device while it is unavailable
const AUDIO_RETRY_INTERVAL: Duration = Duration::from_secs(5);

fn open_audio() -> Option<Audio> {
    match Audio::new() {
        Ok(audio) => {
            error::resolve("audio");
            Some(audio)
        }
        Err(reason) => {
            error::report(
                AppError::new(
                    "audio",
                    "No audio output",
                    "Hitmarker sounds are disabled. deadlocked will retry.",
                )
                .details(reason),
            );
            None
        }
    }
}
