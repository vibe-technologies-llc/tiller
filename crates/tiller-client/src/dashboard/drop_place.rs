use super::DashboardColumn;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColumnOnScreen {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub rows: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropPlace {
    pub column: DashboardColumn,
    pub gap: usize,
}

impl DropPlace {
    pub fn nearest_to(x: f64, y: f64, [first, second]: [ColumnOnScreen; 2], row: f64) -> Self {
        let (column, on_screen) = if second.is_away_by(x, y) < first.is_away_by(x, y) {
            (DashboardColumn::Second, second)
        } else {
            (DashboardColumn::First, first)
        };

        Self {
            column,
            gap: on_screen.gap_at(y, row),
        }
    }
}

impl ColumnOnScreen {
    fn is_away_by(self, x: f64, y: f64) -> (f64, f64) {
        let beyond = |at: f64, start: f64, length: f64| (start - at).max(at - start - length);

        (
            beyond(x, self.left, self.width).max(0.0),
            beyond(y, self.top, self.height).max(0.0),
        )
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn gap_at(self, y: f64, row: f64) -> usize {
        let rows_down = ((y - self.top) / row).round().max(0.0);

        (rows_down as usize).min(self.rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f64 = 50.0;
    const LEFT: ColumnOnScreen = ColumnOnScreen {
        left: 0.0,
        top: 100.0,
        width: 300.0,
        height: 200.0,
        rows: 4,
    };

    fn place(x: f64, y: f64, columns: [ColumnOnScreen; 2]) -> (DashboardColumn, usize) {
        let DropPlace { column, gap } = DropPlace::nearest_to(x, y, columns, ROW);

        (column, gap)
    }

    #[test]
    fn what_is_dropped_beside_each_other_goes_into_the_column_under_the_pointer() {
        let right = ColumnOnScreen {
            left: 320.0,
            height: 50.0,
            rows: 0,
            ..LEFT
        };

        assert_eq!(
            place(10.0, 90.0, [LEFT, right]),
            (DashboardColumn::First, 0)
        );
        assert_eq!(
            place(10.0, 180.0, [LEFT, right]),
            (DashboardColumn::First, 2)
        );
        assert_eq!(
            place(10.0, 900.0, [LEFT, right]),
            (DashboardColumn::First, 4)
        );
        assert_eq!(
            place(400.0, 280.0, [LEFT, right]),
            (DashboardColumn::Second, 0)
        );
    }

    #[test]
    fn on_a_phone_the_columns_follow_each_other_and_the_nearer_one_takes_it() {
        let below = ColumnOnScreen { top: 360.0, ..LEFT };

        assert_eq!(
            place(10.0, 310.0, [LEFT, below]),
            (DashboardColumn::First, 4)
        );
        assert_eq!(
            place(10.0, 350.0, [LEFT, below]),
            (DashboardColumn::Second, 0)
        );
        assert_eq!(
            place(10.0, 470.0, [LEFT, below]),
            (DashboardColumn::Second, 2)
        );
    }
}
