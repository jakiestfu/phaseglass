use eframe::egui::*;
pub const BG: Color32 = Color32::from_rgb(11, 15, 22);
pub const PANEL: Color32 = Color32::from_rgb(18, 23, 32);
pub const HOVER: Color32 = Color32::from_rgb(37, 46, 61);
pub const ACTIVE: Color32 = Color32::from_rgb(22, 54, 57);
pub const ACCENT: Color32 = Color32::from_rgb(99, 232, 205);
pub const TEXT: Color32 = Color32::from_rgb(235, 241, 251);
pub const DIM: Color32 = Color32::from_rgb(161, 176, 198);
pub const EDGE: Color32 = Color32::from_rgb(42, 51, 66);
pub const WARN: Color32 = Color32::from_rgb(255, 179, 92);
pub fn apply(ctx: &Context) {
    let mut style = Style::default();
    let mut vis = Visuals::dark();
    vis.panel_fill = PANEL;
    vis.window_fill = PANEL;
    vis.extreme_bg_color = BG;
    vis.faint_bg_color = HOVER;
    vis.selection.bg_fill = ACTIVE;
    vis.selection.stroke = Stroke::new(1., ACCENT);
    vis.widgets.noninteractive.bg_stroke = Stroke::new(1., EDGE);
    vis.widgets.noninteractive.fg_stroke = Stroke::new(1., DIM);
    vis.widgets.inactive.weak_bg_fill = HOVER;
    vis.widgets.inactive.bg_fill = EDGE;
    vis.widgets.inactive.fg_stroke = Stroke::new(1., TEXT);
    vis.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 62, 79);
    vis.widgets.hovered.bg_stroke = Stroke::new(1., ACCENT);
    vis.widgets.active.bg_fill = ACCENT;
    vis.slider_trailing_fill = true;
    style.visuals = vis;
    style.spacing.interact_size.y = 30.;
    style.spacing.button_padding = vec2(8., 5.);
    style.spacing.item_spacing = vec2(8., 7.);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    ctx.set_style(style);
}
pub fn panel(x: i8, y: i8) -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(x, y))
        .stroke(Stroke::new(1., EDGE))
}
pub fn tag(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).monospace().size(11.5).color(DIM));
}
pub fn watts(p: f64) -> String {
    if p == 0. {
        return "0 W".into();
    }
    for (k, s) in [
        (1e9, "GW"),
        (1e6, "MW"),
        (1e3, "kW"),
        (1., "W"),
        (1e-3, "mW"),
        (1e-6, "µW"),
        (1e-9, "nW"),
    ] {
        if p >= k * 0.999999 {
            return format!("{:.3} {s}", p / k);
        }
    }
    format!("{p:.2e} W")
}
pub fn spectral(nm: f64) -> Color32 {
    let stops = [
        (400., [143., 81., 255.]),
        (440., [83., 103., 255.]),
        (480., [16., 200., 255.]),
        (505., [32., 255., 195.]),
        (535., [87., 255., 92.]),
        (570., [235., 255., 60.]),
        (590., [255., 201., 45.]),
        (620., [255., 97., 43.]),
        (700., [255., 46., 69.]),
    ];
    for w in stops.windows(2) {
        let ((a, c), (b, d)) = (w[0], w[1]);
        if nm <= b {
            let f = ((nm - a) / (b - a)).clamp(0., 1.);
            let x = |i: usize| (c[i] * (1. - f) + d[i] * f) as u8;
            return Color32::from_rgb(x(0), x(1), x(2));
        }
    }
    Color32::RED
}
pub fn logo(p: &Painter, c: Pos2) {
    let points = vec![c + vec2(-14., 11.), c + vec2(-1., -12.), c + vec2(12., 11.)];
    p.add(Shape::closed_line(points, Stroke::new(2., ACCENT)));
    for (i, color) in [
        Color32::LIGHT_RED,
        Color32::GOLD,
        ACCENT,
        Color32::LIGHT_BLUE,
    ]
    .iter()
    .enumerate()
    {
        p.line_segment(
            [c + vec2(0., 2.), c + vec2(16., i as f32 * 3. - 5.)],
            (1.5, *color),
        );
    }
    p.line_segment([c + vec2(-16., 2.), c + vec2(0., 2.)], (1.5, TEXT));
}
pub fn icon(p: &Painter, c: Pos2, i: usize, color: Color32) {
    let s = Stroke::new(1.6, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            s,
        ));
    };
    match i {
        0 => line(&[(-7., -10.), (8., 1.), (1., 2.), (-3., 9.), (-7., -10.)]),
        1 => {
            line(&[(-10., -4.), (0., -4.), (0., 4.), (-10., 4.), (-10., -4.)]);
            line(&[(0., 0.), (11., 0.)]);
            line(&[(4., -3.), (9., -6.)]);
            line(&[(4., 3.), (9., 6.)])
        }
        2 => line(&[(0., -10.), (10., 8.), (-10., 8.), (0., -10.)]),
        3 => {
            for y in [-6., 6.] {
                line(&[(-10., y), (10., y)])
            }
            line(&[(-10., 1.), (-4., -5.), (4., 5.), (10., -1.)])
        }
        4 => {
            line(&[(-9., 9.), (9., -9.)]);
            for x in [-6., 0., 6.] {
                line(&[(x, -x), (x + 3., -x + 3.)]);
            }
        }
        5 => {
            p.add(Shape::ellipse_stroke(c, vec2(4., 10.), s));
            line(&[(-10., 0.), (10., 0.)])
        }
        6 => {
            line(&[(-8., 8.), (8., -8.)]);
            line(&[(-10., 0.), (10., 0.)]);
            line(&[(0., 0.), (0., -10.)])
        }
        7 => {
            p.circle_stroke(c, 9., s);
            p.circle_stroke(c, 4., s);
        }
        _ => {
            line(&[(-9., -8.), (9., -8.), (9., 8.), (-9., 8.), (-9., -8.)]);
            line(&[(-6., 2.), (-3., 2.), (0., -4.), (3., 3.), (6., 3.)])
        }
    }
}
