import math

import bpy
from mathutils import Vector

from kit import add, bake, fade, fade_exposure, mesh_box, node_material, srgb, to_b

VIGNETTE_BLUR_FRACTION = 0.18
BASE_EXPOSURE = 0.6
ENGINE_EXPOSURE = {"BLENDER_EEVEE": 0.0, "CYCLES": 0.7}


def build_world(spec):
    world = bpy.data.worlds.new("GoldenMorning")
    bpy.context.scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()
    sky = spec["sky"]
    sun_dir = Vector(to_b(spec["sun"]["direction_to_sun"])).normalized()

    coord = nt.nodes.new("ShaderNodeTexCoord")
    norm = nt.nodes.new("ShaderNodeVectorMath")
    norm.operation = "NORMALIZE"
    nt.links.new(coord.outputs["Generated"], norm.inputs[0])
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(norm.outputs["Vector"], sep.inputs["Vector"])
    elev = nt.nodes.new("ShaderNodeMapRange")
    elev.inputs["From Min"].default_value, elev.inputs["From Max"].default_value = 0.0, 0.55
    nt.links.new(sep.outputs["Z"], elev.inputs["Value"])
    grad = nt.nodes.new("ShaderNodeMix")
    grad.data_type = "RGBA"
    grad.inputs["A"].default_value = srgb(sky["horizon"])
    grad.inputs["B"].default_value = srgb(sky["top"])
    nt.links.new(elev.outputs["Result"], grad.inputs["Factor"])

    dot = nt.nodes.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    dot.inputs[1].default_value = sun_dir
    nt.links.new(norm.outputs["Vector"], dot.inputs[0])
    halo = nt.nodes.new("ShaderNodeMapRange")
    halo.inputs["From Min"].default_value, halo.inputs["From Max"].default_value = 0.55, 1.0
    nt.links.new(dot.outputs["Value"], halo.inputs["Value"])
    halo_pow = nt.nodes.new("ShaderNodeMath")
    halo_pow.operation = "POWER"
    halo_pow.inputs[1].default_value = 3.0
    nt.links.new(halo.outputs["Result"], halo_pow.inputs[0])
    glow = nt.nodes.new("ShaderNodeMix")
    glow.data_type = "RGBA"
    glow.inputs["B"].default_value = srgb(sky["sun_glow"])
    nt.links.new(halo_pow.outputs["Value"], glow.inputs["Factor"])
    nt.links.new(grad.outputs["Result"], glow.inputs["A"])

    disc = nt.nodes.new("ShaderNodeMapRange")
    disc.inputs["From Min"].default_value, disc.inputs["From Max"].default_value = 0.9995, 0.9999
    disc.inputs["To Min"].default_value, disc.inputs["To Max"].default_value = 0.35, 60.0
    nt.links.new(dot.outputs["Value"], disc.inputs["Value"])
    bg = nt.nodes.new("ShaderNodeBackground")
    nt.links.new(glow.outputs["Result"], bg.inputs["Color"])
    nt.links.new(disc.outputs["Result"], bg.inputs["Strength"])
    out = nt.nodes.new("ShaderNodeOutputWorld")
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    light = bpy.data.lights.new("Sun", "SUN")
    light.color = srgb(spec["sun"]["color"])[:3]
    light.energy = 12.0
    light.angle = math.radians(1.2)
    sun = add("Sun", light)
    sun.rotation_euler = sun_dir.to_track_quat("Z", "Y").to_euler()


def build_mist(spec):
    fog = spec["fog"]
    mat, nt, out = node_material("Mist")
    vol = nt.nodes.new("ShaderNodeVolumePrincipled")
    vol.inputs["Color"].default_value = srgb(fog["color"])
    vol.inputs["Anisotropy"].default_value = 0.7
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(geo.outputs["Position"], sep.inputs["Vector"])
    falloff = nt.nodes.new("ShaderNodeMath")
    falloff.operation = "MULTIPLY"
    falloff.inputs[1].default_value = -1.0 / fog["height_falloff_m"]
    nt.links.new(sep.outputs["Z"], falloff.inputs[0])
    expo = nt.nodes.new("ShaderNodeMath")
    expo.operation = "EXPONENT"
    nt.links.new(falloff.outputs["Value"], expo.inputs[0])
    dens = nt.nodes.new("ShaderNodeMath")
    dens.operation = "MULTIPLY"
    dens.inputs[1].default_value = fog["density_per_m"]
    nt.links.new(expo.outputs["Value"], dens.inputs[0])
    nt.links.new(dens.outputs["Value"], vol.inputs["Density"])
    nt.links.new(vol.outputs["Volume"], out.inputs["Volume"])
    add("MistDomain", mesh_box("MistDomain", -90, 90, -14, 110, -0.5, 40), mat=mat)


def build_camera(spec, frames):
    cam_data = bpy.data.cameras.new("Camera")
    cam_data.sensor_fit = "VERTICAL"
    cam_data.sensor_height = 24.0
    cam_data.lens = (cam_data.sensor_height / 2) / math.tan(math.radians(spec["camera"]["vertical_fov_deg"]) / 2)
    cam_data.clip_start, cam_data.clip_end = spec["camera"]["near"], spec["camera"]["far"]
    cam = add("Camera", cam_data)
    target = add("CameraTarget", None)
    track = cam.constraints.new("TRACK_TO")
    track.target, track.track_axis, track.up_axis = target, "TRACK_NEGATIVE_Z", "UP_Y"
    cam_data.dof.use_dof = True
    cam_data.dof.focus_object = target
    cam_data.dof.aperture_fstop = 4.0
    nums = [f["frame"] for f in frames]
    bake(cam, "location", nums, [to_b(f["cam_pos"]) for f in frames])
    bake(target, "location", nums, [to_b(f["cam_target"]) for f in frames])
    bpy.context.scene.camera = cam


def build_grade(spec, frames):
    scene = bpy.context.scene
    vs = scene.view_settings
    vs.view_transform = "AgX"
    vs.look = "AgX - High Contrast"
    vs.use_white_balance = True
    vs.white_balance_temperature = 7200.0
    bake(scene, "view_settings.exposure", [f["frame"] for f in frames],
         [BASE_EXPOSURE + fade_exposure(fade(f["t"], spec["grade"])) for f in frames])

    tree = bpy.data.node_groups.new("Grade", "CompositorNodeTree")
    tree.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    n, link = tree.nodes, tree.links.new
    layers = n.new("CompositorNodeRLayers")
    glare = n.new("CompositorNodeGlare")
    glare.inputs["Type"].default_value = "Bloom"
    glare.inputs["Threshold"].default_value = 1.0
    glare.inputs["Strength"].default_value = 0.35
    glare.inputs["Size"].default_value = 0.7
    engine_exposure = n.new("CompositorNodeExposure")
    engine_exposure.name = "EngineExposure"
    link(layers.outputs["Image"], engine_exposure.inputs["Image"])
    link(engine_exposure.outputs["Image"], glare.inputs["Image"])
    mask = n.new("CompositorNodeEllipseMask")
    mask.inputs["Value"].default_value = 1.0
    mask.inputs["Size"].default_value = (0.95, 0.95)
    blur = n.new("CompositorNodeBlur")
    blur.name = "VignetteBlur"
    link(mask.outputs["Mask"], blur.inputs["Image"])
    strength = n.new("ShaderNodeMath")
    strength.operation = "MULTIPLY_ADD"
    strength.inputs[1].default_value = spec["grade"]["vignette"]
    strength.inputs[2].default_value = 1.0 - spec["grade"]["vignette"]
    link(blur.outputs["Image"], strength.inputs[0])
    shade = n.new("ShaderNodeMix")
    shade.data_type, shade.blend_type = "RGBA", "MULTIPLY"
    shade.inputs["Factor"].default_value = 1.0
    link(glare.outputs["Image"], shade.inputs["A"])
    link(strength.outputs["Value"], shade.inputs["B"])
    link(shade.outputs["Result"], n.new("NodeGroupOutput").inputs[0])
    scene.compositing_node_group = tree
    scene.render.use_compositing = True


def configure_output(width, height):
    scene = bpy.context.scene
    r = scene.render
    r.resolution_x, r.resolution_y, r.resolution_percentage = width, height, 100
    r.image_settings.file_format = "PNG"
    r.image_settings.color_mode = "RGB"
    blur = scene.compositing_node_group.nodes["VignetteBlur"]
    radius = int(VIGNETTE_BLUR_FRACTION * width)
    blur.inputs["Size"].default_value = (radius, radius)
    exposure = scene.compositing_node_group.nodes["EngineExposure"]
    exposure.inputs["Exposure"].default_value = ENGINE_EXPOSURE[r.engine]


def configure_eevee(samples):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    ee = scene.eevee
    ee.taa_render_samples = samples
    ee.use_shadows = True
    ee.use_volumetric_shadows = True
    ee.volumetric_shadow_samples = 32
    ee.volumetric_tile_size = "2"
    ee.volumetric_samples = 96
    ee.volumetric_sample_distribution = 0.85
    ee.volumetric_start, ee.volumetric_end = 0.5, 130.0
    ee.volumetric_light_clamp = 0.0
    ee.use_raytracing = True


def configure_cycles(samples):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "METAL"
    cy = scene.cycles
    cy.device = "GPU"
    cy.samples = samples
    cy.use_adaptive_sampling = True
    cy.adaptive_threshold = 0.03
    cy.use_denoising = True
    cy.denoiser = "OPENIMAGEDENOISE"
    cy.denoising_use_gpu = True
    cy.max_bounces, cy.diffuse_bounces, cy.glossy_bounces = 6, 2, 2
    cy.transmission_bounces, cy.volume_bounces, cy.transparent_max_bounces = 2, 1, 8
    cy.caustics_reflective = cy.caustics_refractive = False
    scene.render.use_persistent_data = True
