use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Menu {
    File,
    Edit,
    View,
    Object(u64),
}

impl Menu {
    fn title(self) -> &'static str {
        match self {
            Self::File => "Datei",
            Self::Edit => "Bearbeiten",
            Self::View => "Ansicht",
            Self::Object(_) => "Objektaktionen",
        }
    }
}

impl Editor {
    pub(super) fn menu_button(
        &self,
        menu: Menu,
        theme: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let button_bounds = Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
        let anchor_bounds = button_bounds.clone();
        let title = menu.title();
        let trigger = if matches!(menu, Menu::Object(_)) {
            icon_button(Icon::More, title, title, theme, Flat)
        } else {
            button(title, title, theme, Flat)
        };
        trigger
            .relative()
            .aria_expanded(matches!(
                &self.modal,
                Some(Modal::Menu { menu: open, .. }) if *open == menu
            ))
            .child(
                canvas(
                    move |bounds, _, _| button_bounds.set(Some(bounds)),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .on_click(cx.listener(move |editor, event: &ClickEvent, window, cx| {
                let origin = anchor_bounds
                    .get()
                    .map_or_else(|| event.position(), |bounds| bounds.bottom_left());
                editor.show_menu(menu, origin, window, cx);
            }))
    }

    pub(super) fn show_menu(
        &mut self,
        menu: Menu,
        origin: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Menu::Object(id) = menu {
            self.selected = Some(id);
        }
        self.open_modal(Modal::Menu { menu, origin }, window, cx);
    }

    pub(super) fn popup(
        &self,
        menu: Menu,
        origin: Point<Pixels>,
        theme: Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let items = match menu {
            Menu::File => self.file_menu(theme, cx),
            Menu::Edit => self.edit_menu(theme, cx),
            Menu::View => self.view_menu(theme, cx),
            Menu::Object(id) => self.object_menu(id, theme, cx),
        };
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|e, _, w, cx| {
                            e.close_modal(w, cx);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|e, _, w, cx| {
                            e.close_modal(w, cx);
                        }),
                    ),
            )
            .child(
                anchored()
                    .position(origin)
                    .snap_to_window_with_margin(Edges::all(px(6.)))
                    .child(
                        items
                            .id("editor-menu")
                            .role(accesskit::Role::Menu)
                            .aria_label(menu.title())
                            .track_focus(&self.dialog_focus)
                            .tab_group()
                            .w(px(224.))
                            .p_1()
                            .gap_0()
                            .border_1()
                            .border_color(rgb(theme.line))
                            .bg(rgb(theme.paper))
                            .rounded_sm()
                            .shadow_md()
                            .occlude(),
                    ),
            )
    }

    fn file_menu(&self, theme: Palette, cx: &Context<Self>) -> Div {
        stack()
            .child(item("Neu", "Strg+N", theme, cx, |e, w, cx| {
                e.confirm(Change::New, w, cx)
            }))
            .child(item("Öffnen", "Strg+O", theme, cx, |e, w, cx| {
                e.confirm(Change::Open, w, cx)
            }))
            .child(item("Speichern", "Strg+S", theme, cx, |e, w, cx| {
                e.file_dialog(FileAction::Save, w, cx)
            }))
            .child(item("Speichern unter", "", theme, cx, |e, w, cx| {
                e.file_dialog(FileAction::SaveAs, w, cx)
            }))
            .child(rule(theme))
            .child(item("Vorlagen", "", theme, cx, |e, w, cx| {
                e.open_modal(Modal::Templates, w, cx)
            }))
            .child(item("PNG exportieren", "", theme, cx, |e, w, cx| {
                e.file_dialog(FileAction::Export, w, cx)
            }))
    }

    fn edit_menu(&self, theme: Palette, cx: &Context<Self>) -> Div {
        stack()
            .child(item("Rückgängig", "Strg+Z", theme, cx, |e, w, cx| {
                e.history(false, w, cx)
            }))
            .child(item("Wiederholen", "Strg+Y", theme, cx, |e, w, cx| {
                e.history(true, w, cx)
            }))
    }

    fn view_menu(&self, theme: Palette, cx: &Context<Self>) -> Div {
        stack()
            .child(setting("Raster", self.settings.grid, theme, cx, |e| {
                e.settings.grid ^= true
            }))
            .child(setting(
                "An Raster und Hilfslinien fangen",
                self.settings.snap,
                theme,
                cx,
                |e| e.settings.snap ^= true,
            ))
            .child(item("Hilfslinien", "", theme, cx, |e, w, cx| {
                e.form(
                    FormKind::Guides,
                    vec![
                        ("Vertikal · X (mm)", String::new()),
                        ("Horizontal · Y (mm)", String::new()),
                    ],
                    w,
                    cx,
                );
            }))
            .child(rule(theme))
            .child(item("Vergrößern", "Strg++", theme, cx, |e, _, cx| {
                e.zoom_at(ZOOM_STEP, None, cx)
            }))
            .child(item("Verkleinern", "Strg+−", theme, cx, |e, _, cx| {
                e.zoom_at(1. / ZOOM_STEP, None, cx)
            }))
            .child(item("100 %", "Strg+0", theme, cx, |e, _, cx| {
                e.reset_zoom(cx)
            }))
            .child(rule(theme))
            .child(setting("Dunkelmodus", self.settings.dark, theme, cx, |e| {
                e.settings.dark ^= true
            }))
    }

    fn object_menu(&self, id: u64, theme: Palette, cx: &Context<Self>) -> Div {
        let Some(object) = self.document.objects.iter().find(|object| object.id == id) else {
            return stack();
        };
        stack()
            .when(!object.locked, |menu| {
                menu.child(item("Eigenschaften", "Enter", theme, cx, Self::object_form))
                    .child(item("90° nach rechts", "R", theme, cx, |e, w, cx| {
                        e.rotate_selected(90., w, cx)
                    }))
                    .child(item(
                        "90° nach links",
                        "Umschalt+R",
                        theme,
                        cx,
                        |e, w, cx| e.rotate_selected(-90., w, cx),
                    ))
                    .child(item("Löschen", "Entf", theme, cx, Self::delete))
                    .child(rule(theme))
            })
            .child(item(
                if object.hidden {
                    "Einblenden"
                } else {
                    "Ausblenden"
                },
                "",
                theme,
                cx,
                move |e, w, cx| e.layer(id, LayerAction::Show, w, cx),
            ))
            .child(item(
                if object.locked {
                    "Entsperren"
                } else {
                    "Sperren"
                },
                "",
                theme,
                cx,
                move |e, w, cx| e.layer(id, LayerAction::Lock, w, cx),
            ))
            .child(item("Ebene nach oben", "", theme, cx, move |e, w, cx| {
                e.layer(id, LayerAction::Up, w, cx)
            }))
            .child(item("Ebene nach unten", "", theme, cx, move |e, w, cx| {
                e.layer(id, LayerAction::Down, w, cx)
            }))
            .when(!object.locked, |menu| {
                menu.child(rule(theme))
                    .child(theme.small("An Druckfläche ausrichten").px_2().py_1())
                    .children(
                        [
                            ("Links", Some(Alignment::Left), None),
                            ("Horizontal mittig", Some(Alignment::Center), None),
                            ("Rechts", Some(Alignment::Right), None),
                            ("Oben", None, Some(Alignment::Left)),
                            ("Vertikal mittig", None, Some(Alignment::Center)),
                            ("Unten", None, Some(Alignment::Right)),
                        ]
                        .into_iter()
                        .map(|(label, horizontal, vertical)| {
                            item(label, "", theme, cx, move |e, w, cx| {
                                e.align(horizontal, vertical, w, cx)
                            })
                        }),
                    )
            })
    }
}

fn item(
    label: &'static str,
    shortcut: &'static str,
    theme: Palette,
    cx: &Context<Editor>,
    callback: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Stateful<Div> {
    button(label, label, theme, Flat)
        .role(accesskit::Role::MenuItem)
        .justify_between()
        .children((!shortcut.is_empty()).then(|| theme.small(shortcut)))
        .on_click(cx.listener(move |editor, _, window, cx| {
            editor.close_modal(window, cx);
            callback(editor, window, cx);
            cx.notify();
        }))
}

fn setting(
    label: &'static str,
    enabled: bool,
    theme: Palette,
    cx: &Context<Editor>,
    change: impl Fn(&mut Editor) + 'static,
) -> Stateful<Div> {
    button(label, label, theme, Check(enabled))
        .role(accesskit::Role::MenuItemCheckBox)
        .on_click(cx.listener(move |editor, _, window, cx| {
            change(editor);
            editor.save_settings();
            editor.close_modal(window, cx);
        }))
}

fn rule(theme: Palette) -> Div {
    div().h(px(1.)).bg(rgb(theme.line)).my_1()
}
