use super::*;

const ACCENT: u32 = 0x6844d6;

#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    paper: u32,
    canvas: u32,
    line: u32,
    text: u32,
    mute: u32,
    hover: u32,
    selected: u32,
    accent_text: u32,
    danger: u32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x21202a,
                paper: 0x282632,
                canvas: 0x1b1a24,
                line: 0x413e50,
                text: 0xf0edf8,
                mute: 0xb3acc5,
                hover: 0x393448,
                selected: 0x3c315b,
                accent_text: 0xc3acff,
                danger: 0xffaaa8,
            }
        } else {
            Self {
                bg: 0xf6f5fa,
                paper: 0xffffff,
                canvas: 0xebe9f3,
                line: 0xddd9e8,
                text: 0x212031,
                mute: 0x625d74,
                hover: 0xf0edf8,
                selected: 0xede6ff,
                accent_text: 0x5531bc,
                danger: 0xa92e3f,
            }
        }
    }

    fn caption(self, title: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.mute))
            .child(title.into())
    }

    fn small(self, value: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(12.))
            .text_color(rgb(self.mute))
            .child(value.into())
    }
}

fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn stack() -> Div {
    div().flex().flex_col().gap_2()
}

fn action(
    label: impl Into<SharedString>,
    id: impl Into<ElementId>,
    theme: Palette,
    primary: bool,
    cx: &Context<Editor>,
    callback: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(accesskit::Role::Button)
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .justify_center()
        .items_center()
        .flex_shrink_0()
        .rounded_md()
        .border_1()
        .px(px(10.))
        .min_h(px(30.))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .border_color(rgb(if primary { ACCENT } else { theme.line }))
        .bg(rgb(if primary { ACCENT } else { theme.paper }))
        .text_color(rgb(if primary { 0xffffff } else { theme.text }))
        .hover(move |style| style.bg(rgb(if primary { 0x5833c4 } else { theme.hover })))
        .focus(|style| style.border_color(rgb(ACCENT)))
        .child(label)
        .on_click(cx.listener(move |editor, _, window, cx| {
            callback(editor, window, cx);
            cx.notify();
        }))
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Palette::new(self.settings.dark);
        let title = format!(
            "{}{} · Bandwerk",
            self.title(),
            if self.dirty() { " *" } else { "" }
        );
        window.set_window_title(&title);
        let body = stack()
            .gap_0()
            .size_full()
            .child(self.top(theme, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.tools(theme, cx))
                    .child(self.workspace(theme, cx))
                    .child(self.inspector(theme, cx)),
            )
            .child(self.footer(theme, cx));
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme.bg))
            .text_color(rgb(theme.text))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|editor, _, window, cx| editor.end_drag(window, cx)),
            )
            .child(body)
            .children(
                self.modal
                    .as_ref()
                    .map(|modal| self.modal_view(modal, theme, cx)),
            )
    }
}

impl Editor {
    fn top(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let current = format!("{}{}", self.title(), if self.dirty() { " *" } else { "" });
        stack()
            .gap_0()
            .bg(rgb(theme.paper))
            .border_b_1()
            .border_color(rgb(theme.line))
            .child(
                row()
                    .h(px(63.))
                    .px_4()
                    .justify_between()
                    .child(
                        row()
                            .gap_3()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .size(px(34.))
                                    .rounded_md()
                                    .bg(rgb(ACCENT))
                                    .text_color(rgb(0xffffff))
                                    .flex()
                                    .justify_center()
                                    .items_center()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(19.))
                                    .child("B"),
                            )
                            .child(
                                stack()
                                    .gap_0()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::BOLD)
                                            .child("Bandwerk"),
                                    )
                                    .child(theme.small(current).truncate().max_w(px(255.))),
                            ),
                    )
                    .child(
                        row()
                            .child(action(
                                if self.settings.dark { "Hell" } else { "Dunkel" },
                                "theme",
                                theme,
                                false,
                                cx,
                                |e, _, _| {
                                    e.settings.dark ^= true;
                                    e.save_settings();
                                },
                            ))
                            .child(action(
                                "Drucker",
                                "printers",
                                theme,
                                false,
                                cx,
                                Self::printer_form,
                            ))
                            .child(action(
                                "Drucken",
                                "print",
                                theme,
                                true,
                                cx,
                                Self::print_form,
                            )),
                    ),
            )
            .child(
                row()
                    .h(px(47.))
                    .px_4()
                    .border_t_1()
                    .border_color(rgb(theme.line))
                    .gap_2()
                    .child(action("Neu", "new", theme, false, cx, |e, w, cx| {
                        e.confirm(Change::New, w, cx)
                    }))
                    .child(action("Öffnen", "open", theme, false, cx, |e, w, cx| {
                        e.confirm(Change::Open, w, cx)
                    }))
                    .child(action("Speichern", "save", theme, false, cx, |e, w, cx| {
                        e.file_dialog(FileAction::Save, w, cx)
                    }))
                    .child(action(
                        "Speichern unter",
                        "save-as",
                        theme,
                        false,
                        cx,
                        |e, w, cx| e.file_dialog(FileAction::SaveAs, w, cx),
                    ))
                    .child(action(
                        "Vorlagen",
                        "templates",
                        theme,
                        false,
                        cx,
                        |e, _, _| e.modal = Some(Modal::Templates),
                    ))
                    .child(action(
                        "PNG exportieren",
                        "export",
                        theme,
                        false,
                        cx,
                        |e, w, cx| e.file_dialog(FileAction::Export, w, cx),
                    ))
                    .child(div().flex_1())
                    .child(action(
                        "↶  Rückgängig",
                        "undo",
                        theme,
                        false,
                        cx,
                        |e, w, cx| e.history(false, w, cx),
                    ))
                    .child(action(
                        "↷  Wiederholen",
                        "redo",
                        theme,
                        false,
                        cx,
                        |e, w, cx| e.history(true, w, cx),
                    )),
            )
    }

    fn tools(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let items = [
            ("T", "Text", Content::text("Text", 12.)),
            (
                "□",
                "Rechteck",
                Content::Shape {
                    shape: Shape::Rectangle,
                    stroke_mm: 0.3,
                    filled: false,
                },
            ),
            (
                "○",
                "Ellipse",
                Content::Shape {
                    shape: Shape::Ellipse,
                    stroke_mm: 0.3,
                    filled: false,
                },
            ),
            (
                "―",
                "Linie",
                Content::Shape {
                    shape: Shape::Line,
                    stroke_mm: 0.3,
                    filled: false,
                },
            ),
            ("▥", "Code 128", Content::Barcode("ABC-123".into())),
            ("▦", "QR-Code", Content::Qr("Bandwerk".into())),
        ];
        stack()
            .gap_4()
            .w(px(156.))
            .flex_shrink_0()
            .p_3()
            .bg(rgb(theme.paper))
            .border_r_1()
            .border_color(rgb(theme.line))
            .id("tools-scroll")
            .overflow_y_scroll()
            .child(
                stack()
                    .gap_1()
                    .child(theme.caption("EINFÜGEN"))
                    .children(items.into_iter().map(|(icon, name, content)| {
                        self.tool(icon, name, theme, cx, move |editor, window, cx| {
                            editor.insert(content.clone(), window, cx)
                        })
                    }))
                    .child(self.tool("▧", "Bild", theme, cx, |e, w, cx| {
                        e.file_dialog(FileAction::Import, w, cx)
                    })),
            )
            .child(
                stack().gap_1().child(theme.caption("SYMBOLE")).children(
                    [
                        (Symbol::Arrow, "→"),
                        (Symbol::Warning, "△"),
                        (Symbol::Check, "✓"),
                        (Symbol::Star, "☆"),
                    ]
                    .into_iter()
                    .map(|(symbol, icon)| {
                        self.tool(icon, symbol.name(), theme, cx, move |e, w, cx| {
                            e.insert(Content::Symbol(symbol), w, cx)
                        })
                    }),
                ),
            )
    }

    fn tool(
        &self,
        icon: &'static str,
        text: &'static str,
        theme: Palette,
        cx: &Context<Self>,
        callback: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(text)
            .role(accesskit::Role::Button)
            .tab_stop(true)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .h(px(33.))
            .px_2()
            .rounded_md()
            .hover(move |style| style.bg(rgb(theme.hover)))
            .focus(move |style| style.bg(rgb(theme.selected)))
            .child(
                div()
                    .size(px(23.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .bg(rgb(theme.selected))
                    .text_color(rgb(theme.accent_text))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon),
            )
            .child(text)
            .on_click(cx.listener(move |e, _, w, cx| callback(e, w, cx)))
    }

    fn workspace(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let (w, h) = self.document.size_mm();
        let zoom = (self.settings.zoom * 100.).round();
        let bar = row()
            .h(px(44.))
            .px_3()
            .flex_shrink_0()
            .bg(rgb(theme.paper))
            .border_b_1()
            .border_color(rgb(theme.line))
            .child(theme.small(format!("{} × {} mm", format_mm(w), format_mm(h))))
            .child(div().flex_1())
            .child(action(
                if self.settings.grid {
                    "Raster ✓"
                } else {
                    "Raster"
                },
                "grid",
                theme,
                false,
                cx,
                |e, _, _| {
                    e.settings.grid ^= true;
                    e.save_settings();
                },
            ))
            .child(action(
                if self.settings.snap {
                    "Fangen ✓"
                } else {
                    "Fangen"
                },
                "snap",
                theme,
                false,
                cx,
                |e, _, _| {
                    e.settings.snap ^= true;
                    e.save_settings();
                },
            ))
            .child(action(
                "Hilfslinien",
                "guides",
                theme,
                false,
                cx,
                |e, w, cx| {
                    e.form(
                        FormKind::Guides,
                        vec![
                            ("Vertikal · X (mm)", String::new()),
                            ("Horizontal · Y (mm)", String::new()),
                        ],
                        w,
                        cx,
                    )
                },
            ))
            .child(action("−", "zoom-out", theme, false, cx, |e, _, _| {
                e.zoom(1. / 1.25)
            }))
            .child(action(
                format!("{zoom:.0} %"),
                "zoom-reset",
                theme,
                false,
                cx,
                |e, _, _| {
                    e.settings.zoom = 1.;
                    e.save_settings();
                },
            ))
            .child(action("+", "zoom-in", theme, false, cx, |e, _, _| {
                e.zoom(1.25)
            }));
        stack()
            .gap_0()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(theme.canvas))
            .child(bar)
            .child(
                div()
                    .id("canvas-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|e, _, window, cx| {
                            e.selected = None;
                            window.focus(&e.focus, cx);
                            cx.notify();
                        }),
                    )
                    .on_drop::<ExternalPaths>(cx.listener(|e, files: &ExternalPaths, w, cx| {
                        if e.modal.is_some() {
                            return;
                        }
                        for path in files.paths() {
                            e.process_file(FileAction::Import, path.clone(), w, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .min_w_full()
                            .min_h_full()
                            .p(px(37.))
                            .justify_center()
                            .items_center()
                            .child(self.canvas(theme, cx)),
                    ),
            )
            .children(self.issues.first().map(|issue| {
                div()
                    .px_3()
                    .py_2()
                    .flex_shrink_0()
                    .text_size(px(12.))
                    .text_color(rgb(theme.danger))
                    .bg(rgb(theme.paper))
                    .border_t_1()
                    .border_color(rgb(theme.line))
                    .child(issue.clone())
            }))
    }

    fn canvas(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let scale = self.scale();
        let (width_mm, height_mm) = self.document.size_mm();
        let (width, height) = (width_mm * scale, height_mm * scale);
        let mut paper = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .bg(rgb(0xffffff))
            .shadow_md()
            .children(self.preview.as_ref().map(|data| {
                img(data.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Fill)
            }));
        let printable = self.document.printable();
        paper = paper.child(
            outline(printable, scale)
                .border_dashed()
                .border_color(rgba(0x6647b96a)),
        );
        if self.settings.grid {
            let step = if scale >= 6. { 1 } else { 5 };
            paper = paper
                .children(
                    (step..width_mm as usize)
                        .step_by(step)
                        .map(|mm| guide_line(mm as f32 * scale, true, 0x6647b922)),
                )
                .children(
                    (step..height_mm as usize)
                        .step_by(step)
                        .map(|mm| guide_line(mm as f32 * scale, false, 0x6647b922)),
                );
        }
        for guide in &self.document.guides {
            let (at, vertical) = match guide {
                Guide::Vertical(v) => (*v, true),
                Guide::Horizontal(v) => (*v, false),
            };
            paper = paper.child(guide_line(at * scale, vertical, 0x178ba0bb));
        }
        for object in self.document.objects.iter().filter(|o| !o.hidden) {
            let id = object.id;
            let selected = Some(id) == self.selected;
            let bounds = object.bounds;
            let hit = outline(bounds, scale)
                .border_color(rgba(if selected { 0x7842eaff } else { 0x7842ea00 }))
                .cursor(if object.locked {
                    CursorStyle::Arrow
                } else {
                    CursorStyle::OpenHand
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |e, event, w, cx| e.start_drag(id, false, event, w, cx)),
                );
            paper = paper.child(hit);
        }
        if let Some(object) = self.selected_object().filter(|o| !o.hidden && !o.locked) {
            let id = object.id;
            paper = paper.child(
                div()
                    .absolute()
                    .left(px((object.bounds.right() * scale - 7.).max(0.)))
                    .top(px((object.bounds.bottom() * scale - 7.).max(0.)))
                    .size(px(8.))
                    .border_1()
                    .border_color(rgb(0xffffff))
                    .bg(rgb(ACCENT))
                    .cursor(CursorStyle::Crosshair)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |e, event, w, cx| e.start_drag(id, true, event, w, cx)),
                    ),
            );
        }
        let tick = if scale < 3. { 20 } else { 10 };
        div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(-24.))
                    .h(px(18.))
                    .border_b_1()
                    .border_color(rgb(theme.line))
                    .children((0..=width_mm as usize).step_by(tick).map(|value| {
                        div()
                            .absolute()
                            .left(px(value as f32 * scale))
                            .bottom_0()
                            .h_full()
                            .pl_1()
                            .border_l_1()
                            .border_color(rgb(theme.line))
                            .text_size(px(10.))
                            .text_color(rgb(theme.mute))
                            .child(value.to_string())
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(-25.))
                    .w(px(19.))
                    .border_r_1()
                    .border_color(rgb(theme.line))
                    .children((0..=height_mm as usize).step_by(tick).map(|value| {
                        div()
                            .absolute()
                            .top(px(value as f32 * scale))
                            .w_full()
                            .border_t_1()
                            .border_color(rgb(theme.line))
                            .text_size(px(10.))
                            .text_color(rgb(theme.mute))
                            .child(value.to_string())
                    })),
            )
            .child(paper)
    }

    fn zoom(&mut self, multiplier: f32) {
        self.settings.zoom = (self.settings.zoom * multiplier).clamp(0.25, 4.);
        self.save_settings();
    }
}

fn outline(bounds: Rect, scale: f32) -> Div {
    div()
        .absolute()
        .left(px(bounds.x * scale))
        .top(px(bounds.y * scale))
        .w(px(bounds.w * scale))
        .h(px(bounds.h * scale))
        .border_1()
}

fn guide_line(position: f32, vertical: bool, color: u32) -> Div {
    let base = div().absolute().bg(rgba(color));
    if vertical {
        base.left(px(position)).top_0().bottom_0().w(px(1.))
    } else {
        base.top(px(position)).left_0().right_0().h(px(1.))
    }
}

impl Editor {
    fn inspector(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let doc = &self.document;
        let orientation = if doc.orientation == Orientation::Landscape {
            "Querformat"
        } else {
            "Hochformat"
        };
        let details = stack()
            .p_3()
            .border_b_1()
            .border_color(rgb(theme.line))
            .child(
                row()
                    .justify_between()
                    .child(theme.caption("ETIKETT"))
                    .child(action(
                        "Einrichten",
                        "document-settings",
                        theme,
                        false,
                        cx,
                        Self::document_form,
                    )),
            )
            .child(property("Bandbreite", doc.tape.label(), theme))
            .child(property(
                "Länge",
                format!(
                    "{} mm · {}",
                    format_mm(doc.length()),
                    if doc.manual_length.is_some() {
                        "manuell"
                    } else {
                        "automatisch"
                    }
                ),
                theme,
            ))
            .child(property("Ausrichtung", orientation, theme));
        let mut properties = stack()
            .p_3()
            .border_b_1()
            .border_color(rgb(theme.line))
            .child(theme.caption("OBJEKT"));
        if let Some(object) = self.selected_object() {
            properties = properties
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(object.content.name()),
                )
                .child(property(
                    "Position",
                    format!(
                        "{} / {} mm",
                        format_mm(object.bounds.x),
                        format_mm(object.bounds.y)
                    ),
                    theme,
                ))
                .child(property(
                    "Größe",
                    format!(
                        "{} × {} mm",
                        format_mm(object.bounds.w),
                        format_mm(object.bounds.h)
                    ),
                    theme,
                ));
            if object.locked {
                properties = properties.child(theme.small("Ebene gesperrt."));
            } else {
                properties = properties.child(
                    row()
                        .child(action(
                            "Bearbeiten",
                            "object-settings",
                            theme,
                            true,
                            cx,
                            Self::object_form,
                        ))
                        .child(action(
                            "Löschen",
                            "delete-object",
                            theme,
                            false,
                            cx,
                            Self::delete,
                        )),
                );
                properties = properties
                    .child(theme.small("An Druckfläche ausrichten"))
                    .child(
                        row().gap_1().children(
                            [
                                ("Links", "align-l", Some(Alignment::Left), None),
                                ("Mitte", "align-hc", Some(Alignment::Center), None),
                                ("Rechts", "align-r", Some(Alignment::Right), None),
                            ]
                            .into_iter()
                            .map(
                                |(label, id, horizontal, vertical)| {
                                    action(label, id, theme, false, cx, move |e, w, cx| {
                                        e.align(horizontal, vertical, w, cx)
                                    })
                                },
                            ),
                        ),
                    )
                    .child(
                        row().gap_1().children(
                            [
                                ("Oben", "align-t", None, Some(Alignment::Left)),
                                ("Mitte", "align-vc", None, Some(Alignment::Center)),
                                ("Unten", "align-b", None, Some(Alignment::Right)),
                            ]
                            .into_iter()
                            .map(
                                |(label, id, horizontal, vertical)| {
                                    action(label, id, theme, false, cx, move |e, w, cx| {
                                        e.align(horizontal, vertical, w, cx)
                                    })
                                },
                            ),
                        ),
                    );
            }
        } else {
            properties = properties
                .child(theme.small("Objekt auf dem Etikett oder in der Ebenenliste auswählen."));
        }
        let mut layers = stack().p_3().child(theme.caption("EBENEN"));
        if doc.objects.is_empty() {
            layers = layers.child(theme.small("Keine Objekte vorhanden."));
        }
        for object in doc.objects.iter().rev() {
            let id = object.id;
            let selected = Some(id) == self.selected;
            layers = layers.child(
                div()
                    .id(("layer", id))
                    .role(accesskit::Role::Button)
                    .tab_stop(true)
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(theme.line))
                    .bg(rgb(if selected {
                        theme.selected
                    } else {
                        theme.paper
                    }))
                    .hover(move |style| style.bg(rgb(theme.hover)))
                    .cursor_pointer()
                    .child(div().truncate().child(object.content.name()))
                    .child(theme.small(if object.hidden {
                        "Ausgeblendet"
                    } else if object.locked {
                        "Gesperrt"
                    } else {
                        object.content.title()
                    }))
                    .on_click(cx.listener(move |e, _, _, cx| {
                        e.selected = Some(id);
                        cx.notify();
                    })),
            );
            if selected {
                layers = layers.child(
                    row()
                        .gap_1()
                        .child(action(
                            "↑",
                            "layer-up",
                            theme,
                            false,
                            cx,
                            move |e, w, cx| e.layer(id, LayerAction::Up, w, cx),
                        ))
                        .child(action(
                            "↓",
                            "layer-down",
                            theme,
                            false,
                            cx,
                            move |e, w, cx| e.layer(id, LayerAction::Down, w, cx),
                        ))
                        .child(action(
                            if object.hidden {
                                "Zeigen"
                            } else {
                                "Ausblenden"
                            },
                            "layer-visible",
                            theme,
                            false,
                            cx,
                            move |e, w, cx| e.layer(id, LayerAction::Show, w, cx),
                        ))
                        .child(action(
                            if object.locked {
                                "Entsperren"
                            } else {
                                "Sperren"
                            },
                            "layer-lock",
                            theme,
                            false,
                            cx,
                            move |e, w, cx| e.layer(id, LayerAction::Lock, w, cx),
                        )),
                );
            }
        }
        stack()
            .gap_0()
            .id("inspector-scroll")
            .min_h_0()
            .w(px(272.))
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(theme.paper))
            .border_l_1()
            .border_color(rgb(theme.line))
            .child(details)
            .child(properties)
            .child(layers)
    }

    fn footer(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let (state, color) = self.printer_state(theme);
        let pending = self
            .jobs
            .iter()
            .filter(|j| matches!(j.phase, JobPhase::Queued | JobPhase::Sending))
            .count();
        row()
            .gap_3()
            .px_3()
            .h(px(38.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(theme.line))
            .bg(rgb(theme.paper))
            .child(
                row()
                    .min_w_0()
                    .max_w(px(280.))
                    .child(
                        div()
                            .size(px(8.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(rgb(color)),
                    )
                    .child(div().truncate().text_size(px(12.)).child(state)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(rgb(if self.error { theme.danger } else { theme.mute }))
                    .child(self.message.clone()),
            )
            .child(action(
                if pending > 0 {
                    format!("Warteschlange ({pending})")
                } else {
                    "Warteschlange".into()
                },
                "queue",
                theme,
                false,
                cx,
                |e, _, _| e.modal = Some(Modal::Queue),
            ))
    }

    fn printer_state(&self, theme: Palette) -> (String, u32) {
        let Some(address) = self.settings.selected else {
            if self.discovering {
                return ("Netzwerksuche läuft …".into(), theme.accent_text);
            }
            return ("Kein Drucker ausgewählt".into(), theme.mute);
        };
        if self.pending_status == Some(address) {
            return ("Druckerstatus wird abgefragt …".into(), theme.accent_text);
        }
        match self.statuses.get(&address) {
            Some(Ok(Some(status))) if status.check_errors().is_err() => {
                ("Drucker meldet Gerätefehler".into(), theme.danger)
            }
            Some(Ok(Some(status))) if !status.ready() => {
                ("Drucker beschäftigt".into(), theme.accent_text)
            }
            Some(Ok(Some(status))) => (format!("Verbunden · {}", status.band()), 0x33956a),
            Some(Ok(None)) => (
                "Verbunden · Bandstatus nicht verfügbar".into(),
                theme.accent_text,
            ),
            Some(Err(_)) => ("Drucker nicht erreichbar".into(), theme.danger),
            None => ("Drucker ausgewählt · Status unbekannt".into(), theme.mute),
        }
    }

    fn modal_view(&self, modal: &Modal, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let (title, content) = match modal {
            Modal::Form(form) => self.form_view(form, theme, cx),
            Modal::Templates => ("Vorlagen", self.templates(theme, cx)),
            Modal::Queue => ("Druckwarteschlange", self.queue(theme, cx)),
            Modal::Confirm(change) => (
                "Änderungen verwerfen?",
                self.confirm_view(*change, theme, cx),
            ),
        };
        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x17132380))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .child(
                stack()
                    .gap_0()
                    .w(px(535.))
                    .max_h(relative(0.9))
                    .min_h_0()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgb(theme.line))
                    .bg(rgb(theme.paper))
                    .shadow_lg()
                    .child(
                        row()
                            .justify_between()
                            .border_b_1()
                            .border_color(rgb(theme.line))
                            .p_4()
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(title),
                            )
                            .child(action(
                                "Schließen",
                                "modal-close",
                                theme,
                                false,
                                cx,
                                Self::close_modal,
                            )),
                    )
                    .child(
                        stack()
                            .p_4()
                            .gap_3()
                            .id("modal-scroll")
                            .min_h_0()
                            .overflow_y_scroll()
                            .children(self.form_error.as_ref().map(|error| {
                                div().text_color(rgb(theme.danger)).child(error.clone())
                            }))
                            .child(content),
                    ),
            )
    }

    fn form_view(&self, form: &Form, theme: Palette, cx: &Context<Self>) -> (&'static str, Div) {
        let mut result = stack().gap_3();
        let field = |name: &'static str, widget: &Entity<TextInput>| {
            stack()
                .gap_1()
                .child(theme.caption(name))
                .child(widget.clone())
        };
        let title = match &form.kind {
            FormKind::Document {
                tape,
                auto,
                orientation,
            } => {
                result = result
                    .child(theme.caption("Bandbreite"))
                    .child(
                        row()
                            .flex_wrap()
                            .children(Tape::ALL.into_iter().map(|width| {
                                action(
                                    width.label(),
                                    width.label(),
                                    theme,
                                    width == *tape,
                                    cx,
                                    move |e, _, _| {
                                        if let Some(Modal::Form(Form {
                                            kind: FormKind::Document { tape, .. },
                                            ..
                                        })) = &mut e.modal
                                        {
                                            *tape = width;
                                        }
                                    },
                                )
                            })),
                    )
                    .child(
                        row()
                            .child(action(
                                if *auto {
                                    "Automatische Länge"
                                } else {
                                    "Manuelle Länge"
                                },
                                "length-mode",
                                theme,
                                *auto,
                                cx,
                                |e, _, _| {
                                    if let Some(Modal::Form(Form {
                                        kind: FormKind::Document { auto, .. },
                                        ..
                                    })) = &mut e.modal
                                    {
                                        *auto ^= true;
                                    }
                                },
                            ))
                            .children(
                                [
                                    ("Querformat", Orientation::Landscape),
                                    ("Hochformat", Orientation::Portrait),
                                ]
                                .into_iter()
                                .map(|(label, mode)| {
                                    action(
                                        label,
                                        label,
                                        theme,
                                        *orientation == mode,
                                        cx,
                                        move |e, _, _| {
                                            if let Some(Modal::Form(Form {
                                                kind: FormKind::Document { orientation, .. },
                                                ..
                                            })) = &mut e.modal
                                            {
                                                *orientation = mode;
                                            }
                                        },
                                    )
                                }),
                            ),
                    );
                for (i, (name, widget)) in form.fields.iter().enumerate() {
                    if i != 0 || !auto {
                        result = result.child(field(name, widget));
                    }
                }
                "Etikett einrichten"
            }
            FormKind::Object { content, .. } => {
                result = result
                    .child(
                        row().children(
                            form.fields[..4]
                                .iter()
                                .map(|(name, widget)| field(name, widget).flex_1().min_w_0()),
                        ),
                    )
                    .children(
                        form.fields[4..]
                            .iter()
                            .map(|(name, widget)| field(name, widget)),
                    );
                if let Content::Text { bold, align, .. } = content {
                    result = result
                        .child(
                            row()
                                .child(action("Fett", "text-bold", theme, *bold, cx, |e, _, _| {
                                    if let Some(Modal::Form(Form {
                                        kind:
                                            FormKind::Object {
                                                content: Content::Text { bold, .. },
                                                ..
                                            },
                                        ..
                                    })) = &mut e.modal
                                    {
                                        *bold ^= true;
                                    }
                                }))
                                .children(
                                    [
                                        ("Linksbündig", Alignment::Left),
                                        ("Zentriert", Alignment::Center),
                                        ("Rechtsbündig", Alignment::Right),
                                    ]
                                    .into_iter()
                                    .map(|(label, value)| {
                                        action(
                                            label,
                                            label,
                                            theme,
                                            *align == value,
                                            cx,
                                            move |e, _, _| {
                                                if let Some(Modal::Form(Form {
                                                    kind:
                                                        FormKind::Object {
                                                            content: Content::Text { align, .. },
                                                            ..
                                                        },
                                                    ..
                                                })) = &mut e.modal
                                                {
                                                    *align = value;
                                                }
                                            },
                                        )
                                    }),
                                ),
                        )
                        .child(theme.small("Für einen Zeilenumbruch im Text \\n eingeben."));
                    let font_field = form.fields[5].1.clone();
                    result = result.child(theme.caption("Lokale Schriftfamilien")).child(
                        div()
                            .id("fonts-scroll")
                            .h(px(96.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .children(self.families.iter().enumerate().map(|(i, family)| {
                                let font_field = font_field.clone();
                                let family = family.clone();
                                action(
                                    family.clone(),
                                    ("font", i),
                                    theme,
                                    false,
                                    cx,
                                    move |_, window, cx| {
                                        font_field.update(cx, |input, cx| {
                                            input.set_value(family.clone(), window, cx)
                                        });
                                    },
                                )
                            })),
                    );
                }
                if let Content::Shape { filled, shape, .. } = content
                    && *shape != Shape::Line
                {
                    result = result.child(action(
                        if *filled {
                            "Schwarz gefüllt"
                        } else {
                            "Nur Kontur"
                        },
                        "filled",
                        theme,
                        *filled,
                        cx,
                        |e, _, _| {
                            if let Some(Modal::Form(Form {
                                kind:
                                    FormKind::Object {
                                        content: Content::Shape { filled, .. },
                                        ..
                                    },
                                ..
                            })) = &mut e.modal
                            {
                                *filled ^= true;
                            }
                        },
                    ));
                }
                content.title()
            }
            FormKind::Printer => {
                result = result.child(
                    row()
                        .justify_between()
                        .child(theme.caption("DRUCKERPROFILE"))
                        .child(action(
                            if self.discovering {
                                "Suche läuft …"
                            } else {
                                "Im Netzwerk suchen"
                            },
                            "discover",
                            theme,
                            false,
                            cx,
                            |e, _, _| e.discover(),
                        )),
                );
                for profile in &self.settings.profiles {
                    let ip = profile.address;
                    let active = Some(ip) == self.settings.selected;
                    let name = profile.name.clone();
                    result = result.child(
                        row()
                            .justify_between()
                            .child(
                                stack()
                                    .gap_0()
                                    .min_w_0()
                                    .child(div().truncate().child(name.clone()))
                                    .child(theme.small(format!("{ip} · TCP 9100"))),
                            )
                            .child(
                                row()
                                    .child(action(
                                        if active { "Ausgewählt" } else { "Auswählen" },
                                        format!("use:{ip}"),
                                        theme,
                                        active,
                                        cx,
                                        move |e, _, _| e.select_printer(ip, name.clone()),
                                    ))
                                    .child(action(
                                        "Entfernen",
                                        format!("del:{ip}"),
                                        theme,
                                        false,
                                        cx,
                                        move |e, _, _| {
                                            e.settings.profiles.retain(|p| p.address != ip);
                                            if e.settings.selected == Some(ip) {
                                                e.settings.selected = None;
                                            }
                                            e.save_settings();
                                        },
                                    )),
                            ),
                    );
                }
                if !self.found.is_empty() {
                    result = result
                        .child(theme.caption("IM NETZWERK GEFUNDEN"))
                        .children(self.found.iter().map(|printer| {
                            let printer = printer.clone();
                            let ip = printer.address;
                            let active = Some(ip) == self.settings.selected;
                            let detail = printer.status.map_or_else(
                                || "Bandstatus nicht verfügbar".into(),
                                |status| status.band(),
                            );
                            row()
                                .justify_between()
                                .child(
                                    stack()
                                        .min_w_0()
                                        .gap_0()
                                        .child(div().truncate().child(printer.name.clone()))
                                        .child(theme.small(format!("{ip} · {detail}"))),
                                )
                                .child(action(
                                    if active { "Ausgewählt" } else { "Auswählen" },
                                    format!("found:{ip}"),
                                    theme,
                                    active,
                                    cx,
                                    move |e, window, cx| {
                                        e.select_discovered(&printer);
                                        e.close_modal(window, cx);
                                    },
                                ))
                        }));
                }
                result = result
                    .child(theme.caption("PROFIL MANUELL SPEICHERN"))
                    .children(form.fields.iter().map(|(name, widget)| field(name, widget)));
                if let Some(ip) = self.settings.selected {
                    result = result.child(
                        row()
                            .justify_between()
                            .child(theme.small(self.printer_state(theme).0))
                            .child(action(
                                "Status abfragen",
                                "check",
                                theme,
                                false,
                                cx,
                                move |e, _, _| e.check(ip),
                            )),
                    );
                    if let Some(response) = self.statuses.get(&ip) {
                        let message = match response {
                            Ok(Some(status)) => status.check_errors().err().map(|e| e.to_string()),
                            Ok(None) => None,
                            Err(e) => Some(e.clone()),
                        };
                        if let Some(message) = message {
                            result =
                                result.child(div().text_color(rgb(theme.danger)).child(message));
                        }
                    }
                }
                "Drucker verwalten"
            }
            FormKind::Print { cut, manual_media } => {
                let printer = self
                    .settings
                    .profiles
                    .iter()
                    .find(|p| Some(p.address) == self.settings.selected)
                    .map_or_else(
                        || "Kein Drucker ausgewählt".into(),
                        |p| format!("{} · {}", p.name, p.address),
                    );
                result = result
                    .child(property("Drucker", printer, theme))
                    .child(property("Bandbreite", self.document.tape.label(), theme))
                    .child(property(
                        "Etikettenlänge",
                        format!("{} mm", format_mm(self.document.length())),
                        theme,
                    ))
                    .children(form.fields.iter().map(|(name, widget)| field(name, widget)))
                    .child(theme.caption("Schnitt"))
                    .child(
                        row()
                            .flex_wrap()
                            .children(Cut::ALL.into_iter().map(|option| {
                                action(
                                    option.label(),
                                    option.label(),
                                    theme,
                                    *cut == option,
                                    cx,
                                    move |e, _, _| {
                                        if let Some(Modal::Form(Form {
                                            kind: FormKind::Print { cut, .. },
                                            ..
                                        })) = &mut e.modal
                                        {
                                            *cut = option;
                                        }
                                    },
                                )
                            })),
                    );
                if self.settings.selected.is_none() {
                    result = result.child(action(
                        "Drucker auswählen",
                        "print-select-printer",
                        theme,
                        false,
                        cx,
                        Self::printer_form,
                    ));
                }
                result = result.child(action(
                    if *manual_media { "TZe-Band manuell bestätigt ✓" } else { "TZe-Band manuell bestätigen" },
                    "manual-media", theme, *manual_media, cx, |e, _, _| {
                        if let Some(Modal::Form(Form { kind: FormKind::Print { manual_media, .. }, .. })) = &mut e.modal {
                            *manual_media ^= true;
                        }
                    })).child(theme.small("Für RAW-Druck bei fehlendem Status. Nur mit passendem laminiertem TZe-Band verwenden."));
                result = result.children(
                    self.issues
                        .iter()
                        .cloned()
                        .map(move |issue| div().text_color(rgb(theme.danger)).child(issue)),
                );
                "Etikett drucken"
            }
            FormKind::Guides => {
                result = result
                    .children(form.fields.iter().map(|(name, widget)| field(name, widget)))
                    .child(action(
                        "Alle Hilfslinien löschen",
                        "clear-guides",
                        theme,
                        false,
                        cx,
                        |e, w, cx| {
                            let _ = e.edit(w, cx, |doc| doc.guides.clear());
                            e.close_modal(w, cx);
                        },
                    ));
                "Hilfslinien"
            }
        };
        let label = match &form.kind {
            FormKind::Print { .. } => "In Warteschlange",
            FormKind::Printer => "Profil speichern",
            FormKind::Guides => "Hinzufügen",
            _ => "Übernehmen",
        };
        (
            title,
            result.child(row().justify_end().child(action(
                label,
                "apply",
                theme,
                true,
                cx,
                Self::apply_form,
            ))),
        )
    }

    fn templates(&self, theme: Palette, cx: &Context<Self>) -> Div {
        stack()
            .gap_2()
            .children(Template::ALL.into_iter().map(|template| {
                action(
                    template.name(),
                    template.name(),
                    theme,
                    false,
                    cx,
                    move |e, w, cx| e.confirm(Change::Template(template), w, cx),
                )
            }))
            .child(
                row()
                    .flex_wrap()
                    .child(action(
                        "Eigene Vorlage öffnen",
                        "template-open",
                        theme,
                        false,
                        cx,
                        |e, window, cx| {
                            e.close_modal(window, cx);
                            if e.dirty() {
                                e.modal = Some(Modal::Confirm(Change::OpenTemplate));
                                cx.notify();
                            } else {
                                e.file_dialog(FileAction::OpenTemplate, window, cx);
                            }
                        },
                    ))
                    .child(action(
                        "Als Vorlage speichern",
                        "template-save",
                        theme,
                        false,
                        cx,
                        |e, w, cx| {
                            e.close_modal(w, cx);
                            e.file_dialog(FileAction::SaveTemplate, w, cx);
                        },
                    )),
            )
    }

    fn queue(&self, theme: Palette, cx: &Context<Self>) -> Div {
        if self.jobs.is_empty() {
            return stack().child(theme.small("Es gibt noch keine Druckaufträge."));
        }
        stack().children(self.jobs.iter().map(|job| {
            let state = match &job.phase {
                JobPhase::Queued => "Wartet".into(),
                JobPhase::Sending => {
                    format!("Druckt · {} von {} bestätigt", job.confirmed, job.copies)
                }
                JobPhase::Complete => format!("Gedruckt · {} bestätigt", job.copies),
                JobPhase::Cancelled => "Abgebrochen".into(),
                JobPhase::Unconfirmed(sent) => {
                    format!("{sent} Kopie(n) übertragen · Ausgabe am Gerät prüfen")
                }
                JobPhase::Failed(error) => error.clone(),
            };
            let title = format!("#{} · {} · {}", job.id, job.name, job.printer);
            let id = job.id;
            stack()
                .gap_1()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(rgb(theme.line))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(if matches!(job.phase, JobPhase::Failed(_)) {
                            theme.danger
                        } else {
                            theme.mute
                        }))
                        .child(state),
                )
                .children(matches!(job.phase, JobPhase::Queued).then(|| {
                    action(
                        "Abbrechen",
                        ("cancel", id),
                        theme,
                        false,
                        cx,
                        move |e, _, _| {
                            if let Some(job) = e.jobs.iter_mut().find(|job| job.id == id)
                                && job.ticket.cancel()
                            {
                                job.phase = JobPhase::Cancelled;
                            }
                        },
                    )
                }))
        }))
    }

    fn confirm_view(&self, change: Change, theme: Palette, cx: &Context<Self>) -> Div {
        let prompt = if matches!(change, Change::Quit)
            && self
                .jobs
                .iter()
                .any(|j| matches!(j.phase, JobPhase::Sending | JobPhase::Queued))
        {
            "Beim Beenden werden wartende Aufträge beendet. Prüfen Sie bereits übertragene Etiketten am Drucker."
        } else {
            "Das Etikett enthält ungespeicherte Änderungen."
        };
        stack().gap_3().child(prompt).child(
            row()
                .justify_end()
                .child(action(
                    "Zurück",
                    "confirm-back",
                    theme,
                    false,
                    cx,
                    Self::close_modal,
                ))
                .child(action(
                    "Fortfahren",
                    "confirm-yes",
                    theme,
                    true,
                    cx,
                    move |e, w, cx| e.change(change, w, cx),
                )),
        )
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        if key == "tab" && !mods.control && !mods.alt {
            if mods.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.modal.is_some() {
            if key == "escape" {
                self.close_modal(window, cx);
            } else if key == "enter" && matches!(self.modal, Some(Modal::Form(_))) {
                self.apply_form(window, cx);
            }
            return;
        }
        if mods.control {
            match key {
                "n" => self.confirm(Change::New, window, cx),
                "o" => self.confirm(Change::Open, window, cx),
                "s" => self.file_dialog(
                    if mods.shift {
                        FileAction::SaveAs
                    } else {
                        FileAction::Save
                    },
                    window,
                    cx,
                ),
                "p" => self.print_form(window, cx),
                "z" => self.history(mods.shift, window, cx),
                "y" => self.history(true, window, cx),
                "0" => {
                    self.settings.zoom = 1.;
                    self.save_settings();
                }
                "+" | "=" => self.zoom(1.25),
                "-" => self.zoom(1. / 1.25),
                _ => return,
            }
        } else {
            match key {
                "delete" => self.delete(window, cx),
                "enter" => self.object_form(window, cx),
                "escape" => self.selected = None,
                "left" | "right" | "up" | "down" => {
                    let Some(object) = self.selected_object().filter(|o| !o.locked) else {
                        return;
                    };
                    let id = object.id;
                    let step = if mods.shift { 1. } else { 0.1 };
                    if let Err(error) = self.edit(window, cx, |doc| {
                        if let Some(o) = doc.objects.iter_mut().find(|o| o.id == id) {
                            match key {
                                "left" => o.bounds.x -= step,
                                "right" => o.bounds.x += step,
                                "up" => o.bounds.y -= step,
                                _ => o.bounds.y += step,
                            }
                        }
                    }) {
                        self.report_error(error);
                    }
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
}

fn property(name: &'static str, value: impl Into<SharedString>, theme: Palette) -> Div {
    row()
        .justify_between()
        .child(theme.small(name))
        .child(div().text_size(px(12.)).truncate().child(value.into()))
}
