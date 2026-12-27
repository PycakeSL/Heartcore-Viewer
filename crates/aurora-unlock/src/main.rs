#![windows_subsystem = "windows"]

//! The Unlocker, `heartcore-unlock`: opens a lock (docs/TIMELOCK.md) without
//! the viewer, a login or a graphics card. By its date, by its keyholder's
//! answer, or by the safety unlock's hours of work (`work.rs`).
//!
//! `heartcore-unlock [--language=<code>] [--resume] [--on-battery] [file]`
//!
//! `--resume` goes on with the file's safety unlock at once: Windows opens it
//! that way after a restart (`system::OpenAgain`).

mod look;
/// The viewer's painter for its own windows without a graphics card.
#[path = "../../aurora-viewer/src/crash/software.rs"]
mod painter;
mod system;
mod theme;
mod ui;
mod work;

use aurora_i18n::tr;
use aurora_timelock::{EXTENSION, Lock, Opened, net, store::Asker, words};
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use ui::{Action, Model, Safety};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle},
    window::{Window, WindowId},
};
use work::{End, Work};

/// What a thread of its own brings back.
enum News {
    File(PathBuf),
    Key(Result<net::Found, &'static str>),
    /// What reads the keyholder's answers, for one of the two buttons.
    Asker(Option<Asker>, Keyholder),
    /// A dialog that was closed.
    Nothing,
}

/// What is asked of the keyholder.
#[derive(Clone, Copy)]
enum Keyholder {
    Ask,
    Open,
}

struct App {
    model: Model,
    news: Option<mpsc::Receiver<News>>,
    work: Option<Work>,
    /// Goes on after a restart of the computer, for as long as the work runs.
    again: Option<system::OpenAgain>,
    asker: Option<Asker>,
    context: egui::Context,
    painter: painter::Painter,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<OwnedDisplayHandle, Arc<Window>>>,
    input: Option<egui_winit::State>,
    next: Option<Instant>,
    error: Option<anyhow::Error>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

impl App {
    /// The work stops, and saves where it stands.
    fn stop(&mut self) {
        self.work = None;
        self.open_again();
    }

    /// Ask Windows to open this window again if it restarts during the work.
    fn open_again(&mut self) {
        // the old entry goes before the new one of the same name comes
        self.again = None;
        if let (Some(_), Some(lock)) = (&self.work, &self.model.lock) {
            self.again = system::OpenAgain::new(&lock.number(), self.model.on_battery, &self.model.path);
        }
        self.model.again = self.again.is_some();
    }

    fn load(&mut self, path: PathBuf) {
        self.stop();
        self.model = Model {
            on_battery: self.model.on_battery,
            ..Default::default()
        };
        // one byte more than a lock may have, never a whole film
        let read = || -> std::io::Result<Vec<u8>> {
            let mut bytes = Vec::new();
            let limit = aurora_timelock::file::MAX_FILE as u64 + 1;
            std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(&path)?, limit), &mut bytes)?;
            Ok(bytes)
        };
        let lock = match read() {
            Ok(bytes) => Lock::read(&bytes).map_err(words::refusal),
            Err(_) => Err(tr!("timelock-error-unreadable")),
        };
        match lock {
            Ok(lock) => {
                match work::saved_part(&lock, &path) {
                    Ok(part) => self.model.part = part,
                    Err(work::Lost) => self.model.lost = true,
                }
                self.model.problem = (!lock.intact()).then(|| tr!("timelock-not-intact"));
                self.model.lock = Some(lock);
                self.model.path = path;
            }
            Err(problem) => self.model.problem = Some(problem),
        }
    }

    /// Ask a thread, one question at a time.
    fn ask(&mut self, question: impl FnOnce() -> News + Send + 'static) {
        if self.news.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let asked = std::thread::Builder::new().name("question".to_owned()).spawn(move || {
            let _ = send.send(question());
        });
        self.news = asked.is_ok().then_some(receive);
    }

    fn opened(&mut self, result: Result<Opened, aurora_timelock::Error>) {
        match result {
            Ok(opened) => {
                self.stop();
                self.model.safety = Safety::Stopped;
                self.model.problem = None;
                self.model.changed = opened.changed;
                self.model.text = Some(opened.text);
            }
            Err(error) => self.model.problem = Some(words::refusal(error)),
        }
    }

    /// The password store gives the secret the first time: it may ask the user
    /// something, so another thread waits for it.
    fn with_asker(&mut self, what: Keyholder) {
        self.model.problem = None;
        let known = self.asker.clone();
        self.model.asking = true;
        self.ask(move || News::Asker(known.or_else(Asker::of_this_computer), what));
    }

    fn keyholder(&mut self, asker: &Asker, what: Keyholder) {
        let Some(lock) = &self.model.lock else { return };
        match what {
            Keyholder::Ask => {
                if let Some(request) = asker.secret.card().and_then(|card| lock.request(&card)) {
                    self.context.copy_text(request);
                    self.model.asked = Some(if asker.kept {
                        tr!("timelock-ask-copied")
                    } else {
                        tr!("timelock-ask-not-kept")
                    });
                }
            }
            Keyholder::Open => {
                let result = lock.open_by_keyholder(&self.model.answer, &asker.secret);
                self.opened(result);
            }
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Choose => self.ask(|| {
                let dialog = rfd::FileDialog::new().add_filter("Heartlock", &[EXTENSION]);
                dialog.pick_file().map_or(News::Nothing, News::File)
            }),
            Action::OpenByDate => {
                if let Some(lock) = self.model.lock.clone() {
                    self.model.problem = None;
                    self.ask(move || News::Key(words::key(net::key_of(&lock, 0))));
                    self.model.asking = true;
                }
            }
            Action::AskKeyholder => self.with_asker(Keyholder::Ask),
            Action::OpenByKeyholder => self.with_asker(Keyholder::Open),
            Action::StartOver => match work::start_over(&self.model.path) {
                Ok(()) => self.act(Action::Start),
                Err(_) => self.model.problem = Some(tr!("unlock-not-saved")),
            },
            Action::Start => {
                if let Some(lock) = self.model.lock.clone() {
                    self.model.problem = None;
                    self.model.lost = false;
                    match Work::start(lock, &self.model.path, self.model.on_battery) {
                        Ok(work) => self.work = Some(work),
                        Err(_) => self.model.problem = Some(tr!("timelock-error-system")),
                    }
                    self.open_again();
                }
            }
            Action::Pause => {
                if let Some(work) = self.work.take() {
                    self.model.part = work.part();
                }
                self.stop();
                self.model.safety = Safety::Stopped;
            }
            Action::OnBattery(on) => {
                self.model.on_battery = on;
                if let Some(work) = &self.work {
                    work.set_on_battery(on);
                }
                self.open_again();
            }
            Action::Copy => {
                if let Some(text) = &self.model.text {
                    self.context.copy_text(text.to_string());
                    self.model.copied = true;
                }
            }
            Action::SaveText => {
                if let Some(text) = self.model.text.clone() {
                    let name = self.model.path.with_extension("txt");
                    let name = name.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                    self.ask(move || {
                        if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file()
                            && std::fs::write(path, text.as_bytes()).is_err()
                        {
                            let text = tr!("timelock-error-not-saved");
                            rfd::MessageDialog::new()
                                .set_level(rfd::MessageLevel::Error)
                                .set_title(tr!("unlock-title"))
                                .set_description(text)
                                .show();
                        }
                        News::Nothing
                    });
                }
            }
        }
    }

    /// What the threads did since the last frame.
    fn collect(&mut self) {
        self.model.now = now();
        if let Some(news) = self.news.as_ref().and_then(|news| match news.try_recv() {
            Ok(news) => Some(news),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(News::Nothing),
        }) {
            self.news = None;
            self.model.asking = false;
            match news {
                News::File(path) => self.load(path),
                News::Key(Ok((_, signature))) => {
                    if let Some(lock) = &self.model.lock {
                        let result = lock.open_by_date(&signature);
                        self.opened(result);
                    }
                }
                News::Key(Err(problem)) => self.model.problem = Some(problem),
                News::Asker(Some(asker), what) => {
                    self.keyholder(&asker, what);
                    self.asker = Some(asker);
                }
                News::Asker(None, _) => self.model.problem = Some(tr!("timelock-error-system")),
                News::Nothing => {}
            }
        }
        if let Some(work) = &self.work {
            self.model.part = work.part();
            self.model.unsaved = work.unsaved();
            self.model.safety = if work.waiting() {
                Safety::Waiting
            } else {
                Safety::Working(work.left())
            };
            if let Some(end) = work.end() {
                self.stop();
                self.model.safety = Safety::Stopped;
                match end {
                    End::Open(opened) => self.opened(Ok(opened)),
                    End::Refused(error) => self.opened(Err(error)),
                    End::Faulty => self.model.problem = Some(tr!("unlock-faulty")),
                    End::Lost => self.model.lost = true,
                }
            }
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.collect();
        let (Some(window), Some(input)) = (self.window.clone(), self.input.as_mut()) else {
            return Ok(());
        };
        let size = window.inner_size();
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        let raw = input.take_egui_input(&window);
        let (context, mut action) = (self.context.clone(), None);
        let mut output = context.run_ui(raw, |ui| action = action.or(ui::show(ui, &mut self.model)));
        // the button's copy and the keyboard's, out of the clipboard history
        output.platform_output.commands.retain(|command| match command {
            egui::OutputCommand::CopyText(text) => !aurora_timelock::clipboard::copy(text),
            _ => true,
        });
        input.handle_platform_output_with_event_loop(&window, event_loop, output.platform_output);
        let shapes = context.tessellate(output.shapes, output.pixels_per_point);
        if let Some(surface) = &mut self.surface {
            surface.resize(width, height).map_err(|e| anyhow::anyhow!("{e}"))?;
            let mut pixels = surface.buffer_mut().map_err(|e| anyhow::anyhow!("{e}"))?;
            self.painter.paint(
                &mut pixels,
                [size.width as usize, size.height as usize],
                &shapes,
                &output.textures_delta,
                output.pixels_per_point,
                theme::PANEL,
            );
            pixels.present().map_err(|e| anyhow::anyhow!("{e}"))?;
        }
        let egui = output.viewport_output.get(&egui::ViewportId::ROOT);
        let mut delay = egui.map_or(Duration::MAX, |egui| egui.repaint_delay);
        if let Some(action) = action {
            self.act(action);
            delay = Duration::ZERO;
        }
        // a thread at work, or the countdown
        if self.work.is_some() || self.news.is_some() {
            delay = delay.min(Duration::from_millis(250));
        } else if self.model.lock.is_some() {
            delay = delay.min(Duration::from_secs(1));
        }
        self.next = Instant::now().checked_add(delay);
        Ok(())
    }

    fn create(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let size = winit::dpi::LogicalSize::new(620.0, 640.0);
        let window = Window::default_attributes()
            .with_title(format!("{} {}", tr!("unlock-title"), aurora_version::version()))
            .with_inner_size(size)
            .with_min_inner_size(winit::dpi::LogicalSize::new(460.0, 400.0));
        // the executable's own, as its build script numbers it
        #[cfg(windows)]
        let window = {
            use winit::platform::windows::IconExtWindows;
            window.with_window_icon(winit::window::Icon::from_resource(1, None).ok())
        };
        let window = Arc::new(event_loop.create_window(window)?);
        let display = softbuffer::Context::new(event_loop.owned_display_handle()).map_err(|e| anyhow::anyhow!("{e}"))?;
        self.surface = Some(softbuffer::Surface::new(&display, window.clone()).map_err(|e| anyhow::anyhow!("{e}"))?);
        let scale = Some(window.scale_factor() as f32);
        self.input = Some(egui_winit::State::new(
            self.context.clone(),
            egui::ViewportId::ROOT,
            &window,
            scale,
            None,
            None,
        ));
        window.request_redraw();
        self.window = Some(window);
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(error) = self.create(event_loop)
        {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let (Some(input), Some(window)) = (&mut self.input, &self.window)
            && input.on_window_event(window, &event).repaint
        {
            self.next = Some(Instant::now());
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::DroppedFile(path) if self.work.is_none() => self.load(path),
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.draw(event_loop) {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(match self.next {
            Some(next) if next <= Instant::now() => {
                self.next = None;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                ControlFlow::Wait
            }
            Some(next) => ControlFlow::WaitUntil(next),
            None => ControlFlow::Wait,
        });
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // the work saves where it stands; the window's parts go before the
        // connection to the display does
        self.stop();
        self.input = None;
        self.surface = None;
        self.window = None;
    }
}

fn run() -> anyhow::Result<()> {
    let (mut language, mut file, mut resume, mut on_battery) = (String::new(), None, false, false);
    for argument in std::env::args_os().skip(1) {
        match argument.to_str() {
            Some("--resume") => resume = true,
            Some("--on-battery") => on_battery = true,
            text => match text.and_then(|text| text.strip_prefix("--language=")) {
                Some(code) => code.clone_into(&mut language),
                None => file = Some(PathBuf::from(argument)),
            },
        }
    }
    aurora_i18n::select(&language, None);
    aurora_proxy::install(aurora_proxy::Rule::direct());
    let context = egui::Context::default();
    theme::apply(&context, aurora_i18n::language());
    let mut app = App {
        model: Model {
            on_battery,
            ..Default::default()
        },
        news: None,
        work: None,
        again: None,
        asker: None,
        context,
        painter: Default::default(),
        window: None,
        surface: None,
        input: None,
        next: None,
        error: None,
    };
    if let Some(file) = file.filter(|file: &PathBuf| file != Path::new("")) {
        app.load(file);
        if resume {
            app.act(Action::Start);
        }
    }
    EventLoop::new()?.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

fn main() {
    if let Err(error) = run() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(tr!("unlock-title"))
            .set_description(error.to_string())
            .show();
        std::process::exit(1);
    }
}
