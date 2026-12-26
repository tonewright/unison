//! A second Git source for the same math version would give distinct Rust types.

#[test]
fn downstream_and_unison_share_contour_math() {
    let identity: contour_math::Affine = unison::pose::Affine::IDENTITY;
    assert_eq!(identity, contour_math::Affine::IDENTITY);
}

#[test]
fn downstream_can_apply_unison_transforms_with_contour_skin() {
    let transform = unison::pose::Affine {
        t: [0.25, 0.0, 0.0],
        ..unison::pose::Affine::IDENTITY
    };
    let point = [0.5, 0.0, 1.0];
    let result = contour_skin::posed(point, &[(0, 1.0)], |_| Some((transform.m, transform.t)));
    assert_eq!(result, transform.apply(point));
}
