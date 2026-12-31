use crate::layout::Axis;
use trellis_core::math::Rect;

// host passes this
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Track {
    // kept while shown
    pub m_least: f32,
    // taken once room allows
    pub m_want: f32,
    // part of room left over
    pub m_grow: f32,
    // highest leaves first and zero always stays
    pub m_rank: i32,
}

impl Track {
    // room between least and wanted size
    fn ask(&self) -> f32 { (self.m_want - self.m_least).max(0.0) }
}

pub fn fit(area: Rect, axis: Axis, gap: f32, tracks: &[Track]) -> Vec<Option<Rect>> {
    let extent: f32 = axis.main(area.size()).max(0.0);
    let shown: Vec<bool> = kept(extent, gap, tracks);
    let left = || tracks.iter().zip(&shown).filter(|(_, shown)| **shown).map(|(track, _)| track);
    let room: f32 = (extent - gaps(left().count(), gap)).max(0.0);
    let least: f32 = left().map(|track| track.m_least).sum();
    let ask: f32 = left().map(Track::ask).sum();
    let parts: f32 = left().map(|track| track.m_grow).sum();
    let spare: f32 = (room - least).max(0.0);
    let squeeze: f32 = if least > room { room / least } else { 1.0 };
    let eased: f32 = if ask > spare { spare / ask } else { 1.0 };
    let over: f32 = if parts > 0.0 {
        (spare - ask).max(0.0) / parts
    } else {
        0.0
    };
    let mut start: f32 = 0.0;
    tracks
        .iter()
        .zip(&shown)
        .map(|(track, shown)| {
            if !shown {
                return None;
            }

            let length: f32 = track.m_least * squeeze + track.ask() * eased + track.m_grow * over;
            let cell: Rect =
                Rect::fromPosSize(area.pos() + axis.vec(start, 0.0), axis.vec(length, axis.cross(area.size())));

            start += length + gap;
            Some(cell)
        })
        .collect()
}

fn gaps(count: usize, gap: f32) -> f32 { gap * count.saturating_sub(1) as f32 }

// last of equal ranks leaves first
fn kept(extent: f32, gap: f32, tracks: &[Track]) -> Vec<bool> {
    // float sums miss exact fits
    const SLACK: f32 = 0.01;

    let mut shown: Vec<bool> = vec![true; tracks.len()];
    let mut count: usize = tracks.len();
    let mut least: f32 = tracks.iter().map(|track| track.m_least).sum();
    while least + gaps(count, gap) > extent + SLACK {
        let next: Option<usize> =
            (0..tracks.len()).filter(|i| shown[*i] && tracks[*i].m_rank > 0).max_by_key(|i| tracks[*i].m_rank);
        let Some(next) = next else {
            break;
        };

        shown[next] = false;
        count -= 1;
        least -= tracks[next].m_least;
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: f32 = 10.0;
    const LEFT: f32 = 5.0;
    const TOP: f32 = 7.0;

    fn track(least: f32, want: f32, grow: f32, rank: i32) -> Track {
        Track { m_least: least, m_want: want, m_grow: grow, m_rank: rank }
    }

    // left edge and width of each shown track
    fn row(width: f32, tracks: &[Track]) -> Vec<Option<(f32, f32)>> {
        let area: Rect = Rect::new(LEFT, TOP, width, 20.0);
        fit(area, Axis::Horizontal, GAP, tracks).into_iter().map(|cell| cell.map(|cell| (cell.x, cell.w))).collect()
    }

    #[test]
    fn growingTracksShareWhatIsLeft() {
        let cells = row(220.0, &[track(20.0, 40.0, 0.0, 0), track(20.0, 20.0, 1.0, 0), track(20.0, 20.0, 3.0, 0)]);
        assert_eq!(cells, [Some((LEFT, 40.0)), Some((55.0, 50.0)), Some((115.0, 110.0))]);
    }

    #[test]
    fn tightRoomGivesBackWantedSizeFirst() {
        let cells = row(80.0, &[track(20.0, 60.0, 0.0, 0), track(30.0, 70.0, 1.0, 0)]);
        assert_eq!(cells, [Some((LEFT, 30.0)), Some((45.0, 40.0))]);
    }

    #[test]
    fn highestRankLeavesFirstAndItsGapGoesToo() {
        let tracks: [Track; 3] = [track(40.0, 40.0, 1.0, 0), track(30.0, 30.0, 0.0, 2), track(30.0, 30.0, 0.0, 1)];
        assert_eq!(row(120.0, &tracks), [Some((LEFT, 40.0)), Some((55.0, 30.0)), Some((95.0, 30.0))]);
        assert_eq!(row(119.0, &tracks), [Some((LEFT, 79.0)), None, Some((94.0, 30.0))]);
        assert_eq!(row(60.0, &tracks), [Some((LEFT, 60.0)), None, None]);
    }

    #[test]
    fn keptTracksShrinkInsteadOfLeavingTheRoom() {
        let tracks: [Track; 2] = [track(60.0, 60.0, 0.0, 0), track(40.0, 40.0, 1.0, 0)];
        assert_eq!(row(60.0, &tracks), [Some((LEFT, 30.0)), Some((45.0, 20.0))]);
        assert_eq!(row(-20.0, &tracks), [Some((LEFT, 0.0)), Some((15.0, 0.0))]);
    }

    #[test]
    fn columnsRunDownAndKeepTheirWidth() {
        let area: Rect = Rect::new(LEFT, TOP, 90.0, 100.0);
        let cells = fit(area, Axis::Vertical, GAP, &[track(20.0, 20.0, 0.0, 0), track(0.0, 0.0, 1.0, 0)]);
        assert_eq!(cells, [Some(Rect::new(LEFT, TOP, 90.0, 20.0)), Some(Rect::new(5.0, 37.0, 90.0, 70.0))]);
    }
}
