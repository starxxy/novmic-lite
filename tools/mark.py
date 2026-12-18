# Copyright © 2026 9hao.maker. See LICENSE.txt.
"""Resize the original novmic Lite N artwork. The multi-resolution ICO is a separate master."""
from pathlib import Path
from PIL import Image
root = Path(__file__).resolve().parents[1]
res = root/'mobile/android/app/src/main/res'
icon = Image.open(root/'artwork/mark.png').convert('RGBA')
assert icon.size == (1024,1024)
for unit, edge in zip(('mdpi','hdpi','xhdpi','xxhdpi','xxxhdpi'), (48,72,96,144,192)):
    dest = res/('mipmap-'+unit)
    dest.mkdir(exist_ok=True)
    icon.resize((edge,edge),Image.Resampling.LANCZOS).save(dest/'ic_launcher.png')
icon.resize((256,256),Image.Resampling.LANCZOS).save(root/'mobile/assets/mark.png')
# Adaptive launchers crop the image. Scale the N into the central safe zone.
letter = Image.open(root/'artwork/letter.png').convert('RGBA')
(res/'drawable-nodpi').mkdir(exist_ok=True)
letter.resize((432,432),Image.Resampling.LANCZOS).save(res/'drawable-nodpi/letter.png')
