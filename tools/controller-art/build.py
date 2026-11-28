"""Build the controller images of the app from the cut-out photos.

    python build.py

Input:  ds-rgba.png, ds4-rgba.png, pro-rgba.png: each controller cut out of
        its photo, 1600 px wide (made by cut.py or prep.py, see README.md).
Output: out/<name>.webp               the controller with its shadow, stick
                                      caps removed, at half size
        out/<name>-stick-{l,r}.webp   the stick caps
        out/dualsense-light.webp      alpha map of the light bar's glow
        out/dualsense-core.webp       bright core of the light bar
        out/geometry.json             boxes to copy into controllerArt.ts

All coordinates are in the 1600-wide space of the cut-out photo.
"""
import json
import os

import cv2
import numpy as np
from PIL import Image

# Room around the controller for its shadow (PHOTO_PAD in controllerArt.ts).
PAD_X, PAD_TOP, PAD_BOTTOM = 72, 16, 160
SHADOW_DY, SHADOW_BLUR, SHADOW_ALPHA = 64, 28, 0.5

def blur(a, s):
    return cv2.GaussianBlur(a, (0, 0), s)

def half(rgba):
    """Half size, colors weighted by their alpha (no dark or light fringes)."""
    a = rgba[..., 3:4] / 255.0
    pm = cv2.resize(rgba[..., :3] * a, None, fx=0.5, fy=0.5, interpolation=cv2.INTER_AREA)
    ad = cv2.resize(a, None, fx=0.5, fy=0.5, interpolation=cv2.INTER_AREA)
    if ad.ndim == 2:
        ad = ad[..., None]
    col = pm / np.maximum(ad, 1e-4)
    return np.dstack([np.clip(col, 0, 255), ad * 255]).round().astype(np.uint8)

def save(rgba_bgr, path, q=90):
    Image.fromarray(cv2.cvtColor(rgba_bgr, cv2.COLOR_BGRA2RGBA)).save(path, 'WEBP', quality=q, method=6, alpha_quality=100)

def even(v):
    return v - (v % 2)

def cut_caps(im, bgr, sticks):
    """Cuts the stick caps out (so they can move) and leaves the dark well under them."""
    H, W = im.shape[:2]
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    caps = {}
    for key, (cx, cy, ea, eb) in sticks.items():
        d = np.sqrt(((xx - cx) / ea) ** 2 + ((yy - cy) / eb) ** 2)
        edge = np.clip((1.0 - d) * min(ea, eb) / 2.5, 0, 1)
        pad = 6
        x0, x1 = int(cx - ea) - pad, int(cx + ea) + pad + 1
        y0, y1 = int(cy - eb) - pad, int(cy + eb) + pad + 1
        x0 -= (x1 - x0) % 2; y0 -= (y1 - y0) % 2
        caps[key] = (np.dstack([im[y0:y1, x0:x1, :3], edge[y0:y1, x0:x1] * 255]), [x0, y0, x1 - x0, y1 - y0])
        d2 = np.sqrt(((xx - cx) / (ea + 3)) ** 2 + ((yy - cy) / (eb + 3)) ** 2)
        hole = np.clip((1.0 - d2) * min(ea, eb) / 2.0, 0, 1)
        shade = 10 + 11 * np.clip(1 - np.sqrt(((xx - cx) / (ea * 0.75)) ** 2 + ((yy - cy - 8) / (eb * 0.75)) ** 2), 0, 1)
        for ch in range(3):
            bgr[..., ch] = bgr[..., ch] * (1 - hole) + shade * hole
    return caps

def with_shadow(bgr, alpha):
    """Puts the controller on a larger canvas, over a soft shadow of itself."""
    H, W = alpha.shape
    canvas_a = np.zeros((PAD_TOP + H + PAD_BOTTOM, W + 2 * PAD_X), np.float32)
    canvas_c = np.zeros(canvas_a.shape + (3,), np.float32)
    canvas_a[PAD_TOP:PAD_TOP + H, PAD_X:PAD_X + W] = alpha
    canvas_c[PAD_TOP:PAD_TOP + H, PAD_X:PAD_X + W] = bgr
    shadow = np.zeros_like(canvas_a)
    shadow[PAD_TOP + SHADOW_DY:PAD_TOP + SHADOW_DY + H, PAD_X:PAD_X + W] = alpha[:canvas_a.shape[0] - PAD_TOP - SHADOW_DY]
    shadow = blur(shadow, SHADOW_BLUR) * SHADOW_ALPHA
    out_a = canvas_a + (1 - canvas_a) * shadow          # the shadow is black: it adds no color
    col = canvas_c * canvas_a[..., None] / np.maximum(out_a[..., None], 1e-4)
    return np.dstack([np.clip(col, 0, 255), np.clip(out_a, 0, 1) * 255])

def build(name, out, sticks, light=False):
    im = cv2.imread(name + '-rgba.png', cv2.IMREAD_UNCHANGED).astype(np.float32)
    im = im[:even(im.shape[0])]
    H, W = im.shape[:2]
    bgr, alpha = im[..., :3].copy(), im[..., 3] / 255.0
    geo = {'h': H}
    if light:
        geo['light'] = dualsense_light(bgr, out)
    caps = cut_caps(im, bgr, sticks)
    save(half(with_shadow(bgr, alpha)), f'out/{out}.webp', 88)
    geo['photo'] = [-PAD_X, -PAD_TOP, W + 2 * PAD_X, H + PAD_TOP + PAD_BOTTOM]
    for key, (sprite, box) in caps.items():
        save(half(sprite), f'out/{out}-stick-{key}.webp', 90)
        geo['stick_' + key] = box
    return geo

def dualsense_light(bgr, out):
    """The photo was taken with the light bar on (blue). Turns it off in the photo
    and keeps its glow as an alpha map, to light it again in any color."""
    H, W = bgr.shape[:2]
    b, g, r = bgr[..., 0], bgr[..., 1], bgr[..., 2]
    lum = 0.2126 * r + 0.7152 * g + 0.0722 * b
    chroma = b - np.maximum(r, g)
    k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (7, 7))
    # The two strips beside the touchpad.
    side = (chroma > 22).astype(np.uint8)
    side[:, 600:1010] = 0
    side[330:, :] = 0
    side = cv2.dilate(cv2.morphologyEx(side, cv2.MORPH_CLOSE, k), cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3)))
    # The strip under the touchpad: a bright band between the pad and the body.
    roi = np.zeros((H, W), np.uint8); roi[297:327, 566:1066] = 1
    under = cv2.morphologyEx(((lum > 105) & (roi == 1)).astype(np.uint8), cv2.MORPH_CLOSE, k)

    side_f, under_f = blur(side.astype(np.float32), 1.2), blur(under.astype(np.float32), 1.2)
    life = np.clip(chroma / 110.0, 0, 1)              # a little of the real unevenness
    light = np.maximum(side_f * (0.8 + 0.2 * blur(life, 3)), 0.30 * under_f)
    hot = np.clip(blur(cv2.erode(side, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (9, 9))).astype(np.float32), 2.2), 0, 1)
    light = 1 - (1 - light) * (1 - np.clip(blur(light, 8) * 0.75, 0, 1)) * (1 - np.clip(blur(light, 30) * 0.42, 0, 1))
    light = np.clip(light, 0, 1)

    # The same strips, unlit: smoky and dark.
    mn = np.minimum(np.minimum(r, g), b)
    w_side = blur(cv2.dilate(side, k).astype(np.float32), 1.5)
    w_under = blur(cv2.dilate(under, k).astype(np.float32), 1.5)
    for ch in range(3):
        bgr[..., ch] = bgr[..., ch] * (1 - w_side) + (16 + 0.26 * mn) * w_side
        bgr[..., ch] = bgr[..., ch] * (1 - w_under) + (34 + (lum - 34) * 0.2) * w_under
    # Bluish reflections left next to the strips.
    near = blur(cv2.dilate(side | under, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (41, 41))).astype(np.float32), 6)
    bgr[..., 0] -= np.clip(bgr[..., 0] - np.maximum(bgr[..., 1], bgr[..., 2]) - 4, 0, None) * near

    ys, xs = np.where(light > 0.012)
    x0, y0 = even(int(xs.min())), even(int(ys.min()))
    x1, y1 = even(int(xs.max()) + 2), even(int(ys.max()) + 2)
    white = lambda m: np.dstack([np.full(m.shape, 255.0)] * 3 + [m * 255])
    save(half(white(light[y0:y1, x0:x1])), f'out/{out}-light.webp')
    save(half(white(hot[y0:y1, x0:x1])), f'out/{out}-core.webp')
    return [x0, y0, x1 - x0, y1 - y0]

if __name__ == '__main__':
    os.makedirs('out', exist_ok=True)
    # Each stick: center and radii of its cap.
    geo = {
        'dualsense': build('ds', 'dualsense', {'l': (583, 421, 96, 84.5), 'r': (1089, 424, 92.5, 85.5)}, light=True),
        'dualshock4': build('ds4', 'dualshock4', {'l': (447, 401, 88, 82), 'r': (944, 408, 96, 86)}),
        'pro': build('pro', 'pro', {'l': (324, 223, 87, 79), 'r': (949, 396, 92, 82)}),
    }
    json.dump(geo, open('out/geometry.json', 'w'), indent=1)
    for k, v in geo.items():
        print(k, json.dumps(v))
