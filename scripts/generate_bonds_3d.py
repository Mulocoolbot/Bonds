import math
import os
from pathlib import Path

import bmesh
import bpy
from mathutils import Euler, Matrix

ROOT = Path(__file__).resolve().parent.parent
MODELS_DIR = ROOT / "public" / "models"


def hex_to_linear_rgba(value: str) -> tuple[float, float, float, float]:
    h = value.lstrip("#")
    srgb = [int(h[i : i + 2], 16) / 255.0 for i in (0, 2, 4)]
    linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in srgb]
    return (linear[0], linear[1], linear[2], 1.0)


def reset_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    world = bpy.data.worlds.new("BondsWorld")
    bpy.context.scene.world = world


def make_material(name: str, hex_color: str, metallic: float, roughness: float) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = hex_to_linear_rgba(hex_color)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Emission Strength"].default_value = 0.0
    return mat


def rounded_rect_points(
    width: float,
    height: float,
    radius: float,
    segments: int = 24,
    cx: float = 0.0,
    cy: float = 0.0,
) -> list[tuple[float, float]]:
    r = min(radius, width * 0.5 - 1e-5, height * 0.5 - 1e-5)
    hw = width * 0.5 - r
    hh = height * 0.5 - r
    corners = [
        (cx + hw, cy + hh, 0.0),
        (cx - hw, cy + hh, math.pi * 0.5),
        (cx - hw, cy - hh, math.pi),
        (cx + hw, cy - hh, math.pi * 1.5),
    ]
    pts: list[tuple[float, float]] = []
    for ox, oy, start in corners:
        for i in range(segments + 1):
            angle = start + (math.pi * 0.5) * (i / segments)
            pts.append((ox + math.cos(angle) * r, oy + math.sin(angle) * r))
    return pts


def create_solid_rounded_box(
    name: str,
    width: float,
    height: float,
    depth: float,
    radius: float,
    material: bpy.types.Material,
    location: tuple[float, float, float] = (0.0, 0.0, 0.0),
    bevel_width: float = 0.015,
    bevel_segments: int = 3,
    corner_segments: int = 24,
) -> bpy.types.Object:
    mesh = bpy.data.meshes.new(name)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(material)

    pts = rounded_rect_points(width, height, radius, corner_segments)
    hz = depth * 0.5
    bm = bmesh.new()
    front = [bm.verts.new((x, y, hz)) for x, y in pts]
    back = [bm.verts.new((x, y, -hz)) for x, y in pts]
    bm.faces.new(front)
    bm.faces.new(list(reversed(back)))
    count = len(pts)
    for i in range(count):
        j = (i + 1) % count
        bm.faces.new((front[i], back[i], back[j], front[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()

    obj.location = location
    if bevel_width > 0.0:
        mod = obj.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel_width
        mod.segments = bevel_segments
        mod.limit_method = "ANGLE"
        mod.angle_limit = math.radians(30.0)
        mod.harden_normals = False
        apply_modifiers(obj)
    return obj


def create_curve_extrusion(
    name: str,
    splines_points: list[list[tuple[float, float]]],
    extrude: float,
    bevel_depth: float,
    bevel_resolution: int,
    material: bpy.types.Material,
    location: tuple[float, float, float] = (0.0, 0.0, 0.0),
) -> bpy.types.Object:
    curve = bpy.data.curves.new(name=f"{name}_Curve", type="CURVE")
    curve.dimensions = "2D"
    curve.fill_mode = "BOTH"
    curve.extrude = extrude
    curve.bevel_depth = bevel_depth
    curve.bevel_resolution = bevel_resolution
    curve.resolution_u = 1

    for pts in splines_points:
        spline = curve.splines.new("POLY")
        spline.points.add(len(pts) - 1)
        for idx, (x, y) in enumerate(pts):
            spline.points[idx].co = (x, y, 0.0, 1.0)
        spline.use_cyclic_u = True

    curve_obj = bpy.data.objects.new(name, curve)
    bpy.context.collection.objects.link(curve_obj)
    curve_obj.location = location

    bpy.ops.object.select_all(action="DESELECT")
    curve_obj.select_set(True)
    bpy.context.view_layer.objects.active = curve_obj
    bpy.ops.object.convert(target="MESH")

    mesh_obj = bpy.context.active_object
    mesh_obj.data.materials.clear()
    mesh_obj.data.materials.append(material)

    bm = bmesh.new()
    bm.from_mesh(mesh_obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh_obj.data)
    bm.free()
    return mesh_obj


def create_torus(
    name: str,
    major_radius: float,
    minor_radius: float,
    material: bpy.types.Material,
    location: tuple[float, float, float],
    rotation_deg: tuple[float, float, float],
    major_segments: int = 48,
    minor_segments: int = 16,
) -> bpy.types.Object:
    bpy.ops.mesh.primitive_torus_add(
        align="WORLD",
        location=location,
        rotation=Euler([math.radians(a) for a in rotation_deg], "XYZ"),
        major_segments=major_segments,
        minor_segments=minor_segments,
        major_radius=major_radius,
        minor_radius=minor_radius,
    )
    obj = bpy.context.active_object
    obj.name = name
    obj.data.materials.append(material)
    return obj


def apply_modifiers(obj: bpy.types.Object) -> None:
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    for mod in list(obj.modifiers):
        bpy.ops.object.modifier_apply(modifier=mod.name)


def join_and_finalize(name: str, objects: list[bpy.types.Object]) -> bpy.types.Object:
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.join()

    joined = bpy.context.active_object
    joined.name = name
    joined.data.name = name

    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    # Rotate +90° around X so glTF export_yup=True maps local (X, Y up, Z front) 1:1.
    joined.rotation_euler = Euler((math.pi * 0.5, 0.0, 0.0), "XYZ")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    mesh = joined.data
    if len(mesh.polygons) > 0:
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    mesh.update()

    # Blender 4.5 removed use_auto_smooth; WeightedNormal keeps flat faces crisp.
    wn = joined.modifiers.new("WeightedNormal", "WEIGHTED_NORMAL")
    wn.keep_sharp = False
    apply_modifiers(joined)
    return joined


def get_or_create_gltf_output_group() -> bpy.types.NodeTree:
    group_name = "glTF Material Output"
    if group_name in bpy.data.node_groups:
        return bpy.data.node_groups[group_name]
    group = bpy.data.node_groups.new(group_name, "ShaderNodeTree")
    group.interface.new_socket(name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    group_in = group.nodes.new("NodeGroupInput")
    group_in.location = (-200, 0)
    return group


def unwrap_bake_ao_and_export(obj: bpy.types.Object, output_path: Path) -> None:
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.02)
    bpy.ops.object.mode_set(mode="OBJECT")

    ao_image = bpy.data.images.new(f"{obj.name}_AO", width=1024, height=1024, alpha=False)
    tex_nodes: dict[str, bpy.types.ShaderNodeTexImage] = {}

    for slot in obj.material_slots:
        mat = slot.material
        if not mat or not mat.use_nodes:
            continue
        nodes = mat.node_tree.nodes
        tex_node = nodes.new("ShaderNodeTexImage")
        tex_node.image = ao_image
        tex_node.location = (-520, -240)
        nodes.active = tex_node
        tex_nodes[mat.name] = tex_node

    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = False
    scene.cycles.bake_type = "AO"
    scene.render.bake.margin = 8
    scene.render.bake.use_clear = True
    bpy.ops.object.bake(type="AO")

    ao_image.pack()
    ao_image.colorspace_settings.name = "Non-Color"
    gltf_group_tree = get_or_create_gltf_output_group()

    for slot in obj.material_slots:
        mat = slot.material
        if not mat or mat.name not in tex_nodes:
            continue
        nt = mat.node_tree
        group_node = nt.nodes.new("ShaderNodeGroup")
        group_node.node_tree = gltf_group_tree
        group_node.location = (-220, -240)
        nt.links.new(tex_nodes[mat.name].outputs["Color"], group_node.inputs["Occlusion"])

    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj

    output_path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(output_path),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_image_format="WEBP",
        export_image_quality=82,
        export_draco_mesh_compression_enable=True,
        export_draco_mesh_compression_level=6,
        export_draco_position_quantization=14,
        export_draco_normal_quantization=10,
        export_draco_texcoord_quantization=12,
    )

    obj.data.calc_loop_triangles()
    tri_count = len(obj.data.loop_triangles)
    size_kb = os.path.getsize(output_path) / 1024.0
    print(f"[EXPORTED] {output_path.name}: {tri_count} tris, {size_kb:.1f} KB")

    if tri_count > 15_000:
        raise RuntimeError(f"{output_path.name} exceeds 15,000 tris: {tri_count}")
    if size_kb >= 500.0:
        raise RuntimeError(f"{output_path.name} exceeds 500 KB hard limit: {size_kb:.1f} KB")


def build_vault_card() -> None:
    reset_scene()
    obsidian = make_material("Obsidian_Matte", "#141417", 0.78, 0.48)
    titanium = make_material("Bezel_Titanium", "#2A2A32", 0.92, 0.30)
    gunmetal = make_material("Chip_Gunmetal", "#52525B", 0.95, 0.24)
    sage = make_material("Accent_Sage", "#6F9E83", 0.20, 0.40)

    parts = [
        create_solid_rounded_box(
            "CardBody",
            width=3.40,
            height=2.15,
            depth=0.08,
            radius=0.18,
            material=obsidian,
            bevel_width=0.015,
            bevel_segments=3,
            corner_segments=24,
        ),
        create_curve_extrusion(
            "HairlineFrame",
            splines_points=[
                rounded_rect_points(3.12, 1.87, 0.11, segments=20),
                list(reversed(rounded_rect_points(3.095, 1.845, 0.10, segments=20))),
            ],
            extrude=0.0017,
            bevel_depth=0.0012,
            bevel_resolution=2,
            material=titanium,
            location=(0.0, 0.0, 0.0385),
        ),
        create_solid_rounded_box(
            "EmvChip",
            width=0.42,
            height=0.34,
            depth=0.012,
            radius=0.045,
            material=gunmetal,
            location=(-1.15, 0.26, 0.041),
            bevel_width=0.003,
            bevel_segments=2,
            corner_segments=12,
        ),
        create_solid_rounded_box(
            "ChipGrooveH1",
            width=0.38,
            height=0.009,
            depth=0.004,
            radius=0.003,
            material=titanium,
            location=(-1.15, 0.315, 0.0468),
            bevel_width=0.0,
            corner_segments=4,
        ),
        create_solid_rounded_box(
            "ChipGrooveH2",
            width=0.38,
            height=0.009,
            depth=0.004,
            radius=0.003,
            material=titanium,
            location=(-1.15, 0.205, 0.0468),
            bevel_width=0.0,
            corner_segments=4,
        ),
        create_solid_rounded_box(
            "ChipGrooveV",
            width=0.009,
            height=0.30,
            depth=0.004,
            radius=0.003,
            material=titanium,
            location=(-1.15, 0.26, 0.0468),
            bevel_width=0.0,
            corner_segments=4,
        ),
        create_solid_rounded_box(
            "AccentLine",
            width=0.52,
            height=0.020,
            depth=0.005,
            radius=0.009,
            material=sage,
            location=(1.10, -0.82, 0.0398),
            bevel_width=0.001,
            bevel_segments=2,
            corner_segments=8,
        ),
    ]

    vault_card = join_and_finalize("VaultCard", parts)
    unwrap_bake_ao_and_export(vault_card, MODELS_DIR / "vault-card.glb")


def build_invitation_pass() -> None:
    reset_scene()
    obsidian = make_material("Obsidian_Matte", "#141417", 0.78, 0.48)
    titanium = make_material("Bezel_Titanium", "#2A2A32", 0.92, 0.30)
    gunmetal = make_material("Chip_Gunmetal", "#52525B", 0.95, 0.24)
    sage = make_material("Accent_Sage", "#6F9E83", 0.20, 0.40)

    # Curve bevel expands outward on outer splines and inward on hole splines.
    outer_pts = rounded_rect_points(2.20 - 0.024, 3.20 - 0.024, 0.16 - 0.012, segments=24)
    slot_pts = list(reversed(rounded_rect_points(0.55 + 0.024, 0.10 + 0.024, 0.05 + 0.012, segments=16, cx=0.0, cy=1.34)))

    parts = [
        create_curve_extrusion(
            "PassBody",
            splines_points=[outer_pts, slot_pts],
            extrude=0.023,
            bevel_depth=0.012,
            bevel_resolution=3,
            material=obsidian,
        ),
        create_curve_extrusion(
            "SlotCollar",
            splines_points=[
                rounded_rect_points(0.574, 0.124, 0.062, segments=16, cx=0.0, cy=1.34),
                list(reversed(rounded_rect_points(0.542, 0.092, 0.046, segments=16, cx=0.0, cy=1.34))),
            ],
            extrude=0.032,
            bevel_depth=0.002,
            bevel_resolution=2,
            material=titanium,
        ),
        create_torus(
            "BondsRingLeft",
            major_radius=0.22,
            minor_radius=0.024,
            material=titanium,
            location=(-0.135, 0.62, 0.046),
            rotation_deg=(12.0, -18.0, 0.0),
            major_segments=48,
            minor_segments=16,
        ),
        create_torus(
            "BondsRingRight",
            major_radius=0.22,
            minor_radius=0.024,
            material=gunmetal,
            location=(0.135, 0.62, 0.046),
            rotation_deg=(-12.0, 18.0, 0.0),
            major_segments=48,
            minor_segments=16,
        ),
        create_solid_rounded_box(
            "DividerLine",
            width=1.60,
            height=0.010,
            depth=0.004,
            radius=0.004,
            material=titanium,
            location=(0.0, 0.16, 0.035),
            bevel_width=0.0008,
            bevel_segments=1,
            corner_segments=4,
        ),
        create_solid_rounded_box(
            "AccentBar",
            width=0.42,
            height=0.018,
            depth=0.004,
            radius=0.008,
            material=sage,
            location=(0.0, -1.32, 0.035),
            bevel_width=0.0008,
            bevel_segments=1,
            corner_segments=6,
        ),
    ]

    # Nudge flat pass face slightly to keep emblem and divider cleanly grounded.
    invitation_pass = join_and_finalize("InvitationPass", parts)
    invitation_pass.data.transform(Matrix.Identity(4))
    unwrap_bake_ao_and_export(invitation_pass, MODELS_DIR / "invitation-pass.glb")


if __name__ == "__main__":
    build_vault_card()
    build_invitation_pass()
