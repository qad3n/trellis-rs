use crate::context::Id;
use trellis_core::math::Rect;

const INDENT: &str = "  ";

// what a recorded widget is, printed through its row name in the text tree
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Label,
    Button,
    Toggle,
    Check,
    Radio,
    Field,
    Number,
    Slider,
    Dropdown,
    Section,
    Badge,
    Progress,
    Image,
    Swatch,
    MenuItem,
    Nav,
    Tab,
    Window,
    Row,
    TreeNode,
    Header,
    Splitter,
    Link,
    Chart,
}

struct RoleRow {
    m_role: Role,
    m_name: &'static str,
}

const ROLES: [RoleRow; 24] = [
    RoleRow { m_role: Role::Label, m_name: "label" },
    RoleRow { m_role: Role::Button, m_name: "button" },
    RoleRow { m_role: Role::Toggle, m_name: "toggle" },
    RoleRow { m_role: Role::Check, m_name: "check" },
    RoleRow { m_role: Role::Radio, m_name: "radio" },
    RoleRow { m_role: Role::Field, m_name: "field" },
    RoleRow { m_role: Role::Number, m_name: "number" },
    RoleRow { m_role: Role::Slider, m_name: "slider" },
    RoleRow { m_role: Role::Dropdown, m_name: "dropdown" },
    RoleRow { m_role: Role::Section, m_name: "section" },
    RoleRow { m_role: Role::Badge, m_name: "badge" },
    RoleRow { m_role: Role::Progress, m_name: "progress" },
    RoleRow { m_role: Role::Image, m_name: "image" },
    RoleRow { m_role: Role::Swatch, m_name: "swatch" },
    RoleRow { m_role: Role::MenuItem, m_name: "menuitem" },
    RoleRow { m_role: Role::Nav, m_name: "nav" },
    RoleRow { m_role: Role::Tab, m_name: "tab" },
    RoleRow { m_role: Role::Window, m_name: "window" },
    RoleRow { m_role: Role::Row, m_name: "row" },
    RoleRow { m_role: Role::TreeNode, m_name: "treenode" },
    RoleRow { m_role: Role::Header, m_name: "header" },
    RoleRow { m_role: Role::Splitter, m_name: "splitter" },
    RoleRow { m_role: Role::Link, m_name: "link" },
    RoleRow { m_role: Role::Chart, m_name: "chart" },
];

impl Role {
    pub fn name(self) -> &'static str { ROLES.iter().find(|row| row.m_role == self).map_or("item", |row| row.m_name) }
}

// one widget as drawn in a frame, rects in logical pixels
#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub m_role: Role,
    pub m_label: String,
    pub m_value: String,
    pub m_rect: Rect,
    pub m_enabled: bool,
    pub m_focused: bool,
    pub m_selected: bool,
    pub m_tip: Option<String>,
    pub m_id: Id,
    pub m_depth: u32,
}

// every described widget of one frame in paint order
#[derive(Clone, Debug, Default)]
pub struct WidgetTree {
    pub m_widgets: Vec<Widget>,
}

impl WidgetTree {
    pub fn new() -> Self { Self::default() }

    pub fn clear(&mut self) { self.m_widgets.clear(); }

    pub fn push(&mut self, widget: Widget) { self.m_widgets.push(widget); }

    // the nth widget named exactly this, or the nth whose name holds it when none match exactly
    pub fn find(&self, label: &str, nth: usize) -> Option<&Widget> {
        let exact: Option<&Widget> = self.m_widgets.iter().filter(|widget| widget.m_label == label).nth(nth);
        exact.or_else(|| self.m_widgets.iter().filter(|widget| widget.m_label.contains(label)).nth(nth))
    }

    // one widget a line indented by scope depth with label and value keys agents grep for
    pub fn text(&self) -> String {
        let mut out: String = String::new();
        for widget in &self.m_widgets {
            line(&mut out, widget);
        }
        out
    }
}

fn line(out: &mut String, widget: &Widget) {
    let rect: Rect = widget.m_rect;
    let indent: String = INDENT.repeat(widget.m_depth as usize);
    let role: &str = widget.m_role.name();
    out.push_str(&format!(
        "{indent}{role} label: {:?} value: {:?} rect: {},{},{},{}",
        widget.m_label, widget.m_value, rect.x, rect.y, rect.w, rect.h
    ));
    let flags: [(bool, &str); 3] =
        [(!widget.m_enabled, " disabled"), (widget.m_focused, " focused"), (widget.m_selected, " selected")];
    for (on, flag) in flags {
        if on {
            out.push_str(flag);
        }
    }

    if let Some(tip) = &widget.m_tip {
        out.push_str(&format!(" tip: {tip:?}"));
    }
    out.push_str(&format!(" id: {:016x}\n", widget.m_id.value()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(label: &str, role: Role) -> Widget {
        Widget {
            m_role: role,
            m_label: label.to_string(),
            m_value: String::new(),
            m_rect: Rect::new(1.0, 2.0, 3.0, 4.0),
            m_enabled: true,
            m_focused: false,
            m_selected: false,
            m_tip: None,
            m_id: Id::new(label),
            m_depth: 1,
        }
    }

    #[test]
    fn labelsMatchExactlyBeforeContaining() {
        let mut tree: WidgetTree = WidgetTree::new();
        tree.push(widget("Save as", Role::Button));
        tree.push(widget("Save", Role::Button));
        tree.push(widget("Save", Role::MenuItem));

        assert_eq!(tree.find("Save", 0).map(|found| found.m_role), Some(Role::Button));
        assert_eq!(tree.find("Save", 1).map(|found| found.m_role), Some(Role::MenuItem));
        assert_eq!(tree.find("as", 0).map(|found| found.m_label.as_str()), Some("Save as"));

        assert!(tree.find("Open", 0).is_none());
    }

    #[test]
    fn textLinesCarryLabelAndValueKeys() {
        let mut tree: WidgetTree = WidgetTree::new();
        let mut field: Widget = widget("Name", Role::Field);
        field.m_value = "Ada".to_string();
        field.m_selected = true;

        tree.push(field);

        let text: String = tree.text();
        assert!(text.starts_with("  field label: \"Name\" value: \"Ada\" rect: 1,2,3,4 selected id: "));
        assert!(text.ends_with('\n'));
    }
}
