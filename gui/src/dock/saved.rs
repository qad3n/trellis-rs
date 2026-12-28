use super::geometry::fitRatio;
use super::tree::{Node, Stack};
use crate::error::GuiError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use trellis_core::math::Rect;

// format 2 kept floating stacks the dock no longer has, so its layouts start over
pub const FORMAT: u32 = 3;

// a dock layout as written to toml, values come before tables so the writer keeps them in order
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub format: u32,
    // the dock area the ratios were cut for, so a load keeps side panels at their size in any window
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<[f32; 4]>,
    #[serde(default)]
    pub windows: Vec<String>,
    #[serde(default)]
    pub hidden: Vec<String>,
    pub root: Node,
}

impl Saved {
    pub fn toToml(&self) -> Result<String, GuiError> {
        toml::to_string(self).map_err(|error| GuiError::Layout(format!("cannot write: {error}")))
    }

    pub fn parse(text: &str) -> Result<Self, GuiError> {
        let saved: Self = toml::from_str(text).map_err(|error| GuiError::Layout(error.to_string()))?;
        if saved.format != FORMAT {
            return Err(GuiError::Layout(format!("format {} is not {FORMAT}", saved.format)));
        }
        Ok(saved)
    }

    // drops views the app no longer has and repeats, folds empty stacks, numbers stacks from 1 and keeps one centre
    pub fn clean(self, known: &impl Fn(&str) -> bool) -> Result<Self, GuiError> {
        let mut sweep: Sweep<'_, _> = Sweep { m_known: known, m_seen: HashSet::new(), m_next: 1, m_central: false };
        let mut root: Node = sweep.node(self.root).ok_or_else(|| GuiError::Layout("no views left".to_string()))?;
        if !sweep.m_central {
            mark(&mut root);
        }

        let windows: Vec<String> = sweep.views(self.windows);
        let hidden: Vec<String> = sweep.views(self.hidden);
        // the empty centre always stays, so a layout that names nothing the app has would pass as a blank dock
        if sweep.m_seen.is_empty() {
            return Err(GuiError::Layout("no views left".to_string()));
        }

        Ok(Self { format: FORMAT, area: self.area, windows, hidden, root })
    }
}

pub fn rect(values: [f32; 4]) -> Option<Rect> {
    let [x, y, width, height]: [f32; 4] = values;
    let sound: bool = values.iter().all(|value| value.is_finite()) && width > 0.0 && height > 0.0;
    sound.then(|| Rect::new(x, y, width, height))
}

// makes the first stack the centre when a layout lost it
fn mark(node: &mut Node) {
    match node {
        Node::Stack(stack) => stack.central = true,
        Node::Split { first, .. } => mark(first),
    }
}

struct Sweep<'a, F: Fn(&str) -> bool> {
    m_known: &'a F,
    m_seen: HashSet<String>,
    m_next: u32,
    m_central: bool,
}

impl<F: Fn(&str) -> bool> Sweep<'_, F> {
    // a view the app has and no earlier stack took
    fn keep(&mut self, view: &str) -> bool {
        if !(self.m_known)(view) {
            tracing::warn!(view, "dock layout names an unknown view, dropped");
            return false;
        }

        if !self.m_seen.insert(view.to_string()) {
            tracing::warn!(view, "dock layout repeats a view, dropped");
            return false;
        }
        true
    }

    fn views(&mut self, views: Vec<String>) -> Vec<String> {
        views.into_iter().filter(|view| self.keep(view)).collect()
    }

    fn stack(&mut self, stack: Stack) -> Stack {
        let current: Option<String> = stack.current().map(str::to_string);
        let tabs: Vec<String> = self.views(stack.tabs);
        let active: usize = current.and_then(|view| tabs.iter().position(|tab| *tab == view)).unwrap_or(0);
        let id: u32 = self.m_next;

        self.m_next += 1;
        Stack { id, tabs, active, home: stack.home, central: stack.central }
    }

    fn node(&mut self, node: Node) -> Option<Node> {
        match node {
            Node::Stack(stack) => {
                let mut stack: Stack = self.stack(stack);
                if stack.central && self.m_central {
                    tracing::warn!("dock layout has a second centre, kept as a stack");

                    stack.central = false;
                }
                self.m_central |= stack.central;
                (!stack.vacant()).then_some(Node::Stack(stack))
            }

            Node::Split { cut, ratio, first, second } => {
                let ratio: f32 = fitRatio(ratio);
                match (self.node(*first), self.node(*second)) {
                    (Some(first), Some(second)) => {
                        Some(Node::Split { cut, ratio, first: Box::new(first), second: Box::new(second) })
                    }

                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::tree::{Cut, Home};

    fn stack(tabs: &[&str]) -> Stack {
        Stack { id: 7, tabs: tabs.iter().map(|tab| tab.to_string()).collect(), active: 0, home: None, central: false }
    }

    fn sample() -> Saved {
        let mut centre: Stack = stack(&["scene"]);
        centre.central = true;
        centre.home = Some(Home::Centre);

        let side: Stack = Stack { home: Some(Home::Left), ..stack(&["files", "search"]) };
        Saved {
            format: FORMAT,
            area: Some([0.0, 0.0, 800.0, 600.0]),
            windows: vec!["console".to_string()],
            hidden: vec!["help".to_string()],
            root: Node::Split {
                cut: Cut::Columns,
                ratio: 0.25,
                first: Box::new(Node::Stack(side)),
                second: Box::new(Node::Stack(centre)),
            },
        }
    }

    #[test]
    fn layoutsSurviveTomlRoundTrip() {
        let saved: Saved = sample();
        let text: String = saved.toToml().unwrap();
        assert_eq!(Saved::parse(&text).unwrap(), saved);
    }

    #[test]
    fn unknownViewsDropAndEmptyStacksFold() {
        let known = |view: &str| view != "files" && view != "search" && view != "help";
        let cleaned: Saved = sample().clean(&known).unwrap();
        assert!(matches!(&cleaned.root, Node::Stack(stack) if stack.central && stack.id == 2));
        assert!(cleaned.hidden.is_empty());

        assert_eq!(cleaned.windows, vec!["console".to_string()]);
    }

    #[test]
    fn repeatsDrop() {
        let mut saved: Saved = sample();
        saved.windows.push("scene".to_string());

        let cleaned: Saved = saved.clean(&|_: &str| true).unwrap();
        assert_eq!(cleaned.windows, vec!["console".to_string()]);
    }

    #[test]
    fn aLayoutWithNothingKnownFailsAndOtherFormatsRefuse() {
        assert!(sample().clean(&|_: &str| false).is_err());

        let text: String = Saved { format: FORMAT + 1, ..sample() }.toToml().unwrap();
        assert!(Saved::parse(&text).is_err());
        assert!(Saved::parse("root = 3").is_err());
    }
}
