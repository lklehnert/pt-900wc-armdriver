use bandwerk::document::{Content, Shape, Symbol};
use gpui::{IntoElement, PathBuilder, Styled as _, canvas, point, px, rgb};

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Text,
    Image,
    Barcode,
    Qr,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Warning,
    Check,
    Star,
    Bold,
    Italic,
    AlignLeft,
    AlignCenter,
    AlignRight,
    ChevronDown,
    ChevronRight,
    Sliders,
    Edit,
    More,
    Hidden,
    Lock,
    Print,
    Queue,
    Close,
}

impl Icon {
    pub(super) fn for_content(content: &Content) -> Self {
        match content {
            Content::Text { .. } => Self::Text,
            Content::Image { .. } => Self::Image,
            Content::Barcode(_) => Self::Barcode,
            Content::Qr(_) => Self::Qr,
            Content::Shape { shape, .. } => match shape {
                Shape::Rectangle => Self::Rectangle,
                Shape::Ellipse => Self::Ellipse,
                Shape::Line => Self::Line,
            },
            Content::Symbol(symbol) => match symbol {
                Symbol::Arrow => Self::Arrow,
                Symbol::Warning => Self::Warning,
                Symbol::Check => Self::Check,
                Symbol::Star => Self::Star,
            },
        }
    }

    pub(super) fn view(self, color: u32) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let mut path = PathBuilder::stroke(px(1.4));
                let at = |x, y| bounds.origin + point(px(x), px(y));
                let mut lines = |points: &[(f32, f32)]| {
                    let (x, y) = points[0];
                    path.move_to(at(x, y));
                    for &(x, y) in &points[1..] {
                        path.line_to(at(x, y));
                    }
                };

                match self {
                    Self::Text => {
                        lines(&[(2.5, 4.), (13.5, 4.)]);
                        lines(&[(8., 4.), (8., 13.)]);
                        lines(&[(6., 13.), (10., 13.)]);
                    }
                    Self::Image => {
                        lines(&[(1.5, 3.), (14.5, 3.), (14.5, 13.), (1.5, 13.), (1.5, 3.)]);
                        lines(&[(2., 12.), (6., 7.5), (9., 11.), (11., 9.), (14., 12.)]);
                        lines(&[(10., 6.), (11.5, 6.)]);
                    }
                    Self::Barcode => {
                        for x in [2., 4.5, 8., 10., 13.5] {
                            lines(&[(x, 3.), (x, 13.)]);
                        }
                    }
                    Self::Qr => {
                        for (x, y) in [(2., 2.), (10., 2.), (2., 10.)] {
                            lines(&[(x, y), (x + 4., y), (x + 4., y + 4.), (x, y + 4.), (x, y)]);
                        }
                        lines(&[(9., 9.), (11., 9.), (11., 12.), (14., 12.), (14., 14.)]);
                        lines(&[(9., 13.), (9., 15.)]);
                        lines(&[(14., 8.), (14., 10.)]);
                    }
                    Self::Rectangle => {
                        lines(&[(2., 3.5), (14., 3.5), (14., 12.5), (2., 12.5), (2., 3.5)]);
                    }
                    Self::Ellipse => {
                        path.move_to(at(14., 8.));
                        path.cubic_bezier_to(at(8., 12.5), at(14., 10.5), at(11.3, 12.5));
                        path.cubic_bezier_to(at(2., 8.), at(4.7, 12.5), at(2., 10.5));
                        path.cubic_bezier_to(at(8., 3.5), at(2., 5.5), at(4.7, 3.5));
                        path.cubic_bezier_to(at(14., 8.), at(11.3, 3.5), at(14., 5.5));
                        path.close();
                    }
                    Self::Line => lines(&[(3., 13.), (13., 3.)]),
                    Self::Arrow => {
                        lines(&[(2., 8.), (14., 8.)]);
                        lines(&[(9., 3.), (14., 8.), (9., 13.)]);
                    }
                    Self::Warning => {
                        lines(&[(8., 2.), (14.5, 13.), (1.5, 13.), (8., 2.)]);
                        lines(&[(8., 6.), (8., 9.)]);
                        lines(&[(8., 10.5), (8., 11.5)]);
                    }
                    Self::Check => lines(&[(2.5, 8.), (6.5, 12.), (13.5, 4.)]),
                    Self::Star => lines(&[
                        (8., 1.5),
                        (10., 5.8),
                        (14.5, 6.4),
                        (11.2, 9.6),
                        (12., 14.),
                        (8., 11.8),
                        (4., 14.),
                        (4.8, 9.6),
                        (1.5, 6.4),
                        (6., 5.8),
                        (8., 1.5),
                    ]),
                    Self::Bold => {
                        let mut bold = PathBuilder::stroke(px(1.9));
                        bold.move_to(at(4., 13.));
                        bold.line_to(at(4., 3.));
                        bold.line_to(at(8.5, 3.));
                        bold.cubic_bezier_to(at(8.5, 8.), at(12.5, 3.), at(12.5, 8.));
                        bold.move_to(at(4., 8.));
                        bold.line_to(at(9.5, 8.));
                        bold.cubic_bezier_to(at(9.5, 13.), at(13.5, 8.), at(13.5, 13.));
                        bold.line_to(at(4., 13.));
                        path = bold;
                    }
                    Self::Italic => {
                        lines(&[(7., 3.), (13., 3.)]);
                        lines(&[(10., 3.), (6., 13.)]);
                        lines(&[(3., 13.), (9., 13.)]);
                    }
                    Self::AlignLeft | Self::AlignCenter | Self::AlignRight => {
                        let (start, end) = match self {
                            Self::AlignLeft => (2., 10.),
                            Self::AlignRight => (6., 14.),
                            _ => (4., 12.),
                        };
                        lines(&[(2., 3.), (14., 3.)]);
                        lines(&[(start, 6.3), (end, 6.3)]);
                        lines(&[(2., 9.7), (14., 9.7)]);
                        lines(&[(start, 13.), (end, 13.)]);
                    }
                    Self::ChevronDown => lines(&[(4., 6.), (8., 10.), (12., 6.)]),
                    Self::ChevronRight => lines(&[(6., 4.), (10., 8.), (6., 12.)]),
                    Self::Sliders => {
                        for (x, y) in [(3.5, 6.), (8., 10.), (12.5, 5.)] {
                            lines(&[(x, 2.), (x, y)]);
                            lines(&[(x - 1.5, y), (x + 1.5, y)]);
                            lines(&[(x, y), (x, 14.)]);
                        }
                    }
                    Self::Edit => {
                        lines(&[
                            (2.5, 13.5),
                            (3.3, 9.7),
                            (11.5, 1.5),
                            (14.5, 4.5),
                            (6.3, 12.7),
                            (2.5, 13.5),
                        ]);
                        lines(&[(9.7, 3.3), (12.7, 6.3)]);
                    }
                    Self::More => {
                        for x in [3., 8., 13.] {
                            lines(&[(x - 0.9, 8.), (x + 0.9, 8.)]);
                        }
                    }
                    Self::Hidden => {
                        lines(&[
                            (1.5, 8.),
                            (3.5, 5.7),
                            (6.5, 4.),
                            (9.5, 4.),
                            (12.5, 5.7),
                            (14.5, 8.),
                            (12.5, 10.3),
                            (9.5, 12.),
                            (6.5, 12.),
                            (3.5, 10.3),
                            (1.5, 8.),
                        ]);
                        lines(&[(2., 2.), (14., 14.)]);
                    }
                    Self::Lock => {
                        lines(&[(3., 7.), (13., 7.), (13., 14.), (3., 14.), (3., 7.)]);
                        path.move_to(at(5., 7.));
                        path.line_to(at(5., 5.));
                        path.cubic_bezier_to(at(11., 5.), at(5., 1.), at(11., 1.));
                        path.line_to(at(11., 7.));
                    }
                    Self::Print => {
                        lines(&[(4., 6.), (4., 1.5), (12., 1.5), (12., 6.)]);
                        lines(&[
                            (4., 11.),
                            (1.5, 11.),
                            (1.5, 6.),
                            (14.5, 6.),
                            (14.5, 11.),
                            (12., 11.),
                        ]);
                        lines(&[(4., 9.), (12., 9.), (12., 14.5), (4., 14.5), (4., 9.)]);
                        lines(&[(10.5, 7.5), (12., 7.5)]);
                    }
                    Self::Queue => {
                        for y in [4., 8., 12.] {
                            lines(&[(2., y), (3.3, y)]);
                            lines(&[(5.5, y), (14., y)]);
                        }
                    }
                    Self::Close => {
                        lines(&[(4., 4.), (12., 12.)]);
                        lines(&[(4., 12.), (12., 4.)]);
                    }
                }

                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            },
        )
        .size(px(16.))
        .flex_shrink_0()
    }
}
