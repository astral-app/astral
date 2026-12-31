const SOLID: f32 = 0.5;

/// How much ink each pixel of a picture has, from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mask {
    pub width: usize,
    pub height: usize,
    pub ink: Vec<f32>,
}

/// The pixels from the first to the last with ink, as left, top, right and bottom.
pub(crate) type Bounds = [usize; 4];

impl Mask {
    fn like(&self, ink: Vec<f32>) -> Self {
        Self {
            width: self.width,
            height: self.height,
            ink,
        }
    }

    fn at(&self, column: isize, row: isize) -> f32 {
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
            return 0.0;
        };

        if column >= self.width || row >= self.height {
            return 0.0;
        }

        self.ink[row * self.width + column]
    }

    fn between(&self, across: f32, down: f32) -> f32 {
        let (left, top) = (across.floor(), down.floor());
        let (right_share, bottom_share) = (across - left, down - top);
        let (left, top) = (left as isize, top as isize);
        let upper = self.at(left, top) * (1.0 - right_share) + self.at(left + 1, top) * right_share;
        let lower =
            self.at(left, top + 1) * (1.0 - right_share) + self.at(left + 1, top + 1) * right_share;

        upper * (1.0 - bottom_share) + lower * bottom_share
    }

    fn map(&self, ink_at: impl Fn(usize, usize) -> f32) -> Self {
        let mut ink = Vec::with_capacity(self.ink.len());

        for row in 0..self.height {
            for column in 0..self.width {
                ink.push(ink_at(column, row));
            }
        }

        self.like(ink)
    }

    pub fn bounds(&self) -> Option<Bounds> {
        let mut found: Option<Bounds> = None;

        for (index, ink) in self.ink.iter().enumerate() {
            if *ink > 0.0 {
                let (column, row) = (index % self.width, index / self.width);
                let [left, top, right, bottom] = found.unwrap_or([column, row, column, row]);
                found = Some([
                    left.min(column),
                    top.min(row),
                    right.max(column),
                    bottom.max(row),
                ]);
            }
        }

        found
    }

    /// Makes the shape smaller around its middle where `room` pixels around it would not fit.
    pub fn with_room(&self, room: [f32; 4]) -> Self {
        let Some([left, top, right, bottom]) = self.bounds() else {
            return self.clone();
        };

        let fit = |low: usize, high: usize, before: f32, after: f32, size: usize| {
            let length = (high - low + 1) as f32;
            let free = (size as f32 - before - after).max(1.0);
            (free / length).min(1.0)
        };

        let scale = fit(left, right, room[0], room[2], self.width).min(fit(
            top,
            bottom,
            room[1],
            room[3],
            self.height,
        ));

        let place = |low: usize, high: usize, before: f32, after: f32, size: usize| {
            let middle = (low + high + 1) as f32 / 2.0;
            let half = (high - low + 1) as f32 * scale / 2.0;
            (
                middle,
                middle.clamp(
                    before + half,
                    (size as f32 - after - half).max(before + half),
                ),
            )
        };

        let (old_x, new_x) = place(left, right, room[0], room[2], self.width);
        let (old_y, new_y) = place(top, bottom, room[1], room[3], self.height);

        if scale == 1.0 && old_x == new_x && old_y == new_y {
            return self.clone();
        }

        self.map(|column, row| {
            self.between(
                (column as f32 + 0.5 - new_x) / scale + old_x - 0.5,
                (row as f32 + 0.5 - new_y) / scale + old_y - 0.5,
            )
        })
    }

    /// Spreads the ink by a number of pixels in every direction.
    pub fn thicker(&self, radius: f32) -> Self {
        let reach = radius.ceil() as isize;

        let brush: Vec<(isize, isize, f32)> = (-reach..=reach)
            .flat_map(|down| (-reach..=reach).map(move |across| (across, down)))
            .map(|(across, down)| {
                let distance = (across as f32).hypot(down as f32);
                (across, down, (radius + 1.0 - distance).clamp(0.0, 1.0))
            })
            .filter(|(_, _, share)| *share > 0.0)
            .collect();

        self.map(|column, row| {
            brush
                .iter()
                .map(|(across, down, share)| {
                    self.at(column as isize + across, row as isize + down) * share
                })
                .fold(0.0, f32::max)
        })
    }

    /// Draws the shape with this many squares across.
    pub fn squares(&self, across: usize, threshold: f32) -> Self {
        let side = self.width as f32 / across as f32;
        let cell_of = |position: usize| ((position as f32 + 0.5) / side) as usize;
        let down = cell_of(self.height.saturating_sub(1)) + 1;
        let mut totals = vec![(0.0, 0.0); across * down];

        for (index, ink) in self.ink.iter().enumerate() {
            let cell = cell_of(index / self.width) * across + cell_of(index % self.width);
            totals[cell].0 += ink;
            totals[cell].1 += 1.0;
        }

        self.map(|column, row| {
            let (ink, count) = totals[cell_of(row) * across + cell_of(column)];
            f32::from(u8::from(ink > threshold * count))
        })
    }

    /// The areas without ink that ink closes in.
    pub fn enclosed(&self) -> Self {
        let mut is_outside = vec![false; self.ink.len()];

        let mut waiting: Vec<usize> = (0..self.ink.len())
            .filter(|index| {
                let (column, row) = (index % self.width, index / self.width);
                column == 0 || row == 0 || column + 1 == self.width || row + 1 == self.height
            })
            .collect();

        while let Some(index) = waiting.pop() {
            if is_outside[index] || self.ink[index] >= SOLID {
                continue;
            }

            is_outside[index] = true;
            let (column, row) = (index % self.width, index / self.width);

            if column > 0 {
                waiting.push(index - 1);
            }

            if column + 1 < self.width {
                waiting.push(index + 1);
            }

            if row > 0 {
                waiting.push(index - self.width);
            }

            if row + 1 < self.height {
                waiting.push(index + self.width);
            }
        }

        let ink = self
            .ink
            .iter()
            .zip(is_outside)
            .map(|(ink, is_outside)| if is_outside { 0.0 } else { 1.0 - ink })
            .collect();

        self.like(ink)
    }

    pub fn moved(&self, across: f32, down: f32) -> Self {
        self.map(|column, row| self.between(column as f32 - across, row as f32 - down))
    }

    fn averaged(&self, reach: isize, is_across: bool) -> Self {
        let count = (2 * reach + 1) as f32;

        self.map(|column, row| {
            (-reach..=reach)
                .map(|offset| {
                    if is_across {
                        self.at(column as isize + offset, row as isize)
                    } else {
                        self.at(column as isize, row as isize + offset)
                    }
                })
                .sum::<f32>()
                / count
        })
    }

    pub fn blurred(&self, radius: f32) -> Self {
        let reach = (radius / 2.0).round() as isize;

        if reach < 1 {
            return self.clone();
        }

        self.averaged(reach, true)
            .averaged(reach, false)
            .averaged(reach, true)
            .averaged(reach, false)
    }
}
