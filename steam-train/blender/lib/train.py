import math

import bpy

from kit import CONSTANT, add, bake, mesh_box, mesh_cone, mesh_poly, mesh_sphere, node_material, principled, srgb

HALF_PI = math.pi / 2


def build_locomotive(spec, frames):
    p = spec["locomotive"]["parts"]
    rig = add("Locomotive", None)
    mats = {}

    def mat(color, **kw):
        key = (color, tuple(sorted(kw.items())))
        if key not in mats:
            mats[key] = principled(f"Loco{color}", color, **kw)
        return mats[key]

    def part(name, data, color, loc=(0, 0, 0), rot=(0, 0, 0), parent=rig, **kw):
        return add(name, data, loc=loc, rot=rot, mat=mat(color, **kw), parent=parent)

    b = p["boiler"]
    length = b["x_from"] - b["x_to"]
    part("Boiler", mesh_cone("Boiler", b["radius"], b["radius"], length, 32), b["color"],
         loc=(b["x_to"], 0, b["center_height"]), rot=(0, HALF_PI, 0), roughness=0.35, metallic=0.6)
    for i, x in enumerate((-1.2, -2.6)):
        part(f"Band{i}", mesh_cone(f"Band{i}", b["radius"] + 0.02, b["radius"] + 0.02, 0.08, 32), "#c9a24a",
             loc=(x, 0, b["center_height"]), rot=(0, HALF_PI, 0), roughness=0.3, metallic=1.0)
    d = p["smokebox_door"]
    part("SmokeboxDoor", mesh_cone("Door", d["radius"], d["radius"] * 0.9, 0.08, 32), d["color"],
         loc=(d["x"], 0, b["center_height"]), rot=(0, HALF_PI, 0), roughness=0.4, metallic=0.5)

    c = p["chimney"]
    part("Chimney", mesh_cone("Chimney", c["radius"], c["top_radius"], c["top_height"] - c["base_height"], 24),
         c["color"], loc=(c["x"], 0, c["base_height"]), roughness=0.5, metallic=0.4)
    part("ChimneyBase", mesh_cone("ChimneyBase", c["radius"] * 1.4, c["radius"], 0.25, 24), c["color"],
         loc=(c["x"], 0, c["base_height"] - 0.2), roughness=0.5, metallic=0.4)

    s = p["steam_dome"]
    part("SteamDome", mesh_sphere("Dome", s["radius"]), s["color"],
         loc=(s["x"], 0, b["center_height"] + b["radius"] - 0.08), roughness=0.25, metallic=1.0)

    cab = p["cab"]
    w = cab["width"] / 2
    part("Cab", mesh_box("Cab", cab["x_to"], cab["x_from"], -w, w, cab["height_from"], cab["height_to"]),
         cab["color"], roughness=0.5)
    part("CabRoof", mesh_box("Roof", cab["x_to"] - 0.15, cab["x_from"] + 0.15, -w - 0.12, w + 0.12,
                             cab["height_to"], cab["height_to"] + 0.1), cab["roof_color"], roughness=0.5)
    glow = principled("CabGlow", "#000000", emission=cab["window_glow"], strength=1.2)
    wx0, wx1 = cab["x_to"] + 0.25, cab["x_from"] - 0.25
    for side in (-1, 1):
        add(f"CabWindow{side}", mesh_box("Window", wx0, wx1, side * w - 0.01, side * w + 0.01, 1.75, 2.3),
            mat=glow, parent=rig)
    add("CabFrontWindow", mesh_box("FrontWindow", cab["x_from"] - 0.01, cab["x_from"] + 0.01, -0.6, -0.15,
                                   2.0, 2.4), mat=glow, parent=rig)

    f = p["footplate"]
    w = f["width"] / 2
    part("Footplate", mesh_box("Footplate", f["x_to"], f["x_from"], -w, w, f["height_from"], f["height_to"]),
         f["color"], roughness=0.45)

    cc = p["cowcatcher"]
    hw, top = 0.75, cc["height_to"]
    wedge = mesh_poly("Cowcatcher",
                      [(cc["x_to"], -hw, 0.05), (cc["x_to"], hw, 0.05), (cc["x_to"], hw, top), (cc["x_to"], -hw, top),
                       (cc["x_from"], -hw * 0.6, 0.05), (cc["x_from"], hw * 0.6, 0.05)],
                      [(0, 1, 2, 3), (4, 5, 1, 0), (5, 4, 3, 2), (0, 3, 4), (1, 5, 2)])
    part("Cowcatcher", wedge, cc["color"], roughness=0.45)

    h = p["headlamp"]
    part("HeadlampBody", mesh_cone("Lamp", 0.16, 0.18, 0.25, 20), "#1d1f22",
         loc=(h["x"] - 0.25, 0, h["height"]), rot=(0, HALF_PI, 0), roughness=0.4)
    add("HeadlampLens", mesh_cone("Lens", 0.14, 0.14, 0.02, 20), loc=(h["x"], 0, h["height"]), rot=(0, HALF_PI, 0),
        mat=principled("HeadlampGlow", "#000000", emission=h["color"], strength=25.0), parent=rig)
    lamp = bpy.data.lights.new("HeadlampLight", "SPOT")
    lamp.color, lamp.energy, lamp.spot_size, lamp.spot_blend = srgb(h["color"])[:3], 400.0, 0.9, 0.6
    add("HeadlampLight", lamp, loc=(h["x"] + 0.05, 0, h["height"]), rot=(0, HALF_PI, 0), parent=rig)

    wheels = _build_wheels(p["drive_wheels"], rig, mat)
    bake(rig, "location", [f["frame"] for f in frames], [(f["loco_front_x"], 0.0, 0.0) for f in frames])
    for wheel in wheels:
        bake(wheel, "rotation_euler", [f["frame"] for f in frames],
             [(HALF_PI, f["wheel_angle_rad"], 0.0) for f in frames])
    return rig


def _build_wheels(dw, rig, mat):
    r = dw["radius"]
    disc = mesh_cone("WheelDisc", r * 0.86, r * 0.86, 0.11, 32)
    tyre = mesh_cone("WheelTyre", r, r, 0.07, 40)
    spoke = mesh_box("Spoke", -r * 0.85, r * 0.85, -0.035, 0.035, 0.0, 0.14)
    hub = mesh_cone("Hub", 0.09, 0.09, 0.16, 16)
    weight = mesh_box("Counterweight", -0.15, 0.15, 0.18, 0.36, 0.0, 0.11)
    wheels = []
    for x in dw["x"]:
        for z in dw["z"]:
            # tyre mesh spans local z 0..0.12, which maps to world -y after the 90 deg X tilt
            wheel = add(f"Wheel_{x}_{z}", tyre, loc=(x, -z + 0.06, r), mat=mat(dw["rim"], roughness=0.3, metallic=1.0),
                        parent=rig)
            add(f"WheelDisc_{x}_{z}", disc, mat=mat(dw["color"], roughness=0.45), parent=wheel)
            for k in range(4):
                add(f"Spoke_{x}_{z}_{k}", spoke, rot=(0, 0, k * math.pi / 4), mat=mat(dw["rim"], roughness=0.3, metallic=1.0),
                    parent=wheel)
            add(f"Hub_{x}_{z}", hub, mat=mat(dw["rim"], roughness=0.3, metallic=1.0), parent=wheel)
            add(f"Weight_{x}_{z}", weight, mat=mat("#1d1f22", roughness=0.5), parent=wheel)
            wheels.append(wheel)
    return wheels


def _smoke_material(smoke, spec_glow, density_scale):
    mat, nt, out = node_material("Smoke")
    vol = nt.nodes.new("ShaderNodeVolumePrincipled")
    vol.inputs["Color"].default_value = srgb(smoke["lit_color"])
    vol.inputs["Absorption Color"].default_value = srgb(smoke["lit_color"])
    vol.inputs["Anisotropy"].default_value = 0.65
    # faint warm self-glow stands in for the multiple scattering of a sun-backlit plume
    vol.inputs["Emission Color"].default_value = srgb(spec_glow)
    vol.inputs["Emission Strength"].default_value = 0.12
    coords = nt.nodes.new("ShaderNodeTexCoord")
    info = nt.nodes.new("ShaderNodeObjectInfo")
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 2.2
    noise.inputs["Detail"].default_value = 4.0
    add_v = nt.nodes.new("ShaderNodeVectorMath")
    add_v.operation = "ADD"
    length = nt.nodes.new("ShaderNodeVectorMath")
    length.operation = "LENGTH"
    warp = nt.nodes.new("ShaderNodeVectorMath")
    warp.operation = "SCALE"
    warp.inputs["Scale"].default_value = 0.6
    falloff = nt.nodes.new("ShaderNodeMapRange")
    falloff.interpolation_type = "SMOOTHSTEP"
    falloff.inputs["From Min"].default_value, falloff.inputs["From Max"].default_value = 1.15, 0.35
    nt.links.new(coords.outputs["Object"], noise.inputs["Vector"])
    nt.links.new(noise.outputs["Color"], warp.inputs[0])
    nt.links.new(coords.outputs["Object"], add_v.inputs[0])
    nt.links.new(warp.outputs["Vector"], add_v.inputs[1])
    nt.links.new(add_v.outputs["Vector"], length.inputs[0])
    nt.links.new(length.outputs["Value"], falloff.inputs["Value"])
    dens = nt.nodes.new("ShaderNodeMath")
    dens.operation = "MULTIPLY"
    nt.links.new(falloff.outputs["Result"], dens.inputs[0])
    nt.links.new(info.outputs["Alpha"], dens.inputs[1])
    scaled = nt.nodes.new("ShaderNodeMath")
    scaled.operation = "MULTIPLY"
    scaled.inputs[1].default_value = density_scale
    nt.links.new(dens.outputs["Value"], scaled.inputs[0])
    nt.links.new(scaled.outputs["Value"], vol.inputs["Density"])
    nt.links.new(vol.outputs["Volume"], out.inputs["Volume"])
    return mat


def puff_state(smoke, k, t):
    te = smoke["emit_from_t"] + smoke["emit_interval_s"] * k
    a = t - te
    if not 0 <= a < smoke["lifetime_s"]:
        return None
    cx = -26 + 4.6 * te - 0.8
    x = cx - 0.6 * a + 0.3 * math.sin(1.7 * k)
    y = 2.6 + 1.8 * a / (1 + 0.35 * a)
    z = 0.35 * a + 0.3 * math.cos(2.3 * k)
    radius = 0.35 + 0.55 * a
    opacity = min(1.0, a / 0.1) * 0.85 * math.exp(-a / 2.2)
    return (x, -z, y), radius, opacity


def build_smoke(spec, frames, density_scale):
    smoke = spec["smoke"]
    count = round((smoke["emit_to_t"] - smoke["emit_from_t"]) / smoke["emit_interval_s"]) + 1
    sphere = mesh_sphere("Puff", 1.0, subdiv=2)
    mat = _smoke_material(smoke, spec["sky"]["sun_glow"], density_scale)
    sphere.materials.append(mat)
    nums = [f["frame"] for f in frames]
    for k in range(count):
        states = [puff_state(smoke, k, f["t"]) for f in frames]
        if not any(states):
            continue
        puff = add(f"Puff{k:02d}", sphere, rot=(0.7 * k, 1.3 * k, 2.1 * k))
        rest = next(s for s in states if s)
        locs, scales, colors, hidden = [], [], [], []
        for st in states:
            loc, radius, opacity = st or (rest[0], 0.01, 0.0)
            locs.append(loc)
            scales.append((radius,) * 3)
            colors.append((1.0, 1.0, 1.0, opacity))
            hidden.append(st is None)
        bake(puff, "location", nums, locs)
        bake(puff, "scale", nums, scales)
        bake(puff, "color", nums, colors)
        bake(puff, "hide_render", nums, hidden, interpolation=CONSTANT)
        bake(puff, "hide_viewport", nums, hidden, interpolation=CONSTANT)
