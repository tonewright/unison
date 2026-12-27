"""Exercise a Rust rename plan with live skin, constraint and animation references."""

import bpy
import numpy as np

from fixture import evaluate, skin


def capture(directory, export_rig):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    data = bpy.data.armatures.new("Names")
    rig = bpy.data.objects.new("Names", data)
    bpy.context.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")

    def add(name, parent=None, delta=(0, 0, 0.15)):
        bone = data.edit_bones.new(name)
        if parent:
            bone.parent = data.edit_bones[parent]
            bone.head = bone.parent.tail
        bone.tail = tuple(a + b for a, b in zip(bone.head, delta, strict=True))

    add("hips")
    add("pelvis", "hips")
    add("neck", "pelvis")
    add("neck 2", "neck")
    add("face 1.2", "neck 2", (0, -0.1, 0.05))
    for side, sign in (("L", 1), ("R", -1)):
        add(f"thigh.{side}", "pelvis", (sign * 0.1, 0, -0.35))
        add(f"thigh twist 1.{side}", f"thigh.{side}", (0, 0, -0.1))
        add(f"knee front.{side}", f"thigh.{side}", (0, -0.1, 0))
        add(f"knee helper 3.{side}", f"thigh.{side}", (0, 0.1, 0))
        add(f"calf.{side}", f"thigh.{side}", (0, 0, -0.3))
        add(f"calf twist 2.{side}", f"calf.{side}", (0, 0, -0.1))
        add(f"hair 12.1.{side}", "neck 2", (sign * 0.1, 0.12, 0))
        add(f"hair 12.2.{side}", f"hair 12.1.{side}", (0, 0.05, -0.12))
    bpy.ops.object.mode_set(mode="OBJECT")
    skin(rig, (0.25, 0.52, 0.7, 1))
    driver = rig.pose.bones["thigh.L"]
    driver.rotation_mode = "XYZ"
    for frame, angle in ((1, 0), (12, 0.72), (23, -0.2)):
        driver.rotation_euler.x = angle
        driver.keyframe_insert("rotation_euler", frame=frame)
    copy = rig.pose.bones["knee front.R"].constraints.new("COPY_ROTATION")
    copy.target, copy.subtarget = rig, driver.name
    copy.influence = 0.4
    evaluate(1)
    export_rig(rig.name)
    bpy.ops.wm.save_as_mainfile(filepath=str(directory / "Names.blend"))


def snapshot(names, driver_index):
    rig = bpy.data.objects["Names"]
    mesh = bpy.data.objects["Names skin"]
    assert [b.name for b in rig.data.bones] == names
    assert [g.name for g in mesh.vertex_groups] == names
    copy, = (c for b in rig.pose.bones for c in b.constraints)
    assert copy.target == rig and copy.subtarget == names[driver_index]
    poses, skins = [], []
    for frame in (1, 6.5, 12, 18.25, 23):
        graph = evaluate(frame)
        poses.append([list(map(tuple, b.matrix)) for b in rig.evaluated_get(graph).pose.bones])
        skins.append([tuple(v.co) for v in mesh.evaluated_get(graph).data.vertices])
    assert not np.allclose(skins[0], skins[2])
    return np.array(poses), np.array(skins)


def check(directory):
    bpy.ops.wm.open_mainfile(filepath=str(directory / "Names.blend"), load_ui=False)
    names = [b.name for b in bpy.data.objects["Names"].data.bones]
    original = names.copy()
    driver_index = names.index("thigh.L")
    reference = snapshot(names, driver_index)
    for stage in ("studio", "restore"):
        bones = list(bpy.data.objects["Names"].data.bones)
        for line in (directory / (stage + ".tsv")).read_text(encoding="utf8").splitlines():
            index, old, new = line.split("\t")
            i = int(index)
            assert bones[i].name == old == names[i]
            bones[i].name = new
            names[i] = new
        path = str(directory / (stage + ".blend"))
        bpy.ops.wm.save_as_mainfile(filepath=path)
        bpy.ops.wm.open_mainfile(filepath=path, load_ui=False)
        for actual, expected in zip(snapshot(names, driver_index), reference, strict=True):
            # Allow single-precision evaluation noise after saving and reopening.
            np.testing.assert_allclose(actual, expected, rtol=0, atol=2e-6)
    assert names == original
