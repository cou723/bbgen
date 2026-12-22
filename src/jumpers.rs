//! The pre-cut jumpers someone has: one colour to a length. Told them (`jumpers:`), bbgen draws each flat wire in
//! the colour of the jumper to reach for, and says which wires no jumper fits.

use crate::circuit::{aligned, is_color, Circuit, Issue, Wire};
use crate::val::Val;

#[derive(Debug)]
pub struct Stock {
    /// (holes a jumper skips, its colour)
    colors: Vec<(i64, String)>,
    /// holes to add between a terminal row and a rail, for boards whose rails lie further off than drawn
    rail_extra: i64,
}

pub fn read(spec: &Val) -> Result<Option<Stock>, String> {
    if spec.is_null() {
        return Ok(None);
    }
    let wrong = || "jumpers: expected {colors: {holes skipped: colour}, rail_extra: holes}".to_string();
    let mut colors = Vec::new();
    for (k, v) in spec.get("colors").and_then(Val::as_map).ok_or_else(wrong)? {
        let gap = k.py_int().filter(|&g| g >= 0).ok_or_else(wrong)?;
        let color = v.py_str();
        if !is_color(&color) {
            return Err(format!("jumpers.colors: unknown color {}", v.py_repr()));
        }
        colors.push((gap, color));
    }
    let rail_extra = match spec.get("rail_extra") {
        Some(v) => v.py_int().ok_or_else(wrong)?,
        None => 0,
    };
    Ok(Some(Stock { colors, rail_extra }))
}

/// Holes a straight flat wire skips, or None for one whose length the drawing doesn't say.
fn skips(c: &Circuit, stock: &Stock, w: &Wire) -> Option<Option<i64>> {
    if w.flex || !w.on_board() || !w.via.is_empty() {
        return None;
    }
    let (a, b) = (w.a.as_ref()?, w.b.as_ref()?);
    let (p, q) = (c.end_xy(a), c.end_xy(b));
    if !aligned(p, q) {
        return None; // DIAGONAL says so
    }
    let (ha, hb) = (a.hole?, b.hole?);
    if ha.board != hb.board {
        return Some(None);
    }
    let mut gap = ((q.0 - p.0).abs() + (q.1 - p.1).abs()).round() as i64 - 1;
    if ha.is_rail() != hb.is_rail() {
        gap += stock.rail_extra;
    }
    Some(Some(gap))
}

pub fn fit(c: &mut Circuit, stock: &Stock) {
    for i in 0..c.wires.len() {
        let w = &c.wires[i];
        let Some(gap) = skips(c, stock, w) else { continue };
        let found = gap.and_then(|g| stock.colors.iter().find(|(n, _)| *n == g)).map(|(_, color)| color.clone());
        match found {
            Some(color) => {
                if c.wires[i].color.is_none() {
                    c.wires[i].color = Some(color);
                }
            }
            None => {
                let ends = [w.a.as_ref().unwrap().hole.unwrap(), w.b.as_ref().unwrap().hole.unwrap()];
                let why = match gap {
                    Some(g) => format!("skips {} holes, and no jumper in the stock does: move an end or make it flex: true", g),
                    None => "crosses from board to board, where no length is known: make it flex: true".to_string(),
                };
                let msg = format!("W{} ({} → {}) {}", w.num, c.hole_name(ends[0]), c.hole_name(ends[1]), why);
                c.issues.push(Issue::new("warning", "NO_JUMPER", msg).holes(ends.iter().map(|&h| Some(h)).collect()));
            }
        }
    }
}
