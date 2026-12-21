use super::*;

mod icons;
pub(super) mod menu;
use icons::Icon;
use menu::Menu;

const ACCENT: u32 = 0x1558b5;
const ACCENT_HOVER: u32 = 0x104a9a;

#[derive(Clone, Copy)]
pub(super) struct Palette {
    bg: u32,
    paper: u32,
    canvas: u32,
    pub(super) line: u32,
    text: u32,
    mute: u32,
    hover: u32,
    selected: u32,
    pub(super) accent_text: u32,
    danger: u32,
    backdrop: u32,
    pub(super) input: u32,
}

impl Palette {
    pub(super) fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x202327,
                paper: 0x272b30,
                canvas: 0x1b1e22,
                line: 0x3e444d,
                text: 0xeff1f4,
                mute: 0xaab3bf,
                hover: 0x343b43,
                selected: 0x253d58,
                accent_text: 0x9acaff,
                danger: 0xffada5,
                backdrop: 0x0b0e13a3,
                input: 0x202327,
            }
        } else {
            Self {
                bg: 0xf2f4f6,
                paper: 0xffffff,
                canvas: 0xe9ecef,
                line: 0xd7dce2,
                text: 0x222a34,
                mute: 0x526071,
                hover: 0xe9edf2,
                selected: 0xe5effd,
                accent_text: ACCENT,
                danger: 0xa32a24,
                backdrop: 0x1c263665,
                input: 0xffffff,
            }
        }
    }

    fn caption(self, title: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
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

#[derive(Clone, Copy)]
enum ButtonStyle {
    Flat,
    Primary,
    Toggle(bool),
    Radio(bool),
    Check(bool),
}

use ButtonStyle::{Check, Flat, Primary, Radio, Toggle};

fn action(
    label: impl Into<SharedString>,
    id: impl Into<ElementId>,
    theme: Palette,
    kind: ButtonStyle,
    cx: &Context<Editor>,
    callback: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Stateful<Div> {
    on_action(button(label, id, theme, kind), cx, callback)
}

fn on_action(
    button: Stateful<Div>,
    cx: &Context<Editor>,
    callback: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Stateful<Div> {
    button.on_click(cx.listener(move |editor, _, window, cx| {
        callback(editor, window, cx);
        cx.notify();
    }))
}

fn button(
    label: impl Into<SharedString>,
    id: impl Into<ElementId>,
    theme: Palette,
    kind: ButtonStyle,
) -> Stateful<Div> {
    button_base(id, theme, kind).child(label.into())
}

fn button_base(id: impl Into<ElementId>, theme: Palette, kind: ButtonStyle) -> Stateful<Div> {
    let active = matches!(kind, Toggle(true));
    let primary = matches!(kind, Primary);
    let indicator = match kind {
        Radio(checked) => Some((checked, true)),
        Check(checked) => Some((checked, false)),
        _ => None,
    };
    div()
        .id(id)
        .role(match kind {
            Radio(_) => accesskit::Role::RadioButton,
            Check(_) => accesskit::Role::CheckBox,
            _ => accesskit::Role::Button,
        })
        .when_some(
            match kind {
                Toggle(true) | Radio(true) | Check(true) => Some(accesskit::Toggled::True),
                Toggle(false) | Radio(false) | Check(false) => Some(accesskit::Toggled::False),
                _ => None,
            },
            |button, state| button.aria_toggled(state),
        )
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .justify_center()
        .items_center()
        .flex_shrink_0()
        .rounded_sm()
        .border_1()
        .border_color(rgba(0))
        .px(px(8.))
        .h(px(28.))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .when(indicator.is_some(), |button| button.justify_start().gap_2())
        .when(primary, |button| {
            button.bg(rgb(ACCENT)).text_color(rgb(0xffffff))
        })
        .when(active, |button| {
            button
                .bg(rgb(theme.selected))
                .text_color(rgb(theme.accent_text))
        })
        .hover(move |style| {
            style.bg(rgb(if primary {
                ACCENT_HOVER
            } else if active {
                theme.selected
            } else {
                theme.hover
            }))
        })
        .focus(move |style| style.border_color(rgb(theme.accent_text)))
        .children(indicator.map(|(checked, radio)| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(14.))
                .border_1()
                .border_color(rgb(if checked {
                    theme.accent_text
                } else {
                    theme.mute
                }))
                .when_else(radio, |mark| mark.rounded_full(), |mark| mark.rounded_sm())
                .children(checked.then(|| {
                    if radio {
                        div().size(px(6.)).rounded_full().bg(rgb(theme.accent_text))
                    } else {
                        div().text_color(rgb(theme.accent_text)).child("✓")
                    }
                }))
        }))
}

fn icon_button(
    icon: Icon,
    label: impl Into<SharedString>,
    id: impl Into<ElementId>,
    theme: Palette,
    kind: ButtonStyle,
) -> Stateful<Div> {
    let label = label.into();
    let color = if matches!(kind, Toggle(true)) {
        theme.accent_text
    } else {
        theme.text
    };
    with_tooltip(
        button_base(id, theme, kind)
            .size(px(32.))
            .px_0()
            .aria_label(label.clone())
            .child(icon.view(color)),
        label,
        theme,
    )
}

fn icon_action(
    icon: Icon,
    label: impl Into<SharedString>,
    id: impl Into<ElementId>,
    theme: Palette,
    kind: ButtonStyle,
    cx: &Context<Editor>,
    callback: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Stateful<Div> {
    on_action(icon_button(icon, label, id, theme, kind), cx, callback)
}

fn with_tooltip(button: Stateful<Div>, label: SharedString, theme: Palette) -> Stateful<Div> {
    button.tooltip(move |_, cx| {
        cx.new(|_| Tooltip {
            label: label.clone(),
            theme,
        })
        .into()
    })
}

struct Tooltip {
    label: SharedString,
    theme: Palette,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(self.theme.paper))
            .text_color(rgb(self.theme.text))
            .border_color(rgb(self.theme.line))
            .border_1()
            .rounded_sm()
            .px_2()
            .py_1()
            .text_size(px(12.))
            .shadow_md()
            .child(self.label.clone())
    }
}

struct LayerDrag(u64);

struct DragLabel {
    name: SharedString,
    theme: Palette,
}

impl Render for DragLabel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(self.theme.paper))
            .border_1()
            .border_color(rgb(self.theme.accent_text))
            .rounded_sm()
            .px_2()
            .py_1()
            .text_size(px(12.))
            .text_color(rgb(self.theme.text))
            .child(self.name.clone())
    }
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
            .when(cfg!(windows), |root| root.font_family("Segoe UI"))
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|editor, event: &MouseUpEvent, window, cx| {
                    editor.end_drag(Some(event.position), window, cx);
                }),
            )
            .child(body)
            .children(self.modal.as_ref().map(|modal| match modal {
                Modal::Menu { menu, origin } => {
                    self.popup(*menu, *origin, theme, cx).into_any_element()
                }
                _ => self.modal_view(modal, theme, cx).into_any_element(),
            }))
    }
}

impl Editor {
    fn top(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        row()
            .id("editor-toolbar")
            .role(accesskit::Role::Toolbar)
            .aria_label("Bearbeiten und drucken")
            .h(px(42.))
            .px_3()
            .gap_1()
            .flex_shrink_0()
            .bg(rgb(theme.paper))
            .border_b_1()
            .border_color(rgb(theme.line))
            .child(self.menu_button(Menu::File, theme, cx))
            .child(self.menu_button(Menu::Edit, theme, cx))
            .child(self.menu_button(Menu::View, theme, cx))
            .child(div().flex_1())
            .when_some(
                self.selected_object().filter(|o| !o.locked),
                |bar, object| {
                    bar.when_some(
                        match &object.content {
                            Content::Text { points, .. } => Some(*points),
                            _ => None,
                        },
                        |bar, points| {
                            bar.child(theme.small(format!("{} pt", format_mm(points))).mr_2())
                        },
                    )
                    .child(with_tooltip(
                        action("↶ 90°", "rotate-left", theme, Flat, cx, |e, w, cx| {
                            e.rotate_selected(-90., w, cx)
                        })
                        .aria_label("90° nach links drehen"),
                        "90° nach links drehen (Umschalt+R)".into(),
                        theme,
                    ))
                    .child(theme.small(format!("{}°", format_mm(object.rotation))))
                    .child(with_tooltip(
                        action("90° ↷", "rotate-right", theme, Flat, cx, |e, w, cx| {
                            e.rotate_selected(90., w, cx)
                        })
                        .aria_label("90° nach rechts drehen"),
                        "90° nach rechts drehen (R)".into(),
                        theme,
                    ))
                },
            )
            .child(
                on_action(
                    button_base("print", theme, Primary)
                        .gap_1()
                        .child(Icon::Print.view(0xffffff))
                        .child("Drucken"),
                    cx,
                    Self::print_form,
                )
                .aria_keyshortcuts("Control+P"),
            )
    }

    fn tools(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let shapes = [
            (Icon::Rectangle, "Rechteck", Shape::Rectangle),
            (Icon::Ellipse, "Ellipse", Shape::Ellipse),
            (Icon::Line, "Linie", Shape::Line),
        ];
        let symbols = [
            (Icon::Arrow, Symbol::Arrow),
            (Icon::Warning, Symbol::Warning),
            (Icon::Check, Symbol::Check),
            (Icon::Star, Symbol::Star),
        ];
        stack()
            .gap_0()
            .w(px(156.))
            .flex_shrink_0()
            .px_2()
            .py_3()
            .bg(rgb(theme.paper))
            .border_r_1()
            .border_color(rgb(theme.line))
            .id("tools-scroll")
            .overflow_y_scroll()
            .child(theme.caption("Einfügen").px_1().pb_2())
            .child(
                row()
                    .gap(px(2.))
                    .id("insert-toolbar")
                    .role(accesskit::Role::Toolbar)
                    .aria_label("Einfügen")
                    .child(self.insert_tool(
                        Icon::Text,
                        "Text",
                        Content::text("Text", 12.),
                        theme,
                        cx,
                    ))
                    .child(icon_action(
                        Icon::Image,
                        "Bild öffnen",
                        "import-image",
                        theme,
                        Flat,
                        cx,
                        |e, w, cx| e.file_dialog(FileAction::Import, w, cx),
                    ))
                    .child(self.insert_tool(
                        Icon::Barcode,
                        "Barcode (Code 128)",
                        Content::Barcode("ABC-123".into()),
                        theme,
                        cx,
                    ))
                    .child(self.insert_tool(
                        Icon::Qr,
                        "QR-Code",
                        Content::Qr("Bandwerk".into()),
                        theme,
                        cx,
                    )),
            )
            .child(
                stack()
                    .gap_0()
                    .mt_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(theme.line))
                    .child(
                        action(
                            "Formen & Symbole",
                            "more-tools",
                            theme,
                            Flat,
                            cx,
                            |e, _, _| {
                                e.show_more_tools ^= true;
                            },
                        )
                        .role(accesskit::Role::DisclosureTriangle)
                        .aria_label("Formen und Symbole")
                        .aria_expanded(self.show_more_tools)
                        .justify_between()
                        .px_1()
                        .gap_1()
                        .child(
                            if self.show_more_tools {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            }
                            .view(theme.mute),
                        ),
                    )
                    .when(self.show_more_tools, |tools| {
                        tools
                            .child(row().gap(px(2.)).children(shapes.into_iter().map(
                                |(icon, name, shape)| {
                                    self.insert_tool(
                                        icon,
                                        name,
                                        Content::Shape {
                                            shape,
                                            stroke_mm: 0.3,
                                            filled: false,
                                        },
                                        theme,
                                        cx,
                                    )
                                },
                            )))
                            .child(row().gap(px(2.)).children(symbols.into_iter().map(
                                |(icon, symbol)| {
                                    self.insert_tool(
                                        icon,
                                        symbol.name(),
                                        Content::Symbol(symbol),
                                        theme,
                                        cx,
                                    )
                                },
                            )))
                    }),
            )
    }

    fn insert_tool(
        &self,
        icon: Icon,
        label: &'static str,
        content: Content,
        theme: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let insertion = content.clone();
        icon_action(
            icon,
            label,
            label,
            theme,
            Flat,
            cx,
            move |editor, window, cx| {
                editor.insert(insertion.clone(), window, cx);
            },
        )
        .cursor(CursorStyle::OpenHand)
        .aria_description("Klicken zum Einfügen oder auf das Etikett ziehen")
        .on_drag(content, move |_, _, _, cx| {
            cx.new(|_| DragLabel {
                name: label.into(),
                theme,
            })
        })
    }

    fn workspace(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        // Keep the paper origin still under the pointer until the drag finishes.
        let (w, h) = self
            .drag
            .as_ref()
            .map_or(&self.document, |drag| &drag.before)
            .size_mm();
        let scale = self.scale();
        let mut viewport = div().id("canvas-scroll").overflow_scroll();
        viewport.style().allow_concurrent_scroll = Some(true);
        stack()
            .gap_0()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(theme.canvas))
            .child(
                viewport
                    .flex_1()
                    .min_h_0()
                    .track_scroll(&self.viewport.scroll)
                    .capture_pinch(cx.listener(Self::pinch_canvas))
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
                            .flex_shrink_0()
                            .w(px(w * scale + 2. * CANVAS_PADDING))
                            .h(px(h * scale + 2. * CANVAS_PADDING))
                            .min_w_full()
                            .min_h_full()
                            .p(px(CANVAS_PADDING))
                            .on_scroll(cx.listener(Self::scroll_canvas))
                            .justify_center()
                            .items_center()
                            .child(
                                div()
                                    .w(px(w * scale))
                                    .h(px(h * scale))
                                    .flex_shrink_0()
                                    .child(self.canvas(theme, cx)),
                            ),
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
        let paper_bounds = Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
        let drop_bounds = paper_bounds.clone();
        let selection_bounds = paper_bounds.clone();
        let mut paper = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .bg(rgb(0xffffff))
            .shadow_sm()
            .children(self.preview.as_ref().map(|data| {
                img(data.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Fill)
            }));
        paper = paper.child(
            canvas(
                move |bounds, _, _| paper_bounds.set(Some(bounds)),
                |_, (), _, _| {},
            )
            .absolute()
            .size_full(),
        );
        let printable = self.document.printable();
        paper = paper.child(
            outline(printable, scale)
                .border_dashed()
                .border_color(rgba(0x52607195)),
        );
        if self.settings.grid {
            let step = if scale >= 6. { 1 } else { 5 };
            paper = paper
                .children(
                    (step..width_mm as usize)
                        .step_by(step)
                        .map(|mm| guide_line(mm as f32 * scale, true, 0x52607126)),
                )
                .children(
                    (step..height_mm as usize)
                        .step_by(step)
                        .map(|mm| guide_line(mm as f32 * scale, false, 0x52607126)),
                );
        }
        for guide in &self.document.guides {
            let (at, vertical) = match guide {
                Guide::Vertical(v) => (*v, true),
                Guide::Horizontal(v) => (*v, false),
            };
            paper = paper.child(guide_line(at * scale, vertical, 0x157585c0));
        }
        let hover_bounds = selection_bounds.clone();
        paper = paper
            .when(self.viewport.over_movable_object, |p| {
                p.cursor(CursorStyle::OpenHand)
            })
            .on_mouse_move(cx.listener(move |editor, event: &MouseMoveEvent, _, cx| {
                let Some(bounds) = hover_bounds.get() else {
                    return;
                };
                let movable = editor
                    .paper_object(event.position - bounds.origin)
                    .is_some_and(|o| !o.locked);
                if editor.viewport.over_movable_object != movable {
                    editor.viewport.over_movable_object = movable;
                    cx.notify();
                }
            }));
        for button in [MouseButton::Left, MouseButton::Right] {
            let bounds = selection_bounds.clone();
            paper = paper.on_mouse_down(
                button,
                cx.listener(move |editor, event: &MouseDownEvent, window, cx| {
                    let Some(bounds) = bounds.get() else { return };
                    let Some(object) = editor.paper_object(event.position - bounds.origin) else {
                        return;
                    };
                    let id = object.id;
                    if button == MouseButton::Left {
                        editor.start_drag(
                            DragTarget::Object {
                                id,
                                mode: DragMode::Move,
                            },
                            event,
                            window,
                            cx,
                        );
                    } else {
                        cx.stop_propagation();
                        editor.show_menu(Menu::Object(id), event.position, window, cx);
                    }
                }),
            );
        }
        let mut sheet = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .child(ruler(width_mm, scale, true, theme))
            .child(ruler(height_mm, scale, false, theme))
            .child(
                paper
                    .id("label-paper")
                    .drag_over::<Content>(|style, _, _, _| style.shadow_lg())
                    .on_drop::<Content>(cx.listener(
                        move |editor, content: &Content, window, cx| {
                            if editor.modal.is_none()
                                && let Some(bounds) = drop_bounds.get()
                            {
                                let local = window.mouse_position() - bounds.origin;
                                editor.insert_at(
                                    content.clone(),
                                    Some(point(
                                        f32::from(local.x) / scale,
                                        f32::from(local.y) / scale,
                                    )),
                                    window,
                                    cx,
                                );
                            }
                        },
                    )),
            );
        let landscape = self.document.orientation == Orientation::Landscape;
        let grip = div()
            .id("label-length")
            .aria_label("Etikettenlänge ändern")
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .when_else(
                landscape,
                |g| {
                    g.left(px(width - 3.))
                        .top_0()
                        .h_full()
                        .w(px(20.))
                        .cursor(CursorStyle::ResizeLeftRight)
                },
                |g| {
                    g.top(px(height - 3.))
                        .left_0()
                        .w_full()
                        .h(px(20.))
                        .cursor(CursorStyle::ResizeUpDown)
                },
            )
            .child(div().rounded_full().bg(rgb(theme.accent_text)).when_else(
                landscape,
                |g| g.w(px(4.)).h(px(height.min(32.))),
                |g| g.h(px(4.)).w(px(width.min(32.))),
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|e, event, w, cx| {
                    e.start_drag(DragTarget::Length, event, w, cx);
                }),
            );
        sheet = sheet.child(with_tooltip(
            grip,
            "Ziehen, um die Etikettenlänge einzustellen".into(),
            theme,
        ));
        let Some(object) = self.selected_object().filter(|o| !o.hidden) else {
            return sheet;
        };
        let id = object.id;
        let transform = object.transform();
        let to_pixels = |(x, y)| point(px(x * scale), px(y * scale));
        let corners = transform.corners(object.bounds).map(to_pixels);
        let center = to_pixels(object.bounds.center());
        let top = (corners[0] + corners[1]) * 0.5;
        let (dx, dy) = transform.vector(0., -23.);
        let knob = top + point(px(dx), px(dy));
        let locked = object.locked;
        sheet = sheet.child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let mut path = PathBuilder::stroke(px(1.));
                    path.move_to(bounds.origin + corners[0]);
                    for corner in &corners[1..] {
                        path.line_to(bounds.origin + *corner);
                    }
                    path.close();
                    if !locked {
                        path.move_to(bounds.origin + top);
                        path.line_to(bounds.origin + knob);
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgb(ACCENT));
                    }
                },
            )
            .absolute()
            .inset_0(),
        );
        if locked {
            return sheet;
        }
        let handle = |p: Point<Pixels>| {
            div()
                .absolute()
                .left(p.x - px(9.))
                .top(p.y - px(9.))
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
        };
        let grips = ResizeCorner::for_content(&object.content);
        for &corner in grips {
            let position = corners[corner as usize];
            let resize_cursor = if (position.x > center.x) == (position.y > center.y) {
                CursorStyle::ResizeUpLeftDownRight
            } else {
                CursorStyle::ResizeUpRightDownLeft
            };
            let bounds = selection_bounds.clone();
            sheet = sheet.child(
                handle(position)
                    .cursor(resize_cursor)
                    .child(
                        div()
                            .size(px(8.))
                            .border_1()
                            .border_color(rgb(0xffffff))
                            .bg(rgb(ACCENT)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |e, event: &MouseDownEvent, w, cx| {
                            // At low zoom the hit areas can overlap. Use the closest visible grip.
                            let Some(bounds) = bounds.get() else { return };
                            let pointer = event.position - bounds.origin;
                            let distance = |c: &ResizeCorner| {
                                let delta = corners[*c as usize] - pointer;
                                f32::from(delta.x).hypot(f32::from(delta.y))
                            };
                            let corner = grips
                                .iter()
                                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
                                .copied()
                                .unwrap_or(corner);
                            e.start_drag(
                                DragTarget::Object {
                                    id,
                                    mode: DragMode::Resize(corner),
                                },
                                event,
                                w,
                                cx,
                            )
                        }),
                    ),
            );
        }
        sheet.child(with_tooltip(
            handle(knob)
                .id("object-rotation")
                .cursor(CursorStyle::Crosshair)
                .aria_label("Element drehen")
                .child(
                    div()
                        .size(px(12.))
                        .rounded_full()
                        .border_2()
                        .border_color(rgb(ACCENT))
                        .bg(rgb(0xffffff)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |e, event, w, cx| {
                        if let Some(bounds) = selection_bounds.get() {
                            let center = bounds.origin + center;
                            e.start_drag(
                                DragTarget::Object {
                                    id,
                                    mode: DragMode::Rotate { center },
                                },
                                event,
                                w,
                                cx,
                            );
                        }
                    }),
                ),
            "Drehen · Umschalt für 15°-Schritte".into(),
            theme,
        ))
    }

    fn paper_object(&self, local: Point<Pixels>) -> Option<&Object> {
        let scale = self.scale();
        self.document.object_at(
            f32::from(local.x) / scale,
            f32::from(local.y) / scale,
            1.5 / scale,
        )
    }
}

fn ruler(length: f32, scale: f32, horizontal: bool, theme: Palette) -> Div {
    let labels = if scale >= 6. { 10 } else { 20 };
    let step = if scale >= 6. { 1 } else { 5 };
    div()
        .absolute()
        .border_color(rgb(theme.line))
        .when_else(
            horizontal,
            |r| r.left_0().right_0().top(px(-24.)).h(px(19.)).border_b_1(),
            |r| r.top_0().bottom_0().left(px(-30.)).w(px(25.)).border_r_1(),
        )
        .children((0..=length as usize).step_by(step).map(|mm| {
            let at = px(mm as f32 * scale);
            let major = mm % labels == 0;
            let tick = px(if major { 7. } else { 3. });
            div()
                .absolute()
                .text_size(px(10.))
                .text_color(rgb(theme.mute))
                .when_else(
                    horizontal,
                    |r| r.left(at).bottom_0().h_full().pl_1(),
                    |r| r.top(at).right_0().w_full(),
                )
                .child(
                    div()
                        .absolute()
                        .bg(rgb(if major { theme.mute } else { theme.line }))
                        .when_else(
                            horizontal,
                            |r| r.bottom_0().left_0().h(tick).w(px(1.)),
                            |r| r.right_0().top_0().w(tick).h(px(1.)),
                        ),
                )
                .children(major.then(|| {
                    div()
                        .when(!horizontal, |label| label.absolute().top(px(-7.)))
                        .child(mm.to_string())
                }))
        }))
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
        let dimensions = self.label_dimensions();
        let details = stack()
            .px_3()
            .py_2()
            .gap_0()
            .border_b_1()
            .border_color(rgb(theme.line))
            .child(
                row()
                    .justify_between()
                    .child(theme.caption("Etikett"))
                    .child(icon_action(
                        Icon::Sliders,
                        "Etikett einrichten",
                        "document-settings",
                        theme,
                        Flat,
                        cx,
                        Self::document_form,
                    )),
            )
            .child(theme.small(dimensions))
            .children(self.band_mismatch(theme, cx));
        let layer_header = row()
            .h(px(32.))
            .gap_0()
            .child(theme.caption("Ebenen").flex_1())
            .when_some(self.selected_object(), |header, object| {
                header
                    .children((!object.locked).then(|| {
                        icon_action(
                            Icon::Edit,
                            "Eigenschaften",
                            "selected-properties",
                            theme,
                            Flat,
                            cx,
                            Self::object_form,
                        )
                    }))
                    .child(self.menu_button(Menu::Object(object.id), theme, cx))
            });
        let mut layers = stack().gap_0().px_3().pb_3().pt_1().child(layer_header);
        if doc.objects.is_empty() {
            layers = layers.child(theme.small("Keine Ebenen"));
        }
        for object in doc.objects.iter().rev() {
            let name: SharedString = object.content.name().into();
            let drag_name = name.clone();
            let id = object.id;
            let selected = Some(id) == self.selected;
            let state = match (object.hidden, object.locked) {
                (true, true) => Some("Ausgeblendet, gesperrt"),
                (true, false) => Some("Ausgeblendet"),
                (false, true) => Some("Gesperrt"),
                (false, false) => None,
            };
            let layer = row()
                .id(("layer", id))
                .role(accesskit::Role::Button)
                .aria_label(name.clone())
                .aria_toggled(if selected {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                })
                .focusable()
                .tab_stop(true)
                .h(px(28.))
                .px_2()
                .border_l_2()
                .border_color(if selected {
                    rgb(theme.accent_text)
                } else {
                    rgba(0)
                })
                .when(selected, |row| row.bg(rgb(theme.selected)))
                .hover(move |style| {
                    style.bg(rgb(if selected {
                        theme.selected
                    } else {
                        theme.hover
                    }))
                })
                .focus(move |style| style.border_color(rgb(theme.accent_text)))
                .cursor(CursorStyle::OpenHand)
                .aria_description(match state {
                    Some(state) => format!(
                        "{state}. Zum Umsortieren ziehen. Rechtsklick öffnet Objektaktionen."
                    ),
                    None => "Zum Umsortieren ziehen. Rechtsklick öffnet Objektaktionen.".into(),
                })
                .child(Icon::for_content(&object.content).view(if selected {
                    theme.accent_text
                } else {
                    theme.mute
                }))
                .child(div().min_w_0().flex_1().truncate().child(name))
                .children(object.hidden.then(|| Icon::Hidden.view(theme.mute)))
                .children(object.locked.then(|| Icon::Lock.view(theme.mute)))
                .on_click(cx.listener(move |e, event: &ClickEvent, window, cx| {
                    e.selected = Some(id);
                    if event.click_count() == 2 || event.is_keyboard() {
                        e.object_form(window, cx);
                    }
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |e, event: &MouseDownEvent, window, cx| {
                        e.show_menu(Menu::Object(id), event.position, window, cx);
                    }),
                )
                .on_drag(LayerDrag(id), move |_, _, _, cx| {
                    cx.new(|_| DragLabel {
                        name: drag_name.clone(),
                        theme,
                    })
                })
                .drag_over::<LayerDrag>(move |style, moved, _, _| {
                    if moved.0 == id {
                        style
                    } else {
                        style.bg(rgb(theme.selected))
                    }
                })
                .on_drop::<LayerDrag>(cx.listener(move |e, moved: &LayerDrag, window, cx| {
                    e.drop_layer(moved.0, id, window, cx);
                }));
            layers = layers.child(match state {
                Some(state) => with_tooltip(layer, state.into(), theme),
                None => layer,
            });
        }
        stack()
            .gap_0()
            .id("inspector-scroll")
            .min_h_0()
            .w(px(222.))
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(theme.paper))
            .border_l_1()
            .border_color(rgb(theme.line))
            .child(details)
            .child(layers)
    }

    fn label_dimensions(&self) -> String {
        let tape = self.document.tape.label().trim_end_matches(" mm");
        let length = format_mm(self.document.length());
        let (width, height) = match self.document.orientation {
            Orientation::Landscape => (length.as_str(), tape),
            Orientation::Portrait => (tape, length.as_str()),
        };
        format!("{width} × {height} mm")
    }

    fn band_mismatch(&self, theme: Palette, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let tape = self
            .detected_tape()
            .filter(|tape| *tape != self.document.tape)?;
        Some(
            action(
                format!("Auf {} umstellen", tape.label()),
                "use-detected-tape",
                theme,
                Flat,
                cx,
                Self::use_detected_tape,
            )
            .justify_start()
            .text_color(rgb(theme.accent_text))
            .aria_description(
                "Eingelegte Bandbreite übernehmen. Objektmaße und Positionen bleiben erhalten.",
            ),
        )
    }

    fn footer(&self, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let zoom = (self.settings.zoom * 100.).round();
        let (state, color) = self.printer_state(theme);
        let pending = self
            .jobs
            .iter()
            .filter(|j| matches!(j.phase, JobPhase::Queued | JobPhase::Sending))
            .count();
        row()
            .gap_3()
            .px_3()
            .h(px(32.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(theme.line))
            .bg(rgb(theme.paper))
            .child(
                action(state, "printers", theme, Flat, cx, Self::printer_form)
                    .max_w(px(315.))
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(color))
                    .aria_description("Drucker und eingelegtes Band verwalten"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(rgb(if self.error { theme.danger } else { theme.mute }))
                    .children((!self.message.is_empty()).then(|| self.message.clone())),
            )
            .child(
                action(
                    format!("{zoom:.0} %"),
                    "zoom-reset",
                    theme,
                    Flat,
                    cx,
                    |e, _, cx| {
                        e.reset_zoom(cx);
                    },
                )
                .aria_label(format!("{zoom:.0} Prozent. Zoom zurücksetzen")),
            )
            .child(
                icon_action(
                    Icon::Queue,
                    if pending > 0 {
                        format!("Druckwarteschlange ({pending})")
                    } else {
                        "Druckwarteschlange".into()
                    },
                    "queue",
                    theme,
                    Flat,
                    cx,
                    |e, w, cx| e.open_modal(Modal::Queue, w, cx),
                )
                .h(px(28.))
                .when(pending > 0, |button| {
                    button.w_auto().px_2().gap_1().child(pending.to_string())
                }),
            )
    }

    fn printer_state(&self, theme: Palette) -> (String, u32) {
        if self.search.running() {
            return ("Druckersuche läuft …".into(), theme.accent_text);
        }
        let Some(address) = self.settings.selected else {
            return match &self.search {
                PrinterSearch::Complete(found) if found.is_empty() => {
                    ("Kein PT-P900W gefunden".into(), theme.mute)
                }
                PrinterSearch::Failed(_) => ("Druckersuche fehlgeschlagen".into(), theme.danger),
                _ => ("Drucker auswählen".into(), theme.mute),
            };
        };
        if self.pending_status == Some(address) && self.selected_status().is_none() {
            return ("Druckerstatus wird abgefragt …".into(), theme.accent_text);
        }
        match self.statuses.get(&address) {
            Some(Ok(Some(status))) if status.width == 0 => {
                ("Drucker · Kein Band eingelegt".into(), theme.danger)
            }
            Some(Ok(Some(status))) if status.check_errors().is_err() => {
                ("Drucker meldet Gerätefehler".into(), theme.danger)
            }
            Some(Ok(Some(status))) if !status.ready() => {
                ("Drucker beschäftigt".into(), theme.accent_text)
            }
            Some(Ok(Some(status))) => (format!("Drucker · {}", status.band()), theme.text),
            Some(Ok(None)) => (
                "Verbunden · Bandstatus nicht verfügbar".into(),
                theme.accent_text,
            ),
            Some(Err(_)) => ("Drucker nicht erreichbar".into(), theme.danger),
            None => ("Drucker ausgewählt · Status unbekannt".into(), theme.mute),
        }
    }

    fn modal_view(&self, modal: &Modal, theme: Palette, cx: &Context<Self>) -> impl IntoElement {
        let printing = matches!(
            modal,
            Modal::Form(Form {
                kind: FormKind::Print { .. },
                ..
            })
        );
        let waiting_for_printer =
            printing && self.settings.selected.is_none() && self.search.running();
        let (title, content, submit) = match modal {
            Modal::Form(form) => {
                let (title, content, submit) = self.form_view(form, theme, cx);
                (title, content, Some(submit))
            }
            Modal::Templates => ("Vorlagen", self.templates(theme, cx), None),
            Modal::Queue => ("Druckwarteschlange", self.queue(theme, cx), None),
            Modal::Menu { .. } => unreachable!("Menüs werden separat gerendert"),
            Modal::Confirm(change) => (
                "Änderungen verwerfen?",
                self.confirm_view(*change, theme, cx),
                None,
            ),
        };
        let width = match modal {
            Modal::Form(Form {
                kind: FormKind::Print { .. },
                ..
            })
            | Modal::Confirm(_) => 424.,
            _ => 535.,
        };
        div()
            .absolute()
            .inset_0()
            .bg(rgba(theme.backdrop))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .child(
                stack()
                    .gap_0()
                    .id("editor-dialog")
                    .role(accesskit::Role::Dialog)
                    .aria_label(title)
                    .track_focus(&self.dialog_focus)
                    .tab_group()
                    .w(px(width))
                    .max_h(relative(0.9))
                    .min_h_0()
                    .rounded_sm()
                    .border_1()
                    .border_color(rgb(theme.line))
                    .bg(rgb(theme.paper))
                    .shadow_md()
                    .child(
                        row()
                            .justify_between()
                            .px_4()
                            .h(px(44.))
                            .flex_shrink_0()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .children(matches!(modal, Modal::Templates | Modal::Queue).then(
                                || {
                                    icon_action(
                                        Icon::Close,
                                        "Schließen",
                                        "modal-close",
                                        theme,
                                        Flat,
                                        cx,
                                        Self::close_modal,
                                    )
                                },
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
                    )
                    .children(submit.map(|label| {
                        row()
                            .flex_shrink_0()
                            .justify_end()
                            .border_t_1()
                            .border_color(rgb(theme.line))
                            .px_4()
                            .py_2()
                            .child(action(
                                "Abbrechen",
                                "modal-cancel",
                                theme,
                                Flat,
                                cx,
                                Self::close_modal,
                            ))
                            // Keep Cancel away from the position of the emerging Print button.
                            .when(printing, |row| row.child(div().flex_1()))
                            .when(!waiting_for_printer, |row| {
                                row.child(
                                    action(label, "apply", theme, Primary, cx, Self::apply_form)
                                        .aria_keyshortcuts("Control+Enter"),
                                )
                            })
                    })),
            )
    }

    fn form_view(
        &self,
        form: &Form,
        theme: Palette,
        cx: &Context<Self>,
    ) -> (&'static str, Div, &'static str) {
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
                                    Toggle(width == *tape),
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
                                Toggle(*auto),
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
                                        Toggle(*orientation == mode),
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
            FormKind::Object {
                content,
                show_fonts,
                ..
            } => {
                let (dimensions, content_fields) = form.fields.split_at(geometry_fields(content));
                let geometry = row().children(
                    dimensions
                        .iter()
                        .map(|(name, widget)| field(name, widget).flex_1().min_w_0()),
                );
                if let Content::Text {
                    bold,
                    italic,
                    align,
                    ..
                } = content
                {
                    let [(_, text), (font_label, font), (size_label, size)] = content_fields else {
                        unreachable!("Textobjekte haben Text, Schriftfamilie und Schriftgröße");
                    };
                    result = result.child(text.clone()).child(
                        row()
                            .items_end()
                            .child(
                                row()
                                    .items_end()
                                    .gap_1()
                                    .flex_1()
                                    .min_w_0()
                                    .child(field(font_label, font).min_w_0().flex_1())
                                    .child(
                                        icon_action(
                                            Icon::ChevronDown,
                                            "Schriften",
                                            "font-list",
                                            theme,
                                            Flat,
                                            cx,
                                            |e, _, _| {
                                                if let Some(Modal::Form(Form {
                                                    kind: FormKind::Object { show_fonts, .. },
                                                    ..
                                                })) = &mut e.modal
                                                {
                                                    *show_fonts ^= true;
                                                }
                                            },
                                        )
                                        .role(accesskit::Role::DisclosureTriangle)
                                        .aria_expanded(*show_fonts),
                                    ),
                            )
                            .child(field(size_label, size).w(px(82.)))
                            .child(
                                row()
                                    .gap_0()
                                    .id("text-formatting")
                                    .role(accesskit::Role::Toolbar)
                                    .aria_label("Textformatierung")
                                    .child(icon_action(
                                        Icon::Bold,
                                        "Fett",
                                        "text-bold",
                                        theme,
                                        Toggle(*bold),
                                        cx,
                                        |e, _, _| e.update_text_style(|bold, _, _| *bold ^= true),
                                    ))
                                    .child(icon_action(
                                        Icon::Italic,
                                        "Kursiv",
                                        "text-italic",
                                        theme,
                                        Toggle(*italic),
                                        cx,
                                        |e, _, _| {
                                            e.update_text_style(|_, italic, _| *italic ^= true)
                                        },
                                    ))
                                    .child(div().mx_1().w(px(1.)).h(px(18.)).bg(rgb(theme.line)))
                                    .children(
                                        [
                                            (Icon::AlignLeft, "Linksbündig", Alignment::Left),
                                            (Icon::AlignCenter, "Zentriert", Alignment::Center),
                                            (Icon::AlignRight, "Rechtsbündig", Alignment::Right),
                                        ]
                                        .into_iter()
                                        .map(
                                            |(icon, label, value)| {
                                                icon_action(
                                                    icon,
                                                    label,
                                                    label,
                                                    theme,
                                                    Toggle(*align == value),
                                                    cx,
                                                    move |e, _, _| {
                                                        e.update_text_style(|_, _, align| {
                                                            *align = value
                                                        })
                                                    },
                                                )
                                            },
                                        ),
                                    ),
                            ),
                    );
                    if *show_fonts {
                        let font = font.clone();
                        let selected = font.read(cx).value();
                        result = result.child(
                            stack()
                                .id("fonts-scroll")
                                .gap_0()
                                .h(px(108.))
                                .overflow_y_scroll()
                                .border_1()
                                .border_color(rgb(theme.line))
                                .children(self.families.iter().enumerate().map(|(i, family)| {
                                    let font = font.clone();
                                    let family = family.clone();
                                    let active = family.eq_ignore_ascii_case(selected.trim());
                                    action(
                                        family.clone(),
                                        ("font", i),
                                        theme,
                                        Toggle(active),
                                        cx,
                                        move |e, window, cx| {
                                            font.update(cx, |input, cx| {
                                                input.set_value(family.clone(), window, cx);
                                            });
                                            window.focus(&font.focus_handle(cx), cx);
                                            if let Some(Modal::Form(Form {
                                                kind: FormKind::Object { show_fonts, .. },
                                                ..
                                            })) = &mut e.modal
                                            {
                                                *show_fonts = false;
                                            }
                                        },
                                    )
                                    .justify_start()
                                })),
                        );
                    }
                } else {
                    result = result.children(
                        content_fields
                            .iter()
                            .map(|(name, widget)| field(name, widget)),
                    );
                }
                if let Content::Shape {
                    filled,
                    shape: Shape::Ellipse,
                    ..
                } = content
                {
                    result = result.child(action(
                        if *filled {
                            "Schwarz gefüllt"
                        } else {
                            "Nur Kontur"
                        },
                        "filled",
                        theme,
                        Toggle(*filled),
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
                result = result.child(geometry.pt_3().border_t_1().border_color(rgb(theme.line)));
                if matches!(content, Content::Text { .. }) {
                    "Text bearbeiten"
                } else {
                    content.title()
                }
            }
            FormKind::Printer => {
                result = result.child(
                    row()
                        .justify_between()
                        .child(theme.caption("Gespeicherte Drucker"))
                        .child(action(
                            if self.search.running() {
                                "Suche läuft …"
                            } else {
                                "Im Netzwerk suchen"
                            },
                            "discover",
                            theme,
                            Flat,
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
                                    .child(theme.small(ip.to_string())),
                            )
                            .child(
                                row()
                                    .child(action(
                                        if active { "Ausgewählt" } else { "Auswählen" },
                                        format!("use:{ip}"),
                                        theme,
                                        Toggle(active),
                                        cx,
                                        move |e, _, _| e.select_printer(ip, name.clone()),
                                    ))
                                    .child(action(
                                        "Entfernen",
                                        format!("del:{ip}"),
                                        theme,
                                        Flat,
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
                let unsaved = self.search.found().iter().filter(|printer| {
                    !self
                        .settings
                        .profiles
                        .iter()
                        .any(|profile| profile.address == printer.address)
                });
                if unsaved.clone().next().is_some() {
                    result = result
                        .child(theme.caption("Weitere Drucker im Netzwerk"))
                        .children(unsaved.map(|printer| {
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
                                    Flat,
                                    cx,
                                    move |e, window, cx| {
                                        e.select_discovered(&printer);
                                        e.close_modal(window, cx);
                                    },
                                ))
                        }));
                }
                result = result
                    .child(theme.caption("Drucker manuell hinzufügen"))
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
                                Flat,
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
                let profile = self
                    .settings
                    .profiles
                    .iter()
                    .find(|p| Some(p.address) == self.settings.selected);
                let mut summary = stack().gap_1();
                if let Some(profile) = profile {
                    summary = summary.child(theme.caption(profile.name.clone()).truncate());
                } else {
                    summary = match &self.search {
                        PrinterSearch::Searching => summary.child(
                            theme.caption("PT-P900W wird im Netzwerk gesucht …").text_color(rgb(theme.accent_text))
                        ),
                        PrinterSearch::Complete(found) if found.is_empty() => summary.child(
                            theme.small("Kein PT-P900W gefunden. Prüfen Sie, ob der Drucker eingeschaltet und im selben Netzwerk ist.")
                        ),
                        PrinterSearch::Complete(found) => summary
                            .child(theme.caption("Drucker für diesen Auftrag auswählen"))
                            .children(found.iter().cloned().map(|printer| {
                                action(
                                    format!("{} · {}", printer.name, printer.address),
                                    format!("print-use:{}", printer.address),
                                    theme, Flat, cx,
                                    move |e, _, _| e.select_discovered(&printer),
                                ).justify_start().truncate()
                            })),
                        PrinterSearch::Failed(error) => summary.child(theme.small(error.clone()).text_color(rgb(theme.danger))),
                        PrinterSearch::Idle => summary,
                    };
                    summary = summary.child(
                        action(
                            "Drucker verwalten",
                            "print-select-printer",
                            theme,
                            Flat,
                            cx,
                            Self::printer_form,
                        )
                        .justify_start(),
                    );
                }
                summary = summary.child(theme.small(self.label_dimensions()));
                if let Some(tape) = self
                    .detected_tape()
                    .filter(|tape| *tape != self.document.tape)
                {
                    summary = summary.child(
                        row()
                            .justify_between()
                            .child(
                                theme
                                    .small(format!(
                                        "{}-mm-Band eingelegt",
                                        tape.label().trim_end_matches(" mm")
                                    ))
                                    .text_color(rgb(theme.danger)),
                            )
                            .children(self.band_mismatch(theme, cx)),
                    );
                } else if profile.is_some() && self.detected_tape().is_none() {
                    let (status, color) = self.printer_state(theme);
                    summary = summary.child(theme.small(status).text_color(rgb(color)));
                }
                result = result
                    .child(summary.pb_2().border_b_1().border_color(rgb(theme.line)))
                    .children(form.fields.iter().map(|(name, widget)| {
                        row()
                            .gap_3()
                            .child(theme.caption(*name))
                            .child(div().w(px(72.)).child(widget.clone()))
                    }))
                    .child(
                        stack()
                            .gap_0()
                            .id("print-cut")
                            .role(accesskit::Role::RadioGroup)
                            .aria_label("Schnitt")
                            .child(theme.caption("Schnitt").pb_1())
                            .children(Cut::ALL.into_iter().map(|option| {
                                action(
                                    option.label(),
                                    option.label(),
                                    theme,
                                    Radio(*cut == option),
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
                    )
                    .children(
                        (self.settings.selected.is_some() && self.selected_status().is_none())
                            .then(|| {
                                stack()
                                    .gap_0()
                                    .pt_2()
                                    .border_t_1()
                                    .border_color(rgb(theme.line))
                                    .child(action(
                                        "Passendes laminiertes TZe-Band eingelegt",
                                        "manual-media",
                                        theme,
                                        Check(*manual_media),
                                        cx,
                                        |e, _, _| {
                                            if let Some(Modal::Form(Form {
                                                kind: FormKind::Print { manual_media, .. },
                                                ..
                                            })) = &mut e.modal
                                            {
                                                *manual_media ^= true;
                                            }
                                        },
                                    ))
                                    .child(
                                        theme
                                            .small("Nur ohne Rückmeldung zum Band erforderlich.")
                                            .pl(px(30.)),
                                    )
                            }),
                    );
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
                        Flat,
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
            FormKind::Print { .. } if self.settings.selected.is_none() => "Erneut suchen",
            FormKind::Print { .. } => "Drucken",
            FormKind::Printer => "Profil speichern",
            FormKind::Guides => "Hinzufügen",
            _ => "Übernehmen",
        };
        (title, result, label)
    }

    fn update_text_style(&mut self, update: impl FnOnce(&mut bool, &mut bool, &mut Alignment)) {
        if let Some(Modal::Form(Form {
            kind:
                FormKind::Object {
                    content:
                        Content::Text {
                            bold,
                            italic,
                            align,
                            ..
                        },
                    ..
                },
            ..
        })) = &mut self.modal
        {
            update(bold, italic, align);
        }
    }

    fn templates(&self, theme: Palette, cx: &Context<Self>) -> Div {
        stack()
            .gap_1()
            .children(Template::ALL.into_iter().map(|template| {
                action(
                    template.name(),
                    template.name(),
                    theme,
                    Flat,
                    cx,
                    move |e, w, cx| e.confirm(Change::Template(template), w, cx),
                )
                .justify_start()
            }))
            .child(
                row()
                    .flex_wrap()
                    .border_t_1()
                    .border_color(rgb(theme.line))
                    .pt_2()
                    .child(action(
                        "Eigene Vorlage öffnen",
                        "template-open",
                        theme,
                        Flat,
                        cx,
                        |e, window, cx| {
                            if e.dirty() {
                                e.open_modal(Modal::Confirm(Change::OpenTemplate), window, cx);
                            } else {
                                e.close_modal(window, cx);
                                e.file_dialog(FileAction::OpenTemplate, window, cx);
                            }
                        },
                    ))
                    .child(action(
                        "Als Vorlage speichern",
                        "template-save",
                        theme,
                        Flat,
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
        stack().gap_0().children(self.jobs.iter().map(|job| {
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
            let title = format!("{} · {}", job.name, job.printer);
            let id = job.id;
            stack()
                .gap_1()
                .py_2()
                .border_b_1()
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
                        Flat,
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
                    Flat,
                    cx,
                    Self::close_modal,
                ))
                .child(action(
                    "Fortfahren",
                    "confirm-yes",
                    theme,
                    Primary,
                    cx,
                    move |e, w, cx| e.change(change, w, cx),
                )),
        )
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let menu_arrow =
            matches!(self.modal, Some(Modal::Menu { .. })) && matches!(key, "up" | "down");
        if (key == "tab" || menu_arrow) && !mods.control && !mods.alt {
            let previous = window.focused(cx);
            if key == "up" || (key == "tab" && mods.shift) {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            if self.modal.is_some() && !self.dialog_focus.contains_focused(window, cx) {
                window.focus(previous.as_ref().unwrap_or(&self.dialog_focus), cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.modal.is_some() {
            if key == "escape" {
                self.close_modal(window, cx);
            } else if key == "enter"
                && let Some(Modal::Form(form)) = &self.modal
                && form
                    .fields
                    .iter()
                    .any(|(_, input)| input.focus_handle(cx).is_focused(window))
            {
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
                "0" => self.reset_zoom(cx),
                "+" | "=" => self.zoom_at(ZOOM_STEP, None, cx),
                "-" => self.zoom_at(1. / ZOOM_STEP, None, cx),
                _ => return,
            }
        } else {
            match key {
                "delete" => self.delete(window, cx),
                "r" if !mods.alt && !mods.platform => {
                    self.rotate_selected(if mods.shift { -90. } else { 90. }, window, cx)
                }
                "enter" if self.focus.is_focused(window) => self.object_form(window, cx),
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
