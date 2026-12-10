//! The process heap's free memory given back to Windows (spec SKL, design
//! D15): the heap keeps committed the memory freed by Direct2D's factory and
//! by the workers' rounds, in a pattern that changes from one run to the next.

use windows::Win32::System::Memory::{GetProcessHeap, HeapOptimizeResources, HeapSetInformation};

/// `HEAP_OPTIMIZE_RESOURCES_INFORMATION`, which the `windows` crate does not have.
#[repr(C)]
struct OptimizeResources {
    version: u32,
    flags: u32,
}

/// `HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION`.
const CURRENT_VERSION: u32 = 1;

/// Decommits the free pages of the process heap that Windows can. Called once
/// memory was freed in bulk: after `Renderer::reset` and after a worker's
/// round. A failure only leaves the memory committed.
pub fn give_back() {
    let information = OptimizeResources { version: CURRENT_VERSION, flags: 0 };
    unsafe {
        if let Ok(heap) = GetProcessHeap() {
            let _ = HeapSetInformation(
                Some(heap),
                HeapOptimizeResources,
                Some((&information as *const OptimizeResources).cast()),
                size_of::<OptimizeResources>(),
            );
        }
    }
}
