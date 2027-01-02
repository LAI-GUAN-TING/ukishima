//! Snow lying on a piece of glass. It is made of round heaps that overlap, so it can fall off in one place and stay in
//! another. Everything runs in the compositor, and nothing is drawn again while it lies still.
use crate::gfx::Gfx;
use crate::glass::{fade, span, ui_color, Glass};
use crate::Painter;
use smooth_shapes::color::Color;
use smooth_shapes::Rect;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// From one heap to the next, in units of the interface.
const PITCH: f32 = 7.5;
/// Room above the glass for the highest heap, and below its upper edge for what falls.
const ABOVE: f32 = 12.0;
const BELOW: f32 = 74.0;
const ASIDE: f32 = 24.0;

/// One heap: its shade, and the snow in front of it.
struct Heap {
    parts: [CompositionSpriteShape; 2],
    x: f32,
    y: f32,
    /// Until then it is falling or growing again.
    busy: Cell<Option<Instant>>,
}

pub struct Snow {
    gfx: Rc<Gfx>,
    root: ShapeVisual,
    /// Shades lie behind all of the snow, or every heap would have an outline of its own.
    layers: [CompositionContainerShape; 2],
    brushes: [CompositionColorBrush; 2],
    heaps: Vec<Heap>,
    /// Width, height, radius of the glass.
    size: (f32, f32, f32),
    k: f32,
    seed: u32,
    falls: Cell<u32>,
    shown: Cell<bool>,
}

/// Always the same number between 0 and 1 for the same two.
fn chance(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ 0x27d4_eb2f;
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}
/// How far below its highest line the glass begins at `x`, where its corners are round.
pub fn slope(x: f32, (w, _, r): (f32, f32, f32)) -> f32 {
    let d = x.min(w - x).max(0.0);
    if d >= r {
        0.0
    } else {
        r - (r * r - (r - d).powi(2)).max(0.0).sqrt()
    }
}
/// How steep it is there, in degrees: up on the left, down on the right.
pub fn tilt(x: f32, (w, h, r): (f32, f32, f32)) -> f32 {
    let step = |x: f32| slope(x, (w, h, r));
    ((step(x + 0.5) - step(x - 0.5)).atan().to_degrees()).clamp(-50.0, 50.0)
}
/// Where the heaps lie on glass of that size. Nothing stays on the steep part of a corner.
pub fn places(size: (f32, f32, f32), k: f32) -> Vec<f32> {
    let edge = size.2 * 0.34;
    let room = size.0 - edge * 2.0;
    if room <= 0.0 {
        return vec![];
    }
    let n = (room / (PITCH * k)).floor() as usize;
    // What is left over is shared by both ends.
    let first = edge + (room - n as f32 * PITCH * k) / 2.0;
    (0..=n).map(|i| first + i as f32 * PITCH * k).collect()
}

impl Snow {
    pub fn new(gfx: &Rc<Gfx>, glass: &Glass, k: f32, seed: u32) -> Result<Snow> {
        let c = &gfx.compositor;
        let root = c.CreateShapeVisual()?;
        let layers = [c.CreateContainerShape()?, c.CreateContainerShape()?];
        for l in &layers {
            l.SetOffset(Vector2 { X: ASIDE * k, Y: ABOVE * k })?;
            root.Shapes()?.Append(l)?;
        }
        let brushes = [c.CreateColorBrushWithColor(ui_color(Color { r: 0.36, g: 0.48, b: 0.66, a: 0.55 }))?, c.CreateColorBrushWithColor(ui_color(Color { r: 0.96, g: 0.98, b: 1.0, a: 1.0 }))?];
        root.SetOpacity(0.0)?;
        glass.crown(&root.cast()?, ASIDE * k, ABOVE * k)?;
        // Icons that grow under the pointer come out in front of it.
        glass.above.Children()?.InsertAtBottom(&root)?;
        Ok(Snow { gfx: gfx.clone(), root, layers, brushes, heaps: vec![], size: (0.0, 0.0, 0.0), k, seed, falls: Cell::new(0), shown: Cell::new(false) })
    }
    pub fn remove(&self, glass: &Glass) {
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.root));
    }
    /// A panel that has grown out of the glass has none.
    pub fn show(&self, on: bool, time: Duration) -> Result<()> {
        if self.shown.replace(on) == on {
            return Ok(());
        }
        fade(&self.root, None, on as u8 as f32, if on { time * 2 } else { time / 2 }, Duration::ZERO)
    }
    /// Lie on glass of another size. New snow gathers slowly, unless nothing may move.
    pub fn fit(&mut self, w: f32, h: f32, r: f32, still: bool) -> Result<()> {
        let size = (w, h, r.min(h / 2.0));
        if self.size == size {
            return Ok(());
        }
        let first = self.heaps.is_empty();
        self.size = size;
        let k = self.k;
        self.root.SetSize(Vector2 { X: w + 2.0 * ASIDE * k, Y: (ABOVE + BELOW) * k })?;
        let places = places(size, k);
        while self.heaps.len() > places.len() {
            let gone = self.heaps.pop().unwrap();
            for (l, p) in self.layers.iter().zip(&gone.parts) {
                let at = l.Shapes()?;
                let mut i = 0;
                if at.IndexOf(p, &mut i)? {
                    at.RemoveAt(i)?;
                }
            }
        }
        for (i, x) in places.into_iter().enumerate() {
            let n = i as u32;
            let y = slope(x, size) + (0.6 + 1.6 * chance(self.seed, n * 3 + 1)) * k;
            if let Some(h) = self.heaps.get_mut(i) {
                (h.x, h.y) = (x, y);
                // One that is on its way comes back to the new place.
                h.busy.set(None);
                for p in &h.parts {
                    p.SetRotationAngleInDegrees(tilt(x, size))?;
                    settle(p, (x, y))?;
                }
                continue;
            }
            // Smaller towards the ends, so that it runs out instead of stopping.
            let end = (0.62 + 0.38 * (x.min(w - x) / size.2.max(1.0) - 0.34) / 0.66).clamp(0.62, 1.0);
            let (rx, ry) = ((7.6 + 3.0 * chance(self.seed, n * 3 + 2)) * k * end.sqrt(), (3.6 + 2.6 * chance(self.seed, n * 3 + 3)) * k * end);
            let heap = Heap { parts: [self.part(0, rx + 0.9 * k, ry + 1.1 * k)?, self.part(1, rx, ry)?], x, y, busy: Cell::new(None) };
            for p in &heap.parts {
                p.SetRotationAngleInDegrees(tilt(x, size))?;
                settle(p, (x, y))?;
                if !still {
                    let wait = if first { 0.3 + 1.6 * chance(self.seed, n + 900) } else { 0.5 };
                    self.gather(p, Duration::from_secs_f32(wait))?;
                }
            }
            self.heaps.push(heap);
        }
        Ok(())
    }
    fn part(&self, layer: usize, rx: f32, ry: f32) -> Result<CompositionSpriteShape> {
        let c = &self.gfx.compositor;
        let geo = c.CreateEllipseGeometry()?;
        geo.SetRadius(Vector2 { X: rx, Y: ry })?;
        let s = c.CreateSpriteShapeWithGeometry(&geo)?;
        s.SetFillBrush(&self.brushes[layer])?;
        self.layers[layer].Shapes()?.Append(&s)?;
        Ok(s)
    }
    fn gather(&self, p: &CompositionSpriteShape, wait: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        let a = c.CreateVector2KeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, Vector2 { X: 0.0, Y: 0.0 })?;
        a.InsertKeyFrame(1.0, Vector2 { X: 1.0, Y: 1.0 })?;
        a.SetDuration(span(Duration::from_millis(1400)))?;
        a.SetDelayTime(span(wait))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        p.StartAnimation(h!("Scale"), &a)
    }
    /// Something goes over it from `a` to `b`: what lies there falls.
    pub fn brush(&self, a: f32, b: f32) -> usize {
        let (a, b) = (a.min(b) - 9.0 * self.k, a.max(b) + 9.0 * self.k);
        self.drop_where(|h, _| (a..=b).contains(&h.x))
    }
    /// The glass gives a jerk: about that part of the snow falls.
    pub fn shake(&self, part: f32) -> usize {
        let salt = self.falls.get();
        self.drop_where(|_, i| chance(self.seed ^ salt, i as u32 + 77) < part)
    }
    fn drop_where(&self, which: impl Fn(&Heap, usize) -> bool) -> usize {
        if !self.shown.get() {
            return 0;
        }
        let now = Instant::now();
        let mut n = 0;
        for (i, h) in self.heaps.iter().enumerate() {
            if h.busy.get().is_none_or(|t| now >= t) && which(h, i) {
                self.falls.set(self.falls.get().wrapping_add(1));
                let salt = self.falls.get();
                let all = Duration::from_secs_f32(9.0 + 5.0 * chance(salt, 5));
                h.busy.set(Some(now + all));
                let to = ((chance(salt, 1) - 0.5) * 26.0 * self.k, (34.0 + 26.0 * chance(salt, 2)) * self.k);
                let fall = 0.50 + 0.25 * chance(salt, 3);
                for p in &h.parts {
                    let _ = self.tumble(p, (h.x, h.y), to, fall, all);
                }
                n += 1;
            }
        }
        n
    }
    /// Fall, be gone for a while, and gather again in the old place. All in one go, so nobody has to come back for it.
    fn tumble(&self, p: &CompositionSpriteShape, (x, y): (f32, f32), (dx, dy): (f32, f32), fall: f32, all: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        let down = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.0 }, Vector2 { X: 0.9, Y: 0.6 })?;
        let slow = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.3, Y: 0.0 }, Vector2 { X: 0.3, Y: 1.0 })?;
        let end = fall / all.as_secs_f32();
        let way = c.CreateVector2KeyFrameAnimation()?;
        way.InsertKeyFrame(0.0, Vector2 { X: x, Y: y })?;
        way.InsertKeyFrameWithEasingFunction(end, Vector2 { X: x + dx, Y: y + dy }, &down)?;
        // It has no size on the way back.
        way.InsertKeyFrame(end + 0.05, Vector2 { X: x, Y: y })?;
        way.InsertKeyFrame(1.0, Vector2 { X: x, Y: y })?;
        way.SetDuration(span(all))?;
        let size = c.CreateVector2KeyFrameAnimation()?;
        let (one, none) = (Vector2 { X: 1.0, Y: 1.0 }, Vector2 { X: 0.0, Y: 0.0 });
        size.InsertKeyFrame(0.0, one)?;
        // Heaps are flat, and a lump that falls is round.
        size.InsertKeyFrame(end * 0.3, Vector2 { X: 0.42, Y: 0.8 })?;
        size.InsertKeyFrame(end * 0.75, Vector2 { X: 0.30, Y: 0.55 })?;
        size.InsertKeyFrame(end, none)?;
        size.InsertKeyFrame(0.62, none)?;
        size.InsertKeyFrameWithEasingFunction(1.0, one, &slow)?;
        size.SetDuration(span(all))?;
        p.StartAnimation(h!("Offset"), &way)?;
        p.StartAnimation(h!("Scale"), &size)
    }
}
/// A short flurry above a piece of the bar: flakes come down over `area`, in pixels of the overlay, and are gone at its
/// lower edge. Says how long it takes until nothing of it is left. Nothing goes on for ever, since that would keep the
/// graphics card awake.
pub fn flurry(gfx: &Gfx, area: Rect, k: f32, seed: u32, spread: Duration) -> Result<(ShapeVisual, Duration)> {
    let c = &gfx.compositor;
    let v = c.CreateShapeVisual()?;
    let side = 16.0 * k;
    v.SetOffset(Vector3 { X: area.x - side, Y: area.y, Z: 0.0 })?;
    v.SetSize(Vector2 { X: area.w + 2.0 * side, Y: area.h })?;
    let white = c.CreateColorBrushWithColor(ui_color(Color { r: 0.97, g: 0.985, b: 1.0, a: 0.92 }))?;
    let n = ((area.w / (24.0 * k)).round() as u32).clamp(3, 48);
    for i in 0..n {
        let any = |j: u32| chance(seed, i * 7 + j);
        let r = (1.0 + 1.5 * any(0)) * k;
        let geo = c.CreateEllipseGeometry()?;
        geo.SetRadius(Vector2 { X: r, Y: r })?;
        let s = c.CreateSpriteShapeWithGeometry(&geo)?;
        s.SetFillBrush(&white)?;
        let x = side + area.w * (i as f32 + any(1)) / n as f32;
        let (sway, drift) = ((any(2) - 0.5) * 2.0 * side, (any(3) - 0.5) * side);
        // Small ones are further away, and slower.
        let time = Duration::from_secs_f32(4.6 - 1.6 * any(0) + any(4));
        let wait = spread.mul_f32(any(5));
        let way = c.CreateVector2KeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        for (t, x, y) in [(0.0, x, 0.0), (0.35, x + sway * 0.6, area.h * 0.35), (0.7, x + drift - sway * 0.2, area.h * 0.7), (1.0, x + drift, area.h - r)] {
            way.InsertKeyFrameWithEasingFunction(t, Vector2 { X: x, Y: y }, &linear)?;
        }
        let size = c.CreateVector2KeyFrameAnimation()?;
        for (t, v) in [(0.0, 0.0), (0.18, 1.0), (0.92, 1.0), (1.0, 0.0)] {
            size.InsertKeyFrame(t, Vector2 { X: v, Y: v })?;
        }
        for (name, a) in [(h!("Offset"), &way), (h!("Scale"), &size)] {
            a.SetDuration(span(time))?;
            a.SetDelayTime(span(wait))?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            s.StartAnimation(name, a)?;
        }
        v.Shapes()?.Append(&s)?;
    }
    Ok((v, spread + Duration::from_millis(5700)))
}
/// Snow on the upper edge of something that is painted, and does not move.
pub fn paint(p: &Painter, r: Rect, radius: f32, seed: u32) {
    let size = (r.w, r.h, radius);
    for (more, col) in [(1.0, Color { r: 0.36, g: 0.48, b: 0.66, a: 0.55 }), (0.0, Color { r: 0.96, g: 0.98, b: 1.0, a: 1.0 })] {
        let mut x = radius * 0.3;
        let mut i = 0;
        while x <= r.w - radius * 0.3 {
            let big = 3.4 + 2.2 * chance(seed, i);
            p.circle(r.x + x, r.y + slope(x, size) + 0.6, big + more, col);
            x += 4.0;
            i += 1;
        }
    }
}
/// Lie there, whole, whatever it was doing.
fn settle(p: &CompositionSpriteShape, (x, y): (f32, f32)) -> Result<()> {
    let c = p.Compositor()?;
    for (name, v) in [(h!("Offset"), Vector2 { X: x, Y: y }), (h!("Scale"), Vector2 { X: 1.0, Y: 1.0 })] {
        let a = c.CreateVector2KeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, v)?;
        a.InsertKeyFrame(1.0, v)?;
        a.SetDuration(span(Duration::from_millis(1)))?;
        p.StartAnimation(name, &a)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_lies_on_the_glass_and_not_beside_it() {
        for w in [40.0, 57.0, 200.0, 813.0] {
            let size = (w, 44.0, 22.0);
            let p = places(size, 1.0);
            assert!(p.iter().all(|x| *x >= 22.0 * 0.34 && *x <= w - 22.0 * 0.34), "{w}: {p:?}");
            assert!((p[0] - (w - p.last().unwrap())).abs() < 0.01, "the same on both sides");
            // Never so steep that it would slide off.
            assert!(p.iter().all(|x| slope(*x, size) < 22.0 * 0.4));
        }
        assert!(places((10.0, 44.0, 22.0), 1.0).is_empty());
        assert!(tilt(6.0, (200.0, 44.0, 22.0)) < -20.0 && tilt(194.0, (200.0, 44.0, 22.0)) > 20.0 && tilt(100.0, (200.0, 44.0, 22.0)) == 0.0);
        assert_eq!(slope(100.0, (200.0, 44.0, 22.0)), 0.0);
        assert!((slope(0.0, (200.0, 44.0, 22.0)) - 22.0).abs() < 0.01);
    }
    #[test]
    fn chance_is_spread_out() {
        let all: Vec<f32> = (0..1000).map(|i| chance(7, i)).collect();
        assert!(all.iter().all(|v| (0.0..=1.0).contains(v)));
        let mean = all.iter().sum::<f32>() / 1000.0;
        assert!((0.45..0.55).contains(&mean), "{mean}");
    }
}
