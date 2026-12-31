use std::collections::BTreeMap;

use kurbo::Point;
use serde::{Deserialize, Serialize};

/// A line drawn without lifting the finger: x and y in turns, in units of a thousandth of the
/// letter height, with y going up from the line the letters stand on.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Stroke(pub Vec<i16>);

impl Stroke {
    pub(crate) fn points(&self) -> Vec<Point> {
        self.0
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[x, y]| Point::new(f64::from(*x), f64::from(*y)))
            .collect()
    }
}

/// Everything somebody drew, which the font keeps so that it can be changed later.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Drawing {
    /// How thick the pen is in the regular weight.
    pub pen: u16,
    /// How much thicker the pen is in the bold weight, in percent.
    pub bold: u16,
    pub letters: BTreeMap<char, Vec<Stroke>>,
}

impl Drawing {
    /// The letters with something in them.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = (char, &[Stroke])> {
        self.letters
            .iter()
            .filter(|(_, strokes)| strokes.iter().any(|stroke| stroke.0.len() >= 2))
            .map(|(letter, strokes)| (*letter, strokes.as_slice()))
    }
}
