//! A second Git source for the same math version would give distinct Rust types.

#[test]
fn downstream_and_unison_share_contour_math() {
    let identity: contour_math::Affine = unison::pose::Affine::IDENTITY;
    assert_eq!(identity, contour_math::Affine::IDENTITY);
}
