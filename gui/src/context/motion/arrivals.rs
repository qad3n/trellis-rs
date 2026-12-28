use crate::context::{Id, Ui};
use crate::motion::Fade;
use trellis_core::FxHashSet;

// keys of the rows a virtual list drew so rows that join it light in while the ones it had stay
#[derive(Clone, Debug, Default)]
struct Arrivals {
    m_count: usize,
    m_frame: u64,
    m_last: FxHashSet<Id>,
    m_now: FxHashSet<Id>,
    m_grew: bool,
}

impl Ui<'_> {
    // starts a frame of a virtual list's rows, rows only light in when the list drew last frame with another count
    pub(crate) fn arrivals(&mut self, id: Id, count: usize) {
        let frame: u64 = self.m_gui.m_storage.frame();
        let arrivals: &mut Arrivals = self.state::<Arrivals>(id);
        arrivals.m_grew = arrivals.m_frame + 1 == frame && arrivals.m_count != count;
        arrivals.m_count = count;
        arrivals.m_frame = frame;

        std::mem::swap(&mut arrivals.m_last, &mut arrivals.m_now);

        arrivals.m_now.clear();
    }

    // the light of one virtual row, lighting in over its size when it joined the list this frame
    pub(crate) fn arrive(&mut self, id: Id, key: Id, extent: f32) -> f32 {
        let arrivals: &mut Arrivals = self.state::<Arrivals>(id);
        let fresh: bool = arrivals.m_grew && !arrivals.m_last.contains(&key);

        arrivals.m_now.insert(key);

        let seed: f32 = if fresh { 0.0 } else { 1.0 };
        self.motion(id.with(key), seed, |light, clock| Fade::release(light, true, extent, clock))
    }
}
