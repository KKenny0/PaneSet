use super::paneset_tokens::shape::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Pair,
    Child,
    Tight,
}

pub type Point = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

#[derive(Debug, PartialEq)]
pub struct Joint {
    pub gap: f64,
    pub rest_offset: f64,
    pub path: Vec<Command>,
}

pub fn joint(
    axis: Axis,
    relation: Relation,
    span: f64,
    corner: f64,
    progress: f64,
) -> Option<Joint> {
    if !span.is_finite()
        || span < 2.0
        || !corner.is_finite()
        || corner < 0.0
        || !progress.is_finite()
    {
        return None;
    }
    let p = progress.clamp(0.0, 1.0);
    let base = match relation {
        Relation::Child => JOINT_CHILD,
        Relation::Tight => JOINT_TIGHT,
        Relation::Pair if span < 65.0 => JOINT_TIGHT,
        Relation::Pair if span < 240.0 => JOINT_NARROW,
        Relation::Pair if axis == Axis::Horizontal => JOINT_ROW,
        Relation::Pair => JOINT_PAIR,
    };
    let travel = if relation == Relation::Pair {
        JOINT_TRAVEL
    } else {
        JOINT_CHILD
    };
    let gap = base + (JOINT_DETACHED - base) * p + (std::f64::consts::PI * p).sin() * travel * 0.48;
    let mut result = Joint {
        gap,
        rest_offset: base - gap,
        path: Vec::new(),
    };
    if p >= JOINT_BREAK || gap < 1.0 {
        return Some(result);
    }
    let edge = (span * JOINT_ROOT)
        .clamp(JOINT_MIN, JOINT_MAX)
        .max((span * 0.25).min(corner));
    let left = edge.min(span * 0.225).max(1.0);
    let right = span - left;
    let half = gap * 0.5;
    let max_depth = span * 0.5 - left;
    let depth =
        max_depth.min(half + (max_depth - half).max(0.0) * (p / JOINT_BREAK).powf(JOINT_POWER));
    let dx = depth * JOINT_ARC;
    let dy = half * JOINT_ARC;
    let xy = |x, y| {
        if axis == Axis::Horizontal {
            [y, x]
        } else {
            [x, y]
        }
    };
    use Command::*;
    result.path = vec![
        Move(xy(left, -JOINT_OVERLAP)),
        Line(xy(right, -JOINT_OVERLAP)),
        Line(xy(right, 0.0)),
        Cubic(
            xy(right - dx, 0.0),
            xy(right - depth, half - dy),
            xy(right - depth, half),
        ),
        Cubic(
            xy(right - depth, half + dy),
            xy(right - dx, gap),
            xy(right, gap),
        ),
        Line(xy(right, gap + JOINT_OVERLAP)),
        Line(xy(left, gap + JOINT_OVERLAP)),
        Line(xy(left, gap)),
        Cubic(
            xy(left + dx, gap),
            xy(left + depth, half + dy),
            xy(left + depth, half),
        ),
        Cubic(
            xy(left + depth, half - dy),
            xy(left + dx, 0.0),
            xy(left, 0.0),
        ),
        Close,
    ];
    Some(result)
}
