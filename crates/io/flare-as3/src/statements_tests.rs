#![allow(clippy::expect_used)]
use super::*;
use crate::{Movie, fixtures, outline::signature};

#[test]
fn malformed_stacks_unstructured_branches_and_long_bodies_fall_back_whole() {
    let input = fixtures::movie(swf::Compression::Zlib).expect("fixture");
    let mut abc = Movie::read(&input).expect("read").abc(0).expect("block");
    let index = abc.methods[1].body.expect("method body").0 as usize;
    for bytes in [
        vec![0x48],
        vec![0x26, 0x11, 0xfb, 0xff, 0xff, 0x47],
        vec![0x02; 16_385],
        vec![0xff],
    ] {
        abc.method_bodies[index].code = bytes;
        let names = Names::new(&abc);
        assert!(recover(&names, &signature(&names, 1)).is_none());
    }
}
