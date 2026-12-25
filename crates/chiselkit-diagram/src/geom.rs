//! Exact fixed-point geometry. Every coordinate is an integer number of 1/64 px.

pub const PX: i32 = 64;

/// Distance unit used throughout the scene: 1/64 px.
pub type Unit = i32;
pub type Point = (Unit, Unit);

/// A centre and a size. Sizes are even, so both edges are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub x: Unit,
    pub y: Unit,
    pub w: Unit,
    pub h: Unit,
}

impl Frame {
    pub fn rect(self) -> Rect {
        Rect {
            l: self.x - self.w / 2,
            t: self.y - self.h / 2,
            r: self.x + self.w / 2,
            b: self.y + self.h / 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub l: Unit,
    pub t: Unit,
    pub r: Unit,
    pub b: Unit,
}

impl Rect {
    pub fn pad(self, p: Unit) -> Rect {
        Rect {
            l: self.l - p,
            t: self.t - p,
            r: self.r + p,
            b: self.b + p,
        }
    }
    /// Whether the interiors intersect.
    pub fn overlaps(self, o: Rect) -> bool {
        self.l < o.r && o.l < self.r && self.t < o.b && o.t < self.b
    }
    pub fn contains(self, o: Rect) -> bool {
        self.l <= o.l && self.t <= o.t && self.r >= o.r && self.b >= o.b
    }
    pub fn union(self, o: Rect) -> Rect {
        Rect {
            l: self.l.min(o.l),
            t: self.t.min(o.t),
            r: self.r.max(o.r),
            b: self.b.max(o.b),
        }
    }
    pub fn frame(self) -> Frame {
        Frame {
            x: (self.l + self.r) / 2,
            y: (self.t + self.b) / 2,
            w: self.r - self.l,
            h: self.b - self.t,
        }
    }
}

/// The bounding box of an axis-aligned segment.
pub fn span(p: Point, q: Point) -> Rect {
    Rect {
        l: p.0.min(q.0),
        t: p.1.min(q.1),
        r: p.0.max(q.0),
        b: p.1.max(q.1),
    }
}

pub fn length(p: Point, q: Point) -> Unit {
    (p.0 - q.0).abs() + (p.1 - q.1).abs()
}

/// Whether a segment enters the interior of a rectangle.
pub fn enters(p: Point, q: Point, r: Rect) -> bool {
    let s = span(p, q);
    s.l < r.r && s.r > r.l && s.t < r.b && s.b > r.t
}

/// How two axis-aligned segments meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meet {
    Apart,
    /// Each passes through the interior of the other.
    Cross,
    /// A shared run, or an end of one lying on the other.
    Touch,
}

pub fn meet(a: (Point, Point), b: (Point, Point)) -> Meet {
    let (s, t) = (span(a.0, a.1), span(b.0, b.1));
    if s.l > t.r || t.l > s.r || s.t > t.b || t.t > s.b {
        return Meet::Apart;
    }
    let (h, v) = match (s.t == s.b, t.t == t.b) {
        (true, false) => (s, t),
        (false, true) => (t, s),
        _ => return Meet::Touch,
    };
    if h.l < v.l && v.l < h.r && v.t < h.t && h.t < v.b {
        Meet::Cross
    } else {
        Meet::Touch
    }
}

/// The 10 px square an arrowhead occupies behind its tip.
pub fn arrow(points: &[Point]) -> Rect {
    let (tip, tail) = (points[points.len() - 1], points[points.len() - 2]);
    let h = 5 * PX;
    let c = (
        tip.0 + (tail.0 - tip.0).signum() * h,
        tip.1 + (tail.1 - tip.1).signum() * h,
    );
    Rect {
        l: c.0 - h,
        t: c.1 - h,
        r: c.0 + h,
        b: c.1 + h,
    }
}
