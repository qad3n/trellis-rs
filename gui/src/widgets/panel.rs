use super::Look;
use crate::context::{Id, Ui};
use crate::response::{ItemState, Response, Sense};
use crate::theme::Slot;
use trellis_core::math::Rect;

impl<'f> Ui<'f> {
    // a padded box in the panel colour around its content
    pub fn panel(&mut self, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let id: Id = self.makeId("panel");
        let ((), rect): ((), Rect) = self.boxed(Slot::Panel, add);
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None)
    }
}
