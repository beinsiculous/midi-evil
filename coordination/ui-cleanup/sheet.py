"""Lays pictures side by side on one sheet, each under its file's name.

    python3 sheet.py <output.png> <columns> <cell width> <picture> [picture ...]

It scales every picture to one cell width and changes none of the files it is given.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

GAP = 8
CAPTION_HEIGHT = 16


def main() -> None:
    output, columns, cell_width, *names = sys.argv[1:]
    columns, cell_width = int(columns), int(cell_width)
    cells = []
    for name in names:
        picture = Image.open(name).convert("RGB")
        height = round(picture.height * cell_width / picture.width)
        cells.append((Path(name).stem, picture.resize((cell_width, height), Image.LANCZOS)))
    rows = [cells[start : start + columns] for start in range(0, len(cells), columns)]
    row_heights = [max(cell.height for _, cell in row) + CAPTION_HEIGHT + GAP for row in rows]
    sheet = Image.new("RGB", (columns * (cell_width + GAP) + GAP, sum(row_heights) + GAP), "#444444")
    draw = ImageDraw.Draw(sheet)
    top = GAP
    for row, row_height in zip(rows, row_heights):
        for column, (caption, cell) in enumerate(row):
            left = GAP + column * (cell_width + GAP)
            draw.text((left, top), caption, fill="white")
            sheet.paste(cell, (left, top + CAPTION_HEIGHT))
        top += row_height
    sheet.save(output, optimize=True)


main()
