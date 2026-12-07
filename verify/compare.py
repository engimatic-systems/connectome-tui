"""Compare terminal cells and cursor, allowing only documented host-generated fields."""
import gzip
import json
from pathlib import Path
import re
import sys

BASE = ["ffffff","default",False,False,False,False,False,False]
DIM = ["555555",*BASE[1:]]
YELLOW = ["cccc00",*BASE[1:]]


def equivalent_row(row, label, mode, y):
    cells=[(ch,style) for chars,style in row for ch in chars]
    text="".join(c for c,_ in cells)
    if label=="attach" and y==2:
        expected=(r'Error log: \./data/tui-error\.log' if mode=="stock" else r'Attached: ws://127\.0\.0\.1:\d+/ws · [0-9a-f]{8}')
        assert re.fullmatch(expected,text.rstrip()),text
        assert all(s==(DIM if i<len(text.rstrip()) else BASE) for i,(_,s) in enumerate(cells))
        return "verified transport-specific startup line"
    if label=="interrupt" and "turn aborted:" in text:
        origin="TUI" if mode=="stock" else "Web UI"
        assert re.fullmatch(r"\d\d:\d\d \(turn aborted: interrupted from the "+origin+r"\)",text.rstrip()),text
        assert all(s==(YELLOW if i<len(text.rstrip()) else BASE) for i,(_,s) in enumerate(cells))
        return "verified host interrupt-origin line"
    # Replacing glyphs keeps their position and all underlying colors and attributes.
    patterns=[r"(?<=toolu_)[A-Za-z0-9]+",r"(?<=ID: )[0-9a-f]{8}",r"(?<=\[)[0-9a-f]{8}(?=\])",
              r"(?<=unixMs\":)\d+",r"\b\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}",r"\b\d\d:\d\d\b"]
    if label=="first-chunk":patterns.append(r"(?<=thinking )[.·oO](?= \d+ tok)")
    for pat in patterns:
        for m in re.finditer(pat,text):
            for i in range(*m.span()):
                cells[i]=("#",cells[i][1])
    return cells


def compare(file):
    with gzip.open(file,"rt") as f:data=json.load(f)
    if "captures" in data["stock"]:
        for field in ["input","effects"]:
            assert data["stock"][field]==data["rust"][field],field
        captures={mode:x["captures"] for mode,x in data.items()}
    else: captures=data
    stock,rust=captures["stock"],captures["rust"]
    assert stock.keys()==rust.keys()
    differences=[]
    for label,s in stock.items():
        r=rust[label]
        assert s["cursor"]==r["cursor"] and s["size"]==r["size"],label
        for i,(x,y) in enumerate(zip(s["rows"],r["rows"],strict=True)):
            if equivalent_row(x,label,"stock",i)!=equivalent_row(y,label,"rust",i):
                differences.append((label,i+1))
    if differences:raise AssertionError(f"unmatched checkpoint/rows: {differences}")
    print(f"{Path(file).name}: {len(stock)} paired checkpoints passed (glyphs, style, cursor).")


if __name__=="__main__":
    for name in sys.argv[1:]:compare(name)
