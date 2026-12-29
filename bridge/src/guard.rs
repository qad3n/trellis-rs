use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

// a panic never crosses into the host
pub(crate) fn guard<T: Default>(name: &str, run: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(value) => value,

        Err(cause) => {
            tracing::error!("{name} failed: {}", reason(cause.as_ref()));
            T::default()
        }
    }
}

fn reason(cause: &(dyn Any + Send)) -> &str {
    if let Some(text) = cause.downcast_ref::<String>() {
        return text;
    }
    cause.downcast_ref::<&str>().copied().unwrap_or("no reason given")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aPanicGivesTheDefault() {
        let list: Vec<i32> = Vec::new();
        assert_eq!(guard("read", || list[3]), 0);
        assert_eq!(guard("read", || 4), 4);
    }
}
