"""Biome-to-material projection made once for a generated floor.

The renderer consumes tile finishes, not biome numbers. This changes no
tile collision, terrain behavior, wall layout or light-source strength.
"""
from dataclasses import dataclass
from math import cos, sin, tau
from grow_partitions import W,H

CYCLE=10.0
WALLS=('Chiseled stone','Rock','Flesh','Moss-covered wall','Trees','Rock','Rock',
       'Honeycomb','Extradimensional wall','Ice wall','Contorted flesh','Stomach lining',
       'Otherworldly stone','Apollyonic stone')
STATIC={
    'Chiseled stone':('#292527','#aa9b98','#'),
    'Rock':('#28282d','#8e8d96','#'),
    'Flesh':('#460d15','#b93443','#'),
    'Moss-covered wall':('#222b1c','#749054','#'),
    'Trees':('#0b2118','#448e63','♠'),
    'Honeycomb':('#523508','#ffcd4c','#'),
    'Ice wall':('#20445d','#a6e3ff','#'),
    'Stomach lining':('#622440','#e686ad','#'),
    'Tongue':('#77222b','#f29b97','·'),
    'Stomach floor':('#4d2134','#c47898','·'),
}
# Background stops, glyph stops, glyph. The last stop flows back to the first.
ANIM={
    'Extradimensional wall':(('#281339','#171845','#122943'),('#8b54af','#625bb8','#467fba'),'#'),
    'Extradimensional Space':(('#532277','#333f9a','#155baf'),('#f5a5ff','#a8b2ff','#60e9ff'),'.'),
    'Contorted flesh':(('#460d15','#68202e','#7d304d'),('#bd3449','#dd596d','#f681a0'),'#'),
    'Contorted floor':(('#570f1c','#812339','#903451'),('#d14555','#ed6786','#ffa1b3'),'·'),
    'Otherworldly stone':(('#141316','#3b393e'),('#3b3941','#96929a'),'#'),
    'Otherworldly floor':(('#37353b','#3e3c44'),('#8c8990','#a49fa8'),'·'),
    'Apollyonic stone':(('#141318','#38333d','#362044'),('#423b49','#958b9d','#a261c9'),'#'),
    'Apollyonic floor':(('#38343f','#403945','#463352'),('#92869d','#a095a6','#ac89c6'),'·'),
}
FLOOR_BY_BIOME={8:('Extradimensional Space','Extradimensional Space'),
                10:('contorted flesh','Contorted floor'),
                11:('stomach lining','Stomach floor'),
                12:('otherworldly stone','Otherworldly floor'),
                13:('otherworldly stone','Apollyonic floor')}

def rgb(h):
    if not isinstance(h,str):return h
    return tuple(bytes.fromhex(h.lstrip('#')))

def mix(a,b,n):
    return tuple(round(x+(y-x)*n) for x,y in zip(rgb(a),rgb(b)))

def smooth_ramp(stops,t):
    sections=(t%1.)*len(stops)
    i=int(sections)%len(stops)
    fract=sections-int(sections)
    return mix(stops[i],stops[(i+1)%len(stops)],.5-.5*cos(fract*tau/2))

def ink(finish, p, seconds=0):
    if finish in STATIC:
        bg,fg,g=STATIC[finish]
        return rgb(bg),rgb(fg),g
    bg,fg,g=ANIM[finish]
    x,y=p
    t=(seconds%CYCLE)/CYCLE+0.21*sin(x*.12+y*.17)+0.13*sin(x*.23-y*.085)
    return smooth_ramp(bg,t),smooth_ramp(fg,t),g

@dataclass(frozen=True)
class Art:
    finishes:dict
    torches:frozenset

def materialize(stairs):
    z=stairs.lighting.lake_floor
    control=z.terrain.control
    out={}
    for y in range(H):
        for x in range(W):
            p=x,y
            tile=stairs.tile_at(p)
            b=control.biome[p]
            if tile=='tree':
                out[p]='Trees'
            elif tile=='wall':
                out[p]=WALLS[b]
            elif tile=='tongue':
                out[p]='Tongue'
            elif b in FLOOR_BY_BIOME and tile==FLOOR_BY_BIOME[b][0]:
                out[p]=FLOOR_BY_BIOME[b][1]
    return Art(out,frozenset(f.at for f in stairs.fixtures if f.kind=='torch'))

def torch_ink(seconds,p):
    """A bright warm core and gentle flicker, with no changes to exposure."""
    t=tau*(seconds%CYCLE)/CYCLE
    ph=p[0]*1.57+p[1]*.83
    brightness=.78+.13*sin(t*19+ph)+.065*sin(t*29-.5*ph)
    return mix('#bd521a','#ffeeab',brightness),brightness
