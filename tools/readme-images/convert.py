"""Turns the screenshots in out/ (from shots.js) into the README images in docs/images/."""

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
OUT = HERE / "out"
IMAGES = HERE.parent.parent / "docs" / "images"

SCREENS = ["welcome", "controllers", "history", "lighting", "sticks", "vibration", "party", "phones", "settings"]
QUALITY = 90


def save(image: Image.Image, name: str) -> None:
    path = IMAGES / name
    image.save(path, "WEBP", quality=QUALITY, method=6)
    print(f"{path.relative_to(IMAGES.parent.parent)}  {image.width}x{image.height}  {path.stat().st_size // 1024} KB")


def fit(image: Image.Image, width: int) -> Image.Image:
    return image.resize((width, round(image.height * width / image.width)), Image.LANCZOS)


def rounded(size: tuple[int, int], radius: int, scale: int = 3) -> Image.Image:
    """An anti-aliased rounded-rectangle mask."""
    mask = Image.new("L", (size[0] * scale, size[1] * scale), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, mask.width - 1, mask.height - 1], radius=radius * scale, fill=255)
    return mask.resize(size, Image.LANCZOS)


def phone_frame(screen: Image.Image) -> Image.Image:
    """Puts the phone screenshot in a dark phone frame, on a transparent background."""
    border, edge = 24, 3
    size = (screen.width + 2 * border, screen.height + 2 * border)
    frame = Image.new("RGBA", size, (44, 44, 53, 255))
    frame.paste((11, 11, 14, 255), (edge, edge, size[0] - edge, size[1] - edge), rounded((size[0] - 2 * edge, size[1] - 2 * edge), 67))
    frame.paste(screen, (border, border), rounded(screen.size, 46))
    frame.putalpha(rounded(size, 70))
    return frame


def main() -> None:
    IMAGES.mkdir(parents=True, exist_ok=True)
    for lang in ("en", "fr"):
        if not (OUT / f"controllers-{lang}.png").exists():
            print(f"{lang}: no screenshots in out/, skipped")
            continue
        for name in SCREENS:
            save(fit(Image.open(OUT / f"{name}-{lang}.png").convert("RGB"), 1600), f"{name}.{lang}.webp")
        save(phone_frame(fit(Image.open(OUT / f"phone-{lang}.png").convert("RGB"), 1360)), f"phone.{lang}.webp")
        banner = Image.open(OUT / f"banner-{lang}.png").convert("RGB")
        save(banner.resize((2000, 1000), Image.LANCZOS), f"banner.{lang}.webp")
        if lang == "en":
            # GitHub's social preview: Settings > General > Social preview.
            preview = banner.resize((1280, 640), Image.LANCZOS)
            preview.save(IMAGES / "social-preview.png", optimize=True)
            print(f"docs/images/social-preview.png  1280x640  {(IMAGES / 'social-preview.png').stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
