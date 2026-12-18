//! Flat drawings (the EOS occupation diagram): a list of shapes in points,
//! drawn three ways from the same list — by the app's window (egui), as a
//! PNG (`rasterize`, text in Arimo as figure captions are) and as SVG
//! (`to_svg`, for editing in a vector program).

use crate::figure::{blend_over, caption_runs, draw_line, text_width};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub enum Shape {
    Line { a: [f32; 2], b: [f32; 2], width: f32, color: [u8; 3], dashed: bool },
    Circle { center: [f32; 2], radius: f32, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f32)> },
    Rect { min: [f32; 2], max: [f32; 2], fill: [u8; 3], alpha: f32 },
    /// `at` is the baseline's left end, middle or right end (`align`).
    Text { at: [f32; 2], text: String, px: f32, bold: bool, color: [u8; 3], align: Align },
}

/// Shapes in a `width` x `height` box, in points (y down).
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<Shape>,
}

/// Dashes of measurement-like lines: on, off (points).
const DASH: f32 = 3.0;

impl Drawing {
    /// The drawing at `scale` pixels per point, on `background` (or
    /// transparent): straight RGBA.
    pub fn rasterize(&self, scale: f32, background: Option<[u8; 3]>) -> (u32, u32, Vec<u8>) {
        let (w, h) = ((self.width * scale).ceil() as u32, (self.height * scale).ceil() as u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        if let Some(bg) = background {
            for p in pixels.chunks_mut(4) {
                p.copy_from_slice(&[bg[0], bg[1], bg[2], 255]);
            }
        }
        let s = |p: [f32; 2]| [p[0] * scale, p[1] * scale];
        for shape in &self.shapes {
            match shape {
                Shape::Line { a, b, width, color, dashed } => {
                    let (a, b, half) = (s(*a), s(*b), width * scale / 2.0);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let length2 = (dx * dx + dy * dy).max(1e-9);
                    let length = length2.sqrt();
                    let (x0, x1) = (a[0].min(b[0]) - half - 1.0, a[0].max(b[0]) + half + 1.0);
                    let (y0, y1) = (a[1].min(b[1]) - half - 1.0, a[1].max(b[1]) + half + 1.0);
                    for y in y0.floor() as i32..=y1.ceil() as i32 {
                        for x in x0.floor() as i32..=x1.ceil() as i32 {
                            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                            let t = (((px - a[0]) * dx + (py - a[1]) * dy) / length2).clamp(0.0, 1.0);
                            if *dashed && ((t * length / (DASH * scale)) as i32) % 2 == 1 {
                                continue;
                            }
                            let d = ((px - a[0] - t * dx).powi(2) + (py - a[1] - t * dy).powi(2)).sqrt();
                            blend_over(&mut pixels, w, h, x, y, *color, (half - d + 0.5).clamp(0.0, 1.0));
                        }
                    }
                }
                Shape::Circle { center, radius, fill, stroke } => {
                    let (c, r) = (s(*center), radius * scale);
                    let reach = r + stroke.map_or(0.0, |(_, w)| w * scale) + 1.0;
                    for y in (c[1] - reach).floor() as i32..=(c[1] + reach).ceil() as i32 {
                        for x in (c[0] - reach).floor() as i32..=(c[0] + reach).ceil() as i32 {
                            let d = ((x as f32 + 0.5 - c[0]).powi(2) + (y as f32 + 0.5 - c[1]).powi(2)).sqrt();
                            if let Some(color) = fill {
                                blend_over(&mut pixels, w, h, x, y, *color, (r - d + 0.5).clamp(0.0, 1.0));
                            }
                            if let Some((color, width)) = stroke {
                                let half = width * scale / 2.0;
                                blend_over(&mut pixels, w, h, x, y, *color, (half - (d - r).abs() + 0.5).clamp(0.0, 1.0));
                            }
                        }
                    }
                }
                Shape::Rect { min, max, fill, alpha } => {
                    let (a, b) = (s(*min), s(*max));
                    for y in a[1].round() as i32..b[1].round() as i32 {
                        for x in a[0].round() as i32..b[0].round() as i32 {
                            blend_over(&mut pixels, w, h, x, y, *fill, *alpha);
                        }
                    }
                }
                Shape::Text { at, text, px, bold, color, align } => {
                    let size = px * scale;
                    let shift = match align {
                        Align::Left => 0.0,
                        Align::Center => text_width(text, size, *bold) / 2.0,
                        Align::Right => text_width(text, size, *bold),
                    };
                    let at = s(*at);
                    draw_line(&mut pixels, w, h, text, at[0] - shift, at[1], size, *bold, *color);
                }
            }
        }
        (w, h, pixels)
    }

    /// The drawing as an SVG document (points as SVG units; text in Arimo,
    /// or Arial and Helvetica where it isn't installed).
    pub fn to_svg(&self) -> String {
        let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n",
            w = self.width,
            h = self.height
        );
        for shape in &self.shapes {
            match shape {
                Shape::Line { a, b, width, color, dashed } => out += &format!(
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{width}\"{}/>\n",
                    a[0],
                    a[1],
                    b[0],
                    b[1],
                    hex(*color),
                    if *dashed { format!(" stroke-dasharray=\"{DASH} {DASH}\"") } else { String::new() }
                ),
                Shape::Circle { center, radius, fill, stroke } => out += &format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{radius}\" fill=\"{}\"{}/>\n",
                    center[0],
                    center[1],
                    fill.map(hex).unwrap_or_else(|| "none".to_string()),
                    stroke.map(|(c, w)| format!(" stroke=\"{}\" stroke-width=\"{w}\"", hex(c))).unwrap_or_default()
                ),
                Shape::Rect { min, max, fill, alpha } => out += &format!(
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"{alpha}\"/>\n",
                    min[0],
                    min[1],
                    max[0] - min[0],
                    max[1] - min[1],
                    hex(*fill)
                ),
                Shape::Text { at, text, px, bold, color, align } => {
                    let anchor = match align {
                        Align::Left => "start",
                        Align::Center => "middle",
                        Align::Right => "end",
                    };
                    let runs: String = caption_runs(text)
                        .into_iter()
                        .map(|(run, sub)| if sub { format!("<tspan baseline-shift=\"sub\" font-size=\"{:.1}\">{}</tspan>", px * 0.72, escape(&run)) } else { escape(&run) })
                        .collect();
                    out += &format!(
                        "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"Arimo, Arial, Helvetica, sans-serif\" font-size=\"{px}\"{} fill=\"{}\" text-anchor=\"{anchor}\">{runs}</text>\n",
                        at[0],
                        at[1],
                        if *bold { " font-weight=\"bold\"" } else { "" },
                        hex(*color)
                    );
                }
            }
        }
        out + "</svg>\n"
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Drawing {
        Drawing {
            width: 100.0,
            height: 40.0,
            shapes: vec![
                Shape::Line { a: [10.0, 30.0], b: [90.0, 30.0], width: 1.0, color: [0, 0, 0], dashed: false },
                Shape::Circle { center: [50.0, 20.0], radius: 5.0, fill: Some([200, 0, 0]), stroke: Some(([0, 0, 0], 1.0)) },
                Shape::Text { at: [50.0, 12.0], text: "C5H5 < 1".to_string(), px: 8.0, bold: false, color: [0, 0, 0], align: Align::Center },
            ],
        }
    }

    #[test]
    fn rasterizes_at_scale_and_writes_valid_svg() {
        let (w, h, pixels) = sample().rasterize(2.0, Some([255, 255, 255]));
        assert_eq!((w, h), (200, 80));
        // The dot's middle is red, the line's black, a corner white.
        let at = |x: u32, y: u32| &pixels[((y * w + x) * 4) as usize..((y * w + x) * 4 + 3) as usize];
        assert_eq!(at(100, 40), [200, 0, 0]);
        assert!(at(40, 60)[0] < 60);
        assert_eq!(at(2, 2), [255, 255, 255]);
        let svg = sample().to_svg();
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));
        assert!(svg.contains("&lt; 1") && svg.contains("baseline-shift=\"sub\""), "{svg}");
    }
}
