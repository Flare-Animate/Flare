//! The application: owns the workspace and the window, and routes events between them.

use anyhow::Result;
use flare_animate::Workspace;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::WindowId;

use super::UserEvent;
use super::presence::{self, Status};
use super::window::Gpu;

pub(super) struct App {
    /// Test movies still playing; dropping one stops its player and removes its files.
    pub(super) movies: Vec<flare_platform::jobs::TestMovie>,
    /// The Test Movie window, when the player runs inside this one.
    #[cfg(feature = "ruffle")]
    pub(super) movie: super::Movie,
    /// The sound card, if there is one. Sounds are silent without it; nothing else changes.
    player: Option<flare_platform::audio::Player>,
    pub(super) proxy: EventLoopProxy<UserEvent>,
    /// A file picker is open on its own thread; no second one is opened over it.
    pub(super) dialog_open: bool,
    #[cfg(target_os = "macos")]
    menu: Option<super::menu::NativeMenu>,
    pub(super) ctx: egui::Context,
    /// Resizing from the edges of a window the program draws the frame of.
    edges: super::frame::EdgeResize,
    pub(super) workspace: Workspace,
    pub(super) gpu: Option<Gpu>,
    /// Discord Rich Presence, while the person wants it and this desktop can have it.
    presence: Status,
    /// When the app started, as seconds since the Unix epoch: the time Discord shows.
    started_at: u64,
    fatal: Option<anyhow::Error>,
}

impl App {
    pub(super) fn new(mut workspace: Workspace, proxy: EventLoopProxy<UserEvent>) -> Self {
        workspace.set_presence_support(presence::support());
        Self {
            movies: Vec::new(),
            #[cfg(feature = "ruffle")]
            movie: Default::default(),
            player: None,
            proxy,
            dialog_open: false,
            #[cfg(target_os = "macos")]
            menu: None,
            ctx: super::window::new_context(),
            edges: super::frame::EdgeResize::default(),
            workspace,
            gpu: None,
            presence: Status::default(),
            started_at: presence::unix_now(),
            fatal: None,
        }
    }

    pub(super) fn take_fatal(&mut self) -> Option<anyhow::Error> {
        self.fatal.take()
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        // Drawing frames and reading and writing files happen on worker threads, never here.
        self.workspace.start_background_threads(&self.ctx);
        self.player = match flare_platform::audio::Player::new() {
            Ok(player) => Some(player),
            Err(error) => {
                eprintln!("sound is off: {error}");
                None
            }
        };
        self.gpu = Some(Gpu::open(
            event_loop,
            &self.ctx,
            &mut self.workspace,
            self.proxy.clone(),
        )?);
        #[cfg(feature = "autotest")]
        super::autotest::start(&mut self.workspace, self.proxy.clone());
        Ok(())
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gpu) = &mut self.gpu else { return };
        #[cfg(feature = "ruffle")]
        let movie_open = self.movie.is_some();
        #[cfg(not(feature = "ruffle"))]
        let movie_open = false;
        gpu.frame(&self.ctx, &mut self.workspace, movie_open, event_loop);
        if let Some(player) = &self.player {
            player.apply(self.workspace.take_audio_events());
        } else {
            // Without a sound card the events are dropped, not kept for later.
            drop(self.workspace.take_audio_events());
        }
        #[cfg(target_os = "macos")]
        if let Some(menu) = &self.menu {
            menu.sync(&self.workspace);
        }
        self.after_actions(event_loop);
    }

    /// What a menu click or a frame may have asked of the shell.
    fn after_actions(&mut self, event_loop: &ActiveEventLoop) {
        self.handle_dialog();
        if let (Some(request), Some(gpu)) = (self.workspace.take_window_request(), &self.gpu) {
            gpu.apply(request);
        }
        self.handle_test_movie();
        self.handle_font_downloads();
        self.presence.sync(&self.workspace, self.started_at);
        self.quit_if_ready(event_loop);
    }

    /// Closes the app once the workspace says it may: the unsaved work has been asked about in
    /// the window and no file is still being written.
    fn quit_if_ready(&mut self, event_loop: &ActiveEventLoop) {
        if self.workspace.take_quit_request() {
            self.persist_layout();
            self.persist_preferences();
            // Waits briefly for the status to be cleared, so Discord does not show Flare after quit.
            self.presence.stop();
            event_loop.exit();
        }
    }

    /// Does one step of the scripted run.
    #[cfg(feature = "autotest")]
    fn autotest_step(&mut self, event_loop: &ActiveEventLoop, step: super::autotest::Step) {
        use super::autotest::Step;
        match step {
            Step::Menu(action) => {
                self.workspace.perform(action);
                if let Some(gpu) = &self.gpu {
                    gpu.window.request_redraw();
                }
                self.after_actions(event_loop);
            }
            Step::Exit => event_loop.exit(),
            Step::CloseMovie => {
                // The event the window's close box sends, through the same routing.
                if let Some(id) = self.movie.as_ref().map(|movie| movie.window.id()) {
                    self.window_event(event_loop, id, WindowEvent::CloseRequested);
                }
            }
        }
    }

    /// What a screen reader asked: the tree is built only while one is listening, as egui's own
    /// apps do, so nobody else pays for it.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn accesskit_event(&mut self, event: egui_winit::accesskit_winit::Event) {
        use egui_winit::accesskit_winit::WindowEvent as Ask;
        let Some(gpu) = &mut self.gpu else { return };
        if event.window_id != gpu.window.id() {
            return;
        }
        match event.window_event {
            Ask::InitialTreeRequested => self.ctx.enable_accesskit(),
            Ask::ActionRequested(request) => gpu.state.on_accesskit_action_request(request),
            Ask::AccessibilityDeactivated => self.ctx.disable_accesskit(),
        }
        gpu.window.request_redraw();
    }

    /// The native menu bar exists only on macOS; elsewhere the window draws its own menu.
    #[cfg(not(target_os = "macos"))]
    fn ensure_native_menu(&mut self) {}

    #[cfg(target_os = "macos")]
    fn ensure_native_menu(&mut self) {
        if self.menu.is_none() {
            self.install_native_menu();
        }
    }

    /// Installs the native menu bar on macOS and routes its clicks into the event loop.
    #[cfg(target_os = "macos")]
    fn install_native_menu(&mut self) {
        use super::menu::NativeMenu;
        match NativeMenu::build(&self.workspace) {
            Ok(native) => {
                native.install();
                let proxy = self.proxy.clone();
                NativeMenu::on_action(move |action| {
                    // A closed event loop means the app is exiting; nothing to do.
                    let _ = proxy.send_event(UserEvent::Menu(action));
                });
                self.workspace.set_native_menu(true);
                native.sync(&self.workspace);
                self.menu = Some(native);
            }
            // Keep the in-window menu if the native one cannot be built.
            Err(error) => eprintln!("native menu unavailable: {error:#}"),
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none()
            && let Err(error) = self.start(event_loop)
        {
            self.fatal = Some(error);
            event_loop.exit();
            return;
        }
        self.ensure_native_menu();
    }

    // `event_loop` opens the Test Movie window, and applies native menu clicks on macOS.
    #[cfg_attr(
        not(any(target_os = "macos", feature = "ruffle")),
        allow(unused_variables)
    )]
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            #[cfg(target_os = "macos")]
            UserEvent::Menu(action) => {
                self.workspace.perform(action);
                if let Some(gpu) = &self.gpu {
                    gpu.window.request_redraw();
                }
                self.after_actions(event_loop);
            }
            #[cfg(feature = "ruffle")]
            UserEvent::MovieBytes(result) => self.open_movie(event_loop, result),
            #[cfg(not(feature = "ruffle"))]
            UserEvent::MovieStarted(Ok(movie)) => self.movies.push(movie),
            #[cfg(feature = "autotest")]
            UserEvent::Autotest(step) => self.autotest_step(event_loop, step),
            UserEvent::Answer(follow) => {
                follow(self);
                if let Some(gpu) = &self.gpu {
                    gpu.window.request_redraw();
                }
            }
            UserEvent::Exported(Ok(())) => {}
            UserEvent::Exported(Err(message)) => self.say_error("dlg-export-failed", &message),
            UserEvent::FontDownloaded(family, result) => {
                self.workspace.font_downloaded(family, result);
                if let Some(gpu) = &self.gpu {
                    gpu.window.request_redraw();
                }
            }
            #[cfg(not(feature = "ruffle"))]
            UserEvent::MovieStarted(Err(error)) => {
                self.say_error("dlg-cannot-start-movie", &error.to_string());
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            UserEvent::AccessKit(event) => self.accesskit_event(event),
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            event_loop.set_control_flow(ControlFlow::Wait);
            if let Some(gpu) = &self.gpu {
                gpu.window.request_redraw();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // The Test Movie's own window has its own events.
        #[cfg(feature = "ruffle")]
        if let (Some(movie), Some(gpu)) = (&mut self.movie, &mut self.gpu)
            && movie.window.id() == id
        {
            if movie.handle(&self.ctx, &mut gpu.painter, &event) == super::movie_window::Wish::Close
                && let Some(movie) = self.movie.take()
            {
                movie.release(&mut gpu.painter);
            }
            return;
        }
        let Some(gpu) = &mut self.gpu else { return };
        // A window that is gone (the Test Movie's, closed a moment ago) is not the editor's: its
        // last events must not close the editor.
        if gpu.window.id() != id {
            return;
        }
        if gpu.own_frame && self.edges.handle(&gpu.window, &event) {
            return;
        }
        let response = gpu.state.on_window_event(&gpu.window, &event);
        if response.repaint {
            gpu.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => {
                // The same road as Quit in the menu; a frame is drawn to show its question.
                gpu.window.request_redraw();
                self.workspace.request_quit();
                self.quit_if_ready(event_loop);
            }
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) = (
                    std::num::NonZeroU32::new(size.width),
                    std::num::NonZeroU32::new(size.height),
                ) {
                    gpu.painter.on_window_resized(egui::ViewportId::ROOT, w, h);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }
}
