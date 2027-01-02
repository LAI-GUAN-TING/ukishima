//! What hangs on a piece of glass at Christmas: a string of small lights along its lower edge, and a hat.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, ui_color, Glass};
use crate::play::hop;
use crate::snow::slope;
use crate::Painter;
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}
const COLORS: [Color; 4] = [rgb(1.0, 0.33, 0.30), rgb(1.0, 0.80, 0.32), rgb(0.36, 0.86, 0.45), rgb(0.38, 0.68, 1.0)];
/// From one light to the next, in units of the interface, and the room around the glass.
const PITCH: f32 = 17.0;
const ROOM: f32 = 14.0;
/// How far they hang down, clear of the marks under open apps.
const LOW: f32 = 2.5;
/// How bright their glow is when there is no music.
const REST: f32 = 0.30;

pub struct Lights {
    gfx: Rc<Gfx>,
    root: ShapeVisual,
    glow: [CompositionColorBrush; 4],
    bulb: [CompositionColorBrush; 4],
    size: (f32, f32, f32),
    k: f32,
    shown: Cell<bool>,
}

/// Where the lights hang on glass of that size: along the lower edge, and up the corners a little.
pub fn bulbs(size: (f32, f32, f32), k: f32) -> Vec<(f32, f32)> {
    let edge = size.2 * 0.5;
    let room = size.0 - edge * 2.0;
    if room <= 0.0 {
        return vec![];
    }
    let n = (room / (PITCH * k)).round().max(1.0);
    (0..=n as usize)
        .map(|i| {
            let x = edge + room * i as f32 / n;
            (x, size.1 - slope(x, size))
        })
        .collect()
}

impl Lights {
    pub fn new(gfx: &Rc<Gfx>, glass: &Glass, k: f32) -> Result<Lights> {
        let c = &gfx.compositor;
        let root = c.CreateShapeVisual()?;
        root.SetOpacity(0.0)?;
        glass.crown(&root.cast()?, ROOM * k, ROOM * k)?;
        glass.above.Children()?.InsertAtBottom(&root)?;
        let brush = |col: Color| c.CreateColorBrushWithColor(ui_color(col));
        let [a, b, d, e] = COLORS;
        Ok(Lights {
            gfx: gfx.clone(),
            root,
            glow: [brush(a.alpha(REST))?, brush(b.alpha(REST))?, brush(d.alpha(REST))?, brush(e.alpha(REST))?],
            bulb: [brush(a)?, brush(b)?, brush(d)?, brush(e)?],
            size: (0.0, 0.0, 0.0),
            k,
            shown: Cell::new(false),
        })
    }
    pub fn remove(&self, glass: &Glass) {
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.root));
    }
    pub fn show(&self, on: bool, time: Duration) -> Result<()> {
        if self.shown.replace(on) == on {
            return Ok(());
        }
        fade(&self.root, None, on as u8 as f32, if on { time * 2 } else { time / 2 }, Duration::ZERO)
    }
    pub fn fit(&mut self, w: f32, h: f32, r: f32) -> Result<()> {
        let size = (w, h, r.min(h / 2.0));
        if self.size == size {
            return Ok(());
        }
        self.size = size;
        let (k, c) = (self.k, &self.gfx.compositor);
        let shapes = self.root.Shapes()?;
        shapes.Clear()?;
        self.root.SetSize(Vector2 { X: w + 2.0 * ROOM * k, Y: h + 2.0 * ROOM * k })?;
        for (i, (x, y)) in bulbs(size, k).into_iter().enumerate() {
            for (rx, ry, brush) in [(6.0, 6.0, &self.glow[i % 4]), (3.4, 3.8, &self.glow[i % 4]), (2.0, 2.5, &self.bulb[i % 4])] {
                let geo = c.CreateEllipseGeometry()?;
                geo.SetRadius(Vector2 { X: rx * k, Y: ry * k })?;
                let s = c.CreateSpriteShapeWithGeometry(&geo)?;
                s.SetFillBrush(brush)?;
                s.SetOffset(Vector2 { X: x + ROOM * k, Y: y + (ROOM + LOW) * k })?;
                shapes.Append(&s)?;
            }
        }
        Ok(())
    }
    /// How loud the parts of the music are, 0–1: each colour glows with one of them.
    pub fn dance(&self, levels: &[f32; 5]) -> Result<()> {
        if !self.shown.get() {
            return Ok(());
        }
        for ((b, col), v) in self.glow.iter().zip(COLORS).zip(levels) {
            b.SetColor(ui_color(col.alpha(REST + (0.85 - REST) * v.clamp(0.0, 1.0))))?;
        }
        Ok(())
    }
}

/// The room a hat takes, in units of the interface.
pub const HAT: (f32, f32) = (36.0, 30.0);

/// A red hat with a white brim, whose tip has fallen over to the right.
pub fn hat(p: &Painter, x: f32, y: f32) {
    let (red, dark, white) = (rgb(0.86, 0.20, 0.23), rgb(0.66, 0.12, 0.17), rgb(0.97, 0.98, 1.0));
    let at = |v: [(f32, f32); 2]| v.map(|(a, b)| (a + x, b + y));
    // What hangs down is behind, and in the shade.
    p.curve((x + 15.0, y + 5.0), &[at([(27.0, 2.0), (32.0, 15.0)]), at([(26.0, 12.0), (20.0, 15.0)])], dark);
    p.curve((x + 4.0, y + 23.0), &[at([(5.0, 7.0), (17.0, 3.5)]), at([(24.0, 3.5), (27.0, 9.0)]), at([(22.0, 8.0), (22.5, 13.0)]), at([(25.0, 17.0), (26.0, 23.0)])], red);
    p.circle(x + 31.5, y + 16.0, 3.7, white);
    p.fill(rect(x + 1.5, y + 20.5, 27.0, 7.5), 3.75, white);
}

pub struct Hat {
    root: ContainerVisual,
    jump: ContainerVisual,
    layer: Layer,
    k: f32,
    shown: Cell<bool>,
}
impl Hat {
    /// On the left shoulder of the glass.
    pub fn new(gfx: &Rc<Gfx>, glass: &Glass, k: f32) -> Result<Hat> {
        let c = &gfx.compositor;
        let (root, stand, jump) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let layer = gfx.layer()?;
        jump.Children()?.InsertAtTop(&layer.visual)?;
        jump.SetCenterPoint(Vector3 { X: 15.0 * k, Y: 27.0 * k, Z: 0.0 })?;
        stand.Children()?.InsertAtTop(&jump)?;
        stand.SetCenterPoint(Vector3 { X: 15.0 * k, Y: 27.0 * k, Z: 0.0 })?;
        stand.SetRotationAngleInDegrees(-24.0)?;
        root.Children()?.InsertAtTop(&stand)?;
        root.SetOpacity(0.0)?;
        glass.crown(&root.cast()?, 3.0 * k, 20.0 * k)?;
        // In front of the snow, which was put at the bottom.
        glass.above.Children()?.InsertAtTop(&root)?;
        let h = Hat { root, jump, layer, k, shown: Cell::new(false) };
        h.paint()?;
        Ok(h)
    }
    fn paint(&self) -> Result<()> {
        self.layer.paint(HAT.0, HAT.1, self.k, |p| hat(p, 0.0, 0.0))
    }
    /// The graphics device may have been replaced.
    pub fn check(&self) -> Result<()> {
        if self.layer.stale() {
            self.paint()?;
        }
        Ok(())
    }
    pub fn remove(&self, glass: &Glass) {
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.root));
    }
    pub fn show(&self, on: bool, time: Duration) -> Result<()> {
        if self.shown.replace(on) == on {
            return Ok(());
        }
        fade(&self.root, None, on as u8 as f32, if on { time * 2 } else { time / 2 }, Duration::ZERO)
    }
    pub fn hop(&self, time: Duration) -> Result<()> {
        hop(&self.jump.cast()?, 9.0 * self.k, time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lights_hang_on_the_lower_edge() {
        for w in [44.0, 200.0, 640.0] {
            let b = bulbs((w, 44.0, 22.0), 1.0);
            assert!(b.len() >= 2 && b.iter().all(|(x, y)| *x > 0.0 && *x < w && *y <= 44.0 && *y > 36.0), "{b:?}");
        }
    }
}
