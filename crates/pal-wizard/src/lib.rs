#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootWizardEntry {
    pub label: &'static str,
    pub tag: &'static str,
}

const ROOT_ENTRIES: [RootWizardEntry; 6] = [
    RootWizardEntry {
        label: "Create Palette",
        tag: "create palette",
    },
    RootWizardEntry {
        label: "Create ColorPack",
        tag: "create colorpack",
    },
    RootWizardEntry {
        label: "Create TextObject",
        tag: "create text",
    },
    RootWizardEntry {
        label: "Create GridObject",
        tag: "create grid",
    },
    RootWizardEntry {
        label: "Play Object",
        tag: "play object",
    },
    RootWizardEntry {
        label: "Settings",
        tag: "settings",
    },
];

const DIRECT_JUMP_TAGS: [&str; 5] = [
    "create palette",
    "create colorpack",
    "create text",
    "create grid",
    "wizard colors",
];

pub fn root_entries() -> &'static [RootWizardEntry] {
    &ROOT_ENTRIES
}

pub fn direct_jump_tags() -> &'static [&'static str] {
    &DIRECT_JUMP_TAGS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_summary_root_entries() {
        assert_eq!(root_entries()[0].label, "Create Palette");
        assert_eq!(direct_jump_tags()[4], "wizard colors");
    }
}
