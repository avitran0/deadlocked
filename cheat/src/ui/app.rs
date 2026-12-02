use std::{
    collections::{HashMap, VecDeque},
    ops::{Deref, DerefMut},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use shared::{Data, SoundType};
use utils::{Channel, Mutex};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, StartCause, WindowEvent},
    keyboard::NamedKey,
};

use crate::{
    config::{
        CONFIG_PATH, Config, DEFAULT_CONFIG_NAME,
        application::{read_app_config, write_app_config},
        parse_config, write_config,
    },
    error::{self, ErrorEvent},
    message::{GameMessage, GameStatus, RadarMessage, RadarStatus, UiMessage},
    os::is_omarchy,
    ui::{
        grenades::{Grenade, read_grenades},
        hitmarker::HitmarkerState,
        overlay::model::ModelRenderer,
        state::{BvhOverlay, ConfigFiles, GrenadeUi, GuiState, Popups},
        trail::Trail,
        window_context::WindowContext,
    },
    update,
    update::UpdateStatus,
};

pub struct AppState {
    pub channel_game: Channel<GameMessage, UiMessage>,
    pub channel_radar: Channel<RadarMessage, RadarStatus>,
    pub data: Arc<Mutex<Data>>,

    pub game_status: GameStatus,
    pub radar_status: RadarStatus,
    pub update_status: UpdateStatus,
    pub frame_times: VecDeque<Duration>,

    pub config: Config,
    pub config_files: ConfigFiles,
    pub gui_state: GuiState,
    pub popups: Popups,
    pub hitmarker: HitmarkerState,
    pub grenade_ui: GrenadeUi,
    pub bvh_overlay: BvhOverlay,

    pub trails: HashMap<usize, Trail>,
    pub player_sounds: HashMap<u64, (Instant, SoundType)>,

    pub overlay_enabled: bool,
    pub overlay_egui: Option<egui::Context>,
    pub model_renderer: Option<Arc<ModelRenderer>>,
}

pub struct App {
    pub gui: Option<WindowContext>,
    pub overlay: Option<WindowContext>,
    next_frame_time: Instant,
    pub state: AppState,
}

impl Deref for App {
    type Target = AppState;
    fn deref(&self) -> &AppState {
        &self.state
    }
}

impl DerefMut for App {
    fn deref_mut(&mut self) -> &mut AppState {
        &mut self.state
    }
}

impl AppState {
    pub fn new(
        channel_game: Channel<GameMessage, UiMessage>,
        channel_radar: Channel<RadarMessage, RadarStatus>,
        data: Arc<Mutex<Data>>,
    ) -> Self {
        let mut app_config = read_app_config();
        let config_name = Path::new(&app_config.config_name)
            .file_name()
            .filter(|name| name.to_string_lossy() == app_config.config_name)
            .filter(|name| name.to_string_lossy().ends_with(".toml"))
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| DEFAULT_CONFIG_NAME.to_owned());
        if app_config.config_name != config_name {
            app_config.config_name = config_name.clone();
            write_app_config(&app_config);
        }

        let config = parse_config(&CONFIG_PATH.join(&config_name));
        let config_files = ConfigFiles::new(app_config, &config_name);
        write_config(&config, &config_files.current);
        let grenades = read_grenades();
        write_app_config(&config_files.app_config);

        let update_status = update::check();
        let update_popup = matches!(update_status, UpdateStatus::Available { .. });

        let overlay_enabled = config_files.app_config.overlay_enabled
            && !std::env::args().any(|arg| arg == "--no-overlay");

        let hitmarker = HitmarkerState::new(&config.hud.hitmarker);
        Self {
            channel_game,
            channel_radar,
            data,
            game_status: GameStatus::NotStarted,
            radar_status: RadarStatus::Disabled,
            update_status,
            frame_times: VecDeque::with_capacity(500),
            config,
            config_files,
            gui_state: GuiState::new(),
            popups: Popups {
                text: None,
                debug: cfg!(debug_assertions),
                update: update_popup,
                omarchy: is_omarchy(),
                errors: Vec::new(),
            },
            hitmarker,
            grenade_ui: GrenadeUi {
                grenades,
                new_grenade: Grenade::new(),
                current: None,
            },
            bvh_overlay: BvhOverlay::default(),
            trails: HashMap::new(),
            player_sounds: HashMap::new(),
            overlay_enabled,
            overlay_egui: None,
            model_renderer: None,
        }
    }
}

impl App {
    pub fn new(
        channel_game: Channel<GameMessage, UiMessage>,
        channel_radar: Channel<RadarMessage, RadarStatus>,
        data: Arc<Mutex<Data>>,
    ) -> Self {
        let state = AppState::new(channel_game, channel_radar, data);
        let ret = Self {
            gui: None,
            overlay: None,
            next_frame_time: Instant::now() + Duration::from_millis(16),
            state,
        };
        ret.send_config_game();
        ret.send_config_radar();
        ret.send_grenades_game();
        ret
    }

    pub fn create_window(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let gui = WindowContext::new(event_loop, false, self.state.config.accent_color);

        self.state.config.font.set(gui.egui());
        self.state.gui_state.display_scale = gui.window().scale_factor() as f32;
        utils::info!(
            "detected display scale: {}",
            self.state.gui_state.display_scale
        );
        self.gui = Some(gui);

        self.create_overlay(event_loop);
    }

    /// create the overlay window if enabled in the ui
    fn create_overlay(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if !self.state.overlay_enabled || self.overlay.is_some() {
            return;
        }

        let overlay = WindowContext::new(event_loop, true, self.state.config.accent_color);

        self.state.config.font.set(overlay.egui());
        self.state.overlay_egui = Some(overlay.egui().clone());
        self.overlay = Some(overlay);
        utils::info!("overlay window created");
    }

    /// destroy the overlay window and free the GL resources in its context
    fn destroy_overlay(&mut self) {
        if self.overlay.is_none() {
            return;
        }

        if let Some(renderer) = self.state.model_renderer.take() {
            if self
                .overlay
                .as_ref()
                .is_some_and(|overlay| overlay.make_current().is_ok())
            {
                renderer.destroy();
            } else {
                self.state.model_renderer = Some(renderer);
                return;
            }
        }

        self.state.overlay_egui = None;
        self.overlay = None;
        utils::info!("overlay window destroyed");
    }

    fn sync_overlay(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.state.overlay_enabled {
            self.create_overlay(event_loop);
        } else {
            self.destroy_overlay();
        }
    }

    fn frame_duration(&self) -> Duration {
        Duration::from_secs_f32(1.0 / self.state.config.fps as f32)
    }

    fn render_gui(&mut self) {
        let state = &mut self.state;
        let gui = self.gui.as_mut().unwrap();

        gui.make_current().unwrap();
        gui.run(|ui| state.gui(ui));
        gui.clear();
        gui.paint();
        gui.swap_buffers().unwrap();

        if gui.egui().has_requested_repaint() {
            gui.window().request_redraw();
        }
    }

    fn render_overlay(&mut self) {
        let state = &mut self.state;
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };

        overlay.window().set_cursor_hittest(false).unwrap();
        {
            let data = state.data.lock();
            Self::update_overlay_window(overlay, &data);
        }
        overlay.make_current().unwrap();
        let glow = overlay.glow();
        overlay.run(|ui| state.overlay(ui, &glow));
        overlay.clear();
        overlay.paint();
        overlay.swap_buffers().unwrap();
    }

    fn receive_events(&mut self) {
        for event in error::drain() {
            match event {
                ErrorEvent::Show(error) => self.state.popups.errors.push(error),
                ErrorEvent::Resolve(id) => self.state.popups.errors.retain(|error| error.id != id),
            }
        }
        while let Ok(message) = self.state.channel_game.try_receive() {
            match message {
                UiMessage::Status(status) => self.state.game_status = status,
                UiMessage::FrameTime(time) => {
                    if self.state.frame_times.len() >= 500 {
                        self.state.frame_times.pop_front();
                    }
                    self.state.frame_times.push_back(time);
                }
            }
        }
        while let Ok(message) = self.state.channel_radar.try_receive() {
            self.state.radar_status = message;
        }
    }
}

impl ApplicationHandler for App {
    fn new_events(&mut self, event_loop: &winit::event_loop::ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            self.next_frame_time += self.frame_duration();

            let now = Instant::now();
            if self.next_frame_time < now {
                self.next_frame_time = now + self.frame_duration();
            }

            self.receive_events();
            self.render_overlay();

            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                self.next_frame_time,
            ));
        }
    }

    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.create_window(event_loop);

        self.next_frame_time = Instant::now() + self.frame_duration();
        event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
            self.next_frame_time,
        ));
        self.gui.as_ref().unwrap().window().request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        self.receive_events();

        let gui_window_id = self.gui.as_ref().map(|gui| gui.window().id());
        let overlay_window_id = self.overlay.as_ref().map(|overlay| overlay.window().id());
        let is_gui = gui_window_id == Some(window_id);
        let is_overlay = overlay_window_id == Some(window_id);

        if !is_gui && !is_overlay {
            return;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if is_gui {
                    let Some(gui) = self.gui.as_mut() else { return };
                    gui.resize(new_size);
                    let response = gui.process_event(&WindowEvent::Resized(new_size));
                    if response.repaint {
                        gui.window().request_redraw();
                    }
                } else if is_overlay {
                    let Some(overlay) = self.overlay.as_mut() else {
                        return;
                    };
                    overlay.resize(new_size);
                    let response = overlay.process_event(&WindowEvent::Resized(new_size));
                    if response.repaint {
                        overlay.window().request_redraw();
                    }
                }
            }
            WindowEvent::RedrawRequested if is_gui => {
                self.render_gui();
                self.sync_overlay(event_loop);
            }
            _ if is_gui => {
                let Some(gui) = self.gui.as_mut() else { return };
                if let WindowEvent::KeyboardInput {
                    event,
                    is_synthetic: false,
                    ..
                } = &event
                    && let winit::keyboard::Key::Named(key) = event.logical_key
                {
                    let modifiers = match key {
                        NamedKey::Control => Some(egui::Modifiers::CTRL),
                        NamedKey::Shift => Some(egui::Modifiers::SHIFT),
                        NamedKey::Alt => Some(egui::Modifiers::ALT),
                        _ => None,
                    };
                    if let Some(modifiers) = modifiers {
                        gui.process_modifier(
                            modifiers,
                            event.state == ElementState::Pressed,
                            event.repeat,
                        );
                    }
                }
                let response = gui.process_event(&event);
                if response.repaint {
                    gui.window().request_redraw();
                }
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop) {
        let (Some(overlay), Some(renderer)) =
            (self.overlay.as_ref(), self.state.model_renderer.as_ref())
        else {
            return;
        };

        if let Err(error) = overlay.make_current() {
            utils::warn!("could not make overlay context current for model cleanup: {error}");
            return;
        }
        renderer.destroy();
    }
}
