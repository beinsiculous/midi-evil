//! What the gate's worker does with the requests only the gate makes.

use crate::wire::{Answer, Failure, FailureStage, GateRequest};

pub fn answer(request: GateRequest) -> Answer {
    match request {
        GateRequest::Panic { message } => panic!("{message}"),
        GateRequest::ExhaustMemory => exhaust_memory(),
        // The script holds such a request back before it says it has started; one that reaches
        // the work is answered rather than ignored.
        GateRequest::NeverStart => Answer::Failed(Failure {
            stage: FailureStage::Render,
            message: "the request to never start was started".to_owned(),
            cancelled: false,
        }),
    }
}

/// Holds ever more memory, in blocks a quarter of a gibibyte each, until the allocator is
/// refused and the module stops as a render that runs out of memory stops. One block over two
/// gibibytes would be refused as an overflow before any memory was asked for. The blocks are
/// reserved and never written, so the machine's own memory is barely touched.
fn exhaust_memory() -> Answer {
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    loop {
        blocks.push(Vec::with_capacity(256 << 20));
        std::hint::black_box(&blocks);
    }
}
