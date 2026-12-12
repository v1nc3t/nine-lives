use super::{Area, Canvas, Key, widgets};

/// A list to pick a row from: keeps the selection and scrolls it into view. What a row looks like is up to the caller.
#[derive(Clone, Debug)]
pub struct List {
    area: Area,
    row_h: i32,
    pinned: usize, // the first rows, which stay put while the rest scrolls
    top: usize,    // first row shown under the pinned ones
    selected: usize,
}

impl List {
    pub const fn new(area: Area, row_h: i32) -> Self {
        Self { area, row_h, pinned: 0, top: 0, selected: 0 }
    }

    /// Keeps the first `rows` rows on the screen while the rest scrolls.
    pub const fn pinned(mut self, rows: usize) -> Self {
        self.pinned = rows;
        self.top = rows;
        self
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Up and down move the selection, round at the ends. True if it moved.
    pub fn key(&mut self, key: Key, count: usize) -> bool {
        if count == 0 {
            return false;
        }
        match key.nav() {
            Key::Up => self.select((self.selected + count - 1) % count, count),
            Key::Down => self.select((self.selected + 1) % count, count),
            _ => return false,
        }
        true
    }

    /// Selects a row (the last one if there are fewer) and scrolls to it.
    pub fn select(&mut self, row: usize, count: usize) {
        self.selected = row.min(count.saturating_sub(1));
        let scrolling = self.scrolling();
        if self.selected >= self.pinned {
            self.top = self.top.clamp((self.selected + 1).saturating_sub(scrolling).max(self.pinned), self.selected);
        }
        // No empty space at the end when the list got shorter
        self.top = self.top.min(count.saturating_sub(scrolling).max(self.pinned));
    }

    /// Draws the rows that are in view (`row` gets the row's number and its area), a box around the selected one, and a scroll bar.
    pub fn draw(&self, canvas: &mut Canvas, count: usize, mut row: impl FnMut(&mut Canvas, usize, Area)) {
        let shown = (0..self.pinned).chain(self.top..self.top + self.scrolling());
        for (line, index) in shown.take_while(|&index| index < count).enumerate() {
            let area = Area::new(self.area.x, self.area.y + line as i32 * self.row_h, self.area.w, self.row_h);
            row(canvas, index, area);
            if index == self.selected {
                canvas.outline(Area::new(area.x + 3, area.y + 1, area.w - 8, area.h - 2), canvas.accent);
            }
        }
        let track = Area::new(self.area.x, self.area.y + self.pinned as i32 * self.row_h, self.area.w, 0);
        let track = Area::new(track.x, track.y, track.w, self.area.bottom() - track.y);
        widgets::scroll_bar(canvas, track, self.top - self.pinned, self.scrolling(), count.saturating_sub(self.pinned));
    }

    /// How many rows fit under the pinned ones.
    fn scrolling(&self) -> usize {
        ((self.area.h / self.row_h) as usize).saturating_sub(self.pinned).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(list: &List, count: usize) -> Vec<usize> {
        let mut rows = Vec::new();
        list.draw(&mut Canvas::new(), count, |_, row, _| rows.push(row));
        rows
    }

    #[test]
    fn scrolls_just_enough_and_wraps() {
        let mut list = List::new(Area::new(0, 0, 100, 30), 10);
        assert_eq!(shown(&list, 5), [0, 1, 2]);
        for _ in 0..3 {
            list.key(Key::Down, 5);
        }
        assert_eq!((list.selected(), shown(&list, 5)), (3, vec![1, 2, 3]));
        list.key(Key::Up, 5);
        assert_eq!(shown(&list, 5), [1, 2, 3], "the selection moves before the list does");
        list.select(0, 5);
        list.key(Key::Up, 5);
        assert_eq!((list.selected(), shown(&list, 5)), (4, vec![2, 3, 4]));
        list.key(Key::Down, 5);
        assert_eq!((list.selected(), shown(&list, 5)), (0, vec![0, 1, 2]));
    }

    #[test]
    fn pinned_rows_stay() {
        let mut list = List::new(Area::new(0, 0, 100, 30), 10).pinned(1);
        list.select(4, 5);
        assert_eq!(shown(&list, 5), [0, 3, 4]);
        list.select(0, 5);
        assert_eq!(shown(&list, 5), [0, 3, 4], "selecting the pinned row does not scroll");
    }

    #[test]
    fn survives_getting_shorter_or_empty() {
        let mut list = List::new(Area::new(0, 0, 100, 30), 10);
        list.select(9, 10);
        list.select(9, 2);
        assert_eq!((list.selected(), shown(&list, 2)), (1, vec![0, 1]));
        list.select(0, 0);
        assert!(!list.key(Key::Down, 0));
        assert_eq!(shown(&list, 0), [] as [usize; 0]);
    }
}
