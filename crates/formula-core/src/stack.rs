//! Room for a formula's nesting: deep recursion on a stack on the heap.
//!
//! Parsing and layout go one call deeper per level of nesting. A call
//! that goes deeper is a [`Calls::call_with`]: it does not run inside its
//! caller's frame but as a frame of its own on an explicit stack, on the
//! heap, and its caller waits. Each such function is an `async fn`, so
//! that the compiler makes its frame (its locals and where it is) a value
//! that can wait there, and [`run`] runs the frame on top of the stack
//! until it returns, then the one under it, so that the machine's stack
//! is as deep as one frame however deep the formula is. (Growing the
//! machine's stack instead, as `stacker` does, cannot be done in
//! WebAssembly: there the engine keeps the frames on a stack of its own.)
//!
//! The frames are made in place in memory the stack keeps from call to
//! call ([`Arena`]): a call costs no allocation once the stack has been as
//! deep, as on the machine's stack.
//!
//! As on the machine's stack, a callee may borrow from its caller's frame
//! (a node the caller made, the caller's arguments): the caller waits,
//! pinned in its place under the callee, until the callee has returned.
//!
//! Explicit nesting limits (`MAX_NESTING`, `MAX_COMPOSE_DEPTH`) still bound
//! recursion depth: a formula too deep fails cleanly everywhere, and memory
//! stays bounded. Tree walks outside lowering and composition maintain their
//! own explicit worklists, and dropping [`CstNode`](crate::CstNode),
//! [`SemanticNode`](crate::SemanticNode), or [`Frame`](crate::Frame) is
//! iterative and never recurses on the machine stack.

use std::alloc::Layout;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::marker::{PhantomData, PhantomPinned};
use std::mem::MaybeUninit;
use std::pin::Pin;
use std::ptr::NonNull;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// What the stack keeps of a frame, made in the arena just before its
/// future: the future, where the memory was before the frame was made,
/// and the frame under it once it is on the stack.
struct Header {
    /// The future, borrowing for as long as its frame is on the stack
    /// (see [`Call`]'s `poll`), in the arena right after the header.
    future: NonNull<dyn Future<Output = ()>>,
    mark: Mark,
    below: Option<NonNull<Header>>,
}

/// A frame as it is made in the arena.
#[repr(C)]
struct Made<F> {
    header: Header,
    future: F,
}

/// A call's frame, made in the stack's memory ([`Calls::frame`]), for
/// [`Calls::call_with`] to call: it borrows for `'f`.
pub(crate) struct Frame<'f> {
    header: NonNull<Header>,
    arena: NonNull<Arena>,
    _borrows: PhantomData<&'f ()>,
}

impl Drop for Frame<'_> {
    /// A frame never called (on the stack, frames are dropped by
    /// [`Stack::pop`]).
    fn drop(&mut self) {
        // SAFETY: the frame owns its header and future, made in the
        // arena, the last memory made there (it is called, or dropped,
        // right after it is made).
        unsafe {
            let header = self.header.as_ptr();
            std::ptr::drop_in_place((*header).future.as_ptr());
            self.arena.as_ref().free((*header).mark);
        }
    }
}

/// Where the stack's memory is: the chunk, and the offset in it.
#[derive(Clone, Copy)]
struct Mark(usize, usize);

/// The stack's memory: chunks, the frames made in them one after another
/// and taken back from the last down. The first chunk is on the machine's
/// stack, lent by the [`Calls::run`] the frames are made in; the next,
/// which a formula nested deeper needs, on the heap, kept once made.
struct Arena {
    /// The first chunk (its start and size), lent while a run runs.
    first: Cell<(*mut u8, usize)>,
    /// The chunks after the first.
    chunks: RefCell<Vec<(NonNull<u8>, usize)>>,
    at: Cell<Mark>,
    /// The chunk `at` is in (its start and size).
    here: Cell<(*mut u8, usize)>,
}

/// The first chunk, on the machine's stack.
#[repr(C, align(16))]
struct First([u8; FIRST]);

/// The first chunk's size: as much as most formulas take.
const FIRST: usize = 8 << 10;

/// The size of the first chunk on the heap; each next is twice the one
/// before.
const CHUNK: usize = 16 << 10;

/// The alignment of the chunks: of any frame.
const ALIGN: usize = 16;

impl Arena {
    /// Chunk `n`'s start and size.
    fn chunk(&self, n: usize) -> Option<(*mut u8, usize)> {
        match n {
            0 => Some(self.first.get()),
            n => (self.chunks.borrow())
                .get(n - 1)
                .map(|&(start, size)| (start.as_ptr(), size)),
        }
    }

    /// Room for `layout` (aligned at most as a chunk is) after the frames
    /// made, and where the memory was.
    #[inline(always)]
    fn alloc(&self, layout: Layout) -> (NonNull<u8>, Mark) {
        let mark = self.at.get();
        let (start, size) = self.here.get();
        let at = mark.1.next_multiple_of(layout.align());
        if at + layout.size() <= size {
            self.at.set(Mark(mark.0, at + layout.size()));
            // SAFETY: `at` is in the chunk, which is not null (its size
            // is not zero).
            return (unsafe { NonNull::new_unchecked(start.add(at)) }, mark);
        }
        self.alloc_next(layout, mark)
    }

    /// [`Arena::alloc`] in the next chunk with room, made if need be.
    #[cold]
    #[inline(never)]
    fn alloc_next(&self, layout: Layout, mark: Mark) -> (NonNull<u8>, Mark) {
        let mut n = mark.0 + 1;
        loop {
            if let Some((start, size)) = self.chunk(n) {
                if layout.size() <= size {
                    self.at.set(Mark(n, layout.size()));
                    self.here.set((start, size));
                    // SAFETY: a chunk on the heap is not null.
                    return (unsafe { NonNull::new_unchecked(start) }, mark);
                }
                n += 1;
                continue;
            }
            let mut chunks = self.chunks.borrow_mut();
            let size = chunks
                .last()
                .map_or(CHUNK, |&(_, size)| size * 2)
                .max(layout.size().next_multiple_of(ALIGN));
            let chunk = Layout::from_size_align(size, ALIGN).expect("a chunk's layout");
            // SAFETY: the size is not zero.
            let start = NonNull::new(unsafe { std::alloc::alloc(chunk) })
                .unwrap_or_else(|| std::alloc::handle_alloc_error(chunk));
            chunks.push((start, size));
        }
    }

    /// Takes back the memory made after `mark`.
    #[inline(always)]
    fn free(&self, mark: Mark) {
        if mark.0 != self.at.get().0 {
            self.here.set(self.chunk(mark.0).expect("a chunk made"));
        }
        self.at.set(mark);
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        for &(start, size) in self.chunks.get_mut().iter() {
            let layout = Layout::from_size_align(size, ALIGN).expect("a chunk's layout");
            // SAFETY: allocated with this layout in `alloc_next`.
            unsafe { std::alloc::dealloc(start.as_ptr(), layout) };
        }
    }
}

/// The stack of calls of a [`run`], which its calls are given to make
/// calls of their own.
#[derive(Clone)]
pub(crate) struct Calls(Rc<Stack>);

/// The frames waiting (the top one, each on the one under it), and the
/// memory they are in.
struct Stack {
    top: Cell<Option<NonNull<Header>>>,
    arena: Arena,
}

impl Stack {
    /// Puts `frame` on top.
    #[inline(always)]
    fn push(&self, frame: Frame<'_>) {
        let header = frame.header;
        std::mem::forget(frame);
        // SAFETY: the header is the frame's, which the stack now holds.
        unsafe { (*header.as_ptr()).below = self.top.get() };
        self.top.set(Some(header));
    }

    /// Takes `top`, the frame on top, off the stack and drops it.
    ///
    /// # Safety
    ///
    /// `top` is the frame on top, not being polled.
    #[inline(always)]
    unsafe fn pop(&self, top: NonNull<Header>) {
        // SAFETY: as the caller says; the frame's future is dropped where
        // it is, and then its memory (the last made) is taken back.
        unsafe {
            let header = top.as_ptr();
            self.top.set((*header).below);
            std::ptr::drop_in_place((*header).future.as_ptr());
            self.arena.free((*header).mark);
        }
    }
}

impl std::fmt::Debug for Calls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Calls")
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

/// What makes a callee's frame ([`Calls::call_with`]), given where it
/// returns to: a closure, or a value of a type of its own (which a caller
/// can name, to hold its call).
pub(crate) trait Make<'f, T> {
    fn make(self, out: Out<T>) -> Frame<'f>;
}

impl<'f, T, F: FnOnce(Out<T>) -> Frame<'f>> Make<'f, T> for F {
    #[inline(always)]
    fn make(self, out: Out<T>) -> Frame<'f> {
        self(out)
    }
}

/// A call ([`Calls::call_with`]): a future that, polled, puts the
/// callee's frame on top of the stack, and then, once the callee has
/// returned, is what it returned. Its caller holds it, pinned, while the
/// callee is on the stack: the callee may borrow from the caller's frame,
/// and returns to the call's slot. A call dropped while its callee is on
/// the stack (only a caller that polls a call and then drops it, rather
/// than waiting for it, which nothing here does) aborts.
pub(crate) struct Call<'c, 'f, T, M> {
    calls: &'c Calls,
    /// What makes the frame, until it is made.
    make: Option<M>,
    slot: Slot<T>,
    _pinned: PhantomPinned,
    _borrows: PhantomData<&'f ()>,
}

impl<'f, T, M: Make<'f, T>> Future for Call<'_, 'f, T, M> {
    type Output = T;

    #[inline]
    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> {
        // SAFETY: nothing is moved out of the call: its slot stays where
        // it is, pinned, while the callee returns to it.
        let call = unsafe { self.get_unchecked_mut() };
        let Some(make) = call.make.take() else {
            return call.slot.out.take().map_or(Poll::Pending, Poll::Ready);
        };
        let frame = make.make(Out(&call.slot));
        // The frame borrows what the caller's frame borrows or holds, the
        // call's slot too, and it is polled and dropped only while that is
        // alive: [`Calls::run`] polls the top frame, so the callee runs
        // while the caller waits under it, pinned, and the caller holds the
        // call until the callee is done or dropped (the call's `Drop`). The
        // frames are dropped from the top down (`run`'s `Clear`), each
        // before the frames under it, and every frame before `run`
        // returns, before what it borrows from outside `run` is gone. That
        // is also the order they were made in the arena, which takes their
        // memory back so.
        call.calls.0.push(frame);
        Poll::Pending
    }
}

impl<T, M> Drop for Call<'_, '_, T, M> {
    fn drop(&mut self) {
        if self.make.is_none() && !self.slot.gone.get() {
            std::process::abort();
        }
    }
}

impl Calls {
    /// An empty stack.
    pub(crate) fn new() -> Calls {
        Calls(Rc::new(Stack {
            top: Cell::new(None),
            arena: Arena {
                first: Cell::new((std::ptr::null_mut(), 0)),
                chunks: RefCell::new(Vec::new()),
                at: Cell::new(Mark(0, 0)),
                here: Cell::new((std::ptr::null_mut(), 0)),
            },
        }))
    }

    /// Makes the future `make` makes a frame, in place in the stack's
    /// memory (made there, not moved there), for [`Calls::call_with`] to
    /// call there and then.
    #[inline(always)]
    pub(crate) fn frame<'f, F: Future<Output = ()> + 'f>(
        &self,
        make: impl FnOnce() -> F,
    ) -> Frame<'f> {
        const {
            assert!(
                align_of::<Made<F>>() <= ALIGN,
                "a frame aligned as a chunk is"
            )
        };
        let arena = &self.0.arena;
        let (at, mark) = arena.alloc(Layout::new::<Made<F>>());
        let made = at.cast::<Made<F>>().as_ptr();
        // SAFETY: the room is for a `Made<F>`, aligned. Only the lifetime
        // of the future's pointer changes: the frame, which owns the
        // future, borrows for `'f` (see `Call`'s `poll`).
        unsafe {
            let future = &raw mut (*made).future;
            future.write(make());
            let future: NonNull<dyn Future<Output = ()> + 'f> = NonNull::new_unchecked(future);
            let future = std::mem::transmute::<
                NonNull<dyn Future<Output = ()> + 'f>,
                NonNull<dyn Future<Output = ()>>,
            >(future);
            (&raw mut (*made).header).write(Header {
                future,
                mark,
                below: None,
            });
        }
        Frame {
            header: at.cast(),
            arena: NonNull::from(arena),
            _borrows: PhantomData,
        }
    }

    /// Calls `callee` on top of the stack: the caller waits there until it
    /// returns, and is given what it returns.
    #[cfg(test)]
    pub(crate) async fn call<T>(&self, callee: impl Future<Output = T>) -> T {
        self.call_with(|out| {
            self.frame(|| async move {
                out.set(callee.await);
            })
        })
        .await
    }

    /// Calls the frame `make` makes ([`Calls::frame`]) on top of the
    /// stack: the caller waits there until it returns, and is given what
    /// the callee returns through the [`Out`] the frame is given (and
    /// holds until it is done).
    pub(crate) fn call_with<'c, 'f, T, M: FnOnce(Out<T>) -> Frame<'f>>(
        &'c self,
        make: M,
    ) -> Call<'c, 'f, T, M> {
        self.call_made(make)
    }

    /// [`Calls::call_with`] of a [`Make`] of any kind.
    pub(crate) fn call_made<'c, 'f, T, M: Make<'f, T>>(&'c self, make: M) -> Call<'c, 'f, T, M> {
        Call {
            calls: self,
            make: Some(make),
            slot: Slot {
                out: Cell::new(None),
                gone: Cell::new(false),
            },
            _pinned: PhantomPinned,
            _borrows: PhantomData,
        }
    }

    /// Runs `start` to its end, its calls on this stack (above the frames
    /// on it, if a call runs something to its end in turn).
    pub(crate) fn run<T>(&self, start: impl Future<Output = T>) -> T {
        let stack = &*self.0;
        let base = stack.top.get();
        // The first chunk, lent by the run that starts the stack: on the
        // machine's stack, as the frames would be in plain calls.
        let mut first = MaybeUninit::<First>::uninit();
        let lent = stack.arena.first.get().1 == 0;
        if lent {
            let chunk = (first.as_mut_ptr().cast::<u8>(), FIRST);
            stack.arena.first.set(chunk);
            stack.arena.here.set(chunk);
        }
        // A frame borrows from the ones under it, so after a panic they
        // are dropped from the top down; and they hold the stack (to call),
        // which would hold itself if they were left on it. Then the first
        // chunk is given back.
        struct Clear<'b>(&'b Stack, Option<NonNull<Header>>, bool);
        impl Drop for Clear<'_> {
            fn drop(&mut self) {
                while let Some(top) = self.0.top.get()
                    && Some(top) != self.1
                {
                    // SAFETY: it is the frame on top, and nothing polls it.
                    unsafe { self.0.pop(top) };
                }
                if self.2 {
                    let none = (std::ptr::null_mut(), 0);
                    self.0.arena.first.set(none);
                    self.0.arena.here.set(none);
                }
            }
        }
        let mut start = std::pin::pin!(start);
        let _clear = Clear(stack, base, lent);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(out) = start.as_mut().poll(&mut cx) {
                return out;
            }
            // It called: run the stack until the call has returned.
            assert!(stack.top.get() != base, "a call waits only on its callee");
            while let Some(top) = stack.top.get()
                && Some(top) != base
            {
                // Polled where it is, on top of the stack: its callees go
                // above it.
                // SAFETY: the frame stays on the stack until it is done,
                // and its future where it is, pinned.
                let polled = unsafe {
                    Pin::new_unchecked(&mut *(*top.as_ptr()).future.as_ptr()).poll(&mut cx)
                };
                if polled.is_ready() {
                    // SAFETY: it is on top, done.
                    unsafe { stack.pop(top) };
                } else {
                    // It called: the callee is on top, and it waits under it.
                    assert!(
                        stack.top.get() != Some(top),
                        "a call waits only on its callee"
                    );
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

    /// Frames of many sizes, the stack's memory taken back and used again:
    /// what each callee holds is its own.
    #[test]
    fn frames_of_any_size_keep_what_they_hold() {
        fn nest<'a>(calls: &'a Calls, n: usize) -> Pin<Box<dyn Future<Output = usize> + 'a>> {
            Box::pin(async move {
                if n == 0 {
                    return 0;
                }
                let big = [n as u8; 3000];
                let inner = calls.call(nest(calls, n - 1)).await;
                let small = n;
                let again = calls.call(nest(calls, n / 2)).await;
                inner + again + small + usize::from(big[n % 3000] == n as u8)
            })
        }
        let mut expected = vec![0usize; 41];
        for n in 1..=40 {
            expected[n] = expected[n - 1] + expected[n / 2] + n + 1;
        }
        assert_eq!(
            run(|calls| async move { nest(&calls, 40).await }),
            expected[40]
        );
    }
}
