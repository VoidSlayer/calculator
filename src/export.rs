//! Export the Graph tab as a PNG image.
//!
//! The plot is drawn into a headless egui context, the resulting shapes are
//! tessellated into triangle meshes, and those meshes are software-rasterized
//! into an RGBA buffer that the `png` crate encodes. No GPU is involved, so
//! this works on any platform and in tests.

use eframe::egui::{
    ClippedPrimitive, Context, ImageData, Pos2, Rect, RawInput, TextureId, ViewportId,
};
use eframe::egui::epaint::{ColorImage, Primitive, Vertex};
use std::path::PathBuf;

/// Scale factor used for exports: 2x the on-screen point size, so the
/// image stays crisp when viewed at 100% zoom on a typical display.
pub const EXPORT_SCALE: f32 = 2.0;

/// Render the plot frame plus all curves to RGBA8 pixels.
///
/// `width`/`height` are in points; the image is `width * scale` by
/// `height * scale` pixels.
pub fn render_rgba(
    plots: &mut [crate::plot::Plot],
    view: &crate::plot::View,
    width: u32,
    height: u32,
    palette: &crate::theme::Palette,
    scale: f32,
) -> Result<Vec<u8>, String> {
    let ctx = Context::default();
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_max(
            Pos2::new(0.0, 0.0),
            Pos2::new(width as f32, height as f32),
        )),
        ..Default::default()
    };
    // Build the font atlas at export scale so text tessellates crisply.
    if let Some(vp) = raw.viewports.get_mut(&ViewportId::ROOT) {
        vp.native_pixels_per_point = Some(scale);
    }
    let mut out = ctx.run_ui(raw, |ui| {
        let rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(width as f32, height as f32));
        let painter = ui.painter();
        crate::plot::draw_frame(painter, view, &rect, palette);
        for (i, plot) in plots.iter_mut().enumerate() {
            plot.draw_curve(painter, view, &rect, palette.curves[i % palette.curves.len()]);
        }
    });
    let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
    let font = font_atlas(&out.textures_delta);
    let w = ((width as f64) * scale as f64) as u32;
    let h = ((height as f64) * scale as f64) as u32;
    let rgba = rasterize(&prims, w, h, scale as f64, font);
    // The delta was consumed by the rasterizer; clear it so FullOutput can drop.
    out.textures_delta.clear();
    Ok(rgba)
}

/// Encode RGBA8 pixels (row-major, top to bottom) as a PNG.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_compression(png::Compression::default());
        let mut w = enc.write_header()?;
        w.write_image_data(rgba)?;
    }
    Ok(buf)
}

/// Ask the user where to save the image (native save dialog).
/// Returns `None` if the dialog was cancelled.
pub fn save_dialog() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Save graph as PNG")
        .set_file_name("graph.png")
        .add_filter("PNG image", &["png"])
        .save_file()
}

/// Find the font atlas in a textures delta (it lives under `TextureId::default()`).
pub(crate) fn font_atlas(delta: &eframe::egui::TexturesDelta) -> Option<&ColorImage> {
    let image = &delta.set.get(&TextureId::default())?.first()?.image;
    match image {
        ImageData::Color(img) => Some(img.as_ref()),
    }
}

/// Rasterize tessellated primitives into an RGBA8 buffer (premultiplied).
pub(crate) fn rasterize(
    prims: &[ClippedPrimitive],
    width: u32,
    height: u32,
    scale: f64,
    font: Option<&ColorImage>,
) -> Vec<u8> {
    let mut buf = vec![0u8; (width as usize) * (height as usize) * 4];
    for prim in prims {
        match &prim.primitive {
            Primitive::Mesh(mesh) => {
                for i in (0..mesh.indices.len()).step_by(3) {
                    let a = &mesh.vertices[mesh.indices[i] as usize];
                    let b = &mesh.vertices[mesh.indices[i + 1] as usize];
                    let c = &mesh.vertices[mesh.indices[i + 2] as usize];
                    draw_triangle(&mut buf, width, height, scale, prim.clip_rect, a, b, c, font);
                }
            }
            Primitive::Clear(r) => clear_rect(&mut buf, width, height, scale, *r),
            Primitive::Callback(_) => {}
        }
    }
    buf
}

/// Fill `rect` (in points) with transparent black.
fn clear_rect(buf: &mut [u8], width: u32, height: u32, scale: f64, r: Rect) {
    let x0 = (r.left() as f64 * scale).floor() as i64;
    let x1 = (r.right() as f64 * scale).ceil() as i64;
    let y0 = (r.top() as f64 * scale).floor() as i64;
    let y1 = (r.bottom() as f64 * scale).ceil() as i64;
    let x0 = x0.max(0).min(width as i64) as usize;
    let x1 = x1.max(0).min(width as i64) as usize;
    let y0 = y0.max(0).min(height as i64) as usize;
    let y1 = y1.max(0).min(height as i64) as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * width as usize + x) * 4;
            buf[i] = 0;
            buf[i + 1] = 0;
            buf[i + 2] = 0;
            buf[i + 3] = 0;
        }
    }
}

/// Rasterize one triangle with barycentric interpolation of UV and color.
#[allow(clippy::too_many_arguments)]
fn draw_triangle(
    buf: &mut [u8],
    width: u32,
    height: u32,
    scale: f64,
    clip: Rect,
    a: &Vertex,
    b: &Vertex,
    c: &Vertex,
    font: Option<&ColorImage>,
) {
    // Vertices in pixel space.
    let ax = a.pos.x as f64 * scale;
    let ay = a.pos.y as f64 * scale;
    let bx = b.pos.x as f64 * scale;
    let by = b.pos.y as f64 * scale;
    let cx = c.pos.x as f64 * scale;
    let cy = c.pos.y as f64 * scale;
    // Bounding box, clipped to the buffer and the primitive's clip rect.
    let x0 = (ax.min(bx).min(cx)).floor().max(0.0).max(clip.left() as f64 * scale) as i64;
    let x1 = (ax.max(bx).max(cx)).ceil().min(width as f64).min(clip.right() as f64 * scale) as i64;
    let y0 = (ay.min(by).min(cy)).floor().max(0.0).max(clip.top() as f64 * scale) as i64;
    let y1 = (ay.max(by).max(cy)).ceil().min(height as f64).min(clip.bottom() as f64 * scale) as i64;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    // Twice the signed area of the triangle (pixel space).
    let area = edge(ax, ay, bx, by, cx, cy);
    if area.abs() < 1e-9 {
        return;
    }
    for py in y0..y1 {
        for px in x0..x1 {
            // Sample at the pixel center.
            let sx = px as f64 + 0.5;
            let sy = py as f64 + 0.5;
            // Barycentric coordinates.
            let wa = edge(bx, by, cx, cy, sx, sy) / area;
            let wb = edge(cx, cy, ax, ay, sx, sy) / area;
            let wc = edge(ax, ay, bx, by, sx, sy) / area;
            if (wa >= 0.0 && wb >= 0.0 && wc >= 0.0) || (wa <= 0.0 && wb <= 0.0 && wc <= 0.0) {
                // Interpolate UV and premultiplied color.
                let uvx = a.uv.x as f64 * wa + b.uv.x as f64 * wb + c.uv.x as f64 * wc;
                let uvy = a.uv.y as f64 * wa + b.uv.y as f64 * wb + c.uv.y as f64 * wc;
                let mut r = a.color.r() as f64 * wa + b.color.r() as f64 * wb + c.color.r() as f64 * wc;
                let mut g = a.color.g() as f64 * wa + b.color.g() as f64 * wb + c.color.g() as f64 * wc;
                let mut bl = a.color.b() as f64 * wa + b.color.b() as f64 * wb + c.color.b() as f64 * wc;
                let mut al = a.color.a() as f64 * wa + b.color.a() as f64 * wb + c.color.a() as f64 * wc;
                // Font texels are white with an alpha coverage; multiply it in.
                if let Some(f) = font {
                    let t = sample_font(f, uvx, uvy);
                    r *= t;
                    g *= t;
                    bl *= t;
                    al *= t;
                }
                // Premultiplied src-over blend.
                let idx = ((py as usize) * width as usize + px as usize) * 4;
                let dr = buf[idx] as f64;
                let dg = buf[idx + 1] as f64;
                let db = buf[idx + 2] as f64;
                let da = buf[idx + 3] as f64;
                let oa = al + da * (1.0 - al);
                buf[idx] = (r + dr * (1.0 - al)).clamp(0.0, 255.0) as u8;
                buf[idx + 1] = (g + dg * (1.0 - al)).clamp(0.0, 255.0) as u8;
                buf[idx + 2] = (bl + db * (1.0 - al)).clamp(0.0, 255.0) as u8;
                buf[idx + 3] = oa.clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Twice the signed area of triangle (1, 2, 3).
fn edge(x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> f64 {
    (x2 - x1) * (y3 - y1) - (y2 - y1) * (x3 - x1)
}

/// Nearest-neighbour sample of the font atlas (normalized UV in 0..1).
fn sample_font(font: &ColorImage, u: f64, v: f64) -> f64 {
    let x = (u * font.width() as f64).round() as i64;
    let y = (v * font.height() as f64).round() as i64;
    let x = x.clamp(0, font.width() as i64 - 1) as usize;
    let y = y.clamp(0, font.height() as i64 - 1) as usize;
    font.pixels()[y * font.width() + x].a() as f64 / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn vertex(x: f32, y: f32, color: Color32) -> Vertex {
        Vertex::untextured(Pos2::new(x, y), color)
    }

    fn mesh(vertices: Vec<Vertex>, indices: Vec<u32>) -> eframe::egui::Mesh {
        eframe::egui::Mesh {
            indices,
            vertices,
            texture_id: TextureId::default(),
        }
    }

    fn mesh_prims(vertices: Vec<Vertex>, indices: Vec<u32>) -> Vec<ClippedPrimitive> {
        vec![ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0)),
            primitive: Primitive::Mesh(mesh(vertices, indices)),
        }]
    }

    #[test]
    fn triangle_fills_interior_and_leaves_corners_empty() {
        // A right triangle covering the lower-left half of a 10x10 buffer.
        let prims = mesh_prims(
            vec![
                vertex(0.0, 0.0, Color32::from_rgb(255, 0, 0)),
                vertex(10.0, 0.0, Color32::from_rgb(255, 0, 0)),
                vertex(0.0, 10.0, Color32::from_rgb(255, 0, 0)),
            ],
            vec![0, 1, 2],
        );
        let buf = rasterize(&prims, 10, 10, 1.0, None);
        // Inside the triangle: red.
        let p = |x: usize, y: usize| &buf[(y * 10 + x) * 4..(y * 10 + x) * 4 + 4];
        assert_eq!(p(2, 2), &[255, 0, 0, 255]);
        // Outside (upper-right corner): transparent.
        assert_eq!(p(9, 1), &[0, 0, 0, 0]);
    }

    #[test]
    fn triangle_respects_clip_rect() {
        // Same triangle but clipped to the left half.
        let prims = vec![ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(5.0, 10.0)),
            primitive: Primitive::Mesh(mesh(
                vec![
                    vertex(0.0, 0.0, Color32::from_rgb(0, 255, 0)),
                    vertex(10.0, 0.0, Color32::from_rgb(0, 255, 0)),
                    vertex(0.0, 10.0, Color32::from_rgb(0, 255, 0)),
                ],
                vec![0, 1, 2],
            )),
        }];
        let buf = rasterize(&prims, 10, 10, 1.0, None);
        let p = |x: usize, y: usize| &buf[(y * 10 + x) * 4..(y * 10 + x) * 4 + 4];
        // Inside triangle but right of the clip: transparent.
        assert_eq!(p(7, 1), &[0, 0, 0, 0]);
        // Inside triangle and inside the clip: green.
        assert_eq!(p(2, 2), &[0, 255, 0, 255]);
    }

    #[test]
    fn clear_primitive_erases() {
        let prims = vec![
            ClippedPrimitive {
                clip_rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(10.0, 10.0)),
                primitive: Primitive::Mesh(mesh(
                    vec![
                        vertex(0.0, 0.0, Color32::from_rgb(255, 0, 0)),
                        vertex(10.0, 0.0, Color32::from_rgb(255, 0, 0)),
                        vertex(0.0, 10.0, Color32::from_rgb(255, 0, 0)),
                    ],
                    vec![0, 1, 2],
                )),
            },
            ClippedPrimitive {
                clip_rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(10.0, 10.0)),
                primitive: Primitive::Clear(Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(10.0, 10.0))),
            },
        ];
        let buf = rasterize(&prims, 10, 10, 1.0, None);
        assert!(buf.iter().all(|&b| b == 0), "buffer should be fully cleared");
    }

    #[test]
    fn font_alpha_modulates_color() {
        // A 2x2 font atlas: left half opaque white, right half transparent.
        let font = ColorImage::new(
            [2, 1],
            vec![
                Color32::from_rgba_unmultiplied(255, 255, 255, 255),
                Color32::from_rgba_unmultiplied(255, 255, 255, 0),
            ],
        );
        let prims = mesh_prims(
            vec![
                vertex(0.0, 0.0, Color32::from_rgb(255, 0, 0)),
                vertex(2.0, 0.0, Color32::from_rgb(255, 0, 0)),
                vertex(0.0, 2.0, Color32::from_rgb(255, 0, 0)),
            ],
            vec![0, 1, 2],
        );
        // UVs span the whole 2x1 atlas: left half of the triangle samples
        // the opaque texel, right half the transparent one.
        let buf = rasterize(&prims, 2, 2, 1.0, Some(&font));
        let p = |x: usize, y: usize| &buf[(y * 2 + x) * 4..(y * 2 + x) * 4 + 4];
        // Left column: fully red.
        assert_eq!(p(0, 0), &[255, 0, 0, 255]);
        // Right column: transparent (coverage 0).
        assert_eq!(p(1, 1), &[0, 0, 0, 0]);
    }

    #[test]
    fn encode_png_roundtrip() {
        let rgba = vec![255u8, 0, 0, 255, 0, 255, 0, 255]; // 2x1 red+green
        let png = encode_png(2, 1, &rgba).unwrap();
        // PNG signature.
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']);
        let mut reader = png::Decoder::new(std::io::Cursor::new(&png)).read_info().unwrap();
        assert_eq!(reader.info().width, 2);
        assert_eq!(reader.info().height, 1);
        let mut buf = vec![0u8; (reader.info().width as usize) * (reader.info().height as usize) * 4];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(buf, rgba);
    }

    #[test]
    fn render_rgba_produces_expected_size_and_content() {
        let mut plots = vec![crate::plot::Plot::with_expr("sin(x)")];
        let view = crate::plot::View::new(10.0, 10.0);
        let palette = crate::theme::Theme::Dark.palette();
        let rgba = render_rgba(&mut plots, &view, 100, 50, &palette, 2.0).unwrap();
        assert_eq!(rgba.len(), 200 * 100 * 4);
        // The frame fills the whole rect with the plot background, so no
        // pixel should be fully transparent.
        assert!(rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|c| c[3] > 0),
            "expected some opaque pixels");
        // And it should not be a single flat color: the curve and grid add detail.
        let distinct = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| (c[0], c[1], c[2], c[3]))
            .collect::<std::collections::HashSet<_>>();
        assert!(distinct.len() > 2, "expected grid/curve detail, got {} colors", distinct.len());
    }
}
