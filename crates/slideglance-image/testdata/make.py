"""Writes the JPEG files slideglance-image's tests decode (Pillow).

Run from this folder: python3 -I make.py
"""
from PIL import Image

# 8 by 8 of one colour: every pixel decodes near (200, 100, 50).
Image.new("RGB", (8, 8), (200, 100, 50)).save("flat-8x8.jpg", quality=100, subsampling=0)
# 2 by 2, the size PowerPoint averages.
image = Image.new("RGB", (2, 2))
image.putdata([(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)])
image.save("four-2x2.jpg", quality=100, subsampling=0)
# A grey JPEG: one channel.
Image.new("L", (4, 4), 90).save("grey-4x4.jpg", quality=100)
