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

/// A call waiting on the stack, or running on top of it.
type Frame<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// The stack of calls of a [`run`], which its calls are given to make
/// calls of their own.
#[derive(Clone)]
pub(crate) struct Calls<'a>(Rc<RefCell<Vec<Frame<'a>>>>);

impl std::fmt::Debug for Calls<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Calls")
            .field(&self.0.borrow().len())
            .finish()
    }
}

impl<'a> Calls<'a> {
    /// Calls `callee` on top of the stack: the caller waits there until it
    /// returns, and is given what it returns.
    pub(crate) async fn call<T: 'a>(&self, callee: impl Future<Output = T> + 'a) -> T {
        let slot = Rc::new(Cell::new(None));
        let out = Rc::clone(&slot);
        self.0
            .borrow_mut()
            .push(Box::pin(async move { out.set(Some(callee.await)) }));
        std::future::poll_fn(|_| slot.take().map_or(Poll::Pending, Poll::Ready)).await
    }
}

/// Runs `start`, given the stack its calls go on, to its end.
pub(crate) fn run<'a, T: 'a, F: Future<Output = T> + 'a>(start: impl FnOnce(Calls<'a>) -> F) -> T {
    let calls = Calls(Rc::new(RefCell::new(Vec::new())));
    let slot = Rc::new(Cell::new(None));
    let out = Rc::clone(&slot);
    let first = start(calls.clone());
    calls
        .0
        .borrow_mut()
        .push(Box::pin(async move { out.set(Some(first.await)) }));
    // The frames hold the stack (to call), so it would hold itself if a
    // panic left frames on it.
    struct Clear<'b, 'a>(&'b Calls<'a>);
    impl Drop for Clear<'_, '_> {
        fn drop(&mut self) {
            let frames = std::mem::take(&mut *self.0.0.borrow_mut());
            drop(frames);
        }
    }
    let _clear = Clear(&calls);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        let Some(mut top) = calls.0.borrow_mut().pop() else {
            break;
        };
        let under = calls.0.borrow().len();
        if top.as_mut().poll(&mut cx).is_pending() {
            // It called: the callee is on top, and it waits under it.
            let mut frames = calls.0.borrow_mut();
            assert!(frames.len() > under, "a call waits only on its callee");
            frames.insert(under, top);
        }
    }
    slot.take().expect("the first call returned")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depth<'a>(calls: Calls<'a>, n: u32) -> Pin<Box<dyn Future<Output = u32> + 'a>> {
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
        let thread = std::thread::Builder::new()
            .stack_size(64 << 10)
            .spawn(|| run(|calls| depth(calls, 1_000_000)))
            .unwrap();
        assert_eq!(thread.join().unwrap(), 1_000_000);
    }
}

/// TEMPORARY while converting.
pub(crate) fn grown<R>(step: impl FnOnce() -> R) -> R {
    step()
}
