"""Synthetic rigs, motion and sampling conventions shared by the Blender stages."""

import math
from bisect import bisect_left

import bpy
from mathutils import Quaternion, Vector

# One bend cycle followed by nine full turns. Include the last endpoint.
CYCLE_FRAMES = 48
TURN_START = 1 + CYCLE_FRAMES
FRAMES = range(1, TURN_START + 9 * CYCLE_FRAMES + 1)
KEY_STEP = 8
WHOLE = frozenset(FRAMES)
# Exact dyadic sample times survive Blender's single-precision curve storage.
SAMPLES_PER_FRAME = 8
TIMES = tuple(
    tick / SAMPLES_PER_FRAME
    for tick in range(SAMPLES_PER_FRAME * FRAMES[0], SAMPLES_PER_FRAME * FRAMES[-1] + 1)
)
# Bake every other sample and keep the midpoints for independent checks.
BAKE_STEP = 2 / SAMPLES_PER_FRAME
BAKE_TIMES = TIMES[::2]
HOLDOUT = frozenset(TIMES[1::2])
BEND = "head"
SEGMENTS = 4
RING_SIZE = 8
SHORT_UPPER = 0.27
SHORT_LOWER = 0.24
# Quantize reach crossings to a binary fraction and leave enough space
# between keys to survive Blender's curve updates. Both values are in frames.
TRANSITION_TICK = 1 / 8192
KEY_CLEARANCE = 0.01
# The left elbow leads into the first bend. The right stays bent later.
ELBOW_PEAK = {"L": 10.5, "R": 39.5}
ELBOW_RAMP = 9
# Direct retains Blender defaults. Reach and Short must reconstruct the
# same absolute motion through different local channel conventions.
SCALE_MODES = {
    "arm.L": "NONE",
    "arm.R": "AVERAGE",
    "elbow.L": "FIX_SHEAR",
    "elbow.R": "ALIGNED",
    "wrist.R": "NONE_LEGACY",
}
RIGS = ("Target", "Direct", "Reach", "Short")
ALIASES = {"upper arm": "arm", "forearm": "elbow", "hand": "wrist", "calf": "knee", "foot": "ankle"}
ORIGINAL = {v: k for k, v in ALIASES.items()}
COLORS = ((0.15, 0.41, 0.96, 1), (0.09, 0.72, 0.54, 1), (0.89, 0.43, 0.10, 1), (0.62, 0.26, 0.83, 1))


def label(base, side, target=False):
    return (base if target else ALIASES.get(base, base)) + "." + side


def evaluate(time):
    """Advance Blender's dependency graph, including object and pose constraints."""
    frame = int(time)
    bpy.context.scene.frame_set(frame, subframe=time - frame)
    return bpy.context.evaluated_depsgraph_get()


def reach_margin(bones, side):
    """Signed wrist distance past the short arm's full reach."""
    span = (bones["hand." + side].head - bones["upper arm." + side].head).length
    scale = bones["hips"].matrix.col[0].to_3d().length
    return span - (SHORT_UPPER + SHORT_LOWER) * scale


def refinement(target, margins):
    """Refine both sides independently, merging coincident transition windows."""
    centers = set()
    for side, samples in margins.items():
        for start, end in zip(BAKE_TIMES, BAKE_TIMES[1:]):
            a, b = samples[start], samples[end]
            if (a < 0) == (b < 0):
                continue
            # Interpolate the zero, then correct with one fresh evaluation.
            slope = (b - a) / (end - start)
            crossing = round((start - a / slope) / TRANSITION_TICK) * TRANSITION_TICK
            if crossing in HOLDOUT:
                crossing += TRANSITION_TICK
            bones = target.evaluated_get(evaluate(crossing)).pose.bones
            crossing -= reach_margin(bones, side) / slope
            direction = 1 if b < 0 else -1
            # Keep the transition even if rounding lands exactly on a
            # held-out time. Move one tick toward extension in that case.
            ticks = math.floor(direction * crossing / TRANSITION_TICK)
            straight = direction * ticks * TRANSITION_TICK
            if straight in HOLDOUT:
                straight -= direction * TRANSITION_TICK
            centers.add((straight, direction))

    return transition_times(sorted(centers))


def transition_times(centers):
    """Prioritize samples closest to reach transitions over endpoint refinement."""
    extra = []

    def insert(t):
        if t in HOLDOUT or not FRAMES[0] <= t <= FRAMES[-1]:
            return
        # Blender can merge nearby curve keys on update.
        if abs(t - round(t / BAKE_STEP) * BAKE_STEP) <= KEY_CLEARANCE:
            return
        pos = bisect_left(extra, t - KEY_CLEARANCE)
        if pos == len(extra) or extra[pos] > t + KEY_CLEARANCE:
            extra.insert(pos, t)

    # Start at 1/64 frame spacing, doubling at 1/8, 1/4 and 1/2 frame.
    offsets = list(range(9))
    for stride in (2, 4, 8):
        offsets.extend(stride * i for i in range(5, 9))
    for offset in offsets:
        for center, direction in centers:
            insert(center + direction * offset / 64)

    # Easing affects the entire first and last authored intervals.
    subdivisions = 2 * SAMPLES_PER_FRAME
    for i in range(1, KEY_STEP * subdivisions, 2):
        insert(FRAMES[0] + i / subdivisions)
        insert(FRAMES[-1] - i / subdivisions)
    # Copy Rotation eases in and out at the ends of each influence ramp.
    for peak in ELBOW_PEAK.values():
        for i in range(1, subdivisions, 2):
            insert(peak - ELBOW_RAMP + i / subdivisions)
            insert(peak + ELBOW_RAMP - i / subdivisions)
    return extra


def continuous(q, previous):
    """Keep local quaternion component curves on the same hemisphere."""
    if previous is not None and q.dot(previous) < 0:
        q.negate()
    return q


def empty(name):
    obj = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(obj)
    obj.empty_display_size = 0.04
    obj.hide_render = True
    return obj


def place(rig, index):
    """Introduce world shear through rotated children of non-uniform parents."""
    parent = empty(rig.name + " carrier")
    parent.scale = (-1.04 if rig.name == "Reach" else 1.04, 0.85, 1.07)
    for frame in FRAMES[::KEY_STEP]:
        u = math.tau * (frame - FRAMES[0]) / CYCLE_FRAMES + index
        parent.location = ((index - 1.5) * 2.3, 0.12 * math.cos(u), 0.05 * math.sin(u))
        parent.rotation_euler = (0.07 * math.cos(u), 0, 0.22 * math.sin(u))
        parent.keyframe_insert("location", frame=frame)
        parent.keyframe_insert("rotation_euler", frame=frame)
    rig.parent = parent
    rig.location = (0.03, -0.07, 0.04)
    rig.rotation_euler = (0.09, -0.06, 0.28)
    rig.scale = (0.92, 1.05, 0.94)


def armature(index, name):
    target = name == "Target"
    short = name == "Short"
    data = bpy.data.armatures.new(name)
    rig = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(rig)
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
        bone.roll = 0.0 if target or key == BEND else 0.27 * (len(data.edit_bones) % 4 - 2)

    add("hips", (0, 0, 0.96), (0, 0, 1.28))
    add("chest", (0, 0, 1.28), (0, 0, 1.54), "hips")
    add("head", (0, 0, 1.54), (0, 0, 1.79), "chest")
    for side, sign in (("L", 1), ("R", -1)):
        def key(base):
            return label(base, side, target)

        shoulder = Vector((0.2 * sign, 0, 1.48))
        angle = 0.23 if short else 0.0
        axis = Vector((sign * math.cos(angle), 0, -math.sin(angle)))
        elbow = shoulder + axis * (SHORT_UPPER if short else 0.32)
        wrist = elbow + axis * (SHORT_LOWER if short else 0.28)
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
    data.bones[BEND].bbone_segments = SEGMENTS
    data.bones[BEND].bbone_mapping_mode = "STRAIGHT"
    if name in ("Reach", "Short"):
        for key, mode in SCALE_MODES.items():
            data.bones[key].inherit_scale = mode
        data.bones["elbow.R"].use_inherit_rotation = False
        data.bones["hips"].use_local_location = False
    place(rig, index)
    return rig


def bend_channels(rig):
    """Author identical local B-Bone controls on each rig's matching head."""
    pb = rig.pose.bones[BEND]
    for frame in FRAMES[::KEY_STEP]:
        phase = math.tau * (frame - FRAMES[0]) / CYCLE_FRAMES
        pb.bbone_curveinx = 0.055 * math.sin(phase)
        pb.bbone_curveoutz = 0.04 * math.sin(2 * phase)
        pb.bbone_rollout = 0.52 * math.sin(phase)
        for key in ("bbone_curveinx", "bbone_curveoutz", "bbone_rollout"):
            pb.keyframe_insert(key, frame=frame)


def ring_weights(bone, ring):
    """Exercise one through four real influences, plus B-Bone segment blending."""
    mixed = ring == 0 or (bone.name == BEND and ring == 1)
    if not mixed or not bone.parent:
        return [(bone.name, 1.0)]
    base = bone.name.partition(".")[0]
    if base in ("wrist", "ankle"):
        weights = (0.5, 0.25, 0.1875, 0.0625)
    elif base in ("elbow", "knee", BEND):
        weights = (0.625, 0.25, 0.125)
    else:
        weights = (0.75, 0.25)
    chain = [bone, *bone.parent_recursive][:len(weights)]
    return [(b.name, w) for b, w in zip(chain, weights, strict=True)]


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
        # Include every B-Bone joint and every interior segment midpoint.
        steps = SEGMENTS * 2 if bone.name == BEND else 1
        for ring in range(steps + 1):
            fraction = ring / steps
            row = ring_weights(bone, ring)
            for i in range(RING_SIZE):
                r = radius * (1.0 - 0.24 * fraction)
                u = math.tau * i / RING_SIZE
                local = Vector((r * math.cos(u), fraction * length, r * math.sin(u)))
                coords.append(bone.matrix_local @ local)
                weights.append(row)
                if ring:
                    prev = start + (ring - 1) * RING_SIZE
                    a, b = prev + i, prev + (i + 1) % RING_SIZE
                    faces.append((a, a + RING_SIZE, b + RING_SIZE, b))
        end = start + steps * RING_SIZE
        faces.append(tuple(range(start, start + RING_SIZE)))
        faces.append(tuple(reversed(range(end, end + RING_SIZE))))
    data = bpy.data.meshes.new(rig.name + " skin")
    data.from_pydata(coords, [], faces)
    data.update()
    mesh = bpy.data.objects.new(data.name, data)
    bpy.context.collection.objects.link(mesh)
    # Store vertices in a different local frame while preserving the bind.
    mesh.parent = rig
    mesh.location = (0.12, -0.08, 0.25)
    mesh.rotation_euler = (-0.17, 0.29, -0.47)
    mesh.scale = (1.14, 0.83, 1.09)
    data.transform(mesh.matrix_basis.inverted())
    mat = bpy.data.materials.new(rig.name)
    mat.diffuse_color = color
    data.materials.append(mat)
    groups = {b.name: mesh.vertex_groups.new(name=b.name) for b in rig.data.bones}
    for i, row in enumerate(weights):
        for name, value in row:
            groups[name].add([i], value, "REPLACE")
    mod = mesh.modifiers.new("Skin", "ARMATURE")
    mod.object = rig
    mod.use_deform_preserve_volume = rig.name in ("Reach", "Short")
    return mesh


def animate(rig):
    previous = {}
    for frame in FRAMES[::KEY_STEP]:
        turning = frame > TURN_START
        u = math.tau * (frame - (TURN_START if turning else FRAMES[0])) / CYCLE_FRAMES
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
            q = continuous(Quaternion(axis, angle), previous.get(key))
            previous[key] = q
            pb.rotation_quaternion = q
            pb.keyframe_insert("rotation_quaternion", frame=frame)


def local_constraint(rig, bone, kind, control):
    """Drive a local bone channel from a world-space control."""
    constraint = rig.pose.bones[bone].constraints.new(kind)
    constraint.target = control
    constraint.target_space = "WORLD"
    constraint.owner_space = "LOCAL"
    return constraint


def influence(constraint, frame, weight):
    constraint.influence = weight
    constraint.keyframe_insert("influence", frame=frame)


def constrain(rig):
    """Drive local channels from an animated empty with fractional influence keys."""
    control = empty("Motion control")
    hips = local_constraint(rig, "hips", "COPY_LOCATION", control)
    chest = local_constraint(rig, "chest", "COPY_ROTATION", control)
    control_period = 2 * CYCLE_FRAMES
    keys = [(FRAMES[0], 0), (12.5, 0.35), (25.5, 1), (TURN_START, 0),
            (68.5, 1), (FRAMES[0] + control_period, 0)]
    for frame, weight in keys:
        u = math.tau * (frame - FRAMES[0]) / control_period
        control.location = (0.14 * math.sin(u), 0.09 * math.cos(u), 0.06)
        control.rotation_euler = (0.1, 0.45 * math.sin(u), -0.2 * math.cos(u))
        control.keyframe_insert("location", frame=frame)
        control.keyframe_insert("rotation_euler", frame=frame)
        for constraint in (hips, chest):
            influence(constraint, frame, weight)

    for side, peak in ELBOW_PEAK.items():
        control = empty("Elbow control." + side)
        control.rotation_euler.x = 1.65 if side == "L" else -1.65
        elbow = local_constraint(rig, "forearm." + side, "COPY_ROTATION", control)
        for t, weight in ((peak - ELBOW_RAMP, 0), (peak, 1), (peak + ELBOW_RAMP, 0)):
            influence(elbow, t, weight)


def vertices(mesh):
    for v in mesh.data.vertices:
        yield [(mesh.vertex_groups[g.group].name, g.weight) for g in v.groups]


def fork_rig(name, x, extended=False):
    data = bpy.data.armatures.new(name)
    rig = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(rig)
    rig.location = (x, 0, -1.05)
    rig.show_in_front = rig.show_name = True
    data.display_type = "STICK"
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    stem = data.edit_bones.new("stem")
    stem.head, stem.tail = (0, 0, 0), (0, 0, 0.245 if extended else 0.4)
    for side, sign in (("L", 1), ("R", -1)):
        branch = data.edit_bones.new("branch." + side)
        branch.head, branch.tail = stem.tail, (0.32 * sign, 0, 0.54)
        branch.parent = stem
        branch.use_connect = True
        if extended:
            # Shorter stem and two longer, bent links on each side.
            branch.tail = (0.13 * sign, 0, 0.57)
            hinge = data.edit_bones.new("hinge." + side)
            hinge.head, hinge.tail = branch.tail, (0.47 * sign, 0, 0.425)
            hinge.parent = branch
            hinge.use_connect = True
            branch = hinge
        tip = data.edit_bones.new("tip." + side)
        tip.head, tip.tail = branch.tail, (0.40 * sign, 0, 0.64)
        tip.parent = branch
        tip.use_connect = True
    bpy.ops.object.mode_set(mode="OBJECT")
    rig.select_set(False)
    return rig


def fork():
    """Compare direct transfer and simultaneous contacts under the same animation."""
    rig = fork_rig("Fork", -1.6)
    receiver = rig.copy()
    receiver.name = "Follow"
    receiver.location.x = 0.0
    bpy.context.collection.objects.link(receiver)
    skin(rig, COLORS[0])
    skin(receiver, COLORS[1])
    skin(fork_rig("Bridge", 1.6, extended=True), COLORS[2])

    for side, sign in (("L", 1), ("R", -1)):
        goal = empty("Fork goal." + side)
        for t in FRAMES[::KEY_STEP]:
            u = math.tau * (t - 1) / 64 + sign
            goal.location = rig.location + Vector((0.32 * sign + 0.08 * math.sin(u), 0,
                                                   0.54 + 0.09 * math.cos(u)))
            goal.keyframe_insert("location", frame=t)
        ik = rig.pose.bones["branch." + side].constraints.new("IK")
        ik.target = goal
        ik.chain_count = 2
        ik.use_stretch = False

    # Prove both constraints affect the shared joint before exporting.
    def stem_tip():
        return rig.evaluated_get(evaluate(9)).pose.bones["stem"].tail.copy()

    both = stem_tip()
    for side in ("L", "R"):
        ik = rig.pose.bones["branch." + side].constraints[0]
        ik.mute = True
        assert (stem_tip() - both).length > 0.01, side
        ik.mute = False


def build():
    """Create the complete synthetic scene from factory settings."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = FRAMES[0], FRAMES[-1]
    scene.timeline_markers.new("Bend and reach", frame=1)
    scene.timeline_markers.new("Full turn and scale", frame=TURN_START)
    for index, name in enumerate(RIGS):
        skin(armature(index, name), COLORS[index])
    fork()
    target = bpy.data.objects["Target"]
    animate(target)
    bend_channels(target)
    constrain(target)
    return target
