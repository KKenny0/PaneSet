use std::{cell::RefCell, rc::Rc};
use windows::{Win32::Graphics::DirectWrite::DWRITE_CLUSTER_METRICS, core::Result};

use super::{
    GraphicsContext, TextStyle,
    typography::{Line, width},
};
use crate::paper::tokens;

#[derive(Default)]
struct Label {
    width: u32,
    value: Rc<str>,
}

#[derive(Default)]
struct Match {
    prefix: u32,
    tile: RefCell<Label>,
    row: RefCell<Label>,
}

pub struct Titles(Vec<Match>);

impl Titles {
    pub fn new<'a>(items: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let mut sorted = items.enumerate().collect::<Vec<_>>();
        let mut hints = (0..sorted.len())
            .map(|_| Match::default())
            .collect::<Vec<_>>();
        sorted.sort_unstable_by_key(|(_, item)| *item);
        for pair in sorted.windows(2) {
            let (a, (app, left)) = pair[0];
            let (b, (other, right)) = pair[1];
            if app != other || left == right {
                continue;
            }
            let shared = left
                .encode_utf16()
                .zip(right.encode_utf16())
                .take_while(|(x, y)| x == y)
                .count() as u32;
            hints[a].prefix = hints[a].prefix.max(shared);
            hints[b].prefix = hints[b].prefix.max(shared);
        }
        for group in sorted.chunk_by(|left, right| left.1 == right.1) {
            if group.len() > 1 {
                let prefix = hints[group[0].0]
                    .prefix
                    .max(hints[group[group.len() - 1].0].prefix);
                for &(index, _) in group {
                    hints[index].prefix = prefix;
                }
            }
        }
        Self(hints)
    }

    pub fn label(
        &self,
        ctx: &GraphicsContext,
        index: usize,
        title: &str,
        style: TextStyle,
        available: f32,
    ) -> Rc<str> {
        let hint = &self.0[index];
        let store = if style == TextStyle::Caption {
            &hint.row
        } else {
            &hint.tile
        };
        let span = available.floor().max(1.) as u32;
        if store.borrow().width != span {
            let value = abbreviate(ctx, title, hint.prefix, style, span as f32).unwrap_or_default();
            store.replace(Label {
                width: span,
                value: Rc::from(value.as_deref().unwrap_or(title)),
            });
        }
        Rc::clone(&store.borrow().value)
    }
}

fn abbreviate(
    ctx: &GraphicsContext,
    source: &str,
    prefix: u32,
    style: TextStyle,
    available: f32,
) -> Result<Option<String>> {
    if source.is_empty() {
        return Ok(None);
    }
    let line = Line::new(ctx, source, style, tokens::SIZE_32)?;
    if line.width <= available {
        return Ok(None);
    }
    let wide: Vec<_> = source.encode_utf16().collect();
    let mut metrics = vec![DWRITE_CLUSTER_METRICS::default(); wide.len()];
    let mut n = 0;
    unsafe {
        line.layout.GetClusterMetrics(Some(&mut metrics), &mut n)?;
    }
    let mut stops = vec![(0_usize, 0_f32)];
    for glyph in &metrics[..n as usize] {
        let (i, w) = *stops.last().unwrap();
        stops.push((i + glyph.length as usize, w + glyph.width));
    }
    let last = stops.len() - 1;
    let ellipsis = width(ctx, "…", style);
    if last < 3 || stops[last].0 != wide.len() || available <= 2. * ellipsis {
        return Ok(None);
    }
    let mut head = stops
        .partition_point(|&(_, x)| x <= available / 3.)
        .saturating_sub(1);
    let differing = stops
        .partition_point(|&(i, _)| i <= prefix as usize)
        .saturating_sub(1)
        .min(last - 1);
    let anchor = if differing < head || prefix == 0 {
        last - 1
    } else {
        differing
    };
    if prefix > 0
        && let Some(revision) = revision_label(
            source,
            &wide,
            &stops,
            differing,
            available - ellipsis - tokens::SPACE_2,
        )
    {
        return Ok(Some(revision));
    }
    head = head.min(anchor);
    let mut start = anchor;
    let mut end = anchor + 1;
    let fits = |a: usize, b: usize| {
        let gap = if a == head { 0. } else { ellipsis };
        let tail = if b == last { 0. } else { ellipsis };
        stops[head].1 + gap + stops[b].1 - stops[a].1 + tail <= available - tokens::SPACE_2
    };
    if !fits(start, end) {
        return Ok(None);
    }
    loop {
        let expand_right = end < last && fits(start, end + 1);
        let expand_left = start > head && fits(start - 1, end);
        if expand_right && (!expand_left || end - anchor <= anchor - start + 1) {
            end += 1;
        } else if expand_left {
            start -= 1;
        } else {
            break;
        }
    }
    let mut label = String::new();
    let Some(left) = String::from_utf16(&wide[..stops[head].0]).ok() else {
        return Ok(None);
    };
    let Some(right) = String::from_utf16(&wide[stops[start].0..stops[end].0]).ok() else {
        return Ok(None);
    };
    label.push_str(&left);
    if head < start {
        label.push('…');
    }
    label.push_str(&right);
    if end < last {
        label.push('…');
    }
    Ok(Some(label))
}

fn revision_label(
    source: &str,
    wide: &[u16],
    stops: &[(usize, f32)],
    anchor: usize,
    budget: f32,
) -> Option<String> {
    let before = String::from_utf16(&wide[..stops[anchor].0]).ok()?;
    let (separator, mark) = before
        .rmatch_indices(['·', '|', '—', '–', '/', '\\', '：', ':'])
        .next()?;
    let suffix = source[separator + mark.len()..].trim_start();
    let suffix_at = wide.len().checked_sub(suffix.encode_utf16().count())?;
    let first = stops.binary_search_by_key(&suffix_at, |v| v.0).ok()?;
    if first > anchor || suffix.is_empty() {
        return None;
    }
    let room = budget - (stops.last()?.1 - stops[first].1);
    if room < 0. {
        return None;
    }
    let mut start = source[..separator].trim_end();
    for (open, close) in [('（', '）'), ('(', ')'), ('[', ']'), ('【', '】')] {
        if start.ends_with(close)
            && let Some((base, _)) = start.rsplit_once(open)
            && !base.trim().is_empty()
        {
            start = base.trim_end();
            break;
        }
    }
    let limit = start.encode_utf16().count();
    let end = stops
        .partition_point(|&(offset, width)| offset <= limit && width <= room)
        .saturating_sub(1);
    let left = String::from_utf16(&wide[..stops[end].0]).ok()?;
    Some(format!("{}…{}", left.trim_end(), suffix))
}
