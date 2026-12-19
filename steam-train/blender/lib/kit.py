import json
import math
from pathlib import Path

import bmesh
import bpy

REPO = Path(__file__).resolve().parents[2]
SHARED = REPO / "shared"

LINEAR, CONSTANT = 1, 0  # fcurve keyframe interpolation enum indices


def load_spec():
    scene = json.loads((SHARED / "scene.json").read_text())
    timeline = json.loads((SHARED / "timeline.json").read_text())
    return scene, timeline["frames"]


def to_b(p):
    # spec is Y-up (three.js); Blender is Z-up
    x, y, z = p
    return (x, -z, y)


def srgb(hex_color, alpha=1.0):
    h = hex_color.lstrip("#")

    def lin(c):
        c = int(c, 16) / 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return (lin(h[0:2]), lin(h[2:4]), lin(h[4:6]), alpha)


def _mesh_from(name, build):
    bm = bmesh.new()
    build(bm)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for poly in me.polygons:
        poly.use_smooth = True
    return me


def mesh_cone(name, r1, r2, depth, segments=24):
    def build(bm):
        bmesh.ops.create_cone(bm, cap_ends=True, segments=segments, radius1=r1, radius2=r2, depth=depth)
        bmesh.ops.translate(bm, verts=bm.verts, vec=(0, 0, depth / 2))
    return _mesh_from(name, build)


def mesh_sphere(name, radius=1.0, subdiv=3):
    return _mesh_from(name, lambda bm: bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=radius))


def mesh_box(name, x0, x1, y0, y1, z0, z1):
    def build(bm):
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co.x = x0 if v.co.x < 0 else x1
            v.co.y = y0 if v.co.y < 0 else y1
            v.co.z = z0 if v.co.z < 0 else z1
    me = _mesh_from(name, build)
    for poly in me.polygons:
        poly.use_smooth = False
    return me


def mesh_poly(name, verts, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.update()
    return me


def add(name, data, loc=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1), mat=None, parent=None, color=None):
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    obj.location, obj.rotation_euler, obj.scale = loc, rot, scale
    if mat is not None:
        obj.data.materials.append(mat)
    if parent is not None:
        obj.parent = parent
    if color is not None:
        obj.color = color
    return obj


def node_material(name):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    return mat, nt, out


def principled(name, color, roughness=0.7, metallic=0.0, emission=None, strength=0.0):
    mat, nt, out = node_material(name)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Base Color"].default_value = srgb(color) if isinstance(color, str) else color
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if emission is not None:
        bsdf.inputs["Emission Color"].default_value = srgb(emission)
        bsdf.inputs["Emission Strength"].default_value = strength
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    mat.diffuse_color = srgb(color) if isinstance(color, str) else color
    return mat


def tinted(name, color, roughness=0.8, translucency=0.0):
    mat, nt, out = node_material(name)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    info = nt.nodes.new("ShaderNodeObjectInfo")
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    mix.inputs["Factor"].default_value = 1.0
    mix.inputs["A"].default_value = srgb(color)
    nt.links.new(info.outputs["Color"], mix.inputs["B"])
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = roughness
    if translucency:
        # back-lit foliage glows warm: subsurface stands in for leaf transmission
        bsdf.inputs["Subsurface Weight"].default_value = translucency
        nt.links.new(mix.outputs["Result"], bsdf.inputs["Subsurface Radius"])
        bsdf.inputs["Subsurface Scale"].default_value = 0.05
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def bake(id_, path, frames, values, interpolation=LINEAR):
    if id_.animation_data is None:
        id_.animation_data_create()
    if id_.animation_data.action is None:
        id_.animation_data.action = bpy.data.actions.new(f"{id_.name}Action")
    action = id_.animation_data.action
    rows = [v if isinstance(v, (tuple, list)) else (v,) for v in values]
    for index in range(len(rows[0])):
        fc = action.fcurve_ensure_for_datablock(id_, path, index=index)
        kp = fc.keyframe_points
        kp.add(len(frames))
        kp.foreach_set("co", [c for f, row in zip(frames, rows) for c in (f, float(row[index]))])
        kp.foreach_set("interpolation", [interpolation] * len(frames))
        fc.update()


def fade(t, grade):
    a0, a1 = grade["fade_in_s"]
    b0, b1 = grade["fade_out_s"]
    return max(0.0, min(1.0, (t - a0) / (a1 - a0), (b1 - t) / (b1 - b0)))


def fade_exposure(f):
    # measured on this scene: through AgX High Contrast, scaling scene light by f gives ~f on-screen brightness
    return math.log2(max(f, 1e-3))
