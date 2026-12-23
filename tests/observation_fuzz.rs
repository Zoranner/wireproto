use wireproto::observe::{Captured, Completeness, Limits};
use wireproto::protocols::responses::observation;

const SEED: u64 = 0x9e37_79b9_7f4a_7c15;

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn fixed_seed_mutations_terminate_and_respect_their_limits() {
    let seeds: &[&[u8]] = &[
        br#"{"model":"gpt","metadata":{"key":"value"},"temperature":1.0}"#,
        br#"{"input":[{"type":"message","content":"text"}],"stream":true}"#,
    ];
    let alphabet = b"{}[],:\"\\0123456789eE+-truefalsnul \r\n\t";
    let mut state = SEED;

    for case in 0..2_000 {
        let seed = seeds[case % seeds.len()];
        let mut input = seed.to_vec();
        match next(&mut state) % 4 {
            0 => input.truncate((next(&mut state) as usize) % (input.len() + 1)),
            1 => {
                let at = (next(&mut state) as usize) % input.len();
                input[at] = alphabet[(next(&mut state) as usize) % alphabet.len()];
            }
            2 => {
                let at = (next(&mut state) as usize) % input.len();
                input.insert(at, alphabet[(next(&mut state) as usize) % alphabet.len()]);
            }
            _ => input.push(alphabet[(next(&mut state) as usize) % alphabet.len()]),
        }
        let captured = Captured::owned(input);
        let result = observation::request(
            &captured,
            Limits {
                max_bytes: 256,
                max_depth: 24,
                max_nodes: 256,
                max_findings: 16,
            },
        );
        assert!(result.report().findings().len() <= 16);
        assert!(matches!(
            result.report().completeness(),
            Completeness::Complete | Completeness::Limited(_)
        ));
    }
}
