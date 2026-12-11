//! Process management syscalls
use crate::task::{change_program_brk, exit_current_and_run_next, suspend_current_and_run_next};
use crate::mm:: {translated_byte_buffer,PageTable,PhysAddr,PTEFlags,VirtAddr};
use crate::task::current_user_token;
use crate::timer::get_time_us;

#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    trace!("kernel: sys_get_time");
    let now=get_time_us();
    let time=TimeVal {
        sec: now / 1_000_000,
        usec: now % 1_000_000,
    };
    let bytes=unsafe{
        core::slice::from_raw_parts(
            &time as *const TimeVal as *const u8,
            core::mem::size_of::<TimeVal>(),
        )
    };
    let buffers=translated_byte_buffer(current_user_token(), ts as *const u8, bytes.len());
    let mut offset=0;
    for buffer in buffers{
        let len=buffer.len();
        buffer.copy_from_slice(&bytes[offset..offset+len]);
        offset+=len;
    }
    0
}

/// TODO: Finish sys_trace to pass testcases
/// HINT: You might reimplement it with virtual memory management.
pub fn sys_trace(trace_request: usize, id: usize, data: usize) -> isize {
    trace!("kernel: sys_trace");
    match trace_request{
        2 => crate::task::current_syscall_cnt(id) as isize,
        0|1 => {
            let va=VirtAddr::from(id);
            if usize::from(va)!=id{
                return -1;
            }
            let pgtable=PageTable::from_token(current_user_token());
            let pte=match pgtable.translate(va.floor()){
                Some(pte)=>pte,
                None=>return -1,
            };
            let access=if trace_request==0{
                PTEFlags::R
            }
            else{
                PTEFlags::W
            };
            let required=PTEFlags::V|PTEFlags::U|access;
            if !pte.flags().contains(required){
                return -1;
            }
            let pa:PhysAddr=pte.ppn().into();
            let ptr=(pa.0+va.page_offset()) as *mut u8;
            if trace_request==0{
                unsafe{core::ptr::read_volatile(ptr as *const u8) as isize}
            }
            else{
                unsafe{
                    core::ptr::write_volatile(ptr,data as u8);
                }
                0
            }
        }
        _ => -1,
    }
}

// YOUR JOB: Implement mmap.
pub fn sys_mmap(start: usize, len: usize, prot: usize) -> isize {
    trace!("kernel: sys_mmap!");
    crate::task::mmap_current(start,len,prot)
}


// YOUR JOB: Implement munmap.
pub fn sys_munmap(start: usize, len: usize) -> isize {
    trace!("kernel: sys_munmap!");
    crate::task::munmap_current(start,len)
}
/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}
