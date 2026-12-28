"""Independent linear and dual-quaternion references for the synthetic armatures."""

import bpy
import numpy as np

from fixture import BEND, FRAMES, KEY_STEP, RING_SIZE, SEGMENTS, vertices


def positions(mesh):
    """Read the entire coordinate buffer in one Blender API call."""
    xyz = np.empty((len(mesh.data.vertices), 3), dtype=np.float32)
    mesh.data.vertices.foreach_get("co", xyz.ravel())
    return np.column_stack((xyz, np.ones(len(xyz))))


def dual_part(real, translation):
    """Return the dual part 0.5 * (0, translation) * real, scalar first."""
    scalar = -(translation * real[:, 1:]).sum(axis=1)
    vector = real[:, :1] * translation + np.cross(translation, real[:, 1:])
    return 0.5 * np.column_stack((scalar, vector))


def translation_from_dual(q, d):
    """Extract the vector part of 2 * d * conjugate(q)."""
    return 2 * (q[:, :1] * d[:, 1:] - d[:, :1] * q[:, 1:] + np.cross(q[:, 1:], d[:, 1:]))


def split_segments(weights, bind, bone, counts):
    """Distribute the final group between neighboring joints on the rest Y axis."""
    assert bone.bbone_segments == SEGMENTS and bone.bbone_mapping_mode == "STRAIGHT"
    local = bind @ np.asarray(bone.matrix_local.inverted()).T
    along = np.clip(local[:, 1] / bone.length * SEGMENTS, 0, SEGMENTS)
    factors = np.maximum(0, 1 - abs(along[:, None] - np.arange(SEGMENTS + 1)))
    # Suppress float noise at joint boundaries on the synthetic rings.
    split = weights[:, -1:] * np.round(factors, 5)
    assert ((counts == 3) & (np.count_nonzero(split, axis=1) == 2)).sum() == RING_SIZE
    return np.column_stack((weights[:, :-1], split))


class Segments:
    """Map the animated target's segment joints back to the common rest frame."""

    def __init__(self, bone):
        self.rest = bone.bone.matrix_local.copy()
        inverse = self.rest.inverted()
        self.bind = [bone.bbone_segment_matrix(i, rest=True).inverted() @ inverse
                     for i in range(SEGMENTS + 1)]

    def deltas(self, bone, t):
        joints = [bone.bbone_segment_matrix(i, rest=False) for i in range(SEGMENTS + 1)]
        # At the first key after rest, the central joint must bend by over 1 cm.
        if t == FRAMES[0] + KEY_STEP:
            middle = joints[SEGMENTS // 2].translation
            assert np.hypot(middle.x, middle.z) > 0.01
        return [self.rest @ joint @ bind for joint, bind in zip(joints, self.bind, strict=True)]


class Skin:
    """Compare two modifiers on the same weights and local bind coordinates."""

    def __init__(self, mesh, rest):
        # The second object exists only in this verification process.
        other = mesh.copy()
        bpy.context.collection.objects.link(other)
        volume = mesh.modifiers["Skin"].use_deform_preserve_volume
        assert volume == (mesh.parent.name in ("Reach", "Short"))
        other.modifiers["Skin"].use_deform_preserve_volume = not volume
        self.linear, self.volume = (other, mesh) if volume else (mesh, other)
        assert mesh.matrix_local.translation.length > 0.1
        self.bind = positions(mesh) @ np.asarray(mesh.matrix_local).T
        self.groups = tuple(g.name for g in mesh.vertex_groups if g.name != BEND)
        indices = {name: i for i, name in enumerate((*self.groups, BEND))}
        weights = np.zeros((len(self.bind), len(indices)))
        for i, row in enumerate(vertices(mesh)):
            for name, weight in row:
                weights[i, indices[name]] = weight
        assert np.allclose(weights.sum(axis=1), 1.0)
        counts = np.count_nonzero(weights, axis=1)
        assert set(counts) == {1, 2, 3, 4}
        assert (counts == 3).sum() == 6 * RING_SIZE
        assert (counts == 4).sum() == 4 * RING_SIZE
        bone = mesh.parent.data.bones[BEND]
        assert bone.matrix_local == rest
        weights = split_segments(weights, self.bind, bone, counts)
        assert np.allclose(weights.sum(axis=1), 1.0)
        # All eight vertices on each ring share a blend.
        self.weights, ids = np.unique(weights, axis=0, return_inverse=True)
        self.ids = ids.ravel()
        self.reference = self.weights.argmax(axis=1)
        self.mixed = (weights > 0).sum(axis=1) > 1
        assert self.mixed.any() and not self.mixed.all()
        self.masks = {n: counts == n for n in (2, 3, 4)}
        self.peaks = dict.fromkeys(self.masks, 0.0)

    def nonlinear(self, matrices, deltas):
        """All fixture bones share one positive scale in armature space."""
        real = np.array([m.to_quaternion() for m in matrices])
        dual = dual_part(real, deltas[:, :3, 3])
        scales = np.linalg.norm(deltas[:, :3, :3], axis=1)
        # Allow single-precision noise when comparing the extracted scales.
        assert np.ptp(scales) < 1e-6

        # A quaternion and its negative encode the same turn. Align the
        # influences before normalizing their weighted sum.
        signed = np.where(real[self.reference] @ real.T < 0, -self.weights, self.weights)
        q = signed @ real
        length = np.linalg.norm(q, axis=1, keepdims=True)
        q /= length
        d = (signed @ dual) / length
        offset = translation_from_dual(q, d)
        v = scales.mean() * self.bind[:, :3]
        w, axis = q[self.ids, :1], q[self.ids, 1:]
        rotated = v + 2 * np.cross(axis, np.cross(axis, v) + w * v)
        return np.column_stack((rotated + offset[self.ids], self.bind[:, 3]))

    def check(self, errors, graph, world, row, segments):
        matrices = [row[key] for key in self.groups]
        matrices.extend(row[BEND] @ delta for delta in segments)
        deltas = np.array(matrices)
        blended = (self.weights @ deltas.reshape(-1, 16)).reshape(-1, 4, 4)
        linear = (blended[self.ids] @ self.bind[..., None]).squeeze(-1)
        volume = self.nonlinear(matrices, deltas)
        measured = []
        to_world = np.asarray(world).T
        for label, obj, posed in (("linear", self.linear, linear), ("volume", self.volume, volume)):
            mesh = obj.evaluated_get(graph)
            actual = positions(mesh) @ np.asarray(mesh.matrix_world).T
            measured.append(actual)
            expected = posed @ to_world
            assert actual.shape == expected.shape
            distances = np.linalg.norm(actual - expected, axis=1)
            worst = distances.argmax()
            errors.record(label + " skin m", distances[worst], worst, len(distances))

        # Detect a disabled modifier or two copies accidentally using the
        # same mode. A single influence should yield identical deformation.
        difference = np.linalg.norm(measured[1] - measured[0], axis=1)
        assert difference[~self.mixed].max() < 2e-5, errors.sample
        for n, mask in self.masks.items():
            self.peaks[n] = max(self.peaks[n], difference[mask].max())
