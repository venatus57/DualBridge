"""Cut a studio photo taken at an angle out of its white background and level it.

    python prep.py SRC NAME ANGLE [WHITE]

ANGLE turns the picture counter-clockwise, in degrees. Writes NAME-rgba.png:
the controller alone, 1600 px wide with 8 px margins (the size build.py
works in). WHITE is the brightness from which the background counts as white
(default 246).
"""
import sys

import cv2
import numpy as np

src, name, angle = sys.argv[1], sys.argv[2], float(sys.argv[3])
white_from = int(sys.argv[4]) if len(sys.argv) > 4 else 246
WIDTH = 1600

im = cv2.imread(src)
h, w = im.shape[:2]
white = (im.min(axis=2) >= white_from).astype(np.uint8)
_, lab = cv2.connectedComponents(white, connectivity=4)
border = np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))
fg = (~np.isin(lab, border[border != 0])).astype(np.uint8)
_, lab, stats, _ = cv2.connectedComponentsWithStats(fg, connectivity=8)
fg = (lab == 1 + np.argmax(stats[1:, cv2.CC_STAT_AREA])).astype(np.uint8)
# These photos keep a light fringe one pixel wide: drop it.
fg = cv2.erode(fg, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3)))

# Turn the picture, colors weighted by their alpha.
a = fg.astype(np.float32)
pm = np.dstack([im.astype(np.float32) * a[..., None], a * 255])
M = cv2.getRotationMatrix2D((w / 2, h / 2), angle, 1.0)
cos, sin = abs(M[0, 0]), abs(M[0, 1])
nw, nh = int(h * sin + w * cos), int(h * cos + w * sin)
M[0, 2] += nw / 2 - w / 2
M[1, 2] += nh / 2 - h / 2
rot = cv2.warpAffine(pm, M, (nw, nh), flags=cv2.INTER_CUBIC, borderValue=(0, 0, 0, 0))

x, y, bw, bh = cv2.boundingRect((rot[..., 3] > 127).astype(np.uint8))
scale = (WIDTH - 16) / bw
m = int(np.ceil(8 / scale))
crop = rot[max(0, y - m) : y + bh + m, max(0, x - m) : x + bw + m]
height = int(round(crop.shape[0] * WIDTH / crop.shape[1]))
small = cv2.resize(crop, (WIDTH, height), interpolation=cv2.INTER_AREA if scale < 1 else cv2.INTER_CUBIC)
al = np.clip(small[..., 3:4] / 255, 0, 1)
col = small[..., :3] / np.maximum(al, 1e-4)
col[al[..., 0] < 1e-3] = 0
cv2.imwrite(name + "-rgba.png", np.dstack([np.clip(col, 0, 255), al * 255]).round().astype(np.uint8))
print(name, "controller", bw, "x", bh, "px, ratio", round(bh / bw, 3), "->", WIDTH, "x", height)
