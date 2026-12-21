mod input;
mod layout;
mod viewport;

use std::{
    net::IpAddr,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, ensure};
use bandwerk::{
    document::{
        Alignment, Content, Document, Guide, MAX_LENGTH, MAX_POINTS, MIN_LENGTH, MIN_POINTS,
        Object, Orientation, Rect, Rotation, Shape, Symbol, Tape, Template, TextLayout,
    },
    network::{self, Command, Event, FoundPrinter, JobTicket},
    protocol::{Cut, RasterPage, Status},
    raster::{self, RasterLabel, Rasterizer},
    storage::{self, Profile, Settings},
};
use gpui::{prelude::*, *};
use input::TextInput;
use layout::menu::Menu;
use tokio::sync::mpsc;
use viewport::{CANVAS_PADDING, CanvasViewport, ZOOM_STEP};

pub fn run() -> Result<()> {
    #[cfg(windows)]
    let platform = Rc::new(gpui_platform_windows::WindowsPlatform::new(false)?);
    #[cfg(target_os = "linux")]
    let platform = gpui_platform_linux::current_platform(false);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let (commands, events) = network::worker(&runtime);
    let initial_path = std::env::args_os().nth(1).map(PathBuf::from);
    Application::with_platform(platform).run(move |cx| {
        input::bind(cx);
        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(970.), px(620.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Bandwerk".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view =
                    cx.new(|cx| Editor::new(runtime, commands, events, initial_path, window, cx));
                let weak = view.downgrade();
                window.on_window_should_close(cx, move |window, cx| {
                    weak.update(cx, |editor, cx| {
                        if editor.needs_close_confirmation() {
                            editor.confirm(Change::Quit, window, cx);
                            false
                        } else {
                            editor.flush_zoom();
                            true
                        }
                    })
                    .unwrap_or(true)
                });
                view
            },
        );
        cx.spawn(async move |cx| match opening.await {
            Ok(window) => {
                let _ = window.update(cx, |editor, window, cx| {
                    window.focus(&editor.focus, cx);
                    cx.activate(true);
                });
            }
            Err(error) => {
                cx.update(|cx| {
                    show_startup_error(&error.to_string());
                    cx.quit();
                });
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
    Ok(())
}

#[cfg(target_os = "linux")]
fn show_startup_error(message: &str) {
    eprintln!("Bandwerk konnte kein Fenster öffnen. {message}");
}

#[cfg(windows)]
fn show_startup_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let message = format!("Fenster konnte nicht geöffnet werden.\n\n{message}\0")
        .encode_utf16()
        .collect::<Vec<_>>();
    let title: Vec<u16> = "Bandwerk\0".encode_utf16().collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR,
        );
    }
}

#[derive(Clone, Copy)]
enum Change {
    New,
    Open,
    OpenTemplate,
    Template(Template),
    Quit,
}

#[derive(Clone, Copy)]
enum FileAction {
    Open,
    OpenTemplate,
    Import,
    Save,
    SaveAs,
    SaveTemplate,
    Export,
}

enum Modal {
    Menu { menu: Menu, origin: Point<Pixels> },
    Form(Form),
    Templates,
    Queue,
    Confirm(Change),
}

struct Form {
    kind: FormKind,
    fields: Vec<(&'static str, Entity<TextInput>)>,
}

fn geometry_fields(content: &Content) -> usize {
    if matches!(content, Content::Text { .. }) {
        3
    } else {
        5
    }
}

enum FormKind {
    Document {
        tape: Tape,
        auto: bool,
        orientation: Orientation,
    },
    Object {
        id: u64,
        content: Content,
        show_fonts: bool,
    },
    Printer,
    Print {
        cut: Cut,
        manual_media: bool,
    },
    Guides,
}

/// Local corners, in the same order as Rotation::corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResizeCorner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl ResizeCorner {
    fn for_content(content: &Content) -> &'static [Self] {
        match content {
            Content::Text { .. }
            | Content::Shape {
                shape: Shape::Rectangle,
                ..
            } => &[
                Self::TopLeft,
                Self::TopRight,
                Self::BottomRight,
                Self::BottomLeft,
            ],
            _ => &[Self::BottomRight],
        }
    }

    fn signs(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (-1., -1.),
            Self::TopRight => (1., -1.),
            Self::BottomRight => (1., 1.),
            Self::BottomLeft => (-1., 1.),
        }
    }
}

#[derive(Clone, Copy)]
enum DragMode {
    Move,
    Resize(ResizeCorner),
    Rotate { center: Point<Pixels> },
}

#[derive(Clone, Copy)]
enum DragTarget {
    Length,
    Object { id: u64, mode: DragMode },
}

struct Drag {
    before: Document,
    target: DragTarget,
    origin: Point<Pixels>,
    inspect_on_release: bool,
    moved: bool,
    updated_at: Instant,
}

fn passed_drag_threshold(delta: Point<Pixels>) -> bool {
    delta.x.abs().max(delta.y.abs()) >= px(4.)
}

fn dragged_angle(start: f32, from: Point<Pixels>, to: Point<Pixels>, snap: bool) -> f32 {
    let angle = |p: Point<Pixels>| f32::from(p.y).atan2(f32::from(p.x)).to_degrees();
    let step = if snap { 15. } else { 0.1 };
    let degrees = start + angle(to) - angle(from);
    ((degrees / step).round() * step).rem_euclid(360.)
}

fn resized_bounds(start: Rect, rotation: Rotation, corner: ResizeCorner, w: f32, h: f32) -> Rect {
    // Keep the opposite corner fixed in label coordinates.
    let (dx, dy) = ((w - start.w) / 2., (h - start.h) / 2.);
    let (sx, sy) = corner.signs();
    let (mx, my) = rotation.vector(sx * dx, sy * dy);
    Rect {
        x: start.x + (mx - dx),
        y: start.y + (my - dy),
        w,
        h,
    }
}

fn resize_object(
    start: &Object,
    object: &mut Object,
    corner: ResizeCorner,
    dx: f32,
    dy: f32,
    rasterizer: &mut Rasterizer,
) -> Result<()> {
    let b = start.bounds;
    let rotation = start.transform();
    let (local_x, local_y) = rotation.inverse().vector(dx, dy);
    let (sx, sy) = corner.signs();
    let (dw, dh) = (sx * local_x, sy * local_y);
    let (w, h) = if let Content::Text { points, .. } = start.content {
        // Project the pointer movement onto the original diagonal. Changing
        // the font size keeps the glyphs proportional even after rotation.
        let factor = 1. + (dw * b.w + dh * b.h) / (b.w * b.w + b.h * b.h);
        let size = ((points * factor * 10.).round() / 10.).clamp(MIN_POINTS, MAX_POINTS);
        let mut content = start.content.clone();
        if let Content::Text { points, layout, .. } = &mut content {
            *points = size;
            if *layout == TextLayout::Frame {
                *layout = TextLayout::Natural;
            }
        }
        let size = rasterizer.text_size(&content)?;
        object.content = content;
        size
    } else {
        ((b.w + dw).clamp(0.3, 1000.), (b.h + dh).clamp(0.3, 1000.))
    };
    object.bounds = resized_bounds(b, rotation, corner, w, h);
    Ok(())
}

fn dragged_length(document: &Document, dx: f32, dy: f32, snap: bool) -> f32 {
    let length = document.length()
        + match document.orientation {
            Orientation::Landscape => dx,
            Orientation::Portrait => dy,
        };
    let step = if snap { 1. } else { 0.1 };
    // Round up to a valid step and leave at least 0.3 mm of printable area.
    let min = ((2. * document.margin_along + 0.3) / step).ceil() * step;
    let min = if min - 2. * document.margin_along < 0.3 {
        min + step
    } else {
        min
    };
    ((length / step).round() * step).clamp(MIN_LENGTH.max(min), MAX_LENGTH)
}

struct Job {
    id: u64,
    name: String,
    printer: IpAddr,
    copies: u8,
    confirmed: u8,
    phase: JobPhase,
    ticket: JobTicket,
}

enum JobPhase {
    Queued,
    Sending,
    Complete,
    Cancelled,
    Unconfirmed(u8),
    Failed(String),
}

#[derive(Default)]
enum PrinterSearch {
    #[default]
    Idle,
    Searching,
    Complete(Vec<FoundPrinter>),
    Failed(String),
}

impl PrinterSearch {
    fn running(&self) -> bool {
        matches!(self, Self::Searching)
    }

    fn found(&self) -> &[FoundPrinter] {
        match self {
            Self::Complete(found) => found,
            _ => &[],
        }
    }

    fn start(&mut self, commands: &mpsc::Sender<Command>) {
        if self.running() {
            return;
        }
        *self = match commands.try_send(Command::Discover) {
            Ok(()) => Self::Searching,
            Err(_) => Self::Failed(
                "Druckersuche konnte nicht gestartet werden. Bitte erneut versuchen.".into(),
            ),
        };
    }

    fn print_target(
        &mut self,
        selected: Option<IpAddr>,
        commands: &mpsc::Sender<Command>,
    ) -> Option<IpAddr> {
        if selected.is_none() {
            self.start(commands);
        }
        selected
    }
}

struct Editor {
    focus: FocusHandle,
    dialog_focus: FocusHandle,
    document: Document,
    saved: Document,
    follow_tape: bool,
    path: Option<PathBuf>,
    selected: Option<u64>,
    show_more_tools: bool,
    undo: Vec<Document>,
    redo: Vec<Document>,
    drag: Option<Drag>,
    viewport: CanvasViewport,
    rasterizer: Rasterizer,
    families: Vec<String>,
    raster: Option<RasterLabel>,
    preview: Option<Arc<RenderImage>>,
    issues: Vec<String>,
    settings: Settings,
    message: String,
    error: bool,
    modal: Option<Modal>,
    form_error: Option<String>,
    _runtime: tokio::runtime::Runtime,
    commands: mpsc::Sender<Command>,
    search: PrinterSearch,
    statuses: std::collections::BTreeMap<IpAddr, Result<Option<Status>, String>>,
    pending_status: Option<IpAddr>,
    jobs: Vec<Job>,
    next_job: u64,
}

impl Editor {
    fn new(
        runtime: tokio::runtime::Runtime,
        commands: mpsc::Sender<Command>,
        mut events: mpsc::UnboundedReceiver<Event>,
        initial_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rasterizer = Rasterizer::default();
        let families = rasterizer.families();
        let document = Document::default();
        let mut editor = Self {
            focus: cx.focus_handle(),
            dialog_focus: cx.focus_handle(),
            document: document.clone(),
            saved: document,
            follow_tape: true,
            path: None,
            selected: None,
            show_more_tools: true,
            undo: Vec::new(),
            redo: Vec::new(),
            drag: None,
            viewport: CanvasViewport::default(),
            rasterizer,
            families,
            raster: None,
            preview: None,
            issues: Vec::new(),
            settings: Settings::default(),
            message: String::new(),
            error: false,
            modal: None,
            form_error: None,
            _runtime: runtime,
            commands,
            search: PrinterSearch::default(),
            statuses: Default::default(),
            pending_status: None,
            jobs: Vec::new(),
            next_job: 1,
        };
        match storage::load_settings() {
            Ok(settings) => editor.settings = settings,
            Err(error) => editor.report_error(error),
        }
        if let Some(path) = initial_path {
            match storage::open_document(&path) {
                Ok(document) => editor.set_document(document, Some(path), window, cx),
                Err(error) => editor.report_error(error),
            }
        }
        editor.refresh(window, cx);
        editor.check_selected();
        editor.discover();
        cx.spawn_in(window, async move |editor, cx| {
            while let Some(event) = events.recv().await {
                if editor
                    .update_in(cx, |editor, window, cx| {
                        editor.receive(event);
                        editor.adopt_tape(window, cx);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |editor, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(12))
                    .await;
                if editor
                    .update_in(cx, |editor, _, cx| {
                        editor.check_selected();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        editor
    }

    fn dirty(&self) -> bool {
        self.document != self.saved
    }

    fn needs_close_confirmation(&self) -> bool {
        self.dirty()
            || self
                .jobs
                .iter()
                .any(|job| matches!(job.phase, JobPhase::Queued | JobPhase::Sending))
    }

    fn report_error(&mut self, error: impl std::fmt::Display) {
        self.message = error.to_string();
        self.error = true;
    }

    fn report(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.error = false;
    }

    fn title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|path| path.file_stem())
            .map_or_else(
                || "Unbenanntes Etikett".into(),
                |name| name.to_string_lossy().to_string(),
            )
    }

    fn save_settings(&mut self) {
        if let Err(error) = storage::save_settings(&self.settings) {
            self.report_error(error);
        }
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.preview.take() {
            let _ = window.drop_image(previous);
        }
        match self.rasterizer.render(&self.document) {
            Ok(raster) => {
                let (w, h) = raster.paper.dimensions();
                let rgba = image::RgbaImage::from_fn(w, h, |x, y| {
                    let dot = raster.paper.get_pixel(x, y).0[0];
                    image::Rgba([dot, dot, dot, 255])
                });
                self.preview = Some(Arc::new(RenderImage::new(smallvec::smallvec![
                    image::Frame::new(rgba)
                ])));
                self.issues = raster.code_errors.clone();
                let clipped = self.document.clipped();
                if !clipped.is_empty() {
                    self.issues.push(format!(
                        "{} Objekt(e) liegen teilweise außerhalb der Druckfläche.",
                        clipped.len()
                    ));
                }
                self.raster = Some(raster);
            }
            Err(error) => {
                self.report_error(&error);
                self.raster = None;
                self.issues = vec![error.to_string()];
            }
        }
        cx.notify();
    }

    fn set_document(
        &mut self,
        mut document: Document,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut fitted = document.clone();
        for object in &mut fitted.objects {
            self.rasterizer.fit_legacy_text(object);
        }
        if fitted.validate().is_ok() {
            document = fitted;
        }
        self.document = document.clone();
        self.saved = document;
        self.follow_tape = false;
        self.path = path;
        self.selected = None;
        self.modal = None;
        self.drag = None;
        self.undo.clear();
        self.redo.clear();
        self.refresh(window, cx);
    }

    fn checkpoint(&mut self, before: Document) {
        if self.document != before {
            self.follow_tape = false;
            self.undo.push(before);
            self.redo.clear();
            if self.undo.len() > 48 {
                self.undo.remove(0);
            }
        }
    }

    fn edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Document),
    ) -> Result<()> {
        let before = self.document.clone();
        change(&mut self.document);
        if let Err(error) = self.document.validate() {
            self.document = before;
            return Err(error);
        }
        self.checkpoint(before);
        self.refresh(window, cx);
        Ok(())
    }

    fn history(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(document) = from.pop() {
            to.push(std::mem::replace(&mut self.document, document));
            if self.selected_object().is_none() {
                self.selected = None;
            }
            self.refresh(window, cx);
        }
    }

    fn selected_object(&self) -> Option<&Object> {
        self.selected
            .and_then(|id| self.document.objects.iter().find(|object| object.id == id))
    }

    fn insert(&mut self, content: Content, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_at(content, None, window, cx);
    }

    fn insert_at(
        &mut self,
        mut content: Content,
        position: Option<Point<f32>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rect = self.document.printable();
        let (w, h): (f32, f32) = match &mut content {
            Content::Qr(_) => (15., 15.),
            Content::Symbol(_) => (8., 8.),
            Content::Barcode(_) => (32., 7.),
            Content::Text { layout, .. } => {
                *layout = TextLayout::Natural;
                match self.rasterizer.text_size(&content) {
                    Ok(size) => size,
                    Err(error) => {
                        self.report_error(error);
                        cx.notify();
                        return;
                    }
                }
            }
            Content::Shape {
                shape: Shape::Line, ..
            } => (20., 2.),
            _ => (16., 9.),
        };
        let (w, h) = if matches!(content, Content::Text { .. }) {
            (w, h)
        } else {
            (w.min(rect.w), h.min(rect.h))
        };
        let center = position.unwrap_or_else(|| point(rect.x + rect.w / 2., rect.y + rect.h / 2.));
        let bounds = Rect {
            x: (center.x - w / 2.).clamp(rect.x, (rect.right() - w).max(rect.x)),
            y: (center.y - h / 2.).clamp(rect.y, (rect.bottom() - h).max(rect.y)),
            w,
            h,
        };
        let mut id = 0;
        match self.edit(window, cx, |document| id = document.insert(bounds, content)) {
            Ok(()) => {
                self.selected = Some(id);
                window.focus(&self.focus, cx);
            }
            Err(error) => self.report_error(error),
        }
        cx.notify();
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(object) = self.selected_object().filter(|o| !o.locked) {
            let id = object.id;
            let _ = self.edit(window, cx, |doc| doc.objects.retain(|o| o.id != id));
            self.selected = None;
            cx.notify();
        }
    }

    fn rotate_selected(&mut self, degrees: f32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        if self.drag.is_some() {
            return;
        }
        if let Err(error) = self.edit(window, cx, |doc| {
            if let Some(object) = doc.objects.iter_mut().find(|o| o.id == id && !o.locked) {
                object.rotation = (object.rotation + degrees).rem_euclid(360.);
            }
        }) {
            self.report_error(error);
        }
    }

    fn layer(&mut self, id: u64, action: LayerAction, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.edit(window, cx, |doc| {
            if let Some(index) = doc.objects.iter().position(|o| o.id == id) {
                match action {
                    LayerAction::Show => doc.objects[index].hidden ^= true,
                    LayerAction::Lock => doc.objects[index].locked ^= true,
                    LayerAction::Up if index + 1 < doc.objects.len() => {
                        doc.objects.swap(index, index + 1)
                    }
                    LayerAction::Down if index > 0 => doc.objects.swap(index, index - 1),
                    _ => {}
                }
            }
        });
    }

    fn drop_layer(&mut self, moved: u64, target: u64, window: &mut Window, cx: &mut Context<Self>) {
        if moved != target {
            let _ = self.edit(window, cx, |document| document.move_layer(moved, target));
            self.selected = Some(moved);
            window.focus(&self.focus, cx);
        }
    }

    fn align(
        &mut self,
        horizontal: Option<Alignment>,
        vertical: Option<Alignment>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(object) = self.selected_object().filter(|o| !o.locked) {
            let id = object.id;
            let area = self.document.printable();
            let position = |align, start, span, own| match align {
                Alignment::Left => start,
                Alignment::Center => start + (span - own) / 2.,
                Alignment::Right => start + span - own,
            };
            let _ = self.edit(window, cx, |doc| {
                if let Some(o) = doc.objects.iter_mut().find(|object| object.id == id) {
                    let visible = o.rotated_bounds();
                    if let Some(alignment) = horizontal {
                        o.bounds.x += position(alignment, area.x, area.w, visible.w) - visible.x;
                    }
                    if let Some(alignment) = vertical {
                        o.bounds.y += position(alignment, area.y, area.h, visible.h) - visible.y;
                    }
                }
            });
        }
    }

    fn scale(&self) -> f32 {
        7. * self.settings.zoom
    }

    fn start_drag(
        &mut self,
        target: DragTarget,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.focus(&self.focus, cx);
        if let DragTarget::Object { id, .. } = target {
            self.selected = Some(id);
            if self.selected_object().is_none_or(|o| o.locked) {
                cx.notify();
                return;
            }
        }
        self.drag = Some(Drag {
            before: self.document.clone(),
            target,
            origin: event.position,
            inspect_on_release: event.click_count == 2
                && matches!(
                    target,
                    DragTarget::Object {
                        mode: DragMode::Move,
                        ..
                    }
                ),
            moved: false,
            updated_at: Instant::now(),
        });
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.end_drag(None, window, cx);
            return;
        }
        let scale = self.scale();
        let snap = self.settings.snap && !event.modifiers.alt;
        let size = self.document.size_mm();
        let Some(drag) = &mut self.drag else {
            return;
        };
        let delta = event.position - drag.origin;
        let passed = match drag.target {
            DragTarget::Length => match drag.before.orientation {
                Orientation::Landscape => delta.x.abs() >= px(4.),
                Orientation::Portrait => delta.y.abs() >= px(4.),
            },
            DragTarget::Object { .. } => passed_drag_threshold(delta),
        };
        if !drag.moved && !passed {
            return;
        }
        drag.moved = true;
        let (dx, dy) = (f32::from(delta.x) / scale, f32::from(delta.y) / scale);
        let adjust = |value: f32, vertical: bool| {
            if !snap {
                return value;
            }
            let nearest = self
                .document
                .guides
                .iter()
                .filter_map(|guide| match (guide, vertical) {
                    (Guide::Vertical(v), true) | (Guide::Horizontal(v), false) => Some(*v),
                    _ => None,
                })
                .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()));
            nearest
                .filter(|v| (v - value).abs() <= 0.65)
                .unwrap_or_else(|| value.round())
        };
        match drag.target {
            DragTarget::Length => {
                let length = dragged_length(&drag.before, dx, dy, snap);
                if self.document.manual_length == Some(length) {
                    return;
                }
                self.document.manual_length = Some(length);
            }
            DragTarget::Object { id, mode } => {
                let Some(start) = drag.before.objects.iter().find(|o| o.id == id) else {
                    return;
                };
                let Some(object) = self.document.objects.iter_mut().find(|o| o.id == id) else {
                    return;
                };
                match mode {
                    DragMode::Rotate { center } => {
                        object.rotation = dragged_angle(
                            start.rotation,
                            drag.origin - center,
                            event.position - center,
                            event.modifiers.shift,
                        );
                    }
                    DragMode::Resize(corner) => {
                        let (dx, dy) = if matches!(start.content, Content::Text { .. }) {
                            (dx, dy)
                        } else {
                            let (x, y) = start.transform().corners(start.bounds)[corner as usize];
                            (adjust(x + dx, true) - x, adjust(y + dy, false) - y)
                        };
                        if let Err(error) =
                            resize_object(start, object, corner, dx, dy, &mut self.rasterizer)
                        {
                            self.report_error(error);
                            cx.notify();
                            return;
                        }
                    }
                    DragMode::Move => {
                        let visible = start.rotated_bounds();
                        object.bounds.x = start.bounds.x
                            + (adjust(visible.x + dx, true).clamp(0., (size.0 - 0.3).max(0.))
                                - visible.x);
                        object.bounds.y = start.bounds.y
                            + (adjust(visible.y + dy, false).clamp(0., (size.1 - 0.3).max(0.))
                                - visible.y);
                    }
                }
            }
        }
        if drag.updated_at.elapsed() >= Duration::from_millis(28) {
            drag.updated_at = Instant::now();
            self.refresh(window, cx);
        } else {
            cx.notify();
        }
    }

    fn end_drag(
        &mut self,
        release: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if !drag.moved {
            if drag.inspect_on_release
                && let DragTarget::Object { id, .. } = drag.target
                && self.selected == Some(id)
                && release.is_some_and(|position| !passed_drag_threshold(position - drag.origin))
            {
                self.object_form(window, cx);
            }
            return;
        }
        match self.document.validate() {
            Ok(()) => self.checkpoint(drag.before),
            Err(error) => {
                self.document = drag.before;
                self.report_error(error);
            }
        }
        self.refresh(window, cx);
    }
}

#[derive(Clone, Copy)]
enum LayerAction {
    Show,
    Lock,
    Up,
    Down,
}

impl Editor {
    fn send(&mut self, command: Command) -> bool {
        if self.commands.try_send(command).is_ok() {
            true
        } else {
            self.report_error("Die Warteschlange ist voll oder wurde beendet.");
            false
        }
    }

    fn discover(&mut self) {
        self.search.start(&self.commands);
        if let PrinterSearch::Failed(error) = &self.search {
            self.report_error(error.clone());
        }
    }

    fn check(&mut self, address: IpAddr) {
        let device = self.device(address);
        if self.pending_status != Some(address) && self.send(Command::Check(device)) {
            self.pending_status = Some(address);
        }
    }

    fn check_selected(&mut self) {
        if self.search.running()
            || self.pending_status.is_some()
            || self
                .jobs
                .iter()
                .any(|job| matches!(job.phase, JobPhase::Queued | JobPhase::Sending))
        {
            return;
        }
        if let Some(address) = self.settings.selected {
            self.check(address);
        }
    }

    fn selected_status(&self) -> Option<Status> {
        let address = self.settings.selected?;
        self.statuses
            .get(&address)?
            .as_ref()
            .ok()
            .copied()
            .flatten()
    }

    fn detected_tape(&self) -> Option<Tape> {
        self.selected_status()?.detected_tape()
    }

    fn adopt_tape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.follow_tape
            && self.path.is_none()
            && self.drag.is_none()
            && self.modal.is_none()
            && let Some(tape) = self.detected_tape()
            && tape != self.document.tape
        {
            self.document.tape = tape;
            self.saved.tape = tape;
            self.refresh(window, cx);
        }
    }

    fn use_detected_tape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tape) = self.detected_tape() else {
            return;
        };
        if let Err(error) = self.edit(window, cx, |document| document.tape = tape) {
            if self.modal.is_some() {
                self.form_error = Some(error.to_string());
            } else {
                self.report_error(error);
            }
            return;
        }
        self.form_error = None;
        if let Some(Modal::Form(form)) = &self.modal
            && let Some((_, input)) = form.fields.first()
        {
            window.focus(&input.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    fn device(&self, address: IpAddr) -> network::Device {
        let community = self
            .settings
            .profiles
            .iter()
            .find(|p| p.address == address)
            .map_or_else(
                || network::DEFAULT_COMMUNITY.into(),
                |p| p.community.clone(),
            );
        network::Device::new(address, community)
    }

    fn select_printer(&mut self, address: IpAddr, name: String) {
        let community = self.device(address).community;
        self.save_profile(address, name, community);
    }

    fn save_profile(&mut self, address: IpAddr, name: String, community: String) {
        if let Some(profile) = self
            .settings
            .profiles
            .iter_mut()
            .find(|p| p.address == address)
        {
            profile.name = name;
            profile.community = community;
        } else {
            self.settings.profiles.push(Profile {
                address,
                name,
                community,
                discovery_id: None,
            });
        }
        self.settings.selected = Some(address);
        self.save_settings();
        self.check(address);
    }

    fn select_discovered(&mut self, printer: &FoundPrinter) {
        self.settings.select_discovered(printer);
        self.save_settings();
        if printer.status.is_none() {
            self.check(printer.address);
        }
    }

    fn receive(&mut self, event: Event) {
        match event {
            Event::Status { address, result } => {
                if self.pending_status == Some(address) {
                    self.pending_status = None;
                }
                self.statuses
                    .insert(address, result.map_err(|error| error.to_string()));
            }
            Event::Discovery(result) => match result {
                Ok(found) => {
                    for printer in &found {
                        if printer.status.is_some() || !self.statuses.contains_key(&printer.address)
                        {
                            self.statuses.insert(printer.address, Ok(printer.status));
                        }
                    }
                    let previous = self.settings.selected;
                    let changed = self.settings.reconcile_discovery(&found);
                    if previous.is_some() && self.settings.selected.is_none() {
                        self.report("Gerät an gespeicherter Adresse hat gewechselt. Wählen Sie den Drucker erneut.");
                    }
                    if changed {
                        self.save_settings();
                    }
                    if let Some(address) = self.settings.selected
                        && found
                            .iter()
                            .find(|printer| printer.address == address)
                            .is_none_or(|printer| printer.status.is_none())
                    {
                        self.check(address);
                    }
                    self.search = PrinterSearch::Complete(found);
                }
                Err(error) => {
                    let error = format!("Netzwerksuche fehlgeschlagen. {error}");
                    self.report_error(&error);
                    self.search = PrinterSearch::Failed(error);
                    if let Some(address) = self.settings.selected {
                        self.check(address);
                    }
                }
            },
            Event::Started(id) => {
                if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
                    job.phase = JobPhase::Sending;
                }
            }
            Event::Progress(id, confirmed) => {
                if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
                    job.confirmed = confirmed;
                }
            }
            Event::Finished(id, result) => {
                if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
                    let copies = job.copies;
                    let address = job.printer;
                    match result {
                        Ok(()) => {
                            job.phase = JobPhase::Complete;
                            self.report(format!("{copies} Kopie(n) vom Drucker bestätigt."));
                        }
                        Err(network::NetworkError::SentUnconfirmed(sent)) => {
                            job.phase = JobPhase::Unconfirmed(sent);
                            self.report(format!(
                                "{sent} Kopie(n) übertragen. Ausgabe am Drucker prüfen."
                            ));
                        }
                        Err(error) => {
                            job.phase = JobPhase::Failed(error.to_string());
                            self.report_error(error);
                        }
                    }
                    self.check(address);
                }
            }
            Event::Cancelled(id) => {
                if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
                    job.phase = JobPhase::Cancelled;
                }
            }
        }
    }

    fn enqueue(&mut self, address: IpAddr, copies: u8, cut: Cut, manual_media: bool) -> Result<()> {
        ensure!(
            (1..=99).contains(&copies),
            "Bitte 1 bis 99 Kopien eingeben."
        );
        ensure!(
            self.document.objects.iter().any(|o| !o.hidden),
            "Das Etikett enthält keine sichtbaren Objekte."
        );
        let raster = self
            .raster
            .as_ref()
            .context("Die Vorschau konnte nicht gerastert werden.")?;
        ensure!(
            raster.code_errors.is_empty(),
            "{}",
            raster.code_errors.join(" ")
        );
        ensure!(
            raster.paper.pixels().any(|p| p[0] == 0),
            "Der Druckbereich enthält keine druckbaren Punkte."
        );
        let page = RasterPage::from_physical(
            self.document.tape,
            &raster.physical(self.document.orientation),
        )?;
        let id = self.next_job;
        let ticket = JobTicket::new();
        let device = self.device(address);
        ensure!(
            self.send(Command::Print {
                id,
                device,
                page,
                copies,
                cut,
                manual_media,
                ticket: ticket.clone()
            }),
            "Druckwarteschlange voll."
        );
        self.next_job += 1;
        if self.jobs.len() >= 80 {
            self.jobs
                .retain(|job| matches!(job.phase, JobPhase::Queued | JobPhase::Sending));
        }
        self.jobs.insert(
            0,
            Job {
                id,
                name: self.title(),
                printer: address,
                copies,
                confirmed: 0,
                phase: JobPhase::Queued,
                ticket,
            },
        );
        self.settings.copies = copies;
        self.settings.cut = cut;
        self.report(format!("Auftrag {id} zur Warteschlange hinzugefügt."));
        self.save_settings();
        Ok(())
    }

    fn confirm(&mut self, action: Change, window: &mut Window, cx: &mut Context<Self>) {
        if self.dirty() || (matches!(action, Change::Quit) && self.needs_close_confirmation()) {
            self.open_modal(Modal::Confirm(action), window, cx);
        } else {
            self.change(action, window, cx);
        }
    }

    fn change(&mut self, action: Change, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            self.close_modal(window, cx);
        }
        match action {
            Change::New => {
                self.report("Neues Etikett");
                let mut document = Document::default();
                if let Some(tape) = self.detected_tape() {
                    document.tape = tape;
                }
                self.set_document(document, None, window, cx);
                self.follow_tape = true;
                self.check_selected();
            }
            Change::Open => self.file_dialog(FileAction::Open, window, cx),
            Change::OpenTemplate => self.file_dialog(FileAction::OpenTemplate, window, cx),
            Change::Template(template) => {
                self.report(format!("Vorlage gewählt · {}", template.name()));
                self.set_document(template.document(), None, window, cx);
                self.saved = Document::default();
            }
            Change::Quit => {
                self.flush_zoom();
                window.remove_window();
            }
        }
        cx.notify();
    }

    fn file_dialog(&mut self, action: FileAction, window: &mut Window, cx: &mut Context<Self>) {
        if let (FileAction::Save, Some(path)) = (action, self.path.clone()) {
            self.process_file(action, path, window, cx);
            return;
        }
        let open = matches!(
            action,
            FileAction::Open | FileAction::OpenTemplate | FileAction::Import
        );
        let extension = match action {
            FileAction::SaveTemplate => "bandvorlage",
            FileAction::Export => "png",
            _ => "bandwerk",
        };
        let prompt = match action {
            FileAction::Import => "Bild auswählen",
            FileAction::OpenTemplate => "Bandwerk-Vorlage öffnen",
            _ => "Bandwerk-Etikett öffnen",
        };
        if open {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(prompt.into()),
            });
            cx.spawn_in(window, async move |editor, cx| {
                let response = paths.await;
                let _ = editor.update_in(cx, |editor, window, cx| {
                    match response {
                        Ok(Ok(Some(paths))) => {
                            if let Some(path) = paths.into_iter().next() {
                                editor.process_file(action, path, window, cx);
                            }
                        }
                        Ok(Err(error)) => editor.report_error(error),
                        _ => {}
                    }
                    cx.notify();
                });
            })
            .detach();
        } else {
            let directory = self
                .path
                .as_ref()
                .and_then(|path| path.parent())
                .and_then(|path| std::path::absolute(path).ok())
                .filter(|path| path.is_dir())
                .or_else(|| {
                    let home = std::env::home_dir()?;
                    let documents = home.join("Documents");
                    Some(if documents.is_dir() { documents } else { home })
                })
                .unwrap_or_default();
            let suggested = format!("{}.{extension}", self.title());
            let path = cx.prompt_for_new_path(&directory, Some(&suggested));
            cx.spawn_in(window, async move |editor, cx| {
                let response = path.await;
                let _ = editor.update_in(cx, |editor, window, cx| {
                    match response {
                        Ok(Ok(Some(mut path))) => {
                            if path.extension().is_none() {
                                // Let the save dialog own the selected filename and any overwrite prompt.
                                if path.with_extension(extension).exists() {
                                    editor.report_error(format!("Es gibt bereits eine Datei mit der Endung .{extension}. Wählen Sie diese im Speicherdialog aus."));
                                    cx.notify();
                                    return;
                                }
                                path.set_extension(extension);
                            }
                            editor.process_file(action, path, window, cx);
                        }
                        Ok(Err(error)) => editor.report_error(error),
                        _ => {}
                    }
                    cx.notify();
                });
            }).detach();
        }
    }

    fn process_file(
        &mut self,
        action: FileAction,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| -> Result<()> {
            match action {
                FileAction::Open | FileAction::OpenTemplate => {
                    let document = storage::open_document(&path)?;
                    // Validate the embedded images and preview before replacing the current work.
                    let raster = self.rasterizer.render(&document)?;
                    let is_template = matches!(action, FileAction::OpenTemplate)
                        || path
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("bandvorlage"));
                    if !is_template {
                        self.report("Etikett geöffnet.");
                    }
                    self.set_document(document, (!is_template).then_some(path), window, cx);
                    if is_template {
                        self.saved = Document::default();
                        self.report("Vorlage geöffnet.");
                    }
                    drop(raster);
                }
                FileAction::Import => {
                    let content = raster::import_image(&path)?;
                    self.insert(content, window, cx);
                }
                FileAction::Save | FileAction::SaveAs | FileAction::SaveTemplate => {
                    storage::save_document(&path, &self.document)?;
                    if matches!(action, FileAction::SaveTemplate) {
                        self.report("Vorlage gespeichert.");
                    } else {
                        self.saved = self.document.clone();
                        self.path = Some(path);
                        self.report("Etikett gespeichert.");
                    }
                }
                FileAction::Export => {
                    let raster = self
                        .raster
                        .as_ref()
                        .context("Die Vorschau konnte nicht gerastert werden.")?;
                    ensure!(
                        raster.code_errors.is_empty(),
                        "{}",
                        raster.code_errors.join(" ")
                    );
                    storage::write_atomic(&path, &raster.png()?)?;
                    self.report("PNG mit 360 dpi exportiert.");
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.report_error(error);
        }
        cx.notify();
    }

    fn form(
        &mut self,
        kind: FormKind,
        fields: Vec<(&'static str, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text_object = matches!(
            &kind,
            FormKind::Object {
                content: Content::Text { .. },
                ..
            }
        );
        let focus_index = match &kind {
            FormKind::Object { content, .. } if fields.len() > geometry_fields(content) => {
                geometry_fields(content)
            }
            _ => 0,
        };
        let fields = fields
            .into_iter()
            .enumerate()
            .map(|(index, (name, value))| {
                let dark = self.settings.dark;
                let entity = cx.new(|cx| {
                    TextInput::new(cx, name, value, dark, text_object && index == focus_index)
                });
                (name, entity)
            })
            .collect::<Vec<_>>();
        if let Some((_, first)) = fields.get(focus_index) {
            window.focus(&first.focus_handle(cx), cx);
        }
        self.form_error = None;
        self.modal = Some(Modal::Form(Form { kind, fields }));
        cx.notify();
    }

    fn open_modal(&mut self, modal: Modal, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(modal);
        self.form_error = None;
        window.focus(&self.dialog_focus, cx);
        cx.notify();
    }

    fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        self.form_error = None;
        window.focus(&self.focus, cx);
        self.adopt_tape(window, cx);
        cx.notify();
    }

    fn document_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let document = &self.document;
        self.form(
            FormKind::Document {
                tape: document.tape,
                auto: document.manual_length.is_none(),
                orientation: document.orientation,
            },
            vec![
                ("Länge (mm)", format_mm(document.length())),
                ("Längsrand je Seite (mm)", format_mm(document.margin_along)),
                (
                    "Zusätzlicher Querrand je Seite (mm)",
                    format_mm(document.margin_across),
                ),
            ],
            window,
            cx,
        );
    }

    fn object_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(object) = self.selected_object().filter(|o| !o.locked).cloned() else {
            return;
        };
        let b = object.bounds;
        let mut fields = vec![("X (mm)", format_mm(b.x)), ("Y (mm)", format_mm(b.y))];
        if !matches!(object.content, Content::Text { .. }) {
            fields.extend([
                ("Breite (mm)", format_mm(b.w)),
                ("Höhe (mm)", format_mm(b.h)),
            ]);
        }
        fields.push(("Winkel (°)", format_mm(object.rotation)));
        match &object.content {
            Content::Text {
                value,
                family,
                points,
                ..
            } => fields.extend([
                ("Text", value.clone()),
                ("Schriftfamilie", family.clone()),
                ("Größe (pt)", format_mm(*points)),
            ]),
            Content::Barcode(value) | Content::Qr(value) => fields.push(("Inhalt", value.clone())),
            Content::Shape { stroke_mm, .. } => {
                fields.push(("Strichstärke (mm)", format_mm(*stroke_mm)))
            }
            _ => {}
        }
        self.form(
            FormKind::Object {
                id: object.id,
                content: object.content,
                show_fonts: false,
            },
            fields,
            window,
            cx,
        );
    }

    fn printer_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self
            .settings
            .profiles
            .iter()
            .find(|p| Some(p.address) == self.settings.selected);
        let name = active.map_or_else(|| "Brother PT-P900W".into(), |p| p.name.clone());
        let ip = active.map_or_else(String::new, |p| p.address.to_string());
        let community = active.map_or_else(
            || network::DEFAULT_COMMUNITY.into(),
            |p| p.community.clone(),
        );
        self.form(
            FormKind::Printer,
            vec![
                ("Profilname", name),
                ("IP-Adresse", ip),
                ("SNMP-Community", community),
            ],
            window,
            cx,
        );
        if self.search.found().is_empty() {
            self.discover();
        }
    }

    fn print_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .search
            .print_target(self.settings.selected, &self.commands)
            .is_some()
        {
            self.check_selected();
        }
        self.form(
            FormKind::Print {
                cut: self.settings.cut,
                manual_media: false,
            },
            vec![("Kopien", self.settings.copies.to_string())],
            window,
            cx,
        );
    }

    fn apply_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Form(form)) = self.modal.take() else {
            return;
        };
        let values = form
            .fields
            .iter()
            .map(|(_, f)| f.read(cx).value())
            .collect::<Vec<_>>();
        let result = (|| -> Result<bool> {
            match &form.kind {
                FormKind::Document {
                    tape,
                    auto,
                    orientation,
                } => {
                    let length = if *auto {
                        None
                    } else {
                        Some(number(&values[0])?)
                    };
                    let along = number(&values[1])?;
                    let across = number(&values[2])?;
                    self.edit(window, cx, |doc| {
                        doc.tape = *tape;
                        doc.manual_length = length;
                        doc.orientation = *orientation;
                        doc.margin_along = along;
                        doc.margin_across = across;
                    })?;
                    self.follow_tape = false;
                }
                FormKind::Object { id, content, .. } => {
                    let original = self
                        .document
                        .objects
                        .iter()
                        .find(|o| o.id == *id && !o.locked)
                        .context("Das Objekt kann nicht bearbeitet werden.")?;
                    let geometry = geometry_fields(content);
                    let rotation =
                        field_number(&values[geometry - 1], original.rotation)?.rem_euclid(360.);
                    let fields = &values[geometry..];
                    let mut bounds = original.bounds;
                    if !matches!(content, Content::Text { .. }) {
                        bounds.w = field_number(&values[2], bounds.w)?;
                        bounds.h = field_number(&values[3], bounds.h)?;
                    }
                    let mut content = content.clone();
                    match &mut content {
                        Content::Text {
                            value,
                            family,
                            points,
                            layout,
                            ..
                        } => {
                            if *value != fields[0] || *layout == TextLayout::Frame {
                                *layout = TextLayout::Natural;
                            }
                            value.clone_from(&fields[0]);
                            *family = self.families.iter().find(|f| f.eq_ignore_ascii_case(fields[1].trim()))
                                .cloned().context("Diese Schriftfamilie ist nicht installiert. Wählen Sie eine lokale Schrift oder Noto Sans.")?;
                            *points = field_number(&fields[2], *points)?;
                            let (w, h) = self.rasterizer.text_size(&content)?;
                            bounds = resized_bounds(
                                bounds,
                                original.transform(),
                                ResizeCorner::BottomRight,
                                w,
                                h,
                            );
                        }
                        Content::Barcode(value) | Content::Qr(value) => {
                            value.clone_from(&fields[0])
                        }
                        Content::Shape { stroke_mm, .. } => *stroke_mm = number(&fields[0])?,
                        _ => {}
                    }
                    if values[0] != format_mm(original.bounds.x) {
                        bounds.x = number(&values[0])?;
                    }
                    if values[1] != format_mm(original.bounds.y) {
                        bounds.y = number(&values[1])?;
                    }
                    let id = *id;
                    self.edit(window, cx, |doc| {
                        if let Some(object) = doc.objects.iter_mut().find(|o| o.id == id) {
                            object.bounds = bounds;
                            object.rotation = rotation;
                            object.content = content;
                        }
                    })?;
                }
                FormKind::Printer => {
                    let name = values[0].trim();
                    ensure!(
                        !name.is_empty() && name.len() <= 120,
                        "Geben Sie einen Profilnamen ein (maximal 120 Bytes)."
                    );
                    let ip = values[1]
                        .trim()
                        .parse::<IpAddr>()
                        .context("Geben Sie eine gültige IPv4- oder IPv6-Adresse ein.")?;
                    ensure!(
                        !ip.is_unspecified()
                            && !ip.is_multicast()
                            && ip != IpAddr::V4(std::net::Ipv4Addr::BROADCAST),
                        "Diese IP-Adresse kann keinem Drucker zugewiesen werden."
                    );
                    let community = values[2].trim();
                    ensure!(
                        community.len() <= 64,
                        "SNMP-Community darf höchstens 64 Bytes enthalten."
                    );
                    self.save_profile(ip, name.into(), community.into());
                }
                FormKind::Print { cut, manual_media } => {
                    // Enter and the primary button both retry discovery. No print job
                    // is retained while waiting for the user to confirm the printer.
                    let Some(address) = self
                        .search
                        .print_target(self.settings.selected, &self.commands)
                    else {
                        return Ok(false);
                    };
                    self.enqueue(
                        address,
                        values[0]
                            .trim()
                            .parse()
                            .context("Bitte 1 bis 99 Kopien eingeben.")?,
                        *cut,
                        *manual_media,
                    )?;
                }
                FormKind::Guides => {
                    let x = optional_number(&values[0])?;
                    let y = optional_number(&values[1])?;
                    let (w, h) = self.document.size_mm();
                    ensure!(
                        x.is_none_or(|x| (0. ..=w).contains(&x))
                            && y.is_none_or(|y| (0. ..=h).contains(&y)),
                        "Hilfslinien müssen innerhalb des Etiketts liegen."
                    );
                    ensure!(
                        x.is_some() || y.is_some(),
                        "Geben Sie mindestens eine Position ein."
                    );
                    self.edit(window, cx, |doc| {
                        if let Some(x) = x {
                            doc.guides.push(Guide::Vertical(x));
                        }
                        if let Some(y) = y {
                            doc.guides.push(Guide::Horizontal(y));
                        }
                    })?;
                }
            }
            Ok(true)
        })();
        if matches!(result, Ok(true)) {
            self.close_modal(window, cx);
        } else {
            self.form_error = result.err().map(|error| error.to_string());
            self.modal = Some(Modal::Form(form));
        }
        cx.notify();
    }
}

fn format_mm(value: f32) -> String {
    format!("{value:.2}")
        .replace('.', ",")
        .trim_end_matches('0')
        .trim_end_matches(',')
        .to_string()
}

fn number(value: &str) -> Result<f32> {
    let v: f32 = value
        .trim()
        .replace(',', ".")
        .parse()
        .context("Geben Sie gültige Zahlen ein.")?;
    ensure!(v.is_finite(), "Geben Sie gültige Zahlen ein.");
    Ok(v)
}

// Keep sub-pixel geometry when a field was only rounded for display.
fn field_number(value: &str, original: f32) -> Result<f32> {
    if value == format_mm(original) {
        Ok(original)
    } else {
        number(value)
    }
}

fn optional_number(value: &str) -> Result<Option<f32>> {
    if value.trim().is_empty() {
        Ok(None)
    } else {
        number(value).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, FoundPrinter, PrinterSearch, Settings};
    use super::{
        Content, Document, MAX_LENGTH, MAX_POINTS, MIN_LENGTH, MIN_POINTS, Orientation, Rasterizer,
        ResizeCorner, Shape, Template, TextLayout, dragged_angle, dragged_length, resize_object,
    };
    use gpui::{point, px};

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.001, "{a} != {b}");
    }

    #[test]
    fn printing_without_a_target_starts_one_fresh_search_and_allows_retry() {
        let (commands, mut worker) = tokio::sync::mpsc::channel(4);
        let mut search = PrinterSearch::Complete(Vec::new());
        for _ in 0..2 {
            assert_eq!(search.print_target(None, &commands), None);
            assert!(search.running());
            assert!(matches!(worker.try_recv(), Ok(Command::Discover)));
            // Confirming while discovery runs cannot queue another search or a print.
            assert_eq!(search.print_target(None, &commands), None);
            assert!(worker.try_recv().is_err());
            search = PrinterSearch::Failed("offline".into());
        }
    }

    #[test]
    fn discovery_selects_only_a_unique_target_and_never_queues_a_print() {
        let (commands, mut worker) = tokio::sync::mpsc::channel(4);
        let mut search = PrinterSearch::default();
        let mut settings = Settings::default();
        let printer = |ip: &str| FoundPrinter {
            address: ip.parse().unwrap(),
            name: "PT-P900W".into(),
            identity: None,
            status: None,
        };
        let first = printer("192.0.2.1");
        let second = printer("192.0.2.2");
        assert!(search.print_target(settings.selected, &commands).is_none());
        assert!(matches!(worker.try_recv(), Ok(Command::Discover)));
        search = PrinterSearch::Complete(vec![first.clone(), second]);
        settings.reconcile_discovery(search.found());
        assert!(settings.selected.is_none());
        assert!(worker.try_recv().is_err());
        assert!(search.print_target(settings.selected, &commands).is_none());
        assert!(matches!(worker.try_recv(), Ok(Command::Discover)));
        assert!(search.found().is_empty());
        search = PrinterSearch::Complete(vec![first.clone()]);
        settings.reconcile_discovery(search.found());
        assert_eq!(
            search.print_target(settings.selected, &commands),
            Some(first.address)
        );
        assert!(worker.try_recv().is_err());
    }

    #[test]
    fn a_full_queue_does_not_leave_the_print_dialog_searching_forever() {
        let (commands, mut worker) = tokio::sync::mpsc::channel(1);
        commands.try_send(Command::Discover).unwrap();
        let mut search = PrinterSearch::default();
        assert_eq!(search.print_target(None, &commands), None);
        assert!(matches!(search, PrinterSearch::Failed(_)));
        worker.try_recv().unwrap();
        assert_eq!(search.print_target(None, &commands), None);
        assert!(search.running());
        assert!(matches!(worker.try_recv(), Ok(Command::Discover)));
    }

    #[test]
    fn dragging_the_rotation_grip_is_relative_and_shift_snaps_to_absolute_angles() {
        let above = point(px(0.), px(-20.));
        let right = point(px(20.), px(0.));
        close(dragged_angle(285., above, right, false), 15.);
        close(dragged_angle(0., right, above, false), 270.);
        close(dragged_angle(12., above, right, true), 105.);
        close(dragged_angle(12., above, right, false), 102.);
    }

    #[test]
    fn length_drag_follows_the_feed_axis_and_respects_limits_and_margins() {
        let mut doc = Document::default();
        close(dragged_length(&doc, 10.2, -15., false), 74.2);
        close(dragged_length(&doc, 10.2, -15., true), 74.);
        doc.orientation = Orientation::Portrait;
        close(dragged_length(&doc, 10., -15., false), 49.);
        close(dragged_length(&doc, 0., 2000., false), MAX_LENGTH);
        close(dragged_length(&doc, 0., -2000., false), MIN_LENGTH);
        doc.margin_along = 28.;
        doc.manual_length = Some(dragged_length(&doc, 0., -2000., false));
        doc.validate().unwrap();
        doc.margin_along = 2.;
        doc.manual_length = None;
        close(dragged_length(&doc, 1., 15., true), doc.length() + 15.);
    }

    #[test]
    fn resizing_rotated_text_changes_points_and_preserves_the_opposite_corner() {
        let mut renderer = Rasterizer::default();
        let mut start = Template::Ordner.document().objects.remove(0);
        start.content = Content::text("Hallo\nTyp", 12.);
        if let Content::Text { layout, .. } = &mut start.content {
            *layout = TextLayout::Natural;
        }
        (start.bounds.w, start.bounds.h) = renderer.text_size(&start.content).unwrap();
        start.rotation = 37.5;
        let before = start.transform().corners(start.bounds);
        let grips = ResizeCorner::for_content(&start.content);
        assert_eq!(grips.len(), 4);
        let mut object = start.clone();
        for (i, &grip) in grips.iter().enumerate() {
            let opposite = (i + 2) % 4;
            let fixed = before[opposite];
            for (factor, expected) in [(2., 24.), (0.5, 6.), (0., MIN_POINTS), (18., MAX_POINTS)] {
                let dx = (before[i].0 - fixed.0) * (factor - 1.);
                let dy = (before[i].1 - fixed.1) * (factor - 1.);
                resize_object(&start, &mut object, grip, dx, dy, &mut renderer).unwrap();
                let Content::Text { points, .. } = object.content else {
                    unreachable!()
                };
                close(points, expected);
                assert_eq!(
                    renderer.text_size(&object.content).unwrap(),
                    (object.bounds.w, object.bounds.h)
                );
                let corner = object.transform().corners(object.bounds)[opposite];
                close(corner.0, fixed.0);
                close(corner.1, fixed.1);
            }
        }
    }

    #[test]
    fn each_rectangle_corner_tracks_the_pointer_and_fixes_its_opposite() {
        let mut renderer = Rasterizer::default();
        let mut start = Template::Ordner.document().objects.remove(0);
        start.content = Content::Shape {
            shape: Shape::Rectangle,
            stroke_mm: 0.3,
            filled: false,
        };
        let grips = ResizeCorner::for_content(&start.content);
        assert_eq!(grips.len(), 4);
        for angle in [0., 37.5, 90., 180., 270.] {
            start.rotation = angle;
            let before = start.transform().corners(start.bounds);
            for (i, &corner) in grips.iter().enumerate() {
                let mut object = start.clone();
                let opposite = (i + 2) % 4;
                for (dx, dy) in [(-3., 2.), (4., -1.), (0., 3.), (-2., 0.)] {
                    resize_object(&start, &mut object, corner, dx, dy, &mut renderer).unwrap();
                    let after = object.transform().corners(object.bounds);
                    close(after[i].0, before[i].0 + dx);
                    close(after[i].1, before[i].1 + dy);
                    close(after[opposite].0, before[opposite].0);
                    close(after[opposite].1, before[opposite].1);
                }
                // Dragging past the opposite corner must not invert the rectangle.
                let dx = 2. * (before[opposite].0 - before[i].0);
                let dy = 2. * (before[opposite].1 - before[i].1);
                resize_object(&start, &mut object, corner, dx, dy, &mut renderer).unwrap();
                close(object.bounds.w, 0.3);
                close(object.bounds.h, 0.3);
                let after = object.transform().corners(object.bounds);
                close(after[opposite].0, before[opposite].0);
                close(after[opposite].1, before[opposite].1);
            }
        }
    }

    #[test]
    fn other_rotated_elements_still_resize_freely_in_local_coordinates() {
        let mut renderer = Rasterizer::default();
        let mut start = Template::Inventar.document().objects.remove(1);
        assert_eq!(
            ResizeCorner::for_content(&start.content),
            &[ResizeCorner::BottomRight]
        );
        start.rotation = 90.;
        let mut object = start.clone();
        resize_object(
            &start,
            &mut object,
            ResizeCorner::BottomRight,
            -3.,
            7.,
            &mut renderer,
        )
        .unwrap();
        close(object.bounds.w, start.bounds.w + 7.);
        close(object.bounds.h, start.bounds.h + 3.);
        assert_eq!(
            object.transform().corners(object.bounds)[0],
            start.transform().corners(start.bounds)[0]
        );
    }
}
