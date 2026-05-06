#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootWizardEntry {
    pub label: &'static str,
    pub tag: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteWizardChoice {
    pub key: char,
    pub label: &'static str,
    pub parser_value: &'static str,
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

const DIRECT_JUMP_TAGS: [&str; 7] = [
    "create palette",
    "create colorpack",
    "create text",
    "create grid",
    "wizard colors",
    "wizard colorpack",
    "wizard text",
];

const PALETTE_WIZARD_CHOICES: [PaletteWizardChoice; 8] = [
    PaletteWizardChoice {
        key: '1',
        label: "Red",
        parser_value: "#FF0000",
    },
    PaletteWizardChoice {
        key: '2',
        label: "Green",
        parser_value: "#00FF00",
    },
    PaletteWizardChoice {
        key: '3',
        label: "Blue",
        parser_value: "#0000FF",
    },
    PaletteWizardChoice {
        key: '4',
        label: "Yellow",
        parser_value: "#FFFF00",
    },
    PaletteWizardChoice {
        key: '5',
        label: "Cyan",
        parser_value: "#00FFFF",
    },
    PaletteWizardChoice {
        key: '6',
        label: "Magenta",
        parser_value: "#FF00FF",
    },
    PaletteWizardChoice {
        key: '7',
        label: "White",
        parser_value: "#FFFFFF",
    },
    PaletteWizardChoice {
        key: '8',
        label: "Black",
        parser_value: "#000000",
    },
];

pub fn root_entries() -> &'static [RootWizardEntry] {
    &ROOT_ENTRIES
}

pub fn direct_jump_tags() -> &'static [&'static str] {
    &DIRECT_JUMP_TAGS
}

pub fn palette_wizard_choices() -> &'static [PaletteWizardChoice] {
    &PALETTE_WIZARD_CHOICES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_summary_root_entries() {
        assert_eq!(root_entries()[0].label, "Create Palette");
        assert_eq!(direct_jump_tags()[4], "wizard colors");
        assert_eq!(direct_jump_tags()[5], "wizard colorpack");
        assert_eq!(direct_jump_tags()[6], "wizard text");
    }

    #[test]
    fn exposes_palette_wizard_choices() {
        assert_eq!(palette_wizard_choices()[0].key, '1');
        assert_eq!(palette_wizard_choices()[0].parser_value, "#FF0000");
        assert_eq!(palette_wizard_choices()[7].label, "Black");
    }
}
