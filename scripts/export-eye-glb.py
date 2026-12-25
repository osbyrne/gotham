"""Export assets/3d/gotham-eye.blend to landing/public/gotham-eye.glb for Three.js.

Usage:
  uv run --python 3.13 --with bpy==5.3.1 python scripts/export-eye-glb.py
"""

from pathlib import Path
import bpy
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
BLEND_PATH = ROOT / "assets" / "3d" / "gotham-eye.blend"
OUT_PATH = ROOT / "landing" / "public" / "gotham-eye.glb"


def resize_image(img: bpy.types.Image, size: int) -> None:
    if img.size[0] != size or img.size[1] != size:
        img.scale(size, size)


def height_to_normal_image(src: bpy.types.Image, name: str, size: int, strength: float) -> bpy.types.Image:
    resize_image(src, size)
    w, h = src.size[0], src.size[1]
    pixels = np.array(src.pixels[:], dtype=np.float32).reshape((h, w, 4))
    height = pixels[:, :, 0]

    # Sobel gradient with wrap-around
    dx = (
        np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)
    ) * 0.5 * strength
    dy = (
        np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)
    ) * 0.5 * strength

    nx = -dx
    ny = -dy
    nz = np.ones_like(height)
    length = np.sqrt(nx * nx + ny * ny + nz * nz)
    nx /= length
    ny /= length
    nz /= length

    out = np.empty((h, w, 4), dtype=np.float32)
    out[:, :, 0] = nx * 0.5 + 0.5
    out[:, :, 1] = ny * 0.5 + 0.5
    out[:, :, 2] = nz * 0.5 + 0.5
    out[:, :, 3] = 1.0

    dst = bpy.data.images.new(name=name, width=w, height=h, alpha=False)
    dst.colorspace_settings.name = "Non-Color"
    dst.pixels.foreach_set(out.ravel())
    dst.pack()
    return dst


def add_y_fade_vertex_alpha(obj: bpy.types.Object, y_min: float, y_max: float) -> None:
    me = obj.data
    while me.color_attributes:
        me.color_attributes.remove(me.color_attributes[0])
    col_attr = me.color_attributes.new(name="Color", type="BYTE_COLOR", domain="CORNER")
    span = y_max - y_min
    for poly in me.polygons:
        for li in poly.loop_indices:
            v = me.vertices[me.loops[li].vertex_index]
            t = max(0.0, min(1.0, (v.co.y - y_min) / span))
            # Smoothstep for a softer limbus edge
            alpha = t * t * (3.0 - 2.0 * t)
            col_attr.data[li].color = (1.0, 1.0, 1.0, alpha)


def make_simple_pbr(
    name: str,
    *,
    color_img: bpy.types.Image | None = None,
    use_img_alpha: bool = False,
    use_vertex_alpha: bool = False,
    normal_img: bpy.types.Image | None = None,
    normal_strength: float = 1.0,
    base_color: tuple[float, float, float, float] = (1.0, 1.0, 1.0, 1.0),
    roughness: float = 0.5,
    ior: float = 1.5,
    coat_weight: float = 0.0,
    coat_roughness: float = 0.03,
    blend_mode: str = "OPAQUE",
) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Base Color"].default_value = base_color
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["IOR"].default_value = ior
    bsdf.inputs["Coat Weight"].default_value = coat_weight
    bsdf.inputs["Coat Roughness"].default_value = coat_roughness
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex = None
    if color_img is not None:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = color_img
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])

    if use_img_alpha and use_vertex_alpha and tex is not None:
        vcol = nt.nodes.new("ShaderNodeVertexColor")
        vcol.layer_name = "Color"
        mult = nt.nodes.new("ShaderNodeMath")
        mult.operation = "MULTIPLY"
        nt.links.new(tex.outputs["Alpha"], mult.inputs[0])
        nt.links.new(vcol.outputs["Alpha"], mult.inputs[1])
        nt.links.new(mult.outputs["Value"], bsdf.inputs["Alpha"])
    elif use_img_alpha and tex is not None:
        nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
    elif use_vertex_alpha:
        vcol = nt.nodes.new("ShaderNodeVertexColor")
        vcol.layer_name = "Color"
        nt.links.new(vcol.outputs["Alpha"], bsdf.inputs["Alpha"])

    if normal_img is not None:
        ntex = nt.nodes.new("ShaderNodeTexImage")
        ntex.image = normal_img
        nmap = nt.nodes.new("ShaderNodeNormalMap")
        nmap.inputs["Strength"].default_value = normal_strength
        nt.links.new(ntex.outputs["Color"], nmap.inputs["Color"])
        nt.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])

    if blend_mode == "BLEND":
        mat.surface_render_method = "BLENDED"
    else:
        mat.surface_render_method = "DITHERED"

    return mat


def main() -> None:
    bpy.ops.wm.open_mainfile(filepath=str(BLEND_PATH))

    # Resize color textures for crisp web delivery
    for img_name, size in (
        ("ScleraDeep", 512),
        ("ConjunctivaCapillaries", 512),
        ("IrisDeepTex", 512),
        ("IrisStromaTex", 768),
    ):
        resize_image(bpy.data.images[img_name], size)

    # Convert bump maps into tangent-space normal maps for glTF
    iris_normal = height_to_normal_image(
        bpy.data.images["IrisStromaBump"], "IrisStromaNormal", 512, strength=3.5
    )
    conj_normal = height_to_normal_image(
        bpy.data.images["ConjunctivaBump"], "ConjunctivaNormal", 512, strength=1.5
    )

    eye_root = bpy.data.objects["EyeRoot"]
    sclera = bpy.data.objects["ScleraCore"]
    iris_deep = bpy.data.objects["IrisDeep"]
    iris_stroma = bpy.data.objects["IrisStroma"]
    pupil = bpy.data.objects["PupilCavity"]
    wet_outer = bpy.data.objects["WetOuterShell"]

    # Add smooth limbus alpha fade to ScleraCore matching Map Range(-0.89, -0.85)
    add_y_fade_vertex_alpha(sclera, -0.89, -0.85)

    # Create dedicated ConjunctivaCapillaries mesh from WetOuterShell with fade (-0.875, -0.825)
    conj_mesh = wet_outer.data.copy()
    conj_mesh.name = "ConjunctivaCapillariesMesh"
    conj_obj = bpy.data.objects.new("ConjunctivaCapillaries", conj_mesh)
    conj_obj.parent = eye_root
    bpy.context.scene.collection.objects.link(conj_obj)
    add_y_fade_vertex_alpha(conj_obj, -0.875, -0.825)

    # Assign glTF-clean materials
    pupil.data.materials.clear()
    pupil.data.materials.append(
        make_simple_pbr(
            "GLTF_Pupil",
            base_color=(0.0, 0.0, 0.0, 1.0),
            roughness=1.0,
        )
    )

    iris_deep.data.materials.clear()
    iris_deep.data.materials.append(
        make_simple_pbr(
            "GLTF_IrisDeep",
            color_img=bpy.data.images["IrisDeepTex"],
            roughness=0.45,
        )
    )

    iris_stroma.data.materials.clear()
    iris_stroma.data.materials.append(
        make_simple_pbr(
            "GLTF_IrisStroma",
            color_img=bpy.data.images["IrisStromaTex"],
            use_img_alpha=True,
            normal_img=iris_normal,
            normal_strength=0.65,
            roughness=0.36,
            blend_mode="BLEND",
        )
    )

    sclera.data.materials.clear()
    sclera.data.materials.append(
        make_simple_pbr(
            "GLTF_ScleraCore",
            color_img=bpy.data.images["ScleraDeep"],
            use_vertex_alpha=True,
            roughness=0.24,
            ior=1.38,
            coat_weight=0.35,
            coat_roughness=0.08,
            blend_mode="BLEND",
        )
    )

    conj_obj.data.materials.clear()
    conj_obj.data.materials.append(
        make_simple_pbr(
            "GLTF_ConjunctivaCapillaries",
            color_img=bpy.data.images["ConjunctivaCapillaries"],
            use_img_alpha=True,
            use_vertex_alpha=True,
            normal_img=conj_normal,
            normal_strength=0.35,
            roughness=0.14,
            coat_weight=1.0,
            coat_roughness=0.012,
            blend_mode="BLEND",
        )
    )

    # WetOuterShell becomes the pure specular cornea dome (tuned further in Three.js)
    wet_outer.data.materials.clear()
    wet_outer.data.materials.append(
        make_simple_pbr(
            "GLTF_WetOuterShell",
            base_color=(1.0, 1.0, 1.0, 0.0),
            roughness=0.008,
            ior=1.376,
            coat_weight=1.0,
            coat_roughness=0.004,
            blend_mode="BLEND",
        )
    )

    # Select only EyeRoot and its eye meshes for export
    bpy.ops.object.select_all(action="DESELECT")
    for obj in (eye_root, pupil, iris_deep, iris_stroma, sclera, conj_obj, wet_outer):
        obj.select_set(True)

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT_PATH),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_normals=True,
        export_texcoords=True,
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=True,
        export_materials="EXPORT",
        export_image_format="WEBP",
        export_image_quality=85,
        export_draco_mesh_compression_enable=False,
    )
    print(f"Exported {OUT_PATH} ({OUT_PATH.stat().st_size / 1024:.1f} KiB)")


if __name__ == "__main__":
    main()
