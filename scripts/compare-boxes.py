#!/usr/bin/env python3
"""Independent page-geometry comparison of a source PDF and its converted output using pypdf (not the app's own inspector).

Compares, per page: page count/order (via page labels of content size), MediaBox, CropBox, TrimBox, BleedBox, ArtBox and /Rotate.
Ghostscript's pdfwrite bakes /Rotate into the content, so rotated pages are compared in the visual frame (box rotated, /Rotate removed).
ArtBox is dropped by design when a TrimBox exists for PDF/X (the app reports this), so it is listed separately.
Usage: compare-boxes.py SOURCE OUTPUT [--tol 0.02]   -> prints JSON, exit 1 on any mismatch
"""
import json, sys
from pypdf import PdfReader

def rect(b):
    return [float(b.left), float(b.bottom), float(b.right), float(b.top)] if b is not None else None

def visual(box, media, rot):
    """origin-normalise against the media box and apply /Rotate (clockwise) like a viewer does."""
    if box is None: return None
    mx0, my0, mx1, my1 = media
    w, h = mx1 - mx0, my1 - my0
    x0, y0, x1, y1 = box[0]-mx0, box[1]-my0, box[2]-mx0, box[3]-my0
    for _ in range((rot % 360) // 90):
        x0, y0, x1, y1 = y0, w - x1, y1, w - x0
        w, h = h, w
    return [x0, y0, x1, y1]

def main():
    src, out = sys.argv[1], sys.argv[2]
    tol = 0.02
    if "--tol" in sys.argv: tol = float(sys.argv[sys.argv.index("--tol")+1])
    a, b = PdfReader(src), PdfReader(out)
    res = {"sourcePages": len(a.pages), "outputPages": len(b.pages), "mismatches": [], "artBoxDropped": 0, "checkedBoxes": 0, "rotatedPages": 0}
    if len(a.pages) != len(b.pages):
        res["mismatches"].append("page count differs"); print(json.dumps(res)); sys.exit(1)
    for i, (pa, pb) in enumerate(zip(a.pages, b.pages), start=1):
        ma, mb = rect(pa.mediabox), rect(pb.mediabox)
        ra, rb = int(pa.get("/Rotate", 0) or 0), int(pb.get("/Rotate", 0) or 0)
        if ra: res["rotatedPages"] += 1
        va = visual(ma, ma, ra); vb = visual(mb, mb, rb)
        # visual page size
        if any(abs(x - y) > tol for x, y in zip([0, 0, va[2]-va[0], va[3]-va[1]], [0, 0, vb[2]-vb[0], vb[3]-vb[1]])):
            res["mismatches"].append(f"p{i} visual page size {va} vs {vb}")
        for name, getter in (("CropBox", lambda p: p.get("/CropBox")), ("TrimBox", lambda p: p.get("/TrimBox")), ("BleedBox", lambda p: p.get("/BleedBox")), ("ArtBox", lambda p: p.get("/ArtBox"))):
            ga, gb = getter(pa), getter(pb)
            ba = [float(x) for x in ga] if ga is not None else None
            bb = [float(x) for x in gb] if gb is not None else None
            if name == "ArtBox" and ba is not None and bb is None:
                res["artBoxDropped"] += 1; continue
            if name == "CropBox" and ba is None and bb is not None:
                # an output CropBox equal to the MediaBox is an unremarkable default
                if all(abs(x - y) <= tol for x, y in zip(bb, mb)): continue
            if (ba is None) != (bb is None):
                res["mismatches"].append(f"p{i} {name} presence source={ba} output={bb}"); continue
            if ba is None: continue
            res["checkedBoxes"] += 1
            xa, xb = visual(ba, ma, ra), visual(bb, mb, rb)
            if any(abs(x - y) > tol for x, y in zip(xa, xb)):
                res["mismatches"].append(f"p{i} {name} source={xa} output={xb}")
    print(json.dumps(res))
    sys.exit(1 if res["mismatches"] else 0)

main()
