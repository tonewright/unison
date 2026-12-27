"""Blender stages for tests/blender.rs. Run through the ignored Rust test."""

import math
import sys
import time
from pathlib import Path

import bpy
from mathutils import Matrix, Quaternion

# Blender runs --python scripts without their directory on the module path.
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).parent))
from fixture import (
    BAKE_TIMES, ELBOW_PEAK, FRAMES, HOLDOUT, RIGS, SCALE_MODES, TIMES, WHOLE,
    bend_channels, build, continuous, evaluate, reach_margin, refinement, vertices,
)

STAGE, FOLDER = sys.argv[sys.argv.index("--") + 1:]
DIR = Path(FOLDER)
CHANNEL_TOLERANCE = 6e-5
CONSTANT_TOLERANCE = 5e-7


def numbers(m):
    return " ".join(str(x) for x in [*(v for row in m.to_3x3() for v in row), *m.translation])


def export_rig(name):
    """Export rest frames and shared vertex mass in stable per-rig order."""
    bones = list(bpy.data.objects[name].data.bones)
    if name in RIGS[1:]:
        bones.reverse()  # Exercise parents after children.
    mesh = bpy.data.objects[name + " skin"]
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


def write_pose(file, rig, graph, t):
    bones = rig.evaluated_get(graph).pose.bones
    print(t, *(numbers(bones[b.name].matrix) for b in rig.data.bones), sep="\t", file=file)
    return bones


def write_motion(target, fork):
    """Stream both constrained rigs from a single graph evaluation per time."""
    margins = {side: {} for side in ELBOW_PEAK}
    with (
        (DIR / "motion.tsv").open("w", encoding="utf8") as main,
        (DIR / "fork-motion.tsv").open("w", encoding="utf8") as branches,
    ):
        def sample(t):
            graph = evaluate(t)
            write_pose(branches, fork, graph, t)
            return write_pose(main, target, graph, t)

        for t in TIMES:
            bones = sample(t)
            if t not in HOLDOUT:
                for side, samples in margins.items():
                    samples[t] = reach_margin(bones, side)
        for t in refinement(target, margins):
            sample(t)


def export_inheritance(rig):
    """Probe a rotated child of a nonuniform parent, then one level deeper."""
    chest = rig.pose.bones["chest"]
    chest.scale = (1.4, 0.8, 1.12)
    with (DIR / "inheritance.tsv").open("w", encoding="utf8") as file:
        for key in ("arm.L", "elbow.L"):
            bone = rig.data.bones[key]
            assert bone.inherit_scale == "FULL"
            inverse = bone.matrix_local.inverted()
            for mode in ("FULL", *SCALE_MODES.values()):
                bone.inherit_scale = mode
                pose = rig.evaluated_get(evaluate(1)).pose.bones[key].matrix
                print(key, mode, numbers(pose @ inverse), sep="\t", file=file)
            bone.inherit_scale = "FULL"
    chest.scale = (1, 1, 1)


def capture():
    target = build()
    export_inheritance(bpy.data.objects["Direct"])
    for name in (*RIGS, "Fork", "Follow", "Bridge"):
        export_rig(name)
    # Partial rotation constraints on a sheared object can produce real
    # shear in pose space. Retain one such frame as a negative control.
    with (DIR / "sheared.tsv").open("w", encoding="utf8") as file:
        write_pose(file, target, evaluate(12.5), 12.5)
    target.parent.scale = (1.1,) * 3
    target.scale = (0.9,) * 3
    write_motion(target, bpy.data.objects["Fork"])
    evaluate(FRAMES[0])
    bpy.ops.wm.save_as_mainfile(filepath=str(DIR / "input.blend"))


def matrix(values):
    a = list(map(float, values.split()))
    assert len(a) == 12
    m = Matrix((a[:3], a[3:6], a[6:9])).to_4x4()
    m.translation = a[9:]
    return m


def read_delta(name, *, baking=False):
    """Match each returned column to the name exported for its source row."""
    rows = (DIR / (name + ".tsv")).read_text(encoding="utf8").splitlines()
    names = [row.split("\t", 1)[0] for row in rows]
    with (DIR / (name + ".pose")).open(encoding="utf8") as file:
        for line in file:
            stamp, *columns = line.split("\t")
            t = float(stamp)
            if baking and t in HOLDOUT:
                continue
            yield t, dict(zip(names, map(matrix, columns), strict=True))


def local_samples(bone, deltas):
    """Convert absolute deltas using the simultaneous pose of the parent."""
    rest = bone.matrix_local
    parent = bone.parent
    previous = None
    args = {"parent_matrix_local": parent.matrix_local} if parent else {}
    for row in deltas.values():
        if parent:
            args["parent_matrix"] = row[parent.name] @ args["parent_matrix_local"]
        basis = bone.convert_local_to_pose(row[bone.name] @ rest, rest, invert=True, **args)
        location, q, scale = basis.decompose()
        previous = continuous(q, previous)
        yield location, q, scale


def linear_keys(channel, times, anchors):
    """Keep integer samples and split intervals exceeding the local component budget."""
    # Conversion to local channels introduces single-precision noise.
    # A midrange key bounds the worst error for a nearly flat component.
    lo, hi = min(channel), max(channel)
    if hi - lo <= 2 * CONSTANT_TOLERANCE:
        return [times[0], (lo + hi) / 2]
    coords = [times[0], channel[0]]

    def segment(i, j):
        if j - i > 1:
            step = (channel[j] - channel[i]) / (times[j] - times[i])
            split = None
            worst = CHANNEL_TOLERANCE
            for k in range(i + 1, j):
                estimate = channel[i] + step * (times[k] - times[i])
                error = abs(channel[k] - estimate)
                if error > worst:
                    worst, split = error, k
            if split is not None:
                segment(i, split)
                segment(split, j)
                return
        coords.extend((times[j], channel[j]))

    for start, end in zip(anchors, anchors[1:]):
        segment(start, end)
    return coords


def bake_action(rig):
    """Bulk-write linear action curves using the retained local samples."""
    # Rust writes in reverse for streaming verification. Bake one rig
    # at a time in forward order for quaternion continuity.
    deltas = dict(reversed(list(read_delta(rig.name, baking=True))))
    assert set(BAKE_TIMES) <= deltas.keys()
    action = bpy.data.actions.new(rig.name + " motion")
    slot = action.slots.new(id_type="OBJECT", name=rig.name)
    strip = action.layers.new("Motion").strips.new(type="KEYFRAME")
    bag = strip.channelbag(slot, ensure=True)
    linear = bpy.types.Keyframe.bl_rna.properties["interpolation"].enum_items["LINEAR"].value
    times = list(deltas)
    anchors = [i for i, t in enumerate(times) if t in WHOLE]
    total = 0
    for pb in rig.pose.bones:
        pb.rotation_mode = "QUATERNION"
        samples = local_samples(pb.bone, deltas)
        for path, values in zip(("location", "rotation_quaternion", "scale"), zip(*samples)):
            for axis, channel in enumerate(zip(*values)):
                curve = bag.fcurves.new(pb.path_from_id(path), index=axis)
                points = curve.keyframe_points
                coords = linear_keys(channel, times, anchors)
                points.add(len(coords) // 2)
                points.foreach_set("co", coords)
                points.foreach_set("interpolation", [linear] * len(points))
                curve.update()
                assert len(points) * 2 == len(coords), (rig.name, pb.name, path, axis)
                total += len(points)
    print(f"{rig.name}: {total} keys, dense bake would use {len(bag.fcurves) * len(times)}")
    animation = rig.animation_data_create()
    animation.action = action
    animation.action_slot = slot
    if rig.name in RIGS:
        bend_channels(rig)


def bake():
    bpy.ops.wm.open_mainfile(filepath=str(DIR / "input.blend"), load_ui=False)
    for name in (*RIGS[1:], "Follow", "Bridge"):
        bake_action(bpy.data.objects[name])
    bpy.context.scene.frame_set(17)
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.overlay.show_cursor = False
            view.overlay.show_relationship_lines = False
            view.region_3d.view_perspective = "ORTHO"
            view.region_3d.view_rotation = Quaternion((1, 0, 0), math.pi / 2)
            view.region_3d.view_location = (0, 0, 0.5)
            view.region_3d.view_distance = 6.4
    bpy.ops.wm.save_as_mainfile(filepath=str(DIR / "Unison.blend"))


def check():
    # Only the independent skin checks need NumPy.
    from verify import verify

    bpy.ops.wm.open_mainfile(filepath=str(DIR / "Unison.blend"), load_ui=False)
    verify({name: read_delta(name) for name in RIGS[1:]}, read_delta("Follow"), read_delta("Bridge"))


if not bpy.app.background or not __debug__:
    raise RuntimeError("Run as a background test with Python assertions enabled")
started = time.perf_counter()
if STAGE in ("names_capture", "names_check"):
    import naming

    if STAGE == "names_capture":
        naming.capture(DIR, export_rig)
    else:
        naming.check(DIR)
else:
    {"capture": capture, "bake": bake, "check": check}[STAGE]()
(DIR / (STAGE + ".ok")).touch()
print(f"Unison {STAGE} passed in {time.perf_counter() - started:.3f}s on Blender {bpy.app.version_string}")
