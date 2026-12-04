//! What the gate's worker does with the requests only the gate makes.

use crate::wire::{Answer, Failure, FailureStage, GateRequest};

pub fn answer(request: GateRequest) -> Answer {
    match request {
        GateRequest::Panic { message } => panic!("{message}"),
        GateRequest::ExhaustMemory => exhaust_memory(),
        GateRequest::FillMemory => fill_memory(),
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

/// Takes memory a mebibyte at a time, writing every page of each so the machine holds it, until
/// an allocation is refused; then says how far it got. Refused with `try_reserve`, so the worker
/// lives to answer and its memory is as full as it was let be when it does.
fn fill_memory() -> Answer {
    const MEBIBYTE: usize = 1 << 20;
    const PAGE: usize = 4096;
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    loop {
        let mut block = Vec::new();
        if block.try_reserve_exact(MEBIBYTE).is_err() || blocks.try_reserve(1).is_err() {
            break;
        }
        block.resize(MEBIBYTE, 0);
        for page in block.chunks_mut(PAGE) {
            page[0] = 1;
        }
        blocks.push(std::hint::black_box(block));
    }
    Answer::Failed(Failure {
        stage: FailureStage::Render,
        message: format!(
            "the worker filled {} MiB before an allocation was refused",
            blocks.len()
        ),
        cancelled: false,
    })
}
