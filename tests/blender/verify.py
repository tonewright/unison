"""Independent checks for solved motion, baked channels and world-space skin."""

import math
from collections import Counter

import bpy

from fixture import (
    BEND, ELBOW_PEAK, FRAMES, HOLDOUT, ORIGINAL, SCALE_MODES, SHORT_LOWER, SHORT_UPPER, TIMES, WHOLE,
    CYCLE_FRAMES, KEY_STEP, TURN_START, evaluate, reach_margin,
)
from skinning import Segments, Skin


HALF_CYCLE = CYCLE_FRAMES // 2
MID_BEND = FRAMES[0] + HALF_CYCLE
# Allow float roundoff in freshly solved transforms and whole-frame playback.
DIRECT_TOLERANCE = 2e-5
# Interpolated world-space points may deviate by up to half a millimetre.
SUBFRAME_LIMIT_M = 0.0005


class Errors:
    """Track the worst sample per metric and keep the offending bone or vertex."""

    def __init__(self):
        self.sample = None
        self.count = Counter()
        self.worst = {}

    def record(self, metric, error, joint, count=1):
        assert math.isfinite(error), (metric, self.sample, joint)
        self.count[metric] += count
        if metric not in self.worst or error > self.worst[metric][0]:
            self.worst[metric] = (error, self.sample, joint)

    def compare(self, metric, a, b, joint):
        errors = [abs(x - y) for ra, rb in zip(a, b) for x, y in zip(ra, rb)]
        assert all(map(math.isfinite, errors)), (metric, self.sample, joint)
        self.record(metric, max(errors), joint)

    def report(self, label):
        print(label)
        for metric, (worst, sample, joint) in self.worst.items():
            print(f"{metric}: {self.count[metric]} comparisons, maximum {worst:.8g} at {sample} {joint}")


def local_pose(rig, pb):
    return rig.convert_space(pose_bone=pb, matrix=pb.matrix, from_space="POSE", to_space="LOCAL")


def check_rotation(rig, pb):
    q = local_pose(rig, pb).to_quaternion()
    control = pb.constraints[0].target
    assert abs(q.dot(control.rotation_euler.to_quaternion())) > 0.99999
    assert abs(q.dot(pb.rotation_quaternion)) < 0.99


def check_controls(t, target, graph):
    """Prove that the fractional keys affect the evaluated pose after reopening."""
    hips = target.pose.bones["hips"]
    chest = target.pose.bones["chest"]
    expected = {1: 0, 12.5: 0.35, 25.5: 1}.get(t)
    if expected is not None:
        for pb in (hips, chest):
            constraint = pb.constraints[0]
            assert constraint.is_valid and abs(constraint.influence - expected) < 1e-6
    if t == 25.5:
        control = bpy.data.objects["Motion control"].evaluated_get(graph)
        translation = local_pose(target, hips).translation
        assert (translation - control.location).length < 1e-5
        assert (translation - hips.location).length > 0.05
        check_rotation(target, chest)
    if t in ELBOW_PEAK.values():
        for side, peak in ELBOW_PEAK.items():
            pb = target.pose.bones["forearm." + side]
            active = t == peak
            constraint = pb.constraints[0]
            assert constraint.is_valid and constraint.influence == float(active)
            assert (reach_margin(target.pose.bones, side) < 0) == active
            if active:
                check_rotation(target, pb)
    if t in (FRAMES[0], MID_BEND):
        hand = target.pose.bones["hand.L"]
        distance = (hand.head - hand.bone.head_local).length
        assert distance < 1e-5 if t == FRAMES[0] else distance > 0.2


def check_solution(errors, rig, row, target, turns):
    """Compare every fresh Rust solve with the animated target, even between bake keys."""
    size = turns["hips"].col[0].length
    bones = rig.data.bones

    def head(key):
        return row[key] @ bones[key].head_local

    for key, delta in row.items():
        rotation = delta.to_3x3()
        if key == "hair 2.1":
            errors.compare("strand roll removal", delta, row["head"], key)
        elif key == "hair 2.2":
            bend = turns["hair 1.1"].inverted() @ turns["hair 1.3"]
            errors.compare("strand bend", rotation, turns["head"] @ bend, key)
        elif "twist" in key:
            if rig.name != "Short":
                arm = turns["forearm." + key[-1]].to_quaternion()
                hand = turns["hand." + key[-1]].to_quaternion()
                errors.compare("half twist", rotation, arm.slerp(hand, 0.5).to_matrix() * size, key)
        else:
            base, dot, side = key.partition(".")
            other = target.pose.bones[ORIGINAL.get(base, base) + dot + side]
            if rig.name != "Short":
                errors.record("matched joint m", (head(key) - other.head).length, key)
                errors.compare("matched turn", rotation, turns[other.name], key)
            elif base == "wrist":
                shoulder, elbow = head("arm." + side), head("elbow." + side)
                wrist = head(key)
                errors.record("upper length m", abs((elbow - shoulder).length - SHORT_UPPER * size), key)
                errors.record("lower length m", abs((wrist - elbow).length - SHORT_LOWER * size), key)
                v = other.head - shoulder
                goal = shoulder + v.normalized() * min(v.length, (SHORT_UPPER + SHORT_LOWER) * size)
                errors.record("short wrist m", (goal - wrist).length, key)


def check_playback(errors, rig, row, previous, graph, bound, segments):
    """Compare Blender playback to Rust in armature space and after world placement."""
    world = rig.matrix_world
    x, y, _ = world.to_3x3().col
    # Require visible shear in the world axes, well above float noise.
    assert abs(x.normalized().dot(y.normalized())) > 0.02
    assert (world.determinant() < 0) == (rig.name == "Reach")
    for pb in rig.pose.bones:
        key = pb.name
        q = pb.rotation_quaternion
        if key in previous:
            assert q.dot(previous[key]) >= 0, (errors.sample, key)
        previous[key] = q.copy()
        delta = pb.matrix @ pb.bone.matrix_local.inverted()
        errors.compare("baked matrix", delta, row[key], key)
        errors.record("joint m", (pb.head - row[key] @ pb.bone.head_local).length, key)
    bound.check(errors, graph, world, row, segments)


def check_inheritance(graph, size):
    """Ensure alternative modes actually change the channels needed for the same pose."""
    direct = bpy.data.objects["Direct"].evaluated_get(graph).pose.bones
    for name in ("Reach", "Short"):
        rig = bpy.data.objects[name].evaluated_get(graph)
        bones = rig.pose.bones
        for key, mode in SCALE_MODES.items():
            assert bones[key].bone.inherit_scale == mode
            expected = size if mode in ("NONE", "NONE_LEGACY") else 1.0
            assert max(abs(x - expected) for x in bones[key].scale) < 2e-5
        assert not bones["elbow.R"].bone.use_inherit_rotation
        assert not bones["hips"].bone.use_local_location
        assert (bones["hips"].location - direct["hips"].location).length > 0.01
        if name == "Reach":
            q = bones["elbow.R"].rotation_quaternion
            assert abs(q.dot(direct["elbow.R"].rotation_quaternion)) < 0.95


def check_curves(rig, extra=0):
    """Check persisted key times independently of how the action was built."""
    animation = rig.animation_data
    strip = animation.action.layers[0].strips[0]
    curves = strip.channelbag(animation.action_slot).fcurves
    channels = 3 + 4 + 3  # Location, quaternion and scale.
    assert len(curves) == channels * len(rig.pose.bones) + extra
    times = {key.co.x for curve in curves for key in curve.keyframe_points}
    assert HOLDOUT.isdisjoint(times)
    assert any(not t.is_integer() for t in times)


def check_fork(graph, solved, playback, row, contacts):
    """Compare the live coupled solution to the Rust solve and the baked copy."""
    fork = bpy.data.objects["Fork"].evaluated_get(graph)
    follow = bpy.data.objects["Follow"].evaluated_get(graph)
    for pb in fork.pose.bones:
        copy = follow.pose.bones[pb.name]
        assert not copy.constraints
        if pb.name.startswith("branch."):
            ik = pb.constraints[0]
            assert ik.type == "IK" and ik.is_valid and not ik.mute and ik.chain_count == 2
        expected = row[pb.name] @ pb.bone.matrix_local
        solved.compare("shared stem solution", expected, pb.matrix, pb.name)
        playback.compare("shared stem action", copy.matrix, expected, pb.name)

    bridge = bpy.data.objects["Bridge"].evaluated_get(graph)
    solved.sample = playback.sample = (solved.sample[0], "Bridge")
    for pb in bridge.pose.bones:
        assert not pb.constraints
        expected = contacts[pb.name] @ pb.bone.matrix_local
        playback.compare("coupled action", pb.matrix, expected, pb.name)
        solved.record("coupled length m", abs(expected.col[1].to_3d().length - 1) * pb.bone.length, pb.name)
        if pb.name.startswith("tip."):
            goal = fork.pose.bones[pb.name].head
            solved.record("coupled contact m", (expected.translation - goal).length, pb.name)
            playback.record("coupled contact m", (pb.head - goal).length, pb.name)


def verify(predictions, follow, bridge):
    """Scrub backwards to exercise independent re-evaluation after loading."""
    times = []
    check_curves(bpy.data.objects["Follow"])
    check_curves(bpy.data.objects["Bridge"])
    for name in predictions:
        check_curves(bpy.data.objects[name], extra=3)
    solved, baked, refined, held = Errors(), Errors(), Errors(), Errors()
    bend = Segments(bpy.data.objects["Target"].pose.bones[BEND])
    bound = {n: Skin(bpy.data.objects[n + " skin"], bend.rest) for n in predictions}
    previous = {n: {} for n in predictions}
    carriers = {}
    for (t, fork_row), (stamp, contacts), *samples in zip(follow, bridge, *predictions.values(), strict=True):
        assert stamp == t
        assert not times or t < times[-1]
        assert all(stamp == t for stamp, _ in samples)
        times.append(t)
        rows = {name: row for name, (_, row) in zip(predictions, samples, strict=True)}
        graph = evaluate(t)
        target = bpy.data.objects["Target"].evaluated_get(graph)
        check_controls(t, target, graph)
        segments = bend.deltas(target.pose.bones[BEND], t)
        turns = {pb.name: (pb.matrix @ pb.bone.matrix_local.inverted()).to_3x3() for pb in target.pose.bones}
        if t in (TURN_START + HALF_CYCLE, FRAMES[-1] - HALF_CYCLE):
            assert turns["hips"][0][0] < -0.99
        if t == TURN_START + 2 * KEY_STEP:
            assert turns["hips"].col[0].length > 1.05
            check_inheritance(graph, turns["hips"].col[0].length)
        playback = held if t in HOLDOUT else refined
        if t in WHOLE:
            playback = baked
        solved.sample = playback.sample = (t, "Follow")
        check_fork(graph, solved, playback, fork_row, contacts)
        for name, row in rows.items():
            rig = bpy.data.objects[name].evaluated_get(graph)
            solved.sample = playback.sample = (t, name)
            if t == FRAMES[-1]:
                carriers[name] = rig.matrix_world.copy()
            elif t == MID_BEND:
                start = carriers[name]
                assert (rig.matrix_world.translation - start.translation).length > 0.05
                assert (rig.matrix_world.col[0] - start.col[0]).length > 0.03
            if name == "Reach":
                # Rounding at full extension can report Clamped. It must
                # never introduce a new bend into an already matched pose.
                for key, delta in row.items():
                    solved.compare("IK versus direct", delta, rows["Direct"][key], key)
            check_solution(solved, rig, row, target, turns)
            check_playback(playback, rig, row, previous[name], graph, bound[name], segments)

    assert set(TIMES) < set(times)
    report(bound, len(times), solved, baked, refined, held)


def report(bound, total, solved, baked, refined, held):
    """Check coverage independently of the size of the adaptive grid."""
    for name, skin in bound.items():
        for n, peak in skin.peaks.items():
            print(f"{name}: {n} influences, peak linear/volume separation {peak * 1000:.3f} mm")
            # Every mixed influence count must separate the two modes by over 1 mm.
            assert peak > 0.001, (name, n)
    # Independent counts catch missing bones even if both stages omit them.
    receiver_bones, shared_bones, bridge_bones = 19, 5, 7
    solved.report("solved")
    assert solved.count["coupled contact m"] == total * 2
    assert solved.count["shared stem solution"] == total * shared_bones
    assert solved.count["IK versus direct"] == total * receiver_bones
    assert solved.count["half twist"] == total * 4
    assert solved.count["strand bend"] == total * 3
    assert all(err <= DIRECT_TOLERANCE for err, _, _ in solved.worst.values()), solved.worst
    # Held-out midpoints interpolate between bake samples. Allow twice the
    # per-entry matrix error there while retaining the same position bound.
    for stats, label, count, position_limit, matrix_limit in (
        (baked, "whole frames", len(FRAMES), DIRECT_TOLERANCE, DIRECT_TOLERANCE),
        (refined, "bake subframes", total - len(FRAMES) - len(HOLDOUT), SUBFRAME_LIMIT_M, 0.001),
        (held, "held out", len(HOLDOUT), SUBFRAME_LIMIT_M, 0.002),
    ):
        stats.report(label)
        assert stats.count["coupled action"] == count * bridge_bones
        assert stats.count["coupled contact m"] == count * 2
        assert stats.worst["coupled action"][0] <= matrix_limit
        assert stats.count["shared stem action"] == count * shared_bones
        assert stats.count["baked matrix"] == count * len(bound) * receiver_bones
        vertices = sum(len(s.bind) for s in bound.values())
        assert stats.count["linear skin m"] == stats.count["volume skin m"] == count * vertices
        assert stats.worst["baked matrix"][0] <= matrix_limit
        assert stats.worst["shared stem action"][0] <= matrix_limit
        for metric in ("linear skin m", "volume skin m", "joint m", "coupled contact m"):
            assert stats.worst[metric][0] <= position_limit, stats.worst[metric]
