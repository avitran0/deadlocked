use std::{
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use shared::Data;
use utils::{Channel, Mutex};

use crate::{
    config::Config,
    cs2::CS2,
    error::{self, AppError},
    message::{GameMessage, GameStatus, UiMessage},
    os::mouse::{Mouse, check_uinput},
};

pub struct GameManager {
    channel: Channel<UiMessage, GameMessage>,
    data: Arc<Mutex<Data>>,
    config: Config,
    mouse: Mouse,
    cs2: CS2,
    memory_failures: u32,
}

impl GameManager {
    pub fn new(channel: Channel<UiMessage, GameMessage>, data: Arc<Mutex<Data>>) -> Self {
        Self {
            channel,
            data,
            config: Config::default(),
            mouse: open_mouse(),
            cs2: CS2::new(),
            memory_failures: 0,
        }
    }

    fn send_message(&self, message: UiMessage) {
        if self.channel.send(message).is_err() {
            std::process::exit(1);
        }
    }

    pub fn run(&mut self) {
        self.send_message(UiMessage::Status(GameStatus::NotStarted));
        let mut previous_status = GameStatus::NotStarted;
        loop {
            let start = Instant::now();
            while let Ok(message) = self.channel.try_receive() {
                match message {
                    GameMessage::Config(config) => self.config = *config,
                    GameMessage::Grenades(grenades) => self.cs2.set_grenades(*grenades),
                }
            }

            let mut is_valid = self.cs2.is_valid();
            if !is_valid {
                if previous_status == GameStatus::Working {
                    self.send_message(UiMessage::Status(GameStatus::NotStarted));
                    previous_status = GameStatus::NotStarted;
                }
                self.cs2.setup();
                self.check_memory_access();
                is_valid = self.cs2.is_valid();
            }

            if is_valid {
                if previous_status == GameStatus::NotStarted {
                    self.send_message(UiMessage::Status(GameStatus::Working));
                    previous_status = GameStatus::Working;
                }
                self.cs2.run(&self.config, &mut self.mouse);
                let mut data = self.data.lock();
                self.cs2.data(&self.config, &mut data);
            } else {
                *self.data.lock() = Data::default();
            }

            if is_valid {
                let elapsed = start.elapsed();
                if elapsed < self.loop_duration() {
                    sleep(self.loop_duration() - elapsed);
                }
                self.send_message(UiMessage::FrameTime(elapsed));
            } else {
                sleep(Duration::from_secs(5));
            }
        }
    }

    fn check_memory_access(&mut self) {
        // allow startup races to recover before showing an access error
        const REPORT_AFTER: u32 = 3;
        let Some(reason) = self.cs2.memory_error() else {
            self.memory_failures = 0;
            error::resolve("process-memory");
            return;
        };
        self.memory_failures += 1;
        if self.memory_failures < REPORT_AFTER {
            return;
        }
        error::report(
            AppError::new(
                "process-memory",
                "Cannot access the game's memory",
                "deadlocked will keep retrying.",
            )
            .details(reason)
            .fix("Make sure the game and deadlocked run as the same user, and neither runs as root.")
            .fix("Check `cat /proc/sys/kernel/yama/ptrace_scope`. If it is 2 or 3, ptrace is restricted and needs to be relaxed.")
            .fix("If the game runs in a container or sandbox (flatpak, pressure-vessel), run it natively or allow access to /proc.")
            .fix("Restart the game, then deadlocked."),
        );
    }

    fn loop_duration(&self) -> Duration {
        Duration::from_millis(10)
    }
}

fn open_mouse() -> Mouse {
    // keep the worker alive so fixing uinput does not require restarting the app
    loop {
        let mouse = check_uinput().and_then(|()| {
            Mouse::open().map_err(|reason| {
                AppError::new(
                    "uinput",
                    "Could not create the virtual mouse",
                    "deadlocked will keep retrying and starts when uinput is available.",
                )
                .details(reason)
                .fix("Make sure no other program is blocking uinput.")
                .fix("Check that your user is in the input/uinput group (see setup.sh), then log out and back in.")
                .fix("Try restarting deadlocked.")
            })
        });
        match mouse {
            Ok(mouse) => {
                error::resolve("uinput");
                return mouse;
            }
            Err(error) => error::report(error),
        }
        sleep(Duration::from_secs(1));
    }
}
