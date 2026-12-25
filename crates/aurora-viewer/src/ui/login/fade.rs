//! Fade neighbour cards into the sky using ordinary GPU-interpolated mesh alpha.
use egui::epaint::{Mesh, Primitive, Vertex};
use egui::layers::ShapeIdx;
use egui::{Color32, Rect, Shape, Ui};

pub(super) fn opacity(card: Rect, center: Rect) -> f32 {
    let overlap = (card.right().min(center.right()) - card.left().max(center.left())).max(0.0);
    0.45 + 0.55 * (overlap / card.width().max(1.0)).clamp(0.0, 1.0)
}

fn edge_alpha(x: f32, bounds: Rect, center: Rect) -> f32 {
    let left = ((x - bounds.left()) / (center.left() - bounds.left()).max(1.0)).clamp(0.0, 1.0);
    let right = ((bounds.right() - x) / (bounds.right() - center.right()).max(1.0)).clamp(0.0, 1.0);
    left.min(right)
}

fn interpolate(a: Vertex, b: Vertex, t: f32) -> Vertex {
    let ac = a.color.to_array();
    let bc = b.color.to_array();
    let color = std::array::from_fn::<_, 4, _>(|i| (ac[i] as f32 + (bc[i] as f32 - ac[i] as f32) * t).round() as u8);
    Vertex {
        pos: a.pos + (b.pos - a.pos) * t,
        uv: a.uv + (b.uv - a.uv) * t,
        color: Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3]),
    }
}

fn clip(vertices: Vec<Vertex>, axis: usize, edge: f32, greater: bool) -> Vec<Vertex> {
    let mut result = Vec::new();
    for i in 0..vertices.len() {
        let a = vertices[i];
        let b = vertices[(i + 1) % vertices.len()];
        let distance = |v: Vertex| {
            let d = v.pos[axis] - edge;
            if greater { d } else { -d }
        };
        let da = distance(a);
        let db = distance(b);
        if da >= 0.0 {
            result.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            result.push(interpolate(a, b, da / (da - db)));
        }
    }
    result
}

fn faded_mesh(mesh: &Mesh, bounds: Rect, viewport: Rect, center: Rect) -> Mesh {
    let mut result = Mesh::with_texture(mesh.texture_id);
    // Split at fade boundaries so images never fade across a central card.
    let edges = [
        bounds.left(),
        center.left().clamp(bounds.left(), bounds.right()),
        center.right().clamp(bounds.left(), bounds.right()),
        bounds.right(),
    ];
    for indices in mesh.indices.as_chunks::<3>().0 {
        let triangle = [
            mesh.vertices[indices[0] as usize],
            mesh.vertices[indices[1] as usize],
            mesh.vertices[indices[2] as usize],
        ];
        let min_x = triangle.iter().map(|v| v.pos.x).fold(f32::INFINITY, f32::min);
        let max_x = triangle.iter().map(|v| v.pos.x).fold(f32::NEG_INFINITY, f32::max);
        for span in edges.windows(2) {
            if span[1] <= span[0] || max_x <= span[0] || min_x >= span[1] {
                continue;
            }
            let mut polygon = clip(triangle.to_vec(), 0, span[0], true);
            polygon = clip(polygon, 0, span[1], false);
            polygon = clip(polygon, 1, bounds.top(), true);
            polygon = clip(polygon, 1, bounds.bottom(), false);
            if polygon.len() < 3 {
                continue;
            }
            let base = result.vertices.len() as u32;
            for mut vertex in polygon.iter().copied() {
                vertex.color = vertex.color.gamma_multiply(edge_alpha(vertex.pos.x, viewport, center));
                result.vertices.push(vertex);
            }
            for index in 1..polygon.len() as u32 - 1 {
                result.indices.extend_from_slice(&[base, base + index, base + index + 1]);
            }
        }
    }
    result
}

/// Reuse the card's tessellation once, preserving texture UVs and paint order.
/// Central cards keep their original text/vector shapes and incur no work here.
pub(super) fn apply(ui: &Ui, marker: ShapeIdx, viewport: Rect, center: Rect) {
    let ctx = ui.ctx();
    let layer = ui.layer_id();
    let sources = ctx.graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let sources = list.all_entries().skip(marker.0).cloned().collect::<Vec<_>>();
        for index in marker.0..list.next_idx().0 {
            list.reset_shape(ShapeIdx(index));
        }
        sources
    });
    let mut shapes = Vec::new();
    for primitive in ctx.tessellate(sources, ctx.pixels_per_point()) {
        let bounds = primitive.clip_rect.intersect(viewport);
        if !bounds.is_positive() {
            continue;
        }
        match primitive.primitive {
            Primitive::Mesh(mesh) => {
                let mesh = faded_mesh(&mesh, bounds, viewport, center);
                if !mesh.indices.is_empty() {
                    shapes.push(Shape::mesh(mesh));
                }
            }
            Primitive::Callback(callback) => shapes.push(Shape::Callback(callback)),
        }
    }
    ui.painter()
        .with_clip_rect(viewport.intersect(ui.clip_rect()))
        .set(marker, Shape::Vec(shapes));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;
    #[test]
    fn clipped_triangles_keep_uv_and_color() {
        let vertex = |x, y| Vertex {
            pos: Pos2::new(x, y),
            uv: Pos2::new(x, y),
            color: Color32::PLACEHOLDER,
        };
        let polygon = clip(vec![vertex(0.0, 0.0), vertex(2.0, 0.0), vertex(0.0, 2.0)], 0, 1.0, true);
        assert_eq!(polygon.len(), 3);
        assert!(polygon.iter().all(|v| v.pos.x >= 1.0 && v.pos == v.uv));
    }

    #[test]
    fn edge_fade_preserves_the_center_image_and_texture_coordinates() {
        let viewport = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 100.0));
        let center = viewport.shrink2(egui::vec2(60.0, 0.0));
        let mut mesh = Mesh::with_texture(egui::TextureId::User(7));
        mesh.add_rect_with_uv(
            viewport,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        let faded = faded_mesh(&mesh, viewport, viewport, center);
        assert!(faded.is_valid());
        assert_eq!(faded.texture_id, mesh.texture_id);
        for vertex in &faded.vertices {
            assert!((vertex.uv.x * 400.0 - vertex.pos.x).abs() < 0.01);
            let expected = if vertex.pos.x == 0.0 || vertex.pos.x == 400.0 { 0 } else { 255 };
            assert_eq!(vertex.color.a(), expected);
        }
        assert_eq!(opacity(center, center), 1.0);
        assert_eq!(
            opacity(Rect::from_min_max(egui::pos2(-200.0, 0.0), egui::pos2(40.0, 100.0)), center),
            0.45
        );
        assert!(edge_alpha(30.0, viewport, center) > 0.4 && edge_alpha(30.0, viewport, center) < 0.6);
    }
}
