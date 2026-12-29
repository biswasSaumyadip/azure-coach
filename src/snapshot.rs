//! Test only. Runs the UI without a window and draws it to a BMP file, so every
//! screen can be looked at after a change: `cargo test render_screens -- --ignored`

use std::collections::HashMap;
use std::path::Path;

use eframe::egui::{
    self, epaint::Primitive, pos2, vec2, Color32, ColorImage, Event, ImageData, Mesh,
    PointerButton, Pos2, RawInput, Rect, TextureId,
};

use crate::theme;

pub struct Stage {
    ctx: egui::Context,
    size: (usize, usize),
    time: f64,
    textures: HashMap<TextureId, ColorImage>,
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Stage {
    pub fn new(width: usize, height: usize) -> Self {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        Self {
            ctx,
            size: (width, height),
            time: 0.0,
            textures: HashMap::new(),
            shapes: Vec::new(),
        }
    }

    /// Run enough frames for layout and animations to settle.
    pub fn settle(&mut self, mut draw: impl FnMut(&egui::Context)) {
        for _ in 0..12 {
            self.frame(Vec::new(), &mut draw);
        }
    }

    pub fn click(&mut self, x: f32, y: f32, mut draw: impl FnMut(&egui::Context)) {
        let button = |pressed| Event::PointerButton {
            pos: pos2(x, y),
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(pos2(x, y))], &mut draw);
        self.frame(vec![button(true)], &mut draw);
        self.frame(vec![button(false)], &mut draw);
        self.frame(vec![Event::PointerGone], &mut draw);
        self.settle(draw);
    }

    pub fn scroll(&mut self, x: f32, y: f32, amount: f32, mut draw: impl FnMut(&egui::Context)) {
        let wheel = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -amount),
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(pos2(x, y)), wheel], &mut draw);
        self.frame(vec![Event::PointerGone], &mut draw);
        self.settle(draw);
    }

    /// Where a piece of text was painted in the last frame.
    pub fn find(&self, text: &str) -> Option<Pos2> {
        self.shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.visual_bounding_rect().center())
            }
            _ => None,
        })
    }

    pub fn click_text(&mut self, text: &str, draw: impl FnMut(&egui::Context)) {
        let at = self.find(text).unwrap_or_else(|| panic!("no text {text:?} on screen"));
        self.click(at.x, at.y, draw);
    }

    fn frame(&mut self, events: Vec<Event>, draw: &mut impl FnMut(&egui::Context)) {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(self.size.0 as f32, self.size.1 as f32),
            )),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let output = self.ctx.run(input, |ctx| draw(ctx));
        for (id, delta) in output.textures_delta.set {
            let image = match delta.image {
                ImageData::Color(image) => (*image).clone(),
                ImageData::Font(font) => ColorImage {
                    size: font.size,
                    pixels: font.srgba_pixels(None).collect(),
                },
            };
            match delta.pos {
                None => {
                    self.textures.insert(id, image);
                }
                Some([left, top]) => {
                    let whole = self.textures.get_mut(&id).expect("texture to update");
                    for y in 0..image.size[1] {
                        for x in 0..image.size[0] {
                            whole[(left + x, top + y)] = image[(x, y)];
                        }
                    }
                }
            }
        }
        self.shapes = output.shapes;
    }

    pub fn save(&self, path: &Path) {
        let (width, height) = self.size;
        let mut canvas = vec![[255.0f32; 3]; width * height];
        for part in self.ctx.tessellate(self.shapes.clone(), 1.0) {
            if let Primitive::Mesh(mesh) = &part.primitive {
                if let Some(texture) = self.textures.get(&mesh.texture_id) {
                    fill(&mut canvas, self.size, part.clip_rect, mesh, texture);
                }
            }
        }
        std::fs::write(path, bmp(&canvas, width, height)).expect("write snapshot");
    }
}

/// Plain triangle fill with the same premultiplied blending egui uses on the GPU.
fn fill(canvas: &mut [[f32; 3]], size: (usize, usize), clip: Rect, mesh: &Mesh, texture: &ColorImage) {
    for triangle in mesh.indices.chunks_exact(3) {
        let v = [0, 1, 2].map(|i| mesh.vertices[triangle[i] as usize]);
        let edge = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let area = edge(v[0].pos, v[1].pos, v[2].pos);
        if area == 0.0 {
            continue;
        }
        let bounds = Rect::from_points(&[v[0].pos, v[1].pos, v[2].pos]).intersect(clip);
        let top = bounds.top().max(0.0) as usize;
        let left = bounds.left().max(0.0) as usize;
        for y in top..(bounds.bottom().max(0.0).ceil() as usize).min(size.1) {
            for x in left..(bounds.right().max(0.0).ceil() as usize).min(size.0) {
                let at = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let w = [
                    edge(v[1].pos, v[2].pos, at) / area,
                    edge(v[2].pos, v[0].pos, at) / area,
                    edge(v[0].pos, v[1].pos, at) / area,
                ];
                // Shared edges belong to one triangle only, or they would blend twice.
                let inside = (0..3).all(|i| {
                    let (a, b) = (v[(i + 1) % 3].pos, v[(i + 2) % 3].pos);
                    let (dx, dy) = ((b.x - a.x) * area.signum(), (b.y - a.y) * area.signum());
                    w[i] > 0.0 || (w[i] == 0.0 && (dy < 0.0 || (dy == 0.0 && dx > 0.0)))
                });
                if !inside || !clip.contains(at) {
                    continue;
                }
                let u = (0..3).map(|i| w[i] * v[i].uv.x).sum::<f32>();
                let t = (0..3).map(|i| w[i] * v[i].uv.y).sum::<f32>();
                let texel = sample(texture, u, t);
                let mix = |c: usize| {
                    (0..3).map(|i| w[i] * f32::from(v[i].color.to_array()[c])).sum::<f32>() * texel[c] / 255.0
                };
                let alpha = mix(3) / 255.0;
                let pixel = &mut canvas[y * size.0 + x];
                for (c, channel) in pixel.iter_mut().enumerate() {
                    *channel = mix(c) + *channel * (1.0 - alpha);
                }
            }
        }
    }
}

fn sample(texture: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [width, height] = texture.size;
    let (x, y) = (u * width as f32 - 0.5, v * height as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |dx: f32, dy: f32| -> Color32 {
        let px = (x.floor() + dx).clamp(0.0, width as f32 - 1.0) as usize;
        let py = (y.floor() + dy).clamp(0.0, height as f32 - 1.0) as usize;
        texture[(px, py)]
    };
    let corners = [
        (at(0.0, 0.0), (1.0 - fx) * (1.0 - fy)),
        (at(1.0, 0.0), fx * (1.0 - fy)),
        (at(0.0, 1.0), (1.0 - fx) * fy),
        (at(1.0, 1.0), fx * fy),
    ];
    [0, 1, 2, 3].map(|c| {
        corners
            .iter()
            .map(|(color, weight)| f32::from(color.to_array()[c]) * weight)
            .sum()
    })
}

fn bmp(canvas: &[[f32; 3]], width: usize, height: usize) -> Vec<u8> {
    let size = (54 + width * height * 4) as u32;
    let mut out = Vec::with_capacity(size as usize);
    out.extend(b"BM");
    for value in [size, 0, 54, 40, width as u32] {
        out.extend(value.to_le_bytes());
    }
    // A negative height stores the rows top to bottom.
    out.extend((-(height as i32)).to_le_bytes());
    out.extend([1, 0, 32, 0]);
    out.extend([0; 24]);
    for [r, g, b] in canvas {
        out.extend([*b, *g, *r].map(|c| c.round().clamp(0.0, 255.0) as u8));
        out.push(255);
    }
    out
}
