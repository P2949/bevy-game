"""Author the 'beacon' model: original geometry, CC0. Run:
  blender --background --python asset-source/blender/make_beacon.py
Writes asset-source/blender/beacon.blend and assets/models/beacon.glb.
Blender is Z-up; the glTF exporter converts to Y-up (+Y up, -Z forward) for Bevy.
The model stands on the origin plane, 1.0 unit wide and 2.0 tall; the red emissive cap
is at the top (+Y in Bevy) so orientation errors are visible.
"""
import bpy, os

root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
bpy.ops.wm.read_factory_settings(use_empty=True)

def material(name, rgba, emission=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = rgba
    b.inputs["Metallic"].default_value = 0.2
    b.inputs["Roughness"].default_value = 0.5
    if emission:
        b.inputs["Emission Color"].default_value = emission
        b.inputs["Emission Strength"].default_value = 3.0
    return m

bpy.ops.mesh.primitive_cube_add(size=1.0, location=(0, 0, 0.25), scale=(1.0, 1.0, 0.5))
base = bpy.context.object; base.name = "Base"
base.data.materials.append(material("BaseBlue", (0.1, 0.25, 0.7, 1)))

bpy.ops.mesh.primitive_cylinder_add(radius=0.18, depth=1.0, location=(0, 0, 1.0))
mast = bpy.context.object; mast.name = "Mast"
mast.data.materials.append(material("MastGrey", (0.7, 0.7, 0.75, 1)))

bpy.ops.mesh.primitive_uv_sphere_add(radius=0.25, location=(0, 0, 1.75))
cap = bpy.context.object; cap.name = "Cap"
cap.data.materials.append(material("CapRed", (0.9, 0.1, 0.05, 1), (1.0, 0.1, 0.05, 1)))
for o in (base, mast, cap):
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    bpy.ops.object.shade_smooth()

bpy.ops.wm.save_as_mainfile(filepath=os.path.join(root, "asset-source/blender/beacon.blend"))
bpy.ops.export_scene.gltf(
    filepath=os.path.join(root, "assets/models/beacon.glb"),
    export_format="GLB", export_yup=True, export_apply=True,
)
