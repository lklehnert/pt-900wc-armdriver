// Adapted from Zed Industries' GPUI 0.3.0 examples/input.rs (Apache-2.0).
// The accompanying license is in assets/LICENSE-GPUI-INPUT.
use std::{borrow::Cow, ops::Range};

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyBinding, KeyDownEvent,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ScrollEvent, SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, WrappedLine,
    actions, div, fill, point, prelude::*, px, relative, rgb, rgba, size,
};
use smallvec::SmallVec;
use unicode_segmentation::UnicodeSegmentation;

use super::layout::Palette;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
    ]
);

pub(super) struct TextInput {
    dark: bool,
    multiline: bool,
    label: &'static str,
    focus_handle: FocusHandle,
    content: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<InputLayout>,
    scroll: Point<Pixels>,
    reveal_cursor: bool,
    is_selecting: bool,
}

impl TextInput {
    pub(super) fn new(
        cx: &mut Context<Self>,
        label: &'static str,
        value: String,
        dark: bool,
        multiline: bool,
    ) -> Self {
        Self {
            dark,
            multiline,
            label,
            focus_handle: cx.focus_handle().tab_stop(true),
            content: value.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            scroll: Point::default(),
            reveal_cursor: true,
            is_selecting: false,
        }
    }

    pub(super) fn set_value(&mut self, value: String, window: &Window, cx: &mut Context<Self>) {
        self.content = value.into();
        self.marked_range = None;
        self.move_to(self.content.len(), window, cx);
        window.notify_text_input_changed(&self.focus_handle);
    }

    pub(super) fn value(&self) -> String {
        self.content.to_string()
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.line_boundary(false);
        self.move_to(start, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.line_boundary(true);
        self.move_to(end, window, cx);
    }

    fn line_boundary(&self, end: bool) -> usize {
        if self.multiline
            && let Some(layout) = self.layout()
            && let Some(caret) = layout.position(self.cursor_offset())
        {
            layout.index_at(point(
                if end {
                    layout.bounds.right()
                } else {
                    layout.bounds.left()
                },
                caret.y + layout.line_height / 2.,
            ))
        } else if end {
            self.content.len()
        } else {
            0
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
            return;
        }
        let key = event.keystroke.key.as_str();
        match key {
            "enter" => self.replace_text_in_range(None, "\n", window, cx),
            "up" | "down" => {
                if let Some(layout) = self.layout()
                    && let Some(caret) = layout.position(self.cursor_offset())
                {
                    let step = if key == "up" { -0.5 } else { 1.5 };
                    let index =
                        layout.index_at(point(caret.x, caret.y + step * layout.line_height));
                    if event.keystroke.modifiers.shift {
                        self.select_to(index, window, cx);
                    } else {
                        self.move_to(index, window, cx);
                    }
                }
            }
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.multiline
            && let Some(layout) = self.layout()
        {
            let previous = self.scroll.y;
            let delta = event.delta.pixel_delta(layout.line_height).y;
            self.scroll.y = (previous - delta).clamp(px(0.), layout.max_scroll_y());
            if self.scroll.y != previous {
                self.reveal_cursor = false;
                cx.stop_propagation();
                cx.notify();
            }
        }
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                window.play_system_bell();
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                window.play_system_bell();
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        self.is_selecting = true;
        window.request_virtual_keyboard();

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.reveal_cursor = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn layout(&self) -> Option<&InputLayout> {
        self.last_layout
            .as_ref()
            .filter(|layout| layout.text == self.content)
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        self.layout().map_or(0, |layout| layout.index_at(position))
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.reveal_cursor = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        self.reveal_cursor = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_text = if new_text.contains(['\r', '\n']) {
            let normalized = new_text.replace("\r\n", "\n").replace('\r', "\n");
            Cow::Owned(if self.multiline {
                normalized
            } else {
                normalized.replace('\n', " ")
            })
        } else {
            Cow::Borrowed(new_text)
        };
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + &new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.reveal_cursor = true;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        self.reveal_cursor = true;

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.layout()?
            .rects(self.range_from_utf16(&range_utf16))
            .into_iter()
            .reduce(|first, next| first.union(&next))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.layout().map_or_else(Vec::new, |layout| {
            layout.rects(self.range_from_utf16(&range_utf16))
        })
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let layout = self.layout()?;
        layout
            .bounds
            .contains(&position)
            .then(|| self.offset_to_utf16(layout.index_at(position)))
    }
}

struct InputLayout {
    text: SharedString,
    lines: SmallVec<[WrappedLine; 1]>,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
    height: Pixels,
    scroll: Point<Pixels>,
}

impl InputLayout {
    fn max_scroll_y(&self) -> Pixels {
        (self.height - self.bounds.size.height).max(px(0.))
    }

    fn position(&self, index: usize) -> Option<Point<Pixels>> {
        let mut origin = self.bounds.origin - self.scroll;
        let mut start = 0;
        for line in &self.lines {
            let end = start + line.len();
            if index <= end {
                return Some(origin + line.position_for_index(index - start, self.line_height)?);
            }
            origin.y += line.size(self.line_height).height;
            start = end + 1;
        }
        None
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        let mut origin = self.bounds.origin - self.scroll;
        if position.y < origin.y {
            return 0;
        }
        let mut start = 0;
        for line in &self.lines {
            let bottom = origin.y + line.size(self.line_height).height;
            if position.y < bottom {
                let index = line.closest_index_for_position(position - origin, self.line_height);
                return start + index.unwrap_or_else(|edge| edge);
            }
            origin.y = bottom;
            start += line.len() + 1;
        }
        self.text.len()
    }

    fn rects(&self, range: Range<usize>) -> Vec<Bounds<Pixels>> {
        let (Some(first), Some(last)) = (self.position(range.start), self.position(range.end))
        else {
            return Vec::new();
        };
        if first.y == last.y {
            return vec![Bounds::new(
                point(first.x.min(last.x), first.y),
                size((first.x - last.x).abs().max(px(1.)), self.line_height),
            )];
        }

        let mut rects = Vec::new();
        let mut y = first.y;
        while y <= last.y {
            let left = if y == first.y {
                first.x
            } else {
                self.bounds.left()
            };
            let right = if y == last.y {
                last.x
            } else {
                self.bounds.right()
            };
            if right > left {
                rects.push(Bounds::new(
                    point(left, y),
                    size(right - left, self.line_height),
                ));
            }
            y += self.line_height;
        }
        rects
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Option<InputLayout>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let rows = if self.input.read(cx).multiline { 4 } else { 1 };
        style.size.height = (window.line_height() * rows).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let style = window.text_style();

        let run = TextRun {
            len: content.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: content.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();
        let wrap_width = input.multiline.then_some(bounds.size.width);
        let lines = window
            .text_system()
            .shape_text(content.clone(), font_size, &runs, wrap_width, None)
            .unwrap_or_default();
        let height = lines.iter().map(|line| line.size(line_height).height).sum();
        let mut layout = InputLayout {
            text: content,
            lines,
            bounds,
            line_height,
            height,
            scroll: input.scroll,
        };
        if input.reveal_cursor
            && let Some(caret) = layout.position(input.cursor_offset())
        {
            if input.multiline {
                layout.scroll.y += if caret.y < bounds.top() {
                    caret.y - bounds.top()
                } else {
                    (caret.y + line_height - bounds.bottom()).max(px(0.))
                };
            } else {
                layout.scroll.x += if caret.x < bounds.left() {
                    caret.x - bounds.left()
                } else {
                    (caret.x + px(3.) - bounds.right()).max(px(0.))
                };
            }
        }
        layout.scroll.y = layout.scroll.y.clamp(px(0.), layout.max_scroll_y());
        Some(layout)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        layout: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(layout) = layout.take() else {
            return;
        };
        let input = self.input.read(cx);
        let focus_handle = input.focus_handle.clone();
        let selection = input.selected_range.clone();
        let theme = Palette::new(input.dark);
        let mut origin = bounds.origin - layout.scroll;
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if !selection.is_empty() {
            for rect in layout.rects(selection.clone()) {
                window.paint_quad(fill(rect, rgba((theme.accent_text << 8) | 0x45)));
            }
        }

        for line in &layout.lines {
            let _ = line.paint(
                origin,
                layout.line_height,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            );
            origin.y += line.size(layout.line_height).height;
        }
        if focus_handle.is_focused(window)
            && selection.is_empty()
            && let Some(caret) = layout.position(selection.start)
        {
            window.paint_quad(fill(
                Bounds::new(caret, size(px(2.), layout.line_height)),
                rgb(theme.accent_text),
            ));
        }

        self.input.update(cx, |input, _cx| {
            input.scroll = layout.scroll;
            input.reveal_cursor = false;
            input.last_layout = Some(layout);
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Palette::new(self.dark);
        div()
            .id("form-input")
            .role(if self.multiline {
                accesskit::Role::MultilineTextInput
            } else {
                accesskit::Role::TextInput
            })
            .aria_label(self.label)
            .aria_value(self.content.clone())
            .flex()
            .key_context("TextInput")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_key_down(cx.listener(Self::key))
            .on_scroll(cx.listener(Self::scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .h(px(if self.multiline { 86. } else { 30. }))
            .rounded_sm()
            .border_1()
            .border_color(rgb(theme.line))
            .focus(move |style| style.border_color(rgb(theme.accent_text)))
            .bg(rgb(theme.input))
            .line_height(px(19.))
            .text_size(px(13.))
            .px(px(8.))
            .items_center()
            .overflow_hidden()
            .child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

pub(super) fn bind(cx: &mut App) {
    let context = Some("TextInput");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("ctrl-a", SelectAll, context),
        KeyBinding::new("ctrl-v", Paste, context),
        KeyBinding::new("ctrl-c", Copy, context),
        KeyBinding::new("ctrl-x", Cut, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
    ]);
}
