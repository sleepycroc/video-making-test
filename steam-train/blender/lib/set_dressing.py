import math

import bmesh
import bpy

from kit import add, mesh_box, mesh_cone, mesh_poly, node_material, srgb, tinted, principled

PINE_GREEN = "#2c4429"
LEAF_GREEN = "#4d6330"
BARK = "#4a3a2c"
FERN_GREEN = "#5a7a34"


def build_ground(spec):
    mat, nt, out = node_material("ForestFloor")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 0.35
    noise.inputs["Detail"].default_value = 6.0
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.42, 0.62
    ramp.color_ramp.elements[0].color = srgb(spec["ground"]["forest_floor"])
    ramp.color_ramp.elements[1].color = srgb(spec["ground"]["moss"])
    nt.links.new(noise.outputs["Fac"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.95
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    add("Ground", mesh_box("Ground", -160, 160, -40, 220, -0.2, 0.0), mat=mat)

    path = spec["path"]
    half = path["width_m"] / 2
    mat, nt, out = node_material("Path")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 3.0
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.inputs["A"].default_value = srgb(path["color"])
    mix.inputs["B"].default_value = srgb(spec["ground"]["forest_floor"])
    edge = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    absy = nt.nodes.new("ShaderNodeMath")
    absy.operation = "ABSOLUTE"
    blend = nt.nodes.new("ShaderNodeMapRange")
    blend.inputs["From Min"].default_value = half * 0.7
    blend.inputs["From Max"].default_value = half
    add_n = nt.nodes.new("ShaderNodeMath")
    add_n.operation = "MULTIPLY_ADD"
    add_n.inputs[1].default_value = 0.35
    nt.links.new(edge.outputs["Object"], sep.inputs["Vector"])
    nt.links.new(sep.outputs["Y"], absy.inputs[0])
    nt.links.new(absy.outputs["Value"], blend.inputs["Value"])
    nt.links.new(noise.outputs["Fac"], add_n.inputs[0])
    nt.links.new(blend.outputs["Result"], add_n.inputs[2])
    nt.links.new(add_n.outputs["Value"], mix.inputs["Factor"])
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 1.0
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    add("Path", mesh_box("Path", path["from_x"], path["to_x"], -half, half, -0.1, 0.01), mat=mat)


def build_rails(spec):
    rails = spec["rails"]
    x0, x1 = spec["path"]["from_x"], spec["path"]["to_x"]
    steel = principled("Rail", rails["color"], roughness=0.35, metallic=1.0)
    h = rails["rail_height_m"]
    for i, z in enumerate(rails["rail_z"]):
        y = -z
        add(f"Rail{i}", mesh_box(f"Rail{i}", x0, x1, y - 0.035, y + 0.035, 0.0, h), mat=steel)
    sx, sh, sw = rails["sleeper_size_m"]
    spacing = rails["sleeper_spacing_m"]
    wood = principled("Sleeper", rails["sleeper_color"], roughness=0.9)
    sleeper = add("Sleepers", mesh_box("Sleeper", -sx / 2, sx / 2, -sw / 2, sw / 2, 0.0, sh), loc=(x0, 0, 0), mat=wood)
    arr = sleeper.modifiers.new("Array", "ARRAY")
    arr.use_relative_offset, arr.use_constant_offset = False, True
    arr.constant_offset_displace = (spacing, 0, 0)
    arr.count = int((x1 - x0) / spacing) + 1


def _pine_canopy_mesh():
    bm = bmesh.new()
    for i in range(5):
        base = 0.36 + 0.12 * i
        depth = 0.3 - 0.03 * i
        radius = 1.0 - 0.17 * i
        geom = bmesh.ops.create_cone(bm, cap_ends=True, segments=14, radius1=radius, radius2=0.04, depth=depth)
        bmesh.ops.translate(bm, verts=geom["verts"], vec=(0, 0, base + depth / 2))
    me = bpy.data.meshes.new("PineCanopy")
    bm.to_mesh(me)
    bm.free()
    return me


def _broadleaf_canopy_mesh():
    bm = bmesh.new()
    blobs = [((0, 0, 0.74), 0.62), ((0.45, 0.2, 0.62), 0.48), ((-0.42, -0.15, 0.64), 0.5),
             ((0.1, -0.4, 0.86), 0.42), ((-0.1, 0.42, 0.84), 0.42)]
    for (x, y, z), r in blobs:
        geom = bmesh.ops.create_icosphere(bm, subdivisions=2, radius=r)
        for v in geom["verts"]:
            v.co.z *= 0.55
        bmesh.ops.translate(bm, verts=geom["verts"], vec=(x, y, z))
    me = bpy.data.meshes.new("BroadleafCanopy")
    bm.to_mesh(me)
    bm.free()
    for poly in me.polygons:
        poly.use_smooth = True
    return me


def _tint(t):
    b = 1.0 + 0.28 * t
    return (b * (1 + 0.08 * t), b, b * (1 - 0.1 * t), 1.0)


def build_trees(spec):
    trunk_mesh = mesh_cone("Trunk", 1.0, 0.55, 1.0, segments=12)
    canopies = {"pine": _pine_canopy_mesh(), "broadleaf": _broadleaf_canopy_mesh()}
    bark = tinted("Bark", BARK, roughness=0.95)
    foliage = {
        "pine": tinted("PineNeedles", PINE_GREEN, roughness=0.85, translucency=0.25),
        "broadleaf": tinted("Leaves", LEAF_GREEN, roughness=0.8, translucency=0.35),
    }
    trees = spec["trees"]
    for tree in trees["background"] + trees["foreground_framing"]:
        loc = (tree["x"], -tree["z"], 0.0)
        h, tr, cr = tree["height"], tree["trunk_radius"], tree["canopy_radius"]
        color = _tint(tree["tint"])
        trunk_h = h if tree["kind"] == "pine" else 0.62 * h
        add(f"Trunk_{tree['id']}", trunk_mesh, loc=loc, scale=(tr, tr, trunk_h), mat=None, color=color)
        add(f"Canopy_{tree['id']}", canopies[tree["kind"]], loc=loc, scale=(cr, cr, h), color=color)
    trunk_mesh.materials.append(bark)
    for kind, me in canopies.items():
        me.materials.append(foliage[kind])


def _fern_mesh(leaves=8):
    verts, faces = [], []
    for i in range(leaves):
        a = 2 * math.pi * i / leaves + 0.3 * math.sin(3 * i)
        ca, sa = math.cos(a), math.sin(a)
        px, py = -sa, ca
        start = len(verts)
        for s, (r, z, w) in enumerate([(0.0, 0.05, 0.02), (0.35, 0.42, 0.13), (0.7, 0.5, 0.12), (1.0, 0.3, 0.0)]):
            verts += [(r * ca + px * w, r * sa + py * w, z), (r * ca - px * w, r * sa - py * w, z)]
            if s:
                b = start + 2 * (s - 1)
                faces.append((b, b + 1, b + 3, b + 2))
    me = mesh_poly("Fern", verts, faces)
    for poly in me.polygons:
        poly.use_smooth = True
    return me


def build_ferns(spec):
    me = _fern_mesh()
    me.materials.append(tinted("Fern", FERN_GREEN, roughness=0.7, translucency=0.4))
    for i, fern in enumerate(spec["trees"]["ferns"]):
        s = fern["size"]
        add(f"Fern{i}", me, loc=(fern["x"], -fern["z"], 0.0), rot=(0, 0, i * 2.39996),
            scale=(s, s, s), color=_tint(fern["tint"]))
