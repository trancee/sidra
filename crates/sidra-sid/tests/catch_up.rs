use proptest::prelude::*;
use sidra_sid::{Model, Sid};

#[derive(Clone, Debug)]
enum Op {
    Write(u8, u8),
    Clock(u32),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0u8..0x20, any::<u8>()).prop_map(|(reg, value)| Op::Write(reg, value)),
        (0u32..0x400).prop_map(Op::Clock),
    ]
}

/// Every voice's waveform and envelope, and every read-only register (POTX, POTY, OSC3, ENV3).
fn outputs(sid: &mut Sid) -> [u16; 10] {
    [
        sid.waveform(0),
        sid.waveform(1),
        sid.waveform(2),
        u16::from(sid.envelope(0)),
        u16::from(sid.envelope(1)),
        u16::from(sid.envelope(2)),
        u16::from(sid.read(0x19)),
        u16::from(sid.read(0x1A)),
        u16::from(sid.read(0x1B)),
        u16::from(sid.read(0x1C)),
    ]
}

proptest! {
    #[test]
    fn catch_up_clocking_matches_ticking_every_cycle(
        model in prop_oneof![Just(Model::Mos6581), Just(Model::Mos8580)],
        ops in prop::collection::vec(op(), 1..64),
    ) {
        let (mut bulk, mut ticked) = (Sid::new(model), Sid::new(model));
        for op in ops {
            match op {
                Op::Write(reg, value) => {
                    bulk.write(reg, value);
                    ticked.write(reg, value);
                }
                Op::Clock(cycles) => {
                    bulk.clock(cycles);
                    (0..cycles).for_each(|_| ticked.clock(1));
                }
            }
            prop_assert_eq!(outputs(&mut bulk), outputs(&mut ticked));
        }
    }
}
