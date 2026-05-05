use std::ops::Deref;
use std::ptr::NonNull;
use std::sync::atomic::{fence, AtomicUsize, Ordering};
use std::thread;

struct ArcInner<T> {
    rc: AtomicUsize,
    data: T,
}

pub struct Arc<T> {
    ptr: NonNull<ArcInner<T>>,
}

// Arc is Send and Sync ONLY if the underlying data is both Send and Sync.
// This is because multiple threads can hold references to the same data.
unsafe impl<T: Sync + Send> Send for Arc<T> {}
unsafe impl<T: Sync + Send> Sync for Arc<T> {}

impl<T> Arc<T> {
    pub fn new(data: T) -> Arc<T> {
        let inner = Box::new(ArcInner {
            rc: AtomicUsize::new(1),
            data,
        });
        
        Arc {
            // Box::into_raw yields a non-null pointer, so unwrap is safe here.
            ptr: NonNull::new(Box::into_raw(inner)).unwrap(),
        }
    }
}

impl<T> Clone for Arc<T> {
    fn clone(&self) -> Arc<T> {
        let inner = unsafe { self.ptr.as_ref() };
        
        // Relaxed ordering is safe here because we already hold a valid reference 
        // to the Arc, meaning the data cannot be dropped while we are cloning it.
        // We only care about atomicity, not synchronizing other memory operations.
        inner.rc.fetch_add(1, Ordering::Relaxed);
        
        Arc { ptr: self.ptr }
    }
}

impl<T> Drop for Arc<T> {
    fn drop(&mut self) {
        let inner = unsafe { self.ptr.as_ref() };
        
        // We use Release ordering. This ensures that any memory writes made by 
        // this thread are visible to the thread that ultimately drops the data.
        if inner.rc.fetch_sub(1, Ordering::Release) != 1 {
            // We were not the last reference.
            return;
        }
        
        // We are the last reference. 
        // An Acquire fence synchronizes with the Release operations from all other 
        // threads that previously dropped their Arcs. It ensures we see all their 
        // modifications to the data before we drop it.
        fence(Ordering::Acquire);
        
        // Reconstruct the Box from the raw pointer so it gets dropped and 
        // the memory is deallocated safely.
        unsafe { Box::from_raw(self.ptr.as_ptr()) };
    }
}

impl<T> Deref for Arc<T> {
    type Target = T;

    fn deref(&self) -> &T {
        let inner = unsafe { self.ptr.as_ref() };
        &inner.data
    }
}

fn main() {
    let my_arc = Arc::new(vec![1, 2, 3]);
    let mut handles = vec![];

    for _ in 0..3 {
        let arc_clone = my_arc.clone();
        handles.push(thread::spawn(move || {
            // Deref coerces `arc_clone` to `&Vec<i32>`
            println!("Thread sees: {:?}", *arc_clone); 
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }
}
