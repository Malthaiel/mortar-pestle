#!/usr/bin/env python3
"""Bake VistaPrime's Colt Anaconda into revolver.bin: the gun round the watch face's wheel
(`mp_ui::revolver`, Revolver Face plan). Usage, from its own unzipped folder (Sketchfab's
glTF download, a sign-in needed; the credit in README.md here):

    python3 -I bake.py <unzipped>/scene.gltf revolver.bin

Needs numpy and Pillow. Each rule is his pick on the test page (Revolver Face chat 3,
2026-12-08):
- The parts are loose islands of one mesh (corners joined by place). The cylinder (the
  second biggest) and every island whose middle lies in its box (its six bullets, the
  extractor star, the front ring) are left out: the watch face's six-bump wheel takes their
  place (his pick 2026-12-08).
- The 8.54" barrel squeezed to 6" (the Anaconda 6"): only the plain stretch from the
  ejector rod's tip to the front sight.
- Two colour groups: the body, and the detail where the texture is dark (under 60) on the
  frame's island: the grip, bores and slots.
- A light fixed to the gun (it turns with it, so no face flips tone on a small turn), from
  `LIGHT`, searched to show the most detail down the sights; each corner's normal smoothed
  by angle (`SMOOTH`, area-weighted: Blender's Smooth by Angle), as the file's own bend the
  light across sharp corners. The app snaps each spot's light to three tones.

Out, little-endian: u32 triangles, f32 the cylinder's radius (mm); per triangle 9 f32
corners, then 3 f32 corner lights; then a u8 group per triangle (0 body, 1 detail). In mm
from the cylinder's back middle, on `mp_ui::solid`'s axes seen from behind: x right, y down,
z toward the viewer (the grip).
"""
import json
import os
import struct
import sys

import numpy as np
from PIL import Image

SMOOTH = 30.0  # degrees
# The light in the model's axes (x the gun's left, y toward the grip, z up): the test page's
# (0.27, 0.697, 0.664) along the barrel, up, across, mirrored across: that page drew the gun
# mirrored (seen from behind, its left on the screen's right), so the light he picked there
# fell from the screen's right, as it does here on the gun drawn true (its latch on its left).
LIGHT = np.array([-0.664, -0.27, 0.697])
BARREL = 6.0  # inches, front of the cylinder to the muzzle
# The plain stretch of barrel (model units): the ejector rod's tip to the front sight.
ROD_TIP, FRONT_SIGHT = -176.0, -288.0
DARK = 60  # texture grey under which a spot is detail

path, out = sys.argv[1:3]
folder = os.path.dirname(path)
g = json.load(open(path))
data = open(os.path.join(folder, g['buffers'][0]['uri']), 'rb').read()


def read(ai, n, dt):
    a = g['accessors'][ai]
    bv = g['bufferViews'][a['bufferView']]
    return np.frombuffer(data, dt, a['count'] * n, bv.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(-1, n).astype(float)


prim = g['meshes'][0]['primitives'][0]
v = read(prim['attributes']['POSITION'], 3, np.float32)
uv = read(prim['attributes']['TEXCOORD_0'], 2, np.float32)
idx = read(prim['indices'], 1, np.uint32 if g['accessors'][prim['indices']]['componentType'] == 5125 else np.uint16).astype(int).reshape(-1, 3)

# A model unit in mm: the scale of the nodes down to the mesh (metres).
world, node = np.eye(4), next(i for i, n in enumerate(g['nodes']) if n.get('mesh') == 0)
parent = {c: i for i, n in enumerate(g['nodes']) for c in n.get('children', [])}
while node is not None:
    world = np.array(g['nodes'][node].get('matrix', np.eye(4).ravel()), float).reshape(4, 4).T @ world
    node = parent.get(node)
MM = abs(np.linalg.det(world[:3, :3])) ** (1 / 3) * 1000

# Islands: corners joined by place.
_, weld = np.unique(np.round(v, 5), axis=0, return_inverse=True)
weld = weld.ravel()
up = np.arange(weld.max() + 1)


def find(a):
    while up[a] != a:
        up[a] = up[up[a]]
        a = up[a]
    return a


for t in weld[idx]:
    a = find(t[0])
    up[find(t[1])] = a
    up[find(t[2])] = a
island = np.array([find(w) for w in weld[idx[:, 0]]])
names, counts = np.unique(island, return_counts=True)
frame, cylinder = names[np.argsort(-counts)[:2]]
box = lambda m: (v[idx[m]].reshape(-1, 3).min(0), v[idx[m]].reshape(-1, 3).max(0))
clo, chi = box(island == cylinder)
gone = [n for n in names if np.all((sum(box(island == n)) / 2 >= clo - [0, 3, 0]) & (sum(box(island == n)) / 2 <= chi + [0, 3, 0]))]
assert len(gone) == 9, f'the cylinder, six bullets, star and ring: {len(gone)} islands'
axis = (clo + chi) / 2
back = chi[1]  # the cylinder's back face (toward the grip)
radius = (chi[0] - clo[0]) / 2

# The barrel squeezed: its front from the cylinder's front.
front = clo[1]
cut = (front - v[:, 1].min()) - BARREL * 25.4 / MM
y = v[:, 1].copy()
mid = (y < ROD_TIP) & (y >= FRONT_SIGHT)
y[mid] = ROD_TIP + (y[mid] - ROD_TIP) * ((ROD_TIP - FRONT_SIGHT) - cut) / (ROD_TIP - FRONT_SIGHT)
y[v[:, 1] < FRONT_SIGHT] += cut
v[:, 1] = y
assert abs((front - v[:, 1].min()) * MM / 25.4 - BARREL) < 0.01

# Detail where the texture is dark at a triangle's middle, on the frame only.
tex = np.asarray(Image.open(os.path.join(folder, 'textures/Colt_Anaconda_baseColor.png')).convert('L'), float)
c = uv[idx].mean(1)
grey = tex[np.clip((c[:, 1] % 1) * tex.shape[0], 0, tex.shape[0] - 1).astype(int), np.clip((c[:, 0] % 1) * tex.shape[1], 0, tex.shape[1] - 1).astype(int)]
group = ((grey < DARK) & (island == frame)).astype(np.uint8)

# Corner normals smoothed by angle: a corner takes the faces round its point within SMOOTH
# degrees of its own face, each weighed by its area.
gn = np.cross(v[idx[:, 1]] - v[idx[:, 0]], v[idx[:, 2]] - v[idx[:, 0]])
un = gn / (np.linalg.norm(gn, axis=1, keepdims=True) + 1e-12)
_, point = np.unique(np.round(v, 4), axis=0, return_inverse=True)
point = point.ravel()[idx]
round_point = {}
for t in range(len(idx)):
    for k in range(3):
        round_point.setdefault(point[t, k], []).append(t)
near = np.cos(np.radians(SMOOTH))
light = np.zeros((len(idx), 3))
for t in range(len(idx)):
    for k in range(3):
        ring = np.array(round_point[point[t, k]])
        s = gn[ring[un[ring] @ un[t] > near]].sum(0)
        light[t, k] = s @ LIGHT / (np.linalg.norm(s) + 1e-12)

keep = ~np.isin(island, gone)
p = v[idx[keep]]
p = np.stack([-(p[..., 0] - axis[0]), -(p[..., 2] - axis[2]), p[..., 1] - back], -1) * MM
n = int(keep.sum())
with open(out, 'wb') as f:
    f.write(struct.pack('<If', n, radius * MM))
    f.write(np.concatenate([p.reshape(n, 9), light[keep]], 1).astype('<f4').tobytes())
    f.write(group[keep].tobytes())
print(f'{n} triangles ({len(idx) - n} left out), cylinder radius {radius * MM:.2f} mm, a unit {MM:.4f} mm, detail {int(group[keep].sum())}')
