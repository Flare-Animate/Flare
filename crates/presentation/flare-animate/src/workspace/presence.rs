//! Discord Rich Presence as the workspace sees it: whether the person wants it, and whether the
//! surface this workspace runs on can have it at all. The connection itself is the desktop
//! shell's (`flare_platform::presence`); this says what the Preferences window may offer.

use super::Workspace;

/// What this surface can do about Discord. A surface that never says otherwise is the browser
/// build, which has no Discord desktop app to talk to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresenceSupport {
    /// A browser tab: there is no Discord IPC to reach.
    #[default]
    Browser,
    /// A phone or tablet: Discord's desktop app is not there.
    Device,
    /// A desktop without an application id in the build, so there is nothing to present as.
    NotBuilt,
    /// The desktop can present Flare in Discord.
    Available,
}

impl Workspace {
    pub fn set_presence_support(&mut self, support: PresenceSupport) {
        self.presence_support = support;
    }

    pub fn presence_support(&self) -> PresenceSupport {
        self.presence_support
    }

    /// Whether the person wants Flare in their Discord status (the Preferences checkbox).
    pub fn discord_presence(&self) -> bool {
        self.discord_presence
    }

    /// Whether the shell should keep a presence running now: wanted, and possible here.
    pub fn presence_wanted(&self) -> bool {
        self.discord_presence && self.presence_support == PresenceSupport::Available
    }
}
