//! The Selection tool's dotted overlay for merged art. Keep the ordinary boxes
//! for mixed selections and when the overlay would exceed its per-frame budget.

use super::{Tool, Workspace, ops};
use egui::{Color32, Mesh, Pos2, Rect, Vec2};
use flare_document::Content;

const MAX_DOTS: usize = 65_536;
const MAX_EDGES: usize = 25_000;
const MAX_CROSSINGS: usize = 100_000;
const GAP: f32 = 5.;

fn dot(mesh: &mut Mesh, at: Pos2) -> Option<()> {
    if mesh.vertices.len() / 4 >= MAX_DOTS {
        return None;
    }
    mesh.add_colored_rect(
        Rect::from_center_size(at, Vec2::splat(2.)),
        Color32::from_rgb(52, 122, 255),
    );
    Some(())
}

/// Non-zero winding across each visible row, so holes stay clear.
fn fill(mesh: &mut Mesh, rows: &mut [Vec<(f32, i32)>], clip: Rect) -> Option<()> {
    for (index, row) in rows.iter_mut().enumerate() {
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        let mut left = clip.left();
        let y = clip.top() + (index as f32 + 0.5) * GAP;
        for &(right, delta) in row.iter() {
            if winding != 0 && y <= clip.bottom() {
                let start = (left.max(clip.left()) / GAP).ceil() as i32;
                let end = (right.min(clip.right()) / GAP).ceil() as i32;
                for x in start..end {
                    dot(mesh, Pos2::new(x as f32 * GAP, y))?;
                }
            }
            winding += delta;
            left = right;
        }
        row.clear();
    }
    Some(())
}

impl Workspace {
    pub(super) fn selection_dots(&self, clip: Rect, origin: Pos2, scale: f32) -> Option<Mesh> {
        if self.tool != Tool::Select
            || self.selected.is_none()
            || !clip.is_positive()
            || clip.height() > 16384.
        {
            return None;
        }
        let scene = self.scene_id()?;
        let mut mesh = Mesh::default();
        let mut rows = vec![Vec::new(); (clip.height() / GAP).ceil() as usize];
        let mut budget = MAX_EDGES;
        let mut crossings = MAX_CROSSINGS;
        for at in self.selection_all() {
            let Content::Shape(shape) = ops::find_element(self.document(), scene, at)? else {
                return None;
            };
            if !shape.is_merged() {
                return None;
            }
            budget = budget.checked_sub(shape.path().len())?;
            let area = !shape.fill_is_invisible();
            let screen = |p: glamx::DVec2| origin + Vec2::new(p.x as f32, p.y as f32) * scale;
            for line in flare_eval::flatten(shape.path()) {
                budget = budget.checked_sub(line.len())?;
                for (a, b) in line.iter().zip(line.iter().cycle().skip(1)).take(if area {
                    line.len()
                } else {
                    line.len().saturating_sub(1)
                }) {
                    let (a, b) = (screen(*a), screen(*b));
                    if !a.is_finite() || !b.is_finite() {
                        return None;
                    }
                    if area {
                        let index = |y: f32| {
                            (((y - clip.top()) / GAP - 0.5).ceil() as usize).min(rows.len())
                        };
                        let start = index(a.y.min(b.y));
                        let end = index(a.y.max(b.y));
                        crossings = crossings.checked_sub(end - start)?;
                        for (i, row) in rows[start..end].iter_mut().enumerate() {
                            let y = clip.top() + ((start + i) as f32 + 0.5) * GAP;
                            let x = a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y));
                            row.push((x, if b.y > a.y { 1 } else { -1 }));
                        }
                    } else {
                        let steps = (a.distance(b) / GAP).ceil() as usize;
                        crossings = crossings.checked_sub(steps)?;
                        for j in 0..steps {
                            let p = a + (b - a) * (j as f32 / steps as f32);
                            if clip.contains(p) {
                                dot(&mut mesh, p)?;
                            }
                        }
                    }
                }
            }
            if area {
                crossings = crossings.checked_sub(rows.len())?;
                fill(&mut mesh, &mut rows, clip)?;
            }
        }
        (!mesh.vertices.is_empty()).then_some(mesh)
    }
}
