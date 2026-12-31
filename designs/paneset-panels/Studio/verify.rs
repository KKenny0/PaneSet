#[path = "../Native/joint.rs"]
pub mod joint;
#[path = "../Native/paneset_tokens.rs"]
pub mod paneset_tokens;

use joint::{Axis, Command, Relation, joint};

#[unsafe(no_mangle)]
pub extern "C" fn coordinate(
    horizontal: bool,
    kind: u32,
    span: f64,
    radius: f64,
    progress: f64,
    index: usize,
) -> f64 {
    let axis = if horizontal {
        Axis::Horizontal
    } else {
        Axis::Vertical
    };
    let relation = match kind {
        0 => Relation::Pair,
        1 => Relation::Child,
        2 => Relation::Tight,
        _ => return f64::NAN,
    };
    let Some(c) = joint(axis, relation, span, radius, progress) else {
        return f64::NAN;
    };
    let mut data = vec![c.gap, c.rest_offset];
    for command in c.path {
        match command {
            Command::Move(a) | Command::Line(a) => data.extend(a),
            Command::Cubic(a, b, c) => {
                data.extend(a);
                data.extend(b);
                data.extend(c);
            }
            Command::Close => (),
        }
    }
    data.get(index).copied().unwrap_or(f64::NAN)
}
