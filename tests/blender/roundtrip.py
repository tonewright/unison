"""Synthetic Blender fixtures for tests/blender.rs. Run in factory-startup background processes."""

import math
import sys
import time
from pathlib import Path

import bpy
from mathutils import Matrix, Quaternion, Vector

STAGE, FOLDER = sys.argv[sys.argv.index("--") + 1:]
DIR = Path(FOLDER)
FRAMES = range(1, 98)
RIGS = ("Target", "Direct", "Reach", "Short")
ALIASES = {"upper arm": "arm", "forearm": "elbow", "hand": "wrist", "calf": "knee", "foot": "ankle"}
ORIGINAL = {v: k for k, v in ALIASES.items()}
COLORS = ((0.15, 0.41, 0.96, 1), (0.09, 0.72, 0.54, 1), (0.89, 0.43, 0.10, 1), (0.62, 0.26, 0.83, 1))


def label(base, side, target=False):
    return (base if target else ALIASES.get(base, base)) + "." + side


def armature(index, name):
    target = name == "Target"
    short = name == "Short"
    data = bpy.data.armatures.new(name)
    rig = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(rig)
    rig.location.x = (index - 1.5) * 2.2
    rig.show_in_front = True
    rig.show_name = True
    data.display_type = "STICK"
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")

    def add(key, a, b, parent=None):
        bone = data.edit_bones.new(key)
        bone.head, bone.tail = a, b
        if parent:
            bone.parent = data.edit_bones[parent]
        # Distinct bone rolls force proper rest-to-now conversion.
        bone.roll = 0.0 if target else 0.27 * (len(data.edit_bones) % 4 - 2)

    add("hips", (0, 0, 0.96), (0, 0, 1.28))
    add("chest", (0, 0, 1.28), (0, 0, 1.54), "hips")
    add("head", (0, 0, 1.54), (0, 0, 1.79), "chest")
    for side, sign in (("L", 1), ("R", -1)):
        def key(base):
            return label(base, side, target)

        shoulder = Vector((0.2 * sign, 0, 1.48))
        angle = 0.23 if short else 0.0
        axis = Vector((sign * math.cos(angle), 0, -math.sin(angle)))
        elbow = shoulder + axis * (0.27 if short else 0.32)
        wrist = elbow + axis * (0.24 if short else 0.28)
        add(key("upper arm"), shoulder, elbow, "chest")
        parent = key("forearm")
        add(parent, elbow, wrist, key("upper arm"))
        if not target:
            twist = key("forearm twist 1")
            add(twist, elbow.lerp(wrist, 0.5), wrist, parent)
            parent = twist
        add(key("hand"), wrist, wrist + axis * 0.13, parent)
        hip = Vector((0.11 * sign, 0, 0.96))
        knee = hip + Vector((0, -0.035, -0.43))
        ankle = hip + Vector((0, 0, -0.86))
        add(key("thigh"), hip, knee, "hips")
        add(key("calf"), knee, ankle, key("thigh"))
        add(key("foot"), ankle, ankle + Vector((0, -0.19, -0.04)), key("calf"))

    parent = "head"
    for j, z in enumerate([1.7, 1.5, 1.3] if target else [1.7, 1.3]):
        key = f"hair {1 if target else 2}.{j + 1}"
        add(key, (0.08, 0.16, z), (0.08, 0.16, z - 0.18), parent)
        parent = key
    bpy.ops.object.mode_set(mode="OBJECT")
    rig.select_set(False)
    return rig


def skin(rig, color):
    # Tapered sections plus mixed weights on every child ring. Use Blender
    # itself for skinning and measure the actual group weights on export.
    coords, faces, weights = [], [], []
    for bone in rig.data.bones:
        start = len(coords)
        radius = 0.019 if bone.name.startswith("hair") else 0.042
        if bone.name in ("hips", "chest", "head"):
            radius = 0.11
        length = bone.length
        if any("twist" in child.name for child in bone.children):
            length *= 0.5
        for ring in range(2):
            for i in range(8):
                r = radius * (1.0 if ring == 0 else 0.76)
                u = math.tau * i / 8
                coords.append(bone.matrix_local @ Vector((r * math.cos(u), ring * length, r * math.sin(u))))
                if bone.parent and ring == 0:
                    weights.append([(bone.name, 0.75), (bone.parent.name, 0.25)])
                else:
                    weights.append([(bone.name, 1.0)])
                a, b = start + i, start + (i + 1) % 8
                if ring:
                    faces.append((a, a + 8, b + 8, b))
        faces.append(tuple(range(start, start + 8)))
        faces.append(tuple(reversed(range(start + 8, start + 16))))
    data = bpy.data.meshes.new(rig.name + " skin")
    data.from_pydata(coords, [], faces)
    data.update()
    mesh = bpy.data.objects.new(data.name, data)
    bpy.context.collection.objects.link(mesh)
    mesh.matrix_world = rig.matrix_world
    mat = bpy.data.materials.new(rig.name)
    mat.diffuse_color = color
    data.materials.append(mat)
    groups = {b.name: mesh.vertex_groups.new(name=b.name) for b in rig.data.bones}
    for i, row in enumerate(weights):
        for name, value in row:
            groups[name].add([i], value, "REPLACE")
    mod = mesh.modifiers.new("Linear skin", "ARMATURE")
    mod.object = rig
    mod.use_deform_preserve_volume = False
    return mesh


def animate(rig):
    previous = {}
    for frame in FRAMES[::8]:
        turning = frame > 49
        u = math.tau * (frame - (49 if turning else 1)) / 48
        for pb in rig.pose.bones:
            key = pb.name
            sign = -1 if key.endswith(".R") else 1
            base = key[:-2]
            axis, angle = (0, 1, 0), 0.0
            if key == "hips":
                pb.location = (0.08 * math.sin(u), 0.035 * math.sin(u * 2), 0.03 * (1 - math.cos(u)))
                pb.keyframe_insert("location", frame=frame)
                angle = u if turning else 0.35 * math.sin(u)
                pb.scale = (1 + 0.08 * math.sin(u) if turning else 1.0,) * 3
                pb.keyframe_insert("scale", frame=frame)
            elif key == "chest":
                axis, angle = (1, 0, 0), 0.21 * math.sin(u)
            elif base == "upper arm":
                axis, angle = (0, 0, 1), sign * (1.14 if turning else 0.54) * math.sin(u)
            elif base == "forearm":
                axis, angle = (1, 0, 0), sign * 1.1 * (1 - math.cos(u))
            elif base == "hand":
                angle = sign * 1.5 * math.sin(u)
            elif base in ("thigh", "calf"):
                axis = (1, 0, 0)
                angle = (0.52 if base == "thigh" else -0.79) * (1 - math.cos(u)) * (0.9 + sign * 0.1)
            elif key == "hair 1.1":
                angle = 1.2 * math.sin(u)
            elif key == "hair 1.2":
                axis, angle = (1, 0, 0), 0.45 * math.sin(u * 2)
            pb.rotation_mode = "QUATERNION"
            q = Quaternion(axis, angle)
            if key in previous and q.dot(previous[key]) < 0:
                q.negate()
            previous[key] = q
            pb.rotation_quaternion = q
            pb.keyframe_insert("rotation_quaternion", frame=frame)


def numbers(m):
    return " ".join(str(x) for x in [*(v for row in m.to_3x3() for v in row), *m.translation])


def vertices(mesh):
    for v in mesh.data.vertices:
        yield [(mesh.vertex_groups[g.group].name, g.weight) for g in v.groups]


def capture():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = FRAMES.start, FRAMES.stop - 1
    scene.timeline_markers.new("Bend and reach", frame=1)
    scene.timeline_markers.new("Full turn and scale", frame=49)
    for index, name in enumerate(RIGS):
        rig = armature(index, name)
        mesh = skin(rig, COLORS[index])
        # Opposite row order exercises parents after children.
        bones = list(rig.data.bones)
        if index:
            bones.reverse()
        ids = {b.name: i for i, b in enumerate(bones)}
        mass = [[0.0] * len(bones) for _ in bones]
        for row in vertices(mesh):
            for a, wa in row:
                for b, wb in row:
                    mass[ids[a]][ids[b]] += min(wa, wb)
        with (DIR / (name + ".tsv")).open("w", encoding="utf8") as file:
            for i, bone in enumerate(bones):
                p = ids[bone.parent.name] if bone.parent else "-"
                print(bone.name, p, numbers(bone.matrix_local), *mass[i], sep="\t", file=file)
    target = bpy.data.objects["Target"]
    animate(target)
    with (DIR / "motion.tsv").open("w", encoding="utf8") as file:
        for frame in FRAMES:
            scene.frame_set(frame)
            evaluated = target.evaluated_get(bpy.context.evaluated_depsgraph_get())
            print(*(numbers(evaluated.pose.bones[b.name].matrix) for b in target.data.bones), sep="\t", file=file)
    scene.frame_set(1)
    bpy.ops.wm.save_as_mainfile(filepath=str(DIR / "input.blend"))


def read_delta(name):
    result = {f: {} for f in FRAMES}
    for line in (DIR / (name + ".pose")).read_text(encoding="utf8").splitlines():
        frame, row = line.split("\t")
        key, *values = row.rsplit(" ", 12)
        a = list(map(float, values))
        m = Matrix((a[:3], a[3:6], a[6:9])).to_4x4()
        m.translation = a[9:]
        result[int(frame)][key] = m
    return result


def bake_action(rig, deltas):
    # Build complete curves once instead of looking up and inserting
    # individual keys through RNA on every frame.
    action = bpy.data.actions.new(rig.name + " motion")
    slot = action.slots.new(id_type="OBJECT", name=rig.name)
    strip = action.layers.new("Motion").strips.new(type="KEYFRAME")
    bag = strip.channelbag(slot, ensure=True)
    for pb in rig.pose.bones:
        b = pb.bone
        pb.rotation_mode = "QUATERNION"
        previous = None
        samples = []
        for frame in FRAMES:
            row = deltas[frame]
            parent = {}
            if b.parent:
                rest = b.parent.matrix_local
                parent = dict(parent_matrix=row[b.parent.name] @ rest, parent_matrix_local=rest)
            posed = row[b.name] @ b.matrix_local
            basis = b.convert_local_to_pose(posed, b.matrix_local, invert=True, **parent)
            location, q, scale = basis.decompose()
            if previous is not None and q.dot(previous) < 0:
                q.negate()
            previous = q
            samples.append((location, q, scale))
        for path, values in zip(("location", "rotation_quaternion", "scale"), zip(*samples)):
            for axis, channel in enumerate(zip(*values)):
                curve = bag.fcurves.new(pb.path_from_id(path), index=axis)
                points = curve.keyframe_points
                points.add(len(FRAMES))
                points.foreach_set("co", [v for pair in zip(FRAMES, channel) for v in pair])
                curve.update()
    animation = rig.animation_data_create()
    animation.action = action
    animation.action_slot = slot


def bake():
    bpy.ops.wm.open_mainfile(filepath=str(DIR / "input.blend"), load_ui=False)
    for name in RIGS[1:]:
        bake_action(bpy.data.objects[name], read_delta(name))
    bpy.context.scene.frame_set(17)
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.overlay.show_cursor = False
            view.overlay.show_relationship_lines = False
            view.region_3d.view_perspective = "ORTHO"
            view.region_3d.view_rotation = Quaternion((1, 0, 0), math.pi / 2)
            view.region_3d.view_location = (0, 0, 0.96)
            view.region_3d.view_distance = 5.3
    bpy.ops.wm.save_as_mainfile(filepath=str(DIR / "Unison.blend"))


def check():
    bpy.ops.wm.open_mainfile(filepath=str(DIR / "Unison.blend"), load_ui=False)
    scene = bpy.context.scene
    predictions = {name: read_delta(name) for name in RIGS[1:]}
    weights = {name: list(vertices(bpy.data.objects[name + " skin"])) for name in predictions}
    previous = {}
    stats = {}
    counts = {}

    def record(metric, error, joint):
        assert math.isfinite(error)
        stats[metric] = max(stats.get(metric, (0.0, "")), (error, f"{frame} {name} {joint}"))
        counts[metric] = counts.get(metric, 0) + 1

    def compare(metric, a, b, joint):
        errors = [abs(x - y) for ra, rb in zip(a, b) for x, y in zip(ra, rb)]
        assert all(map(math.isfinite, errors)), (metric, frame, name, joint)
        record(metric, max(errors), joint)

    for frame in reversed(FRAMES):
        scene.frame_set(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        target = bpy.data.objects["Target"].evaluated_get(graph)
        turns = {pb.name: (pb.matrix @ pb.bone.matrix_local.inverted()).to_3x3() for pb in target.pose.bones}
        size = turns["hips"].col[0].length
        if frame == 73:
            assert turns["hips"][0][0] < -0.99
        if frame == 65:
            assert size > 1.05
        for name, result in predictions.items():
            obj = bpy.data.objects[name]
            rig = obj.evaluated_get(graph)
            for pb in rig.pose.bones:
                key = pb.name
                q = pb.rotation_quaternion
                if (name, key) in previous:
                    assert q.dot(previous[name, key]) >= 0, (frame, name, key)
                previous[name, key] = q.copy()
                delta = pb.matrix @ pb.bone.matrix_local.inverted()
                compare("baked matrix", delta, result[frame][key], key)
                if key == "hair 2.1":
                    head = rig.pose.bones["head"]
                    compare("strand roll removal", delta, head.matrix @ head.bone.matrix_local.inverted(), key)
                if key == "hair 2.2":
                    bend = turns["hair 1.1"].inverted() @ turns["hair 1.3"]
                    compare("strand bend", delta.to_3x3(), turns["head"] @ bend, key)
                if "twist" in key and name != "Short":
                    # The target hand has pure axial roll. A halfway helper
                    # must take exactly half the roll, in the correct direction.
                    arm = turns["forearm." + key[-1]].to_quaternion()
                    hand = turns["hand." + key[-1]].to_quaternion()
                    compare("half twist", delta.to_3x3(), arm.slerp(hand, 0.5).to_matrix() * size, key)
                if "twist" in key or key.startswith("hair "):
                    continue
                base, _, side = key.partition(".")
                original = ORIGINAL.get(base, base)
                other = target.pose.bones[original + "." + side if side else original]
                if name != "Short":
                    record(name + " joint m", (pb.head - other.head).length, key)
                    compare(name + " rotation", delta.to_3x3(), turns[other.name], key)
                elif base == "wrist":
                    shoulder = rig.pose.bones["arm." + side].head
                    elbow = rig.pose.bones["elbow." + side].head
                    record("upper length m", abs((elbow - shoulder).length - 0.27 * size), key)
                    record("lower length m", abs((pb.head - elbow).length - 0.24 * size), key)
                    v = other.head - shoulder
                    goal = shoulder + v.normalized() * min(v.length, 0.51 * size)
                    record("short wrist m", (goal - pb.head).length, key)
            mesh = bpy.data.objects[name + " skin"]
            moved = mesh.evaluated_get(graph)
            assert len(moved.data.vertices) == len(mesh.data.vertices) > 0
            for i, row in enumerate(weights[name]):
                v = mesh.data.vertices[i].co
                predicted = sum(((result[frame][b] @ v) * weight for b, weight in row), Vector())
                record("skin m", (moved.data.vertices[i].co - predicted).length, str(i))
    assert counts["baked matrix"] == len(FRAMES) * 3 * 19
    assert counts["skin m"] == counts["baked matrix"] * 16
    assert counts["half twist"] == len(FRAMES) * 4
    assert counts["strand bend"] == len(FRAMES) * 3
    assert (target.pose.bones["hand.L"].head - target.pose.bones["hand.L"].bone.head_local).length < 1e-5
    scene.frame_set(25)
    target = bpy.data.objects["Target"].evaluated_get(bpy.context.evaluated_depsgraph_get())
    assert (target.pose.bones["hand.L"].head - target.pose.bones["hand.L"].bone.head_local).length > 0.2
    for metric, (worst, where) in stats.items():
        print(f"{metric}: {counts[metric]} comparisons, maximum {worst:.8g} at {where}")
    failures = [m for m, (err, _) in stats.items() if err > 2e-5]
    assert not failures, failures


if not bpy.app.background or not __debug__:
    raise RuntimeError("Run as a background test with Python assertions enabled")
started = time.perf_counter()
{"capture": capture, "bake": bake, "check": check}[STAGE]()
(DIR / (STAGE + ".ok")).touch()
print(f"Unison {STAGE} passed in {time.perf_counter() - started:.3f}s on Blender {bpy.app.version_string}")
