"""Independent checks for solved motion, baked channels and world-space skin."""

import math
from collections import Counter

import bpy
import numpy as np

from fixture import (
    ELBOW_PEAK, FRAMES, HOLDOUT, ORIGINAL, SCALE_MODES, SHORT_LOWER, SHORT_UPPER, TIMES,
    evaluate, reach_margin, vertices,
)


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
    if t == 1 or t == 25:
        hand = target.pose.bones["hand.L"]
        distance = (hand.head - hand.bone.head_local).length
        assert distance < 1e-5 if t == 1 else distance > 0.2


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


def positions(mesh):
    """Read the entire coordinate buffer in one Blender API call."""
    xyz = np.empty((len(mesh.data.vertices), 3), dtype=np.float32)
    mesh.data.vertices.foreach_get("co", xyz.ravel())
    return np.column_stack((xyz, np.ones(len(xyz))))


class Skin:
    """Small dense linear-blend reference for the fixture's mixed vertex groups."""

    def __init__(self, mesh):
        self.mesh = mesh
        assert mesh.matrix_local.translation.length > 0.1
        self.bind = positions(mesh) @ np.asarray(mesh.matrix_local).T
        self.groups = tuple(g.name for g in mesh.vertex_groups)
        indices = {name: i for i, name in enumerate(self.groups)}
        self.weights = np.zeros((len(self.bind), len(self.groups)))
        for i, row in enumerate(vertices(mesh)):
            for name, weight in row:
                self.weights[i, indices[name]] = weight
        assert np.allclose(self.weights.sum(axis=1), 1.0)

    def check(self, errors, graph, world, row):
        # Blend the transforms, then apply each vertex's weighted matrix.
        deltas = np.array([row[key] for key in self.groups])
        blended = self.weights @ deltas.reshape(len(deltas), 16)
        posed = (blended.reshape(-1, 4, 4) @ self.bind[..., None]).squeeze(-1)
        expected = posed @ np.asarray(world).T
        mesh = self.mesh.evaluated_get(graph)
        actual = positions(mesh) @ np.asarray(mesh.matrix_world).T
        assert actual.shape == expected.shape
        distances = np.linalg.norm(actual - expected, axis=1)
        worst = distances.argmax()
        errors.record("world skin m", distances[worst], worst, len(distances))


def check_playback(errors, rig, row, previous, graph, bound):
    """Compare Blender playback to Rust in armature space and after world placement."""
    world = rig.matrix_world
    x, y, _ = world.to_3x3().col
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
    bound.check(errors, graph, world, row)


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


def check_curves(rig):
    """Check persisted key times independently of how the action was built."""
    animation = rig.animation_data
    strip = animation.action.layers[0].strips[0]
    curves = strip.channelbag(animation.action_slot).fcurves
    assert len(curves) == 10 * len(rig.pose.bones)
    times = {key.co.x for curve in curves for key in curve.keyframe_points}
    assert HOLDOUT.isdisjoint(times)
    assert any(not t.is_integer() for t in times)


def verify(predictions):
    """Scrub backwards to exercise independent re-evaluation after loading."""
    times = sorted(predictions["Direct"])
    assert len(times) > len(TIMES)
    for name, result in predictions.items():
        assert sorted(result) == times
        check_curves(bpy.data.objects[name])
    solved, baked, refined, held = Errors(), Errors(), Errors(), Errors()
    bound = {n: Skin(bpy.data.objects[n + " skin"]) for n in predictions}
    previous = {n: {} for n in predictions}
    carriers = {}
    for t in reversed(times):
        graph = evaluate(t)
        target = bpy.data.objects["Target"].evaluated_get(graph)
        check_controls(t, target, graph)
        turns = {pb.name: (pb.matrix @ pb.bone.matrix_local.inverted()).to_3x3() for pb in target.pose.bones}
        if t == 73:
            assert turns["hips"][0][0] < -0.99
        if t == 65:
            assert turns["hips"].col[0].length > 1.05
            check_inheritance(graph, turns["hips"].col[0].length)
        playback = held if t in HOLDOUT else refined
        if t in FRAMES:
            playback = baked
        for name, result in predictions.items():
            rig = bpy.data.objects[name].evaluated_get(graph)
            solved.sample = playback.sample = (t, name)
            if t == FRAMES[-1]:
                carriers[name] = rig.matrix_world.copy()
            elif t == 25:
                start = carriers[name]
                assert (rig.matrix_world.translation - start.translation).length > 0.05
                assert (rig.matrix_world.col[0] - start.col[0]).length > 0.03
            if name == "Reach":
                # Rounding at full extension can report Clamped. It must
                # never introduce a new bend into an already matched pose.
                for key, delta in result[t].items():
                    solved.compare("IK versus direct", delta, predictions["Direct"][t][key], key)
            check_solution(solved, rig, result[t], target, turns)
            check_playback(playback, rig, result[t], previous[name], graph, bound[name])

    solved.report("solved")
    assert solved.count["IK versus direct"] == len(times) * 19
    assert solved.count["half twist"] == len(times) * 4
    assert solved.count["strand bend"] == len(times) * 3
    assert all(err <= 2e-5 for err, _, _ in solved.worst.values()), solved.worst
    for stats, label, count, position_limit, matrix_limit in (
        (baked, "whole frames", len(FRAMES), 2e-5, 2e-5),
        (refined, "bake subframes", len(times) - len(FRAMES) - len(HOLDOUT), 0.0005, 0.001),
        (held, "held out", len(HOLDOUT), 0.001, 0.003),
    ):
        stats.report(label)
        assert stats.count["baked matrix"] == count * len(predictions) * 19
        assert stats.count["world skin m"] == stats.count["baked matrix"] * 16
        assert stats.worst["baked matrix"][0] <= matrix_limit
        for metric in ("world skin m", "joint m"):
            assert stats.worst[metric][0] <= position_limit, stats.worst[metric]
