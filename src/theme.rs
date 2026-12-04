// 6 paletas x 2 modos (claro y oscuro), 1-a-1 con renderer/style.css y TERM_THEME en renderer/app.js.
use egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn from_str(s: &str) -> Self {
        if s == "dark" {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteId {
    Sky,
    Matrix,
    Neon,
    Amber,
    Paper,
    Mono,
}

pub const ALL_PALETTES: [PaletteId; 6] = [
    PaletteId::Sky,
    PaletteId::Matrix,
    PaletteId::Neon,
    PaletteId::Amber,
    PaletteId::Paper,
    PaletteId::Mono,
];

impl PaletteId {
    pub fn from_str(s: &str) -> Self {
        match s {
            "matrix" => PaletteId::Matrix,
            "neon" => PaletteId::Neon,
            "amber" => PaletteId::Amber,
            "paper" => PaletteId::Paper,
            "mono" => PaletteId::Mono,
            _ => PaletteId::Sky,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PaletteId::Sky => "sky",
            PaletteId::Matrix => "matrix",
            PaletteId::Neon => "neon",
            PaletteId::Amber => "amber",
            PaletteId::Paper => "paper",
            PaletteId::Mono => "mono",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            PaletteId::Sky => "palSky",
            PaletteId::Matrix => "palMatrix",
            PaletteId::Neon => "palNeon",
            PaletteId::Amber => "palAmber",
            PaletteId::Paper => "palPaper",
            PaletteId::Mono => "palMono",
        }
    }

    /// [light_swatch, dark_swatch]
    pub fn swatches(self) -> [Color32; 2] {
        match self {
            PaletteId::Sky => [hex(0x8fd3ff), hex(0x0d1b26)],
            PaletteId::Matrix => [hex(0x6ee88a), hex(0x030b05)],
            PaletteId::Neon => [hex(0xe452b0), hex(0x0a0514)],
            PaletteId::Amber => [hex(0xe09a2c), hex(0x0f0a02)],
            PaletteId::Paper => [hex(0x9aa3b2), hex(0x0e1116)],
            PaletteId::Mono => [hex(0xffffff), hex(0x000000)],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct UiTokens {
    pub accent: Color32,
    pub accent_mid: Color32,
    pub accent_strong: Color32,
    pub surface: Color32,
    pub surface_2: Color32,
    pub term_bg: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub grid: Color32,
    pub warn: Color32,
    pub warn_ink: Color32,
    pub bad: Color32,
    pub dim: Color32,
    pub install: Color32,
    pub bad_soft: Color32,
    pub shadow: Color32,
    pub preview: Color32,
}

#[derive(Debug, Clone, Copy)]
pub struct TermTheme {
    pub bg: Color32,
    pub fg: Color32,
    pub cursor: Color32,
    pub selection: Color32,
    pub ansi: [Color32; 16],
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb(((rgb >> 16) & 0xff) as u8, ((rgb >> 8) & 0xff) as u8, (rgb & 0xff) as u8)
}

fn rgba(rgb: u32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((rgb >> 16) & 0xff) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
        a,
    )
}

pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn ui_tokens(p: PaletteId, m: ThemeMode) -> UiTokens {
    match (p, m) {
        (PaletteId::Sky, ThemeMode::Light) => UiTokens {
            accent: hex(0x8fd3ff),
            accent_mid: hex(0x58b8f5),
            accent_strong: hex(0x1b7fcc),
            surface_2: hex(0xe3f2fd),
            ink: hex(0x102538),
            muted: hex(0x57758c),
            surface: hex(0xfbfaf5),
            term_bg: hex(0xf7fcff),
            grid: hex(0xcfe4f2),
            warn: hex(0xd99b00),
            warn_ink: hex(0x9e6d00),
            bad: hex(0xd93834),
            dim: hex(0xb8cddb),
            install: hex(0xffe799),
            bad_soft: hex(0xffd6d6),
            shadow: hex(0x102538),
            preview: rgba(0x58b8f5, 97),
        },
        (PaletteId::Sky, ThemeMode::Dark) => UiTokens {
            accent: hex(0x183e59),
            accent_mid: hex(0x23587d),
            accent_strong: hex(0x58b8f5),
            surface_2: hex(0x102230),
            ink: hex(0xd7eefc),
            muted: hex(0x769bb5),
            surface: hex(0x0b1620),
            term_bg: hex(0x0d1b26),
            grid: hex(0x173245),
            warn: hex(0xe0aa22),
            warn_ink: hex(0xf0ca5b),
            bad: hex(0xff7b75),
            dim: hex(0x264054),
            install: hex(0x42330d),
            bad_soft: hex(0x421917),
            shadow: hex(0x04090e),
            preview: rgba(0x58b8f5, 72),
        },
        (PaletteId::Matrix, ThemeMode::Light) => UiTokens {
            accent: hex(0x6ee88a),
            accent_mid: hex(0x38c25b),
            accent_strong: hex(0x116b29),
            surface_2: hex(0xe3f7e8),
            ink: hex(0x0a2410),
            muted: hex(0x4b7856),
            surface: hex(0xfaf8f0),
            term_bg: hex(0xf4fff6),
            grid: hex(0xc9e8d0),
            warn: hex(0xb88600),
            warn_ink: hex(0x7d5b00),
            bad: hex(0xc0392b),
            dim: hex(0xb5d4bc),
            install: hex(0xe3f5b8),
            bad_soft: hex(0xffdbd6),
            shadow: hex(0x0a2410),
            preview: rgba(0x38c25b, 90),
        },
        (PaletteId::Matrix, ThemeMode::Dark) => UiTokens {
            accent: hex(0x0f3d1c),
            accent_mid: hex(0x196b2d),
            accent_strong: hex(0x39ff6a),
            surface_2: hex(0x07170b),
            ink: hex(0xa6ffbd),
            muted: hex(0x4c9962),
            surface: hex(0x030b05),
            term_bg: hex(0x030b05),
            grid: hex(0x0e2915),
            warn: hex(0xc9d94a),
            warn_ink: hex(0xe3f06a),
            bad: hex(0xff6b6b),
            dim: hex(0x183b21),
            install: hex(0x2a3d12),
            bad_soft: hex(0x3d1414),
            shadow: hex(0x000000),
            preview: rgba(0x39ff6a, 64),
        },
        (PaletteId::Neon, ThemeMode::Light) => UiTokens {
            accent: hex(0xffaddc),
            accent_mid: hex(0xe452b0),
            accent_strong: hex(0x9e1178),
            surface_2: hex(0xfae8f4),
            ink: hex(0x24082b),
            muted: hex(0x7d5f87),
            surface: hex(0xfcf9f5),
            term_bg: hex(0xfffafd),
            grid: hex(0xebd3e4),
            warn: hex(0xc98a00),
            warn_ink: hex(0x8a5f00),
            bad: hex(0xd12d4e),
            dim: hex(0xd9bfd3),
            install: hex(0xffe5bd),
            bad_soft: hex(0xffd4df),
            shadow: hex(0x24082b),
            preview: rgba(0xe452b0, 82),
        },
        (PaletteId::Neon, ThemeMode::Dark) => UiTokens {
            accent: hex(0x3d1152),
            accent_mid: hex(0x7722a6),
            accent_strong: hex(0xff3ea5),
            surface_2: hex(0x140924),
            ink: hex(0xefe8ff),
            muted: hex(0x9a82c4),
            surface: hex(0x090412),
            term_bg: hex(0x0a0514),
            grid: hex(0x211138),
            warn: hex(0xffc857),
            warn_ink: hex(0xffd98a),
            bad: hex(0xff5c8a),
            dim: hex(0x311d4f),
            install: hex(0x3d2a12),
            bad_soft: hex(0x3d1426),
            shadow: hex(0x020005),
            preview: rgba(0x26f5ff, 72),
        },
        (PaletteId::Amber, ThemeMode::Light) => UiTokens {
            accent: hex(0xffd48a),
            accent_mid: hex(0xe09a2c),
            accent_strong: hex(0x945500),
            surface_2: hex(0xfaeedb),
            ink: hex(0x2e1c03),
            muted: hex(0x856a4c),
            surface: hex(0xfcf8ee),
            term_bg: hex(0xfffaf0),
            grid: hex(0xebd9be),
            warn: hex(0xb57c00),
            warn_ink: hex(0x7d5500),
            bad: hex(0xc0392b),
            dim: hex(0xd9c7ad),
            install: hex(0xffeab3),
            bad_soft: hex(0xffd9d4),
            shadow: hex(0x2e1c03),
            preview: rgba(0xe09a2c, 87),
        },
        (PaletteId::Amber, ThemeMode::Dark) => UiTokens {
            accent: hex(0x4f3300),
            accent_mid: hex(0x7d5204),
            accent_strong: hex(0xffb000),
            surface_2: hex(0x171002),
            ink: hex(0xffdea6),
            muted: hex(0x9e7d46),
            surface: hex(0x0d0801),
            term_bg: hex(0x0f0a02),
            grid: hex(0x261a04),
            warn: hex(0xffd24a),
            warn_ink: hex(0xffe28a),
            bad: hex(0xff7a5c),
            dim: hex(0x3b2a0c),
            install: hex(0x4a3708),
            bad_soft: hex(0x3d1a12),
            shadow: hex(0x000000),
            preview: rgba(0xffb000, 64),
        },
        (PaletteId::Paper, ThemeMode::Light) => UiTokens {
            accent: hex(0xd0d5dd),
            accent_mid: hex(0x9aa3b2),
            accent_strong: hex(0x3b4452),
            surface_2: hex(0xeaecef),
            ink: hex(0x161b22),
            muted: hex(0x606a78),
            surface: hex(0xf7f5f0),
            term_bg: hex(0xfafbfc),
            grid: hex(0xd8dce2),
            warn: hex(0xb07c00),
            warn_ink: hex(0x7a5600),
            bad: hex(0xc0392b),
            dim: hex(0xc5cbd4),
            install: hex(0xede2c2),
            bad_soft: hex(0xffd9d4),
            shadow: hex(0x161b22),
            preview: rgba(0x8d97a6, 90),
        },
        (PaletteId::Paper, ThemeMode::Dark) => UiTokens {
            accent: hex(0x2c3440),
            accent_mid: hex(0x455061),
            accent_strong: hex(0xb8c4d4),
            surface_2: hex(0x15191f),
            ink: hex(0xe4eaf0),
            muted: hex(0x8793a3),
            surface: hex(0x0c0f14),
            term_bg: hex(0x0e1116),
            grid: hex(0x1f252e),
            warn: hex(0xe0b64a),
            warn_ink: hex(0xf0d184),
            bad: hex(0xff8a80),
            dim: hex(0x2b3240),
            install: hex(0x3d3620),
            bad_soft: hex(0x3a1f1c),
            shadow: hex(0x030406),
            preview: rgba(0xaab6c6, 64),
        },
        (PaletteId::Mono, ThemeMode::Light) => UiTokens {
            accent: hex(0xe4e4e4),
            accent_mid: hex(0xb8b8b8),
            accent_strong: hex(0x000000),
            surface_2: hex(0xededed),
            ink: hex(0x000000),
            muted: hex(0x5c5c5c),
            surface: hex(0xffffff),
            term_bg: hex(0xffffff),
            grid: hex(0xdcdcdc),
            warn: hex(0x946b00),
            warn_ink: hex(0x5e4300),
            bad: hex(0xb71c1c),
            dim: hex(0xc4c4c4),
            install: hex(0xede6cf),
            bad_soft: hex(0xfad4d4),
            shadow: hex(0x000000),
            preview: rgba(0x000000, 41),
        },
        (PaletteId::Mono, ThemeMode::Dark) => UiTokens {
            accent: hex(0x222222),
            accent_mid: hex(0x444444),
            accent_strong: hex(0xffffff),
            surface_2: hex(0x121212),
            ink: hex(0xffffff),
            muted: hex(0x8c8c8c),
            surface: hex(0x000000),
            term_bg: hex(0x000000),
            grid: hex(0x1f1f1f),
            warn: hex(0xe0b64a),
            warn_ink: hex(0xf0d184),
            bad: hex(0xff6b6b),
            dim: hex(0x333333),
            install: hex(0x3a3420),
            bad_soft: hex(0x3a1818),
            shadow: hex(0x4d4d4d),
            preview: rgba(0xffffff, 51),
        },
    }
}

pub fn term_theme(p: PaletteId, m: ThemeMode) -> TermTheme {
    match (p, m) {
        (PaletteId::Sky, ThemeMode::Light) => TermTheme {
            bg: hex(0xf7fcff),
            fg: hex(0x102538),
            cursor: hex(0x1b7fcc),
            selection: hex(0x8fd3ff),
            ansi: [
                hex(0x102538), hex(0xd93834), hex(0x2f9e44), hex(0xb8860b),
                hex(0x1b7fcc), hex(0x9c54c7), hex(0x1a9aa8), hex(0x57758c),
                hex(0x6c8ca6), hex(0xe8615d), hex(0x3fb257), hex(0xd7a119),
                hex(0x58b8f5), hex(0xb06ede), hex(0x2bb7c6), hex(0x102538),
            ],
        },
        (PaletteId::Sky, ThemeMode::Dark) => TermTheme {
            bg: hex(0x0d1b26),
            fg: hex(0xd7eefc),
            cursor: hex(0x58b8f5),
            selection: hex(0x23587d),
            ansi: [
                hex(0x0d1b26), hex(0xff8a85), hex(0x7ad67f), hex(0xe8c75a),
                hex(0x58b8f5), hex(0xcf9bf0), hex(0x5fd4e0), hex(0xd7eefc),
                hex(0x769bb5), hex(0xffa9a4), hex(0x9ae89e), hex(0xf5dd84),
                hex(0x8fd3ff), hex(0xe0baff), hex(0x8ae6ef), hex(0xffffff),
            ],
        },
        (PaletteId::Matrix, ThemeMode::Light) => TermTheme {
            bg: hex(0xf4fff6),
            fg: hex(0x0a2410),
            cursor: hex(0x116b29),
            selection: hex(0x6ee88a),
            ansi: [
                hex(0x0a2410), hex(0xb23c2e), hex(0x116b29), hex(0x8a6a00),
                hex(0x2f7a4f), hex(0x5a7a2f), hex(0x1a8a5c), hex(0x4b7856),
                hex(0x4b7856), hex(0xcc5544), hex(0x38c25b), hex(0xb58e00),
                hex(0x4aa06c), hex(0x7aa045), hex(0x34b081), hex(0x0a2410),
            ],
        },
        (PaletteId::Matrix, ThemeMode::Dark) => TermTheme {
            bg: hex(0x030b05),
            fg: hex(0xa6ffbd),
            cursor: hex(0x39ff6a),
            selection: hex(0x196b2d),
            ansi: [
                hex(0x030b05), hex(0xff6b6b), hex(0x39ff6a), hex(0xc9d94a),
                hex(0x36c96a), hex(0x7ddb8f), hex(0x4fe6a0), hex(0xa6ffbd),
                hex(0x2f7a46), hex(0xff9a9a), hex(0x7bff9a), hex(0xe3f06a),
                hex(0x5fe88a), hex(0xa8f5b8), hex(0x86ffd0), hex(0xe8ffef),
            ],
        },
        (PaletteId::Neon, ThemeMode::Light) => TermTheme {
            bg: hex(0xfffafd),
            fg: hex(0x24082b),
            cursor: hex(0x9e1178),
            selection: hex(0xffaddc),
            ansi: [
                hex(0x24082b), hex(0xd12d4e), hex(0x1f8a6d), hex(0xb07c00),
                hex(0x2f6fd0), hex(0x9e1178), hex(0x0f8aa6), hex(0x7d5f87),
                hex(0x7d5f87), hex(0xff5c8a), hex(0x2fb894), hex(0xd9a52c),
                hex(0x5a93e8), hex(0xe452b0), hex(0x2bc0da), hex(0x24082b),
            ],
        },
        (PaletteId::Neon, ThemeMode::Dark) => TermTheme {
            bg: hex(0x0a0514),
            fg: hex(0xefe8ff),
            cursor: hex(0xff3ea5),
            selection: hex(0x4b1f6b),
            ansi: [
                hex(0x0a0514), hex(0xff5c8a), hex(0x5ce6a8), hex(0xffc857),
                hex(0x6aa8ff), hex(0xff3ea5), hex(0x26f5ff), hex(0xefe8ff),
                hex(0x6b5a8f), hex(0xff8aae), hex(0x8af5c4), hex(0xffdc8f),
                hex(0x9ac6ff), hex(0xff7ac4), hex(0x7dfaff), hex(0xffffff),
            ],
        },
        (PaletteId::Amber, ThemeMode::Light) => TermTheme {
            bg: hex(0xfffaf0),
            fg: hex(0x2e1c03),
            cursor: hex(0x945500),
            selection: hex(0xffd48a),
            ansi: [
                hex(0x2e1c03), hex(0xb5402b), hex(0x5f7a1f), hex(0x945500),
                hex(0x7a5a2f), hex(0x8a4a2f), hex(0x6a6a2f), hex(0x856a4c),
                hex(0x856a4c), hex(0xd4593c), hex(0x7a9b2c), hex(0xc98a0f),
                hex(0xa3804a), hex(0xb3663f), hex(0x8f8f3f), hex(0x2e1c03),
            ],
        },
        (PaletteId::Amber, ThemeMode::Dark) => TermTheme {
            bg: hex(0x0f0a02),
            fg: hex(0xffdea6),
            cursor: hex(0xffb000),
            selection: hex(0x5a3a00),
            ansi: [
                hex(0x0f0a02), hex(0xff7a5c), hex(0xc7d64a), hex(0xffd24a),
                hex(0xd9a04a), hex(0xff9d5c), hex(0xe0c060), hex(0xffdea6),
                hex(0x8a6a30), hex(0xffa58f), hex(0xdced7a), hex(0xffe28a),
                hex(0xf0c070), hex(0xffba8a), hex(0xf0d890), hex(0xfff4dd),
            ],
        },
        (PaletteId::Paper, ThemeMode::Light) => TermTheme {
            bg: hex(0xfafbfc),
            fg: hex(0x161b22),
            cursor: hex(0x3b4452),
            selection: hex(0xd0d5dd),
            ansi: [
                hex(0x161b22), hex(0xc0392b), hex(0x2f7a4f), hex(0xa07400),
                hex(0x2f5f99), hex(0x7a4f99), hex(0x2f7f8a), hex(0x606a78),
                hex(0x606a78), hex(0xd9594a), hex(0x45a06d), hex(0xc29a1f),
                hex(0x4f85c7), hex(0x9a72bd), hex(0x4fa3b0), hex(0x161b22),
            ],
        },
        (PaletteId::Paper, ThemeMode::Dark) => TermTheme {
            bg: hex(0x0e1116),
            fg: hex(0xe4eaf0),
            cursor: hex(0xb8c4d4),
            selection: hex(0x2c3440),
            ansi: [
                hex(0x0e1116), hex(0xff8a80), hex(0x8fd6a3), hex(0xe0b64a),
                hex(0x8ab4e8), hex(0xc3a0e0), hex(0x8fd0da), hex(0xe4eaf0),
                hex(0x6b7686), hex(0xffb0a8), hex(0xb2e8c0), hex(0xf0d184),
                hex(0xaecdf2), hex(0xd8bdef), hex(0xb4e4ec), hex(0xffffff),
            ],
        },
        (PaletteId::Mono, ThemeMode::Light) => TermTheme {
            bg: hex(0xffffff),
            fg: hex(0x000000),
            cursor: hex(0x000000),
            selection: hex(0xcccccc),
            ansi: [
                hex(0x000000), hex(0xb71c1c), hex(0x1b5e20), hex(0x8d6e00),
                hex(0x0d47a1), hex(0x6a1b9a), hex(0x00695c), hex(0x606060),
                hex(0x808080), hex(0xd32f2f), hex(0x2e7d32), hex(0xa07c00),
                hex(0x1565c0), hex(0x8e24aa), hex(0x00897b), hex(0x000000),
            ],
        },
        (PaletteId::Mono, ThemeMode::Dark) => TermTheme {
            bg: hex(0x000000),
            fg: hex(0xffffff),
            cursor: hex(0xffffff),
            selection: hex(0x404040),
            ansi: [
                hex(0x000000), hex(0xff6b6b), hex(0x7ee08a), hex(0xf0d060),
                hex(0x82b1ff), hex(0xd8a0f0), hex(0x7fe0e0), hex(0xd0d0d0),
                hex(0x707070), hex(0xff9a9a), hex(0xa8f0b0), hex(0xf8e490),
                hex(0xb0ccff), hex(0xe8c4f8), hex(0xb0f0f0), hex(0xffffff),
            ],
        },
    }
}
