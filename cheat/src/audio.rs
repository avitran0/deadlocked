use std::{io::Cursor, sync::Arc};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};

use crate::config::hud::{HitmarkerConfig, HitmarkerSound};

pub struct Audio {
    sink: MixerDeviceSink,
}

impl Audio {
    pub fn new() -> Self {
        let mut sink = DeviceSinkBuilder::open_default_sink().unwrap_or_else(|error| {
            utils::error!("failed to initialize audio output: {error}");
            std::process::exit(1);
        });
        sink.log_on_drop(false);
        Self { sink }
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
    audio: Audio,
    hit: CustomSound,
    kill: CustomSound,
}

impl HitmarkerAudio {
    pub fn new(config: &HitmarkerConfig) -> Self {
        let mut audio = Self {
            audio: Audio::new(),
            hit: CustomSound::default(),
            kill: CustomSound::default(),
        };
        audio.reload(config);
        audio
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
        let (custom, sound, volume) = if kill {
            (&self.kill, config.kill_sound, config.kill_volume)
        } else {
            (&self.hit, config.hit_sound, config.hit_volume)
        };
        for _ in 0..count {
            match &custom.bytes {
                Some(bytes) => self.audio.play(bytes.clone(), volume),
                None => self.audio.play(builtin_sound(sound), volume),
            }
        }
    }
}
