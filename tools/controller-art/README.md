# Controller pictures

The app shows a real photo of each controller, with the buttons, sticks and
lights drawn live on top. These scripts turn a photo from Wikimedia Commons
into the files in `app/ui/src/assets/controllers/` (credits and licenses are
in `CREDITS.md` there).

## Requirements

```
python -m venv venv
venv/bin/pip install numpy opencv-python-headless pillow
```

## Rebuilding the pictures

Download the three photos listed in `CREDITS.md` (the DualSense at full
size, the DualShock 4 at 1920 px wide, the Pro Controller at full size), then:

```
venv/bin/python cut.py  dualsense.jpg  ds          # already level
venv/bin/python prep.py dualshock4.jpg ds4 22      # turned 22° to sit level
venv/bin/python prep.py pro.jpg        pro 13
venv/bin/python build.py                           # writes out/
cp out/*.webp ../../app/ui/src/assets/controllers/
```

`cut.py` and `prep.py` write `<name>-rgba.png`: the controller alone, 1600 px
wide. Every position in `app/ui/src/lib/controllerArt.ts` is measured on
that picture, in pixels from its top-left corner.

`build.py` then:

- cuts the two stick caps out, so the app can move them, and leaves a dark
  well under each;
- for the DualSense, turns the light bar off (it is lit in the photo) and
  keeps its glow as a mask the app colors;
- adds a soft shadow under the controller, as part of the picture: nothing
  is blurred while the app runs;
- saves everything at half size as WebP.

## Adding a controller

1. Find a photo that is free to use, seen from the front on a plain
   background, and add it to `CREDITS.md`.
2. Cut it out with `cut.py` or `prep.py`, and look at `<name>-rgba.png` on a
   dark background.
3. Measure the stick caps (center and radii) and add a `build(...)` line at
   the end of `build.py`.
4. Measure every button on `<name>-rgba.png` and describe them in
   `controllerArt.ts`, next to the existing controllers.
5. Check in the app, with every button lit, that each mark sits on its
   button.
