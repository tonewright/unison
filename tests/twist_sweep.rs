//! One-dimensional fixtures for the comparison with Overtone's along_limb.
//! Midpoint ties are intentional departures from its first-minimum rule.

use unison::{Bone, Matcher, Outcome, Reason, Rest, Skeleton, Twists};

fn joint(name: &str, x: f64) -> Bone {
    Bone {
        rest: Some(Rest {
            head: [x, 0., 0.],
            basis: None,
        }),
        ..Bone::named(name)
    }
}

#[test]
fn moving_a_twist_across_its_limb_is_independent_of_target_order() {
    // All coordinates are exact multiples of 1/128 m. The two midpoints
    // are at steps 16 and 48. A helper at step 16 must never compete.
    for side in [".L", ".R"] {
        let name = format!("forearm twist 1{side}");
        let mut targets = [
            joint(&format!("forearm{side}"), 0.),
            joint(&name, 0.25),
            joint(&format!("forearm twist 2{side}"), 0.5),
            joint("helper", 0.125),
        ];
        let source = Skeleton::new(
            (-10..=80)
                .map(|k| joint(&name, f64::from(k) / 128.))
                .collect(),
        )
        .unwrap();
        let count = targets.len();
        for rotation in 0..count {
            let target = Skeleton::new(targets.to_vec()).unwrap();
            let index = |original: usize| (original + count - rotation) % count;
            let mode = Twists::Nearest {
                same_name_within: 0.03,
            };
            let rows = Matcher::new(&target)
                .correspond(&source, &[], mode)
                .unwrap();
            for (step, result) in (-10..=80).zip(rows) {
                let reason = Reason::NearestOnLimb;
                let expected = match step {
                    16 | 48 => {
                        let left = usize::from(step == 48);
                        let mut candidates = vec![index(left), index(left + 1)];
                        candidates.sort_unstable();
                        Outcome::Ambiguous { candidates, reason }
                    }
                    // Within 3 cm of the namesake at step 32 on this 1/128 m grid.
                    29..=35 => Outcome::Matched {
                        target: index(1),
                        reason: Reason::NearbyTwist,
                    },
                    _ => {
                        let original = if step < 16 {
                            0
                        } else if step < 48 {
                            1
                        } else {
                            2
                        };
                        Outcome::Matched {
                            target: index(original),
                            reason,
                        }
                    }
                };
                assert_eq!(result, expected, "{side} step {step}, rotation {rotation}");
            }
            targets.rotate_left(1);
        }
    }
}
