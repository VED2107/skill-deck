"""Cuts the invisible window border off the screenshots and puts them into the website.   crop.py <folder of shots>"""
import glob, os, sys
import numpy as np
from PIL import Image
out = os.path.join(os.path.dirname(__file__), '../website/src/shots/')
for f in glob.glob(sys.argv[1] + '/*.png'):
    im = Image.open(f).convert('RGB'); a = np.asarray(im).sum(2) > 0
    y, x = (np.where(a.mean(k) > .5)[0] for k in (1, 0)); im.crop((x[0], y[0], x[-1] + 1, y[-1] + 1)).save(out + os.path.basename(f), optimize=True)
