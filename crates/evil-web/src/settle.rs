//! How every promise the page's files begin hands what it settled with to the application: kept
//! for the one handle that began it, if that handle still listens, and a frame asked for, since a
//! quiet page would otherwise draw no frame to find it in. Needing nothing but the standard
//! library, so the wasm tests compile this same file and hold it there.

/// Puts `answer` where its handle finds it and asks for a frame by `wake`, when `heard`; else drops
/// it and asks for nothing. Returns whether it was delivered.
pub fn deliver<Answer>(
    heard: bool,
    slot: &mut Option<Answer>,
    answer: Answer,
    wake: impl FnOnce(),
) -> bool {
    if !heard {
        return false;
    }
    *slot = Some(answer);
    wake();
    true
}
