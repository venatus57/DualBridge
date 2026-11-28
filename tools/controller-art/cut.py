"""Cut a studio photo that is already level out of its white background.

    python cut.py SRC NAME [WHITE]

Writes NAME-rgba.png: the controller alone, 1600 px wide with 8 px margins
(the size build.py works in). WHITE is the brightness from which the
background counts as white (default 250).
"""
import sys

import cv2
import numpy as np

src, name = sys.argv[1], sys.argv[2]
white_from = int(sys.argv[3]) if len(sys.argv) > 3 else 250
WIDTH = 1600

im = cv2.imread(src, cv2.IMREAD_COLOR)
h, w = im.shape[:2]

# The background is the white that touches the border; white inside the
# controller (highlights) stays.
white = (im.min(axis=2) >= white_from).astype(np.uint8)
_, lab = cv2.connectedComponents(white, connectivity=4)
border = np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))
fg = (~np.isin(lab, border[border != 0])).astype(np.uint8)
# Keep the controller only (drop specks).
_, lab, stats, _ = cv2.connectedComponentsWithStats(fg, connectivity=8)
fg = (lab == 1 + np.argmax(stats[1:, cv2.CC_STAT_AREA])).astype(np.uint8)

x, y, bw, bh = cv2.boundingRect(fg)
m = 8
x0, y0, x1, y1 = max(0, x - m), max(0, y - m), min(w, x + bw + m), min(h, y + bh + m)
rgb = im[y0:y1, x0:x1].astype(np.float32)
a = fg[y0:y1, x0:x1].astype(np.float32)
height = round((y1 - y0) * WIDTH / (x1 - x0))
# Scale colors weighted by their alpha, so no white bleeds into the edge.
pm = cv2.resize(rgb * a[..., None], (WIDTH, height), interpolation=cv2.INTER_AREA)
ad = cv2.resize(a, (WIDTH, height), interpolation=cv2.INTER_AREA)
col = pm / np.maximum(ad[..., None], 1e-4)
col[ad < 1e-3] = 0
cv2.imwrite(name + "-rgba.png", np.dstack([np.clip(col, 0, 255), ad * 255]).round().astype(np.uint8))
print(name, "controller", bw, "x", bh, "px, ratio", round(bh / bw, 3), "->", WIDTH, "x", height)
