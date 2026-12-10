#!/usr/bin/env python3
"""Compose cropped production framebuffer captures without repainting the map."""
import json, pathlib, subprocess, sys
out = pathlib.Path(sys.argv[1])
info = json.loads((out/"receipt.json").read_text())
rows = info["captures"]
assert [f["radius"] for f in rows] == [1,2,3,2,1]
labels = ["Starting pit", "First growth", "Full size", "First shrink", "Back to start"]
font = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
args = ["ffmpeg","-v","error","-y"]
filters=[]
for i,row in enumerate(rows):
    args += ["-i",str(out/row["file"])]
    x,y,w,h=row["crop"]
    label=f"{i+1}. {labels[i]} | Radius {row['radius']} | Turn {int(row['turn'])}"
    filters += [f"[{i}:v]crop={w}:{h}:{x}:{y},scale=356:238:flags=neighbor:force_original_aspect_ratio=decrease,pad=380:298:(ow-iw)/2:12:color=0x171523,drawtext=fontfile={font}:text='{label}':fontcolor=0xf3eafa:fontsize=16:x=(w-tw)/2:y=h-36[p{i}]"]
filters += ["[p0][p1][p2][p3][p4]xstack=inputs=5:layout=0_0|388_0|776_0|194_306|582_306:fill=0x0e0d15[grid]",
    f"[grid]pad=1180:710:12:82:color=0x0e0d15,drawtext=fontfile={font}:text='SHIFTING PIT':fontcolor=0xf8f0ff:fontsize=26:x=24:y=17,drawtext=fontfile={font}:text='Native game capture | Floor {int(info['depth'])} | Turns advanced in a controlled scene':fontcolor=0xc6b8d5:fontsize=16:x=24:y=52[out]"]
args += ["-filter_complex_threads","1","-filter_complex",";".join(filters),"-map","[out]","-frames:v","1","-update","1",str(out/"Shifting Pit - five phases.png")]
subprocess.run(args,check=True)
