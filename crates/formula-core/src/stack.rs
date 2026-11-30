//! Room for a formula's nesting: deep recursion on a stack on the heap.
//!
//! Parsing and layout go one call deeper per level of nesting. A call
//! that goes deeper is a [`Calls::call`]: it does not run inside its
//! caller's frame but as a frame of its own on an explicit stack, a
//! `Vec` on the heap, and its caller waits. Each such function is an
//! `async fn`, so that the compiler makes its frame (its locals and where
//! it is) a value that can wait there, and [`run`] runs the frame on top
//! of the stack until it returns, then the one under it, so that the
//! machine's stack is as deep as one frame however deep the formula is.
//! (Growing the machine's stack instead, as `stacker` does, cannot be
//! done in WebAssembly: there the engine keeps the frames on a stack of
//! its own.)
//!
//! As on the machine's stack, a callee may borrow from its caller's frame
//! (a node the caller made, the caller's arguments): the caller waits,
//! pinned in its box under the callee, until the callee has returned.
//!
//! The parser's [`MAX_DEPTH`](crate::tex::parse_options::MAX_DEPTH) still
//! bounds nesting: a formula too deep is the same error everywhere, and
//! the memory it takes stays bounded. Walks over a tree that are not
//! parsing or layout keep their own stack of nodes in a loop, and dropping
//! an AST does not recurse at all (`Node`'s `Drop`).

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// A call waiting on the stack, or running on top of it. What it borrows
/// is erased from its type ([`Calls::call`] says why it outlives it).
type Frame = Pin<Box<dyn Future<Output = ()>>>;

/// The stack of calls of a [`run`], which its calls are given to make
/// calls of their own.
#[derive(Clone)]
pub(crate) struct Calls(Rc<RefCell<Vec<Frame>>>);

impl std::fmt::Debug for Calls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Calls")
            .field(&self.0.borrow().len())
            .finish()
    }
}

/// What a callee gives its caller, and whether its frame is gone: in the
/// caller's frame, which waits pinned until the callee's is gone.
struct Slot<T> {
    out: Cell<Option<T>>,
    gone: Cell<bool>,
}

/// Where a callee's frame puts what it returns ([`Calls::call_with`]):
/// held by the frame, which it tells, when it is dropped, that it is gone.
pub(crate) struct Out<T>(*const Slot<T>);

impl<T> Out<T> {
    /// Returns `out` to the caller.
    pub(crate) fn set(self, out: T) {
        // SAFETY: the caller's slot outlives the frame that holds this
        // (`Calls::call_with`).
        unsafe { (*self.0).out.set(Some(out)) }
    }
}

impl<T> Drop for Out<T> {
    fn drop(&mut self) {
        // SAFETY: as in `set`.
        unsafe { (*self.0).gone.set(true) }
    }
}

/// Held by a caller while its callee is on the stack: the caller must not
/// let go of the call before the callee is done or dropped, as the callee
/// may borrow from the caller's frame, and returns to its slot.
struct Waiting<'s, T>(&'s Slot<T>);

impl<T> Drop for Waiting<'_, T> {
    fn drop(&mut self) {
        if !self.0.gone.get() {
            // Only a caller that polls a call and then drops it, rather
            // than waiting for it (which nothing here does), gets here.
            std::process::abort();
        }
    }
}

impl Calls {
    /// An empty stack.
    pub(crate) fn new() -> Calls {
        Calls(Rc::new(RefCell::new(Vec::new())))
    }

    /// Calls `callee` on top of the stack: the caller waits there until it
    /// returns, and is given what it returns.
    pub(crate) async fn call<T>(&self, callee: impl Future<Output = T>) -> T {
        self.call_with(|out| {
            Box::pin(async move {
                out.set(callee.await);
            })
        })
        .await
    }

    /// [`Calls::call`] of the frame `frame` makes, which returns what the
    /// callee returns through the [`Out`] it is given (and holds it until
    /// it is done): a callee that is boxed anyway (one of a node's
    /// layouts) is then boxed once.
    pub(crate) async fn call_with<'f, T>(
        &self,
        frame: impl FnOnce(Out<T>) -> Pin<Box<dyn Future<Output = ()> + 'f>>,
    ) -> T {
        let slot = Slot {
            out: Cell::new(None),
            gone: Cell::new(false),
        };
        let frame = frame(Out(&slot));
        // SAFETY: only the lifetime changes. The frame borrows what the
        // caller's frame borrows or holds, its slot too, and it is polled
        // and dropped only while that is alive: [`Calls::run`] polls the
        // top frame, so the callee runs while the caller waits under it,
        // pinned, and the caller waits (the code below) until the callee
        // is done or dropped (`Waiting`). The frames are dropped from the
        // top down (`run`'s `Clear`), each before the frames under it, and
        // every frame before `run` returns, before what it borrows from
        // outside `run` is gone.
        let frame: Frame =
            unsafe { std::mem::transmute::<Pin<Box<dyn Future<Output = ()> + 'f>>, Frame>(frame) };
        self.0.borrow_mut().push(frame);
        let waiting = Waiting(&slot);
        std::future::poll_fn(|_| waiting.0.out.take().map_or(Poll::Pending, Poll::Ready)).await
    }

    /// Runs `start` to its end, its calls on this stack (above the frames
    /// on it, if a call runs something to its end in turn).
    pub(crate) fn run<T>(&self, start: impl Future<Output = T>) -> T {
        let base = self.0.borrow().len();
        // A frame borrows from the ones under it, so after a panic they
        // are dropped from the top down; and they hold the stack (to call),
        // which would hold itself if they were left on it.
        struct Clear<'b>(&'b Calls, usize);
        impl Drop for Clear<'_> {
            fn drop(&mut self) {
                loop {
                    let mut frames = self.0.0.borrow_mut();
                    if frames.len() <= self.1 {
                        break;
                    }
                    let top = frames.pop();
                    drop(frames);
                    drop(top);
                }
            }
        }
        let mut start = std::pin::pin!(start);
        let _clear = Clear(self, base);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(out) = start.as_mut().poll(&mut cx) {
                return out;
            }
            // It called: run the stack until the call has returned.
            assert!(
                self.0.borrow().len() > base,
                "a call waits only on its callee"
            );
            loop {
                let top = {
                    let mut frames = self.0.borrow_mut();
                    if frames.len() <= base {
                        break;
                    }
                    frames.pop()
                };
                let Some(mut top) = top else { break };
                let under = self.0.borrow().len();
                if top.as_mut().poll(&mut cx).is_pending() {
                    // It called: the callee is on top, and it waits under it.
                    let mut frames = self.0.borrow_mut();
                    assert!(frames.len() > under, "a call waits only on its callee");
                    frames.insert(under, top);
                }
            }
        }
    }
}

/// Runs `start`, given a stack for its calls, to its end.
pub(crate) fn run<T, F: Future<Output = T>>(start: impl FnOnce(Calls) -> F) -> T {
    let calls = Calls::new();
    calls.run(start(calls.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depth(calls: Calls, n: u32) -> Pin<Box<dyn Future<Output = u32>>> {
        Box::pin(async move {
            if n == 0 {
                return 0;
            }
            let inner = calls.clone();
            1 + calls.call(depth(inner, n - 1)).await
        })
    }

    #[test]
    fn calls_go_deep_on_a_small_stack() {
        let n = if cfg!(miri) { 1_000 } else { 1_000_000 };
        let thread = std::thread::Builder::new()
            .stack_size(64 << 10)
            .spawn(move || run(|calls| depth(calls, n)))
            .unwrap();
        assert_eq!(thread.join().unwrap(), n);
    }

    /// A callee borrows from its caller's frame, as a layout borrows a node
    /// its caller made.
    fn sum<'a>(calls: &'a Calls, values: &'a [u32]) -> Pin<Box<dyn Future<Output = u32> + 'a>> {
        Box::pin(async move {
            match values {
                [] => 0,
                [first, rest @ ..] => {
                    let rest: Vec<u32> = rest.to_vec();
                    first + calls.call(sum(calls, &rest)).await
                }
            }
        })
    }

    #[test]
    fn callees_borrow_from_their_callers() {
        let values: Vec<u32> = (1..=100).collect();
        assert_eq!(run(|calls| async move { sum(&calls, &values).await }), 5050);
    }

    #[test]
    fn a_panic_drops_the_frames_from_the_top() {
        fn fail<'a>(calls: &'a Calls, here: &'a [u32]) -> Pin<Box<dyn Future<Output = u32> + 'a>> {
            Box::pin(async move {
                if here.is_empty() {
                    panic!("deep enough");
                }
                let below: Vec<u32> = here[1..].to_vec();
                calls.call(fail(calls, &below)).await + here[0]
            })
        }
        let values: Vec<u32> = (1..=100).collect();
        let result =
            std::panic::catch_unwind(|| run(|calls| async move { fail(&calls, &values).await }));
        assert!(result.is_err());
    }
}
