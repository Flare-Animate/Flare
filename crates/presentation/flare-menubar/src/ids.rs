//! The stable identifiers of menu actions, for native menu items and for the command line.

use crate::MenuAction;

impl MenuAction {
    /// A stable identifier for native menu items (the variant name).
    pub fn id(self) -> String {
        format!("{self:?}")
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.id() == id)
    }
}
