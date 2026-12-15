"""Procedural 16x16 pixel art sprites for Serogaki & Dopagaki."""

from __future__ import annotations

from PIL import Image, ImageDraw

Palette = dict[str, tuple[int, int, int, int]]

# Common outline / transparent
BASE_PALETTE: Palette = {
    ".": (0, 0, 0, 0),
    "K": (30, 30, 42, 255),      # dark outline
    "W": (255, 255, 255, 255),   # white highlight
    "B": (255, 165, 180, 255),   # blush pink
    "Y": (253, 224, 71, 255),    # yellow / gold / spark
    "O": (251, 146, 60, 255),    # orange
}

# --- 16x16 Sprite Grids (2 frames each) ---

SPRITE_EGG = [
    [
        "................",
        "......KKKK......",
        "....KKWWWWKK....",
        "...KWWYYYYWWK...",
        "..KWWYWWWWYWWK..",
        "..KWWWWWWWWWWK..",
        "..KWWKWWWWKWWK..",
        "..KWWWWWWWWWWK..",
        "..KWGGWWWWPPWK..",
        "..KWWGWWWWPWWK..",
        "..KWWWWWWWWWWK..",
        "...KWWWWWWWWK...",
        "....KKWWWWKK....",
        "......KKKK......",
        "................",
        "................",
    ],
    [
        "................",
        ".......KKKK.....",
        ".....KKWWWWKK...",
        "....KWWYYYYWWK..",
        "...KWWYWWWWYWWK.",
        "...KWWWWKWWWWWK.",
        "...KWWWKWWWWWWK.",
        "...KWWWWKWWWWWK.",
        "...KWGGWWWWPPWK.",
        "...KWWGWWWWPWWK.",
        "...KWWWWWWWWWWK.",
        "....KWWWWWWWWK..",
        ".....KKWWWWKK...",
        ".......KKKK.....",
        "................",
        "................",
    ],
]

SPRITE_BABY = [
    [
        "................",
        "................",
        "......KKKK......",
        "....KKMMMMKK....",
        "...KMMMMMMMMK...",
        "..KMMWMMMMMMMK..",
        "..KMMMMMMMMMMK..",
        "..KMMKMMMMKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "....KKMMMMKK....",
        ".....KMK.KMK....",
        ".....KK...KK....",
        "................",
        "................",
    ],
    [
        "................",
        "......KKKK......",
        "....KKMMMMKK....",
        "...KMMMMMMMMK...",
        "..KMMWMMMMMMMK..",
        "..KMMMMMMMMMMK..",
        "..KMMKMMMMKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "....KKMMMMKK....",
        "....KMK...KMK...",
        "....KK.....KK...",
        "................",
        "................",
        "................",
    ],
]

SPRITE_CHILD_SERO = [
    [
        "........GG......",
        ".......GLLG.....",
        ".......KGG......",
        ".....KKKKKK.....",
        "...KKMMMMMMKK...",
        "..KMMWMMMMMMMK..",
        "..KMMMMMMMMMMK..",
        "..KMMKMMMMKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "....KKCCCCKK....",
        "...KCCCMMCCC K..".replace(" ", ""),
        "....KKK..KKK....",
        "................",
        "................",
    ],
    [
        ".........GG.....",
        "........GLLG....",
        ".......KGG......",
        ".....KKKKKK.....",
        "...KKMMMMMMKK...",
        "..KMMWMMMMMMMK..",
        "..KMMMMMMMMMMK..",
        "..KMMKKMMKKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "....KKCCCCKK....",
        "...KCCCMMCCCK...",
        ".....KK..KK.....",
        "................",
        "................",
    ],
]

SPRITE_CHILD_DOPA = [
    [
        "....Y......Y....",
        ".....KKKKKK.....",
        "...KKMMMMMMKK...",
        "..KHHMMMMMMHHK..",
        "..KHMMMMMMMMHK..",
        "..KMWRKMMKRWMK..",
        "..KMKRWMMWRKMK..",
        "..KMMMMMMMMMMK..",
        "..KMMKWWWWKMMK..",
        "...KMMMMMMMMK...",
        "....KKCCCCKK....",
        "...KCCCMMCCCK...",
        "....KK....KK....",
        "................",
        "................",
        "................",
    ],
    [
        "...Y........Y...",
        ".....KKKKKK.....",
        "...KKMMMMMMKK...",
        "..KHHMMMMMMHHK..",
        "..KHMMMMMMMMHK..",
        "..KMKRWMMWRKMK..",
        "..KMWRKMMKRWMK..",
        "..KMMMMMMMMMMK..",
        "..KMMKWWWWKMMK..",
        "...KMMMMMMMMK...",
        "...KKCCCCCCKK...",
        "..KCCCMMMMCCCK..",
        "...KK......KK...",
        "................",
        "................",
        "................",
    ],
]

SPRITE_TEEN_SERO = [
    [
        "......GG..GG....",
        ".....GLLGGLLG...",
        ".......KGGK.....",
        "....KKKKKKKK....",
        "...KMMMMMMMMK...",
        "..KMMWMMMMMMMK..",
        "..KMMKKMMKKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "..KKCCCCCCCCKK..",
        ".KCCWCCCCCCWCCK.",
        ".KCCKCCCCCCKCCK.",
        "..KK.KCCCCK.KK..",
        ".....KK..KK.....",
        "................",
    ],
    [
        "..Y...GG..GG....",
        ".....GLLGGLLG.Y.",
        ".......KGGK.....",
        "....KKKKKKKK....",
        "...KMMMMMMMMK...",
        "..KMMWMMMMMMMK..",
        "..KMMKMMMMKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "..KKCCCCCCCCKK..",
        ".KCCWCCCCCCWCCK.",
        "..KKKCCCCCCKKK..",
        ".....KCCCCK.....",
        "....KK....KK....",
        "................",
    ],
]

SPRITE_TEEN_DOPA = [
    [
        ".Y..KKKKKKKK..Y.",
        "...KHHHHHHHHK...",
        "..KHHMMMMMMHHK..",
        ".KHHMMMMMMMMHHK.",
        ".KHMWRKMMKRWMHK.",
        ".KHMKRWMMWRKMHK.",
        "..KMMMMMMMMMMK..",
        "..KMMKWWWWKMMK..",
        "..KMMKWWWWKMMK..",
        "...KMMMMMMMMK...",
        "..KKCCCCCCCCKK..",
        ".KCCYCCCCCCYCCK.",
        ".KCCKCCCCCCKCCK.",
        "..KK.KCCCCK.KK..",
        "....KK....KK....",
        "................",
    ],
    [
        "..Y.KKKKKKKK.Y..",
        "...KHHHHHHHHK...",
        "..KHHMMMMMMHHK..",
        ".KHHMMMMMMMMHHK.",
        ".KHMKRWMMWRKMHK.",
        ".KHMWRKMMKRWMHK.",
        "..KMMMMMMMMMMK..",
        "..KMMKWWWWKMMK..",
        "..KMMKWWWWKMMK..",
        "...KMMMMMMMMK...",
        ".KKCCCCCCCCCCKK.",
        "KCCYCCCCCCCCYCCK",
        ".KK.KCCCCCCK.KK.",
        "....KK....KK....",
        "................",
        "................",
    ],
]

SPRITE_FINAL_SERO = [
    [
        "....YYYYYYYY....",
        "...Y........Y...",
        "....YYYYYYYY....",
        "....KKKKKKKK....",
        "...KMMMMMMMMK...",
        "..KMMWMMMMMMMK..",
        "..KMKGKKKKGKMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        ".YKKCCCCCCCCKKY.",
        ".KCCWCCCCCCWCCK.",
        ".KCCKCCWWCCKCCK.",
        "..KK.KCCCCK.KK..",
        ".....KK..KK.....",
        "....Y......Y....",
    ],
    [
        ".....YYYYYY.....",
        "..Y.Y......Y.Y..",
        "....YYYYYYYY....",
        "....KKKKKKKK....",
        "...KMMMMMMMMK...",
        "..KMMWMMMMMMMK..",
        "..KMMKKMMKKMMK..",
        "..KMBMMMMMMBMK..",
        "..KMMMMKKMMMMK..",
        "...KMMMMMMMMK...",
        "..KKCCCCCCCCKK..",
        "YKCCWCCCCCCWCCKY",
        ".KCCKCCWWCCKCCK.",
        "..KK.KCCCCK.KK..",
        "....KK....KK....",
        "...Y........Y...",
    ],
]

SPRITE_FINAL_DOPA = [
    [
        "Y..K.KKKKKK.K..Y",
        ".YKHHMMMMMMHHKY.",
        "..KHHMMMMMMHHK..",
        ".KHHMMMMMMMMHHK.",
        ".KHKKWWWWWWKKHK.",
        ".KHKRKWKKWRKKHK.",
        "..KMMMMMMMMMMK..",
        "..KMKWWWWWWKMK..",
        "..KMMKWWWWKMMK..",
        ".Y.KMMMMMMMMK.Y.",
        "..KKCCCCCCCCKK..",
        "YKCCYCCCCCCYCCKY",
        ".KK.KCCCCCCK.KK.",
        "....KK....KK....",
        ".Y............Y.",
        "................",
    ],
    [
        ".Y.K.KKKKKK.K.Y.",
        "Y.KHHMMMMMMHHK.Y",
        "..KHHMMMMMMHHK..",
        ".KHHMMMMMMMMHHK.",
        ".KHKRKWKKWRKKHK.",
        ".KHKKWWWWWWKKHK.",
        "..KMMMMMMMMMMK..",
        "..KMKWWWWWWKMK..",
        "..KMMKWWWWKMMK..",
        "Y..KMMMMMMMMK..Y",
        ".KKCCCCCCCCCCKK.",
        "KCCYCCCCCCCCYCCK",
        ".KK.KCCCCCCK.KK.",
        "...KK......KK...",
        "Y..............Y",
        "................",
    ],
]

# Palette overrides per form_id
FORM_PALETTES: dict[str, Palette] = {
    "egg": {
        "G": (52, 211, 153, 255),
        "P": (244, 114, 182, 255),
    },
    "baby": {
        "M": (186, 230, 253, 255),
    },
    "child_sero": {
        "M": (167, 243, 208, 255),
        "G": (16, 185, 129, 255),
        "L": (110, 231, 183, 255),
        "C": (52, 211, 153, 255),
    },
    "child_neutral": {
        "M": (254, 240, 138, 255),
        "G": (251, 191, 36, 255),
        "L": (253, 224, 71, 255),
        "C": (251, 146, 60, 255),
    },
    "child_dopa": {
        "M": (249, 168, 212, 255),
        "H": (168, 85, 247, 255),
        "R": (239, 68, 68, 255),
        "C": (236, 72, 153, 255),
    },
    "teen_sero": {
        "M": (167, 243, 208, 255),
        "G": (5, 150, 105, 255),
        "L": (110, 231, 183, 255),
        "C": (16, 185, 129, 255),
    },
    "teen_neutral": {
        "M": (199, 210, 254, 255),
        "G": (99, 102, 241, 255),
        "L": (165, 180, 252, 255),
        "C": (129, 140, 248, 255),
    },
    "teen_dopa": {
        "M": (244, 114, 182, 255),
        "H": (34, 211, 238, 255),  # neon cyan headphones
        "R": (255, 30, 142, 255),
        "C": (147, 51, 234, 255),
    },
    "final_sero": {
        "M": (204, 251, 241, 255),
        "G": (13, 148, 136, 255),
        "C": (20, 184, 166, 255),
    },
    "final_neutral": {
        "M": (224, 231, 255, 255),
        "G": (79, 70, 229, 255),
        "C": (99, 102, 241, 255),
    },
    "final_dopa": {
        "M": (255, 92, 184, 255),
        "H": (0, 245, 255, 255),
        "R": (255, 0, 85, 255),
        "C": (124, 58, 237, 255),
    },
}

FORM_SPRITES: dict[str, list[list[str]]] = {
    "egg": SPRITE_EGG,
    "baby": SPRITE_BABY,
    "child_sero": SPRITE_CHILD_SERO,
    "child_neutral": SPRITE_CHILD_SERO,
    "child_dopa": SPRITE_CHILD_DOPA,
    "teen_sero": SPRITE_TEEN_SERO,
    "teen_neutral": SPRITE_TEEN_SERO,
    "teen_dopa": SPRITE_TEEN_DOPA,
    "final_sero": SPRITE_FINAL_SERO,
    "final_neutral": SPRITE_FINAL_SERO,
    "final_dopa": SPRITE_FINAL_DOPA,
}


def render_sprite(
    form_id: str,
    frame: int = 0,
    scale: int = 8,
    flip_x: bool = False,
) -> Image.Image:
    """Render a 16x16 pixel sprite scaled up with nearest-neighbor."""
    frames = FORM_SPRITES.get(form_id, SPRITE_BABY)
    grid = frames[frame % len(frames)]
    palette = {**BASE_PALETTE, **FORM_PALETTES.get(form_id, {})}

    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()
    for y, row in enumerate(grid[:16]):
        for x, ch in enumerate(row[:16]):
            color = palette.get(ch)
            if color:
                px[x, y] = color

    if flip_x:
        img = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)

    if scale != 1:
        img = img.resize((16 * scale, 16 * scale), Image.Resampling.NEAREST)
    return img


def render_tray_icon(
    form_id: str,
    activity: str = "neutral",
    paused: bool = False,
    size: int = 64,
) -> Image.Image:
    """Render a crisp 64x64 system tray icon with circular badge & activity dot."""
    bg_map = {
        "sero": (209, 250, 229, 255),
        "dopa": (88, 28, 135, 255),
        "neutral": (241, 245, 249, 255),
        "idle": (226, 232, 240, 255),
    }
    border_map = {
        "sero": (16, 185, 129, 255),
        "dopa": (236, 72, 153, 255),
        "neutral": (100, 116, 139, 255),
        "idle": (148, 163, 184, 255),
    }
    key = "idle" if paused else activity
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(canvas)

    # Rounded square / circle background
    draw.rounded_rectangle(
        (2, 2, size - 3, size - 3),
        radius=14,
        fill=bg_map.get(key, bg_map["neutral"]),
        outline=border_map.get(key, border_map["neutral"]),
        width=4,
    )

    sprite = render_sprite(form_id, frame=0, scale=3)  # 48x48
    offset = (size - sprite.width) // 2
    canvas.alpha_composite(sprite, (offset, offset))

    # Small status dot in bottom-right corner
    dot_color = (148, 163, 184, 255) if paused else border_map.get(key, (100, 116, 139, 255))
    r = 9
    draw.ellipse(
        (size - 2 * r - 2, size - 2 * r - 2, size - 2, size - 2),
        fill=dot_color,
        outline=(255, 255, 255, 255),
        width=2,
    )
    return canvas
