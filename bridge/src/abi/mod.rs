mod canvas;
mod charts;
mod dress;
mod input;
mod menu;
mod parts;
mod rows;
mod scopes;
mod session;
mod tracks;

use crate::guard::guard;
use crate::session::Session;
pub use canvas::*;
pub use charts::*;
pub use dress::*;
pub use input::*;
pub use menu::*;
pub use parts::*;
pub use rows::*;
pub use scopes::*;
pub use session::*;
pub use tracks::*;

// runs with the session behind a host pointer
fn at<R: Default>(name: &str, session: *const Session, run: impl FnOnce(&Session) -> R) -> R {
    guard(name, || {
        // SAFETY: host passes what ui_open gave it until ui_close
        let Some(session) = (unsafe { session.as_ref() }) else {
            return R::default();
        };

        run(session)
    })
}
