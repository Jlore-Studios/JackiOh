import bpy, bmesh, math, random, sys, os
from mathutils import Vector, Euler, Matrix

D = os.path.dirname(os.path.abspath(__file__))
W, H = 0.63, 0.885
TH = 0.011


def reset(threads=3):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.render.threads_mode = "FIXED"
    s.render.threads = threads
    s.cycles.use_denoising = True
    s.cycles.denoiser = "OPENIMAGEDENOISE"
    s.cycles.use_adaptive_sampling = True
    s.cycles.adaptive_threshold = 0.03
    s.cycles.max_bounces = 6
    s.cycles.transmission_bounces = 6
    s.cycles.caustics_reflective = False
    s.cycles.caustics_refractive = False
    s.cycles.sample_clamp_indirect = 4
    s.view_settings.view_transform = "AgX"
    s.view_settings.exposure = 0.3
    try:
        s.view_settings.look = "AgX - Punchy"
    except Exception:
        pass
    return s


def link(o):
    bpy.context.scene.collection.objects.link(o)
    return o


def world(rgb, strength=0.35):
    w = bpy.data.worlds.new("w")
    bpy.context.scene.world = w
    w.use_nodes = True
    b = w.node_tree.nodes.get("Background") or w.node_tree.nodes.new("ShaderNodeBackground")
    o = next((n for n in w.node_tree.nodes if n.type == "OUTPUT_WORLD"), None) or w.node_tree.nodes.new(
        "ShaderNodeOutputWorld"
    )
    w.node_tree.links.new(b.outputs[0], o.inputs[0])
    b.inputs[0].default_value = (*rgb, 1)
    b.inputs[1].default_value = strength


def new_mat(name):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    o = nt.nodes.new("ShaderNodeOutputMaterial")
    p = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(p.outputs[0], o.inputs[0])
    return m, nt, p


def mat(name, rgb, rough=0.5, metal=0, coat=0, bump=0, bscale=12, emit=0, trans=0, vary=0, ior=1.45):
    m, nt, p = new_mat(name)
    p.inputs["Base Color"].default_value = (*rgb, 1)
    p.inputs["Roughness"].default_value = rough
    p.inputs["Metallic"].default_value = metal
    p.inputs["Coat Weight"].default_value = coat
    p.inputs["IOR"].default_value = ior
    p.inputs["Transmission Weight"].default_value = trans
    if emit:
        p.inputs["Emission Color"].default_value = (*rgb, 1)
        p.inputs["Emission Strength"].default_value = emit
    if bump or vary:
        t = nt.nodes.new("ShaderNodeTexCoord")
        n = nt.nodes.new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = bscale
        n.inputs["Detail"].default_value = 8
        nt.links.new(t.outputs["Object"], n.inputs["Vector"])
        if bump:
            b = nt.nodes.new("ShaderNodeBump")
            b.inputs["Strength"].default_value = bump
            b.inputs["Distance"].default_value = 0.05
            nt.links.new(n.outputs[0], b.inputs["Height"])
            nt.links.new(b.outputs[0], p.inputs["Normal"])
        if vary:
            r = nt.nodes.new("ShaderNodeValToRGB")
            r.color_ramp.elements[0].position = 0.3
            r.color_ramp.elements[1].position = 0.72
            r.color_ramp.elements[0].color = (*[c * (1 - vary) for c in rgb], 1)
            r.color_ramp.elements[1].color = (*[min(1, c * (1 + vary)) for c in rgb], 1)
            nt.links.new(n.outputs[0], r.inputs[0])
            nt.links.new(r.outputs[0], p.inputs["Base Color"])
    return m


def wood(rgb=(0.16, 0.065, 0.025), scale=1.0, rough=0.42):
    m, nt, p = new_mat("wood")
    t = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (1.2 * scale, 14 * scale, 14 * scale)
    n = nt.nodes.new("ShaderNodeTexNoise")
    n.inputs["Scale"].default_value = 2.2
    n.inputs["Detail"].default_value = 9
    n.inputs["Distortion"].default_value = 0.6
    r = nt.nodes.new("ShaderNodeValToRGB")
    r.color_ramp.elements[0].position = 0.32
    r.color_ramp.elements[1].position = 0.7
    r.color_ramp.elements[0].color = (*[c * 0.42 for c in rgb], 1)
    r.color_ramp.elements[1].color = (*[c * 1.5 for c in rgb], 1)
    b = nt.nodes.new("ShaderNodeBump")
    b.inputs["Strength"].default_value = 0.25
    b.inputs["Distance"].default_value = 0.02
    L = nt.links.new
    L(t.outputs["Object"], mp.inputs[0])
    L(mp.outputs[0], n.inputs["Vector"])
    L(n.outputs[0], r.inputs[0])
    L(r.outputs[0], p.inputs["Base Color"])
    L(n.outputs[0], b.inputs["Height"])
    L(b.outputs[0], p.inputs["Normal"])
    p.inputs["Roughness"].default_value = rough
    p.inputs["Coat Weight"].default_value = 0.25
    return m


def gold(rough=0.22):
    return mat("gold", (1, 0.62, 0.17), rough, 1, bump=0.05, bscale=30)


def stone(rgb=(0.12, 0.115, 0.13)):
    return mat("stone", rgb, 0.85, bump=0.8, bscale=7, vary=0.45)


def face_mat(cid, foil=1.0):
    k = f"face-{cid}"
    if k in bpy.data.materials:
        return bpy.data.materials[k]
    m, nt, p = new_mat(k)
    i = nt.nodes.new("ShaderNodeTexImage")
    i.image = bpy.data.images.load(f"{D}/faces/{cid}.png")
    L = nt.links.new
    hs = nt.nodes.new("ShaderNodeHueSaturation")
    hs.inputs["Saturation"].default_value = 1.25
    hs.inputs["Value"].default_value = 1.0
    L(i.outputs[0], hs.inputs["Color"])
    L(hs.outputs[0], p.inputs["Base Color"])
    p.inputs["Roughness"].default_value = 0.34
    p.inputs["Coat Weight"].default_value = 0.22
    p.inputs["Coat Roughness"].default_value = 0.12
    p.inputs["Specular IOR Level"].default_value = 0.3
    # foil: the bright parts of the print turn to iridescent metal, and a fine grain breaks the shine up
    bw = nt.nodes.new("ShaderNodeRGBToBW")
    L(i.outputs[0], bw.inputs[0])
    mr = nt.nodes.new("ShaderNodeMapRange")
    mr.inputs["From Min"].default_value = 0.35
    mr.inputs["From Max"].default_value = 0.75
    mr.inputs["To Max"].default_value = 0.4 * foil
    L(bw.outputs[0], mr.inputs[0])
    L(mr.outputs[0], p.inputs["Metallic"])
    p.inputs["Thin Film Thickness"].default_value = 420 * foil
    p.inputs["Thin Film IOR"].default_value = 1.45
    t = nt.nodes.new("ShaderNodeTexCoord")
    v = nt.nodes.new("ShaderNodeTexVoronoi")
    v.inputs["Scale"].default_value = 55
    b = nt.nodes.new("ShaderNodeBump")
    b.inputs["Strength"].default_value = 0.05 * foil
    b.inputs["Distance"].default_value = 0.01
    L(t.outputs["UV"], v.inputs["Vector"])
    L(v.outputs[0], b.inputs["Height"])
    L(b.outputs[0], p.inputs["Normal"])
    # the print glows a little, so a card in shadow still reads
    L(hs.outputs[0], p.inputs["Emission Color"])
    p.inputs["Emission Strength"].default_value = 0.42
    return m


def back_mat():
    if "back" in bpy.data.materials:
        return bpy.data.materials["back"]
    if os.path.exists(f"{D}/faces/back.png"):
        m, nt, p = new_mat("back")
        i = nt.nodes.new("ShaderNodeTexImage")
        i.image = bpy.data.images.load(f"{D}/faces/back.png")
        nt.links.new(i.outputs[0], p.inputs["Base Color"])
        nt.links.new(i.outputs[0], p.inputs["Emission Color"])
        p.inputs["Emission Strength"].default_value = 0.12
        p.inputs["Roughness"].default_value = 0.35
        p.inputs["Coat Weight"].default_value = 0.5
        return m
    return mat("back", (0.09, 0.03, 0.14), 0.4, coat=0.5)


def outline(w=W, h=H, r=0.034, n=7):
    pts = []
    for cx, cz, a in (
        (w / 2 - r, h / 2 - r, 0),
        (-w / 2 + r, h / 2 - r, 90),
        (-w / 2 + r, -h / 2 + r, 180),
        (w / 2 - r, -h / 2 + r, 270),
    ):
        for k in range(n + 1):
            t = math.radians(a + 90 * k / n)
            pts.append((cx + r * math.cos(t), cz + r * math.sin(t)))
    return pts


def slab(pts, th, name, mats, uvw=W, uvh=H, bend=0):
    """A flat piece facing -Y with `pts` (x,z) counterclockwise seen from the front; front, back, side materials."""
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("uv")
    y = lambda x: bend * (x * x)
    f = [bm.verts.new((x, y(x) - th / 2, z)) for x, z in pts]
    k = [bm.verts.new((x, y(x) + th / 2, z)) for x, z in pts]
    F = bm.faces.new(f)
    F.material_index = 0
    B = bm.faces.new(list(reversed(k)))
    B.material_index = 1
    n = len(pts)
    for i in range(n):
        s = bm.faces.new((f[(i + 1) % n], f[i], k[i], k[(i + 1) % n]))
        s.material_index = 2
        s.smooth = True
    e = 0.004
    for l in F.loops:
        l[uv].uv = (e + (1 - 2 * e) * (l.vert.co.x / uvw + 0.5), e + (1 - 2 * e) * (l.vert.co.z / uvh + 0.5))
    for l in B.loops:
        l[uv].uv = (1 - (l.vert.co.x / uvw + 0.5), l.vert.co.z / uvh + 0.5)
    bm.normal_update()
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    o = link(bpy.data.objects.new(name, me))
    for m in mats:
        me.materials.append(m)
    return o


def place(o, loc, rot=(0, 0, 0), scale=1):
    o.location = loc
    o.rotation_euler = [math.radians(a) for a in rot]
    o.scale = (scale,) * 3 if not isinstance(scale, tuple) else scale
    return o


def card(cid, loc, rot=(0, 0, 0), scale=1, foil=1.0):
    edge = bpy.data.materials.get("edge") or mat("edge", (0.82, 0.74, 0.6), 0.6)
    return place(
        slab(outline(), TH, f"card-{cid}", [face_mat(cid, foil) if cid else back_mat(), back_mat(), edge]),
        loc,
        rot,
        scale,
    )


def mesh(name, verts, faces, m, smooth=False, bevel=0, seg=3, solid=0):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.validate()
    o = link(bpy.data.objects.new(name, me))
    me.materials.append(m)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    if solid:
        x = o.modifiers.new("s", "SOLIDIFY")
        x.thickness = solid
    if bevel:
        x = o.modifiers.new("b", "BEVEL")
        x.width = bevel
        x.segments = seg
        x.limit_method = "ANGLE"
    if smooth or bevel:
        for q in me.polygons:
            q.use_smooth = True
    return o


def box(size, loc, m, rot=(0, 0, 0), bevel=0.01, name="box"):
    x, y, z = [s / 2 for s in size]
    v = [(a * x, b * y, c * z) for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)]
    f = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return place(mesh(name, v, f, m, bevel=bevel), loc, rot)


def spin(profile, loc, m, rot=(0, 0, 0), n=64, name="spin", solid=0, scale=1):
    v = []
    f = []
    for r, z in profile:
        for k in range(n):
            a = 2 * math.pi * k / n
            v.append((r * math.cos(a), r * math.sin(a), z))
    for j in range(len(profile) - 1):
        for k in range(n):
            f.append((j * n + k, j * n + (k + 1) % n, (j + 1) * n + (k + 1) % n, (j + 1) * n + k))
    o = mesh(name, v, f, m, smooth=True, solid=solid)
    x = o.modifiers.new("e", "EDGE_SPLIT")
    x.split_angle = math.radians(40)
    return place(o, loc, rot, scale)


def ball(r, loc, m, n=24, scale=1):
    return spin(
        [(max(1e-4, r * math.sin(math.pi * k / n)), -r * math.cos(math.pi * k / n)) for k in range(n + 1)],
        loc,
        m,
        n=32,
        name="ball",
        scale=scale,
    )


def area(loc, target, rgb, power, size=1.2):
    l = bpy.data.lights.new("a", "AREA")
    l.energy = power
    l.color = rgb
    l.size = size
    o = link(bpy.data.objects.new("a", l))
    o.location = loc
    o.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    return o


def point(loc, rgb, power, r=0.05):
    l = bpy.data.lights.new("p", "POINT")
    l.energy = power
    l.color = rgb
    l.shadow_soft_size = r
    o = link(bpy.data.objects.new("p", l))
    o.location = loc
    return o


def camera(loc, target, lens=50, fstop=2.8, focus=None):
    c = bpy.data.cameras.new("c")
    c.lens = lens
    o = link(bpy.data.objects.new("c", c))
    o.location = loc
    o.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = o
    c.dof.use_dof = True
    c.dof.aperture_fstop = fstop
    c.dof.focus_distance = (Vector(focus or target) - Vector(loc)).length
    return o


def backdrop(rgb, rgb2, y=2.6, glow=1.0, z=0.7, size=2.2):
    """A wall behind the scene with a soft pool of light in it."""
    m = bpy.data.materials.new("bd")
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    o = nt.nodes.new("ShaderNodeOutputMaterial")
    e = nt.nodes.new("ShaderNodeEmission")
    t = nt.nodes.new("ShaderNodeTexCoord")
    g = nt.nodes.new("ShaderNodeTexGradient")
    g.gradient_type = "SPHERICAL"
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (1 / size,) * 3
    mp.inputs["Location"].default_value = (0, 0, -z / size)
    r = nt.nodes.new("ShaderNodeValToRGB")
    r.color_ramp.interpolation = "EASE"
    r.color_ramp.elements[0].color = (*rgb, 1)
    r.color_ramp.elements[1].color = (*rgb2, 1)
    L = nt.links.new
    L(t.outputs["Object"], mp.inputs[0])
    L(mp.outputs[0], g.inputs[0])
    L(g.outputs[0], r.inputs[0])
    L(r.outputs[0], e.inputs[0])
    e.inputs[1].default_value = glow
    L(e.outputs[0], o.inputs[0])
    return place(mesh("wall", [(-9, 0, -3), (9, 0, -3), (9, 0, 7), (-9, 0, 7)], [(0, 1, 2, 3)], m), (0, y, 0))


def floor(m, z=0):
    return place(mesh("floor", [(-9, -6, 0), (9, -6, 0), (9, 6, 0), (-9, 6, 0)], [(0, 1, 2, 3)], m), (0, 0, z))


def sparks(rgb, n, box_, seed=1, r=(0.002, 0.006), emit=3.2):
    m = mat("spark", rgb, emit=emit)
    R = random.Random(seed)
    for _ in range(n):
        ball(R.uniform(*r), [R.uniform(*b) for b in box_], m, n=6)


def render(out, w=480, h=360, samples=24):
    s = bpy.context.scene
    s.cycles.samples = samples
    s.render.resolution_x = w
    s.render.resolution_y = h
    s.render.image_settings.file_format = "PNG"
    s.render.filepath = out
    bpy.ops.render.render(write_still=True)
