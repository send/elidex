//! CSS 2 §9.5: only a taller unit can narrow the current line.
//! Ask before placing it, so a rejected unit leaves the old line intact.
use super::LinePacker;
use crate::block::float::{Band, FloatFrame};

#[derive(Clone, Copy)]
pub(in crate::inline) struct Space<'a> {
    pub width: f32,
    pub frame: Option<FloatFrame<'a>>,
}

#[derive(Clone, Copy)]
pub(super) struct Room {
    pub height: f32,
    pub band: Band,
    pub available: f32,
}

#[cfg(test)]
#[derive(Default)]
pub(super) struct Counts {
    queries: usize,
    drops: usize,
    rises: usize,
    floats: usize,
    steps: usize,
}

#[cfg(test)]
thread_local! {
    pub(in crate::inline) static TOTALS: std::cell::Cell<(usize,usize,usize)> = const {std::cell::Cell::new((0,0,0))};
}

impl LinePacker {
    pub(super) fn room_for(&mut self, space: Space<'_>, height: f32) -> Room {
        if let Some(room) = self.room.filter(|r| r.height >= height) {
            return room;
        }
        self.ask(space, height)
    }

    fn ask(&mut self, space: Space<'_>, height: f32) -> Room {
        let band = if let Some(frame) = space.frame {
            #[cfg(test)]
            {
                self.counts.queries += 1;
                self.counts.floats = frame.count();
            }
            frame.band([0., space.width], self.current_block_offset, height)
        } else {
            Band {
                start: 0.,
                end: space.width,
                next: None,
            }
        };
        Room {
            height,
            band,
            available: band.width() - self.indent(),
        }
    }

    // Only the first indivisible unit can move down. Its measured width
    // survives every bottom edge, without a speculative fit at each y.
    pub(super) fn descend(&mut self, space: Space<'_>, room: &mut Room, needed: f32) {
        while !self.on_line && needed > room.available {
            let Some(next) = room.band.next else { break };
            #[cfg(test)]
            {
                self.counts.drops += 1;
                assert!(
                    next > self.current_block_offset && self.counts.drops <= self.counts.floats
                );
            }
            self.current_block_offset = next;
            *room = self.ask(space, room.height);
        }
    }

    pub(super) fn accept(&mut self, room: Room) {
        #[cfg(test)]
        if self.room.is_none_or(|r| r.height < room.height) {
            self.counts.rises += 1;
        }
        self.room = Some(room);
    }

    #[cfg(test)]
    pub(super) fn check_line(&mut self, prior: usize) {
        let counts = std::mem::take(&mut self.counts);
        let committed = self.line_boxes.len() - prior;
        assert_eq!(committed, usize::from(self.any_rendered_content));
        assert!(counts.queries <= counts.rises + 1 + counts.drops);
        if counts.floats == 0 {
            assert_eq!(counts.queries, 0);
        }
        TOTALS.with(|t| {
            let (lines, steps, drops) = t.get();
            t.set((
                lines + committed,
                steps + counts.steps,
                drops + counts.drops,
            ));
        });
    }

    #[cfg(test)]
    pub(super) fn count_step(&mut self) {
        self.counts.steps += 1;
    }
}
