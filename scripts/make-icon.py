from PIL import Image, ImageDraw, ImageFont
import os

SIZE = 512
img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

d.rounded_rectangle([8, 8, SIZE - 8, SIZE - 8], radius=84, fill=(13, 10, 9, 255), outline=(58, 45, 37, 255), width=6)

plate = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
pd = ImageDraw.Draw(plate)
for i in range(400):
    t = i / 399
    r = int(255 - 70 * t)
    g = int(140 - 82 * t)
    b = int(70 - 54 * t)
    pd.line([(0, i), (SIZE, i)], fill=(r, g, b, 255), width=1)
mask = Image.new("L", (SIZE, SIZE), 0)
md = ImageDraw.Draw(mask)
md.polygon([(58, 58), (454, 58), (454, 356), (356, 454), (58, 454)], fill=255)
img.paste(plate, (0, 0), mask)
d.line([(454, 356), (356, 454)], fill=(120, 36, 8, 255), width=6)

font = None
for path in ["C:/Windows/Fonts/ariblk.ttf", "C:/Windows/Fonts/impact.ttf", "C:/Windows/Fonts/arialbd.ttf"]:
    if os.path.exists(path):
        font = ImageFont.truetype(path, 300)
        break
if font:
    bbox = d.textbbox((0, 0), "C", font=font)
    w = bbox[2] - bbox[0]
    h = bbox[3] - bbox[1]
    d.text(((SIZE - w) / 2 - bbox[0], (SIZE - h) / 2 - bbox[1] - 14), "C", font=font, fill=(20, 10, 5, 255))

os.makedirs("build", exist_ok=True)
img.save("build/icon.png", "PNG")
img.save("build/icon.ico", format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("saved")
