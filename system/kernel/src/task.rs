//! Threads and the scheduler.
//!
//! Preemptive round robin over every processor: one queue of ready threads
//! that each processor takes from, and a 10 ms slice per thread. Threads
//! sleep with [`sleep_ms`], wait for events with [`WaitQueue`], and end with
//! [`exit`] (or by returning). Each processor has an idle thread of its own;
//! a thread that becomes ready is announced to a processor in its idle thread
//! ([`Sched::announce`]), so it does not wait for the next tick there.
//!
//! A thread switched away from is handed to the next thread on the same
//! processor ([`after_switch`]): only once its registers are saved can it be
//! queued again, run elsewhere or, when it has ended, have its stack freed.
//! Threads of user programs run anywhere too: the processors say which
//! address space they have loaded, so that a page a program unmaps is
//! flushed where the program runs ([`smp::shootdown_user`]).

use crate::arch::smp::{self, MAX_CPUS};
use crate::arch::{cpu, gdt, syscall};
use crate::arch::cpu::FpuArea;
use crate::mem::{self, region};
use crate::sync::IrqLock;
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::vec::Vec;
use core::arch::global_asm;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, Ordering};

pub type Tid = u32;

const STACK_PAGES: u64 = 16; // 64 KiB
const SLICE_TICKS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    Running,
    Sleeping,
    Blocked,
    Dead,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Ready => "ready",
            State::Running => "running",
            State::Sleeping => "sleeping",
            State::Blocked => "waiting",
            State::Dead => "ended",
        }
    }
}

struct Thread {
    tid: Tid,
    name: String,
    state: State,
    rsp: u64,
    /// Lowest address of the stack (0 for the boot thread's static stack).
    stack: u64,
    stack_pages: u64,
    wake_at: u64,
    cpu_ticks: u64,
    /// Of those, the ticks that found it in its program (not in the kernel).
    user_ticks: u64,
    /// Times a processor switched to it.
    runs: u64,
    /// The processor it ran on last: its data may still be in the caches.
    last_cpu: usize,
    /// When it first woke another thread since it runs (ns; 0: it did not),
    /// and how many times in a row it stopped soon after ([`HAND_OVER`]).
    woke_at: u64,
    hands_over: u32,
    /// Address space (0 = kernel only).
    cr3: u64,
    /// The process this thread belongs to (0 = kernel).
    pid: u32,
    /// User FS and GS bases, while the thread is not running.
    fs_base: u64,
    gs_base: u64,
    /// Its data segment registers and own descriptors, likewise.
    segs: gdt::Segments,
    /// x87/SSE/AVX state while the thread is not running.
    fpu: FpuArea,
    /// Running on a processor, or not yet handed over after it stopped:
    /// its registers are not saved yet.
    on_cpu: bool,
    /// Woken while it was not waiting: the next [`park`] returns at once.
    wake_pending: bool,
    /// Made suspended and not let go yet ([`wake_new`]): nothing else wakes
    /// it (a signal for its process, say).
    unstarted: bool,
    /// Mutexes it holds, while it is not running (see [`HOLDING`]).
    holding: u32,
    /// What [`current_flags`] says while it runs.
    flags: u32,
    /// The system call it is in, while it is not running (see [`IN_CALL`]).
    in_call: u32,
}

impl Thread {
    fn new(tid: Tid, name: &str, state: State) -> Thread {
        Thread {
            tid,
            name: String::from(name),
            state,
            rsp: 0,
            stack: 0,
            stack_pages: 0,
            wake_at: 0,
            cpu_ticks: 0,
            user_ticks: 0,
            runs: 0,
            last_cpu: 0,
            woke_at: 0,
            hands_over: 0,
            cr3: 0,
            pid: 0,
            fs_base: 0,
            gs_base: 0,
            segs: gdt::Segments { tls: [0; gdt::TLS_COUNT], ds: 0, es: 0, fs: 0 },
            fpu: FpuArea::new(),
            on_cpu: false,
            wake_pending: false,
            unstarted: false,
            holding: 0,
            flags: 0,
            in_call: 0,
        }
    }

    fn stack_top(&self) -> u64 {
        self.stack + self.stack_pages * mem::PAGE_SIZE
    }
}

/// Whether a thread may run on `cpu`: the other processors run nothing
/// while they are being stopped (before sleep).
fn allowed_on(_t: &Thread, cpu: usize) -> bool {
    cpu == 0 || !smp::parking()
}

/// What the scheduler keeps for each processor.
#[derive(Clone, Copy)]
struct Cpu {
    current: Tid,
    idle: Tid,
    slice: u32,
    /// Ticks the running thread kept past its slice because it held a mutex.
    overtime: u32,
    /// The thread just switched away from, and whether it goes back in the
    /// ready queue (see [`after_switch`]).
    prev: Option<(Tid, bool)>,
    /// Ticks of its timer, and switches from one thread to another, since
    /// it started (for the shell's `top`).
    ticks: u64,
    switches: u64,
}

struct Sched {
    // Boxed: a thread's saved stack pointer must stay put while its
    // context is being saved into it.
    threads: BTreeMap<Tid, Box<Thread>>,
    ready: VecDeque<Tid>,
    sleepers: Vec<Tid>,
    cpus: [Cpu; MAX_CPUS],
    next_tid: Tid,
    started: bool,
}

impl Sched {
    /// The thread running on this processor (with the lock held, so the
    /// caller cannot move to another processor).
    fn current(&self) -> Tid {
        self.cpus[smp::this_cpu()].current
    }

    fn runnable_on(&self, tid: Tid, cpu: usize) -> bool {
        self.threads.get(&tid).is_some_and(|t| t.state == State::Ready && !t.on_cpu && allowed_on(t, cpu))
    }

    /// The thread `tid` became ready: a processor with nothing to do is told
    /// (this one if it is idle, as an interrupt on it found it; else the one
    /// the thread ran on last; else any). With all of them busy the thread
    /// waits for its turn.
    fn announce(&self, tid: Tid) {
        let me = smp::this_cpu();
        let Some(t) = self.threads.get(&tid) else { return };
        let free = |&c: &usize| {
            let p = &self.cpus[c];
            p.idle != 0 && p.current == p.idle && smp::is_online(c) && allowed_on(t, c) && !CALLED[c].load(Ordering::SeqCst)
        };
        let Some(cpu) = [me, t.last_cpu].into_iter().chain(0..smp::started()).find(free) else { return };
        CALLED[cpu].store(true, Ordering::SeqCst);
        if cpu != me && !WATCHING[cpu].load(Ordering::SeqCst) {
            smp::call(cpu);
        }
    }

    /// The running thread woke `tid`. One that asks and waits for the answer
    /// stops right after: the other then runs here at once, with the data in
    /// this processor's cache, sooner than another processor can start. That
    /// is what is expected of a thread that did so the last times; any other
    /// goes on working, so another processor is told.
    fn announce_by_thread(&mut self, tid: Tid) {
        let me = smp::this_cpu();
        let (cur, idle) = (self.cpus[me].current, self.cpus[me].idle);
        if cur != idle && !IN_IRQ[me].load(Ordering::Relaxed) {
            if let Some(t) = self.threads.get_mut(&cur) {
                if t.woke_at == 0 {
                    t.woke_at = crate::time::uptime_ns();
                }
                if t.hands_over >= HAND_OVER {
                    UNTOLD[me].store(true, Ordering::Relaxed);
                    return;
                }
            }
        }
        self.announce(tid);
    }

    /// Tells the idle processors of the threads [`Self::announce_by_thread`]
    /// kept for this one.
    fn announce_untold(&self, me: usize) {
        if UNTOLD[me].swap(false, Ordering::Relaxed) {
            for &tid in &self.ready {
                self.announce(tid);
            }
        }
    }

    /// Takes the next thread `cpu` may run from the ready queue. Threads it
    /// may not run (yet) stay queued.
    fn pick(&mut self, cpu: usize) -> Option<Tid> {
        for _ in 0..self.ready.len() {
            let tid = self.ready.pop_front()?;
            if self.runnable_on(tid, cpu) {
                return Some(tid);
            }
            if self.threads.get(&tid).is_some_and(|t| t.state == State::Ready) {
                self.ready.push_back(tid);
            }
        }
        None
    }
}

/// An idle processor has a thread to take from the ready queue.
static CALLED: [AtomicBool; MAX_CPUS] = [const { AtomicBool::new(false) }; MAX_CPUS];

/// How many times in a row a thread has to stop soon after it woke another to
/// be expected to again, and what soon is.
const HAND_OVER: u32 = 2;
const HAND_OVER_NS: u64 = 50_000;

/// A processor has threads in the ready queue that no other was told of.
static UNTOLD: [AtomicBool; MAX_CPUS] = [const { AtomicBool::new(false) }; MAX_CPUS];

/// A processor is in a device's interrupt: what is woken there is not the
/// running thread's doing.
static IN_IRQ: [AtomicBool; MAX_CPUS] = [const { AtomicBool::new(false) }; MAX_CPUS];

/// Runs a device's interrupt handler (interrupts are off).
pub fn in_interrupt(handler: impl FnOnce()) {
    let me = smp::this_cpu();
    IN_IRQ[me].store(true, Ordering::Relaxed);
    handler();
    IN_IRQ[me].store(false, Ordering::Relaxed);
}

/// An idle processor looks at [`CALLED`] by itself for now: it needs no
/// interrupt to see it.
static WATCHING: [AtomicBool; MAX_CPUS] = [const { AtomicBool::new(false) }; MAX_CPUS];

/// In a virtual machine, stopping a processor and starting it again takes the
/// hypervisor's work, tens of microseconds; two programs that answer each
/// other would pay it at every turn. There a processor whose last pause was
/// shorter than this watches for as long before it stops.
const WATCH_NS: u64 = 100_000;

static SCHED: IrqLock<Sched> = IrqLock::new(Sched {
    threads: BTreeMap::new(),
    ready: VecDeque::new(),
    sleepers: Vec::new(),
    cpus: [Cpu { current: 0, idle: 0, slice: SLICE_TICKS, overtime: 0, prev: None, ticks: 0, switches: 0 }; MAX_CPUS],
    next_tid: 1,
    started: false,
});

global_asm!(
    r#"
    .global context_switch
context_switch:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov [rdi], rsp
    mov rsp, rsi
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret

    .global thread_trampoline
thread_trampoline:
    mov rdi, r12
    mov rsi, r13
    call thread_start
    ud2
"#
);

extern "C" {
    fn context_switch(old_rsp: *mut u64, new_rsp: u64);
    fn thread_trampoline();
}

type Entry = unsafe extern "C" fn(*mut c_void);

#[no_mangle]
extern "C" fn thread_start(entry: Entry, arg: *mut c_void) -> ! {
    after_switch();
    cpu::enable_irq();
    // SAFETY: entry/arg were given to spawn_raw together.
    unsafe { entry(arg) };
    exit();
}

/// What each processor runs: the thread (low half) and its process (high
/// half), so that [`current_tid`] and [`current_pid`], asked on nearly
/// every system call, need not take the scheduler's lock.
static RUNNING: [core::sync::atomic::AtomicU64; MAX_CPUS] = [const { core::sync::atomic::AtomicU64::new(0) }; MAX_CPUS];

/// Mutexes the thread running on each processor holds: one that holds any
/// keeps running past its slice for a while ([`OVERTIME_TICKS`]), since
/// every thread that needs the mutex would wait for its next turn. Saved in
/// the thread when it stops running and put back when it runs again.
static HOLDING: [core::sync::atomic::AtomicU32; MAX_CPUS] = [const { core::sync::atomic::AtomicU32::new(0) }; MAX_CPUS];

/// The flags of the thread running on each processor (see [`current_flags`]).
static FLAGS: [core::sync::atomic::AtomicU32; MAX_CPUS] = [const { core::sync::atomic::AtomicU32::new(0) }; MAX_CPUS];

/// The Linux system call the thread running on each processor is in (its
/// number + 1; 0: none), saved and put back like [`HOLDING`]: a timer tick
/// that finds the kernel running charges it to that call (the shell's
/// `top`).
static IN_CALL: [core::sync::atomic::AtomicU32; MAX_CPUS] = [const { core::sync::atomic::AtomicU32::new(0) }; MAX_CPUS];

/// The running thread enters system call `n` (None: leaves it).
pub fn set_in_call(n: Option<u64>) {
    let irq = cpu::irq_save();
    IN_CALL[smp::this_cpu()].store(n.map_or(0, |n| (n as u32).wrapping_add(1)), Ordering::Relaxed);
    cpu::irq_restore(irq);
}

/// Flags other parts of the kernel keep on a thread, to be read on every
/// system call without a lock (the Linux layer's: whether a seccomp filter
/// looks at its calls).
pub fn current_flags() -> u32 {
    let irq = cpu::irq_save();
    let v = FLAGS[smp::this_cpu()].load(Ordering::Relaxed);
    cpu::irq_restore(irq);
    v
}

/// Sets a thread's flags, also if it is running on another processor.
pub fn set_flags(tid: Tid, flags: u32) {
    let mut s = SCHED.lock();
    if let Some(t) = s.threads.get_mut(&tid) {
        t.flags = flags;
    }
    for (cpu, c) in s.cpus.iter().enumerate() {
        if c.current == tid {
            FLAGS[cpu].store(flags, Ordering::Relaxed);
        }
    }
}

/// A processor whose thread kept running past its slice: it yields when it
/// lets go of its last mutex.
static OVERDUE: [AtomicBool; MAX_CPUS] = [const { AtomicBool::new(false) }; MAX_CPUS];

/// How long a thread holding a mutex may run past its slice, at most.
const OVERTIME_TICKS: u32 = 5;

/// The running thread took a mutex.
pub fn mutex_taken() {
    let irq = cpu::irq_save();
    HOLDING[smp::this_cpu()].fetch_add(1, Ordering::Relaxed);
    cpu::irq_restore(irq);
}

/// The running thread let go of a mutex: if it ran past its slice and
/// holds no other, others get their turn now (unless interrupts are off: a
/// spinlock is held, and switching away from it could deadlock).
pub fn mutex_released() {
    let irq = cpu::irq_save();
    let me = smp::this_cpu();
    let last = HOLDING[me].fetch_sub(1, Ordering::Relaxed) == 1;
    let overdue = last && irq && OVERDUE[me].swap(false, Ordering::Relaxed);
    cpu::irq_restore(irq);
    if overdue {
        yield_now();
    }
}

fn set_running(cpu: usize, tid: Tid, pid: u32) {
    RUNNING[cpu].store((pid as u64) << 32 | tid as u64, core::sync::atomic::Ordering::Relaxed);
}

fn running() -> u64 {
    // Interrupts off: the thread cannot move to another processor between
    // asking which one it is on and reading.
    let irq = cpu::irq_save();
    let v = RUNNING[smp::this_cpu()].load(core::sync::atomic::Ordering::Relaxed);
    cpu::irq_restore(irq);
    v
}

/// Turns the boot code into thread 1 and creates the idle thread.
pub fn init() {
    let mut s = SCHED.lock();
    let tid = s.next_tid;
    s.next_tid += 1;
    let mut init = Thread::new(tid, "init", State::Running);
    init.on_cpu = true;
    s.threads.insert(tid, Box::new(init));
    s.cpus[0].current = tid;
    set_running(0, tid, 0);
    drop(s);
    let idle = spawn_raw("idle", idle_main, core::ptr::null_mut()).expect("cannot create the idle thread");
    let mut s = SCHED.lock();
    s.ready.retain(|&t| t != idle);
    s.cpus[0].idle = idle;
    s.started = true;
}

/// Turns the code running on a processor that just started (on `stack`)
/// into that processor's idle thread.
pub fn start_cpu(cpu: usize, stack: u64, pages: u64) {
    let mut s = SCHED.lock();
    let tid = s.next_tid;
    s.next_tid += 1;
    let mut idle = Thread::new(tid, "idle", State::Running);
    (idle.stack, idle.stack_pages, idle.on_cpu) = (stack, pages, true);
    s.threads.insert(tid, Box::new(idle));
    s.cpus[cpu] = Cpu { current: tid, idle: tid, slice: SLICE_TICKS, overtime: 0, prev: None, ticks: 0, switches: 0 };
    set_running(cpu, tid, 0);
}

unsafe extern "C" fn idle_main(_: *mut c_void) {
    let mut idle = Idle::new();
    loop {
        idle.turn();
    }
}

/// What a processor does in its idle thread.
pub struct Idle {
    /// When it ran out of threads (ns, [`crate::time::uptime_ns`]).
    since: u64,
    /// Whether stopping it is dear here, and its last pause was short.
    virtual_cpu: bool,
    short: bool,
}

impl Default for Idle {
    fn default() -> Self {
        Self::new()
    }
}

impl Idle {
    pub fn new() -> Idle {
        let virtual_cpu = cpu::hypervisor(&mut [0u8; 12]).is_some() && !cpu::emulated();
        Idle { since: crate::time::uptime_ns(), virtual_cpu, short: false }
    }

    /// Stops the processor until something happens, and runs the thread it
    /// was called for, if any. Interrupts are on when it returns.
    pub fn turn(&mut self) {
        cpu::disable_irq();
        let me = smp::this_cpu();
        let called = || CALLED[me].load(Ordering::SeqCst);
        if !called() && self.virtual_cpu && core::mem::take(&mut self.short) {
            WATCHING[me].store(true, Ordering::SeqCst);
            cpu::enable_irq();
            while !called() && crate::time::uptime_ns() - self.since < WATCH_NS {
                for _ in 0..16 {
                    cpu::relax();
                }
            }
            cpu::disable_irq();
            WATCHING[me].store(false, Ordering::SeqCst);
        }
        if !called() {
            // An interrupt that calls from here on ends the halt.
            cpu::enable_and_halt();
            return;
        }
        self.short = crate::time::uptime_ns() - self.since < WATCH_NS;
        schedule();
        self.since = crate::time::uptime_ns();
        cpu::enable_irq();
    }
}

/// Starts a thread running `entry(arg)`.
pub fn spawn_raw(name: &str, entry: Entry, arg: *mut c_void) -> Option<Tid> {
    spawn_in(name, entry, arg, 0, 0)
}

pub(crate) fn spawn_in(name: &str, entry: Entry, arg: *mut c_void, cr3: u64, pid: u32) -> Option<Tid> {
    spawn_with(name, entry, arg, cr3, pid, false)
}

/// Like [`spawn_in`], but the thread waits for [`wake`] before it runs.
pub(crate) fn spawn_suspended(name: &str, entry: Entry, arg: *mut c_void, cr3: u64, pid: u32) -> Option<Tid> {
    spawn_with(name, entry, arg, cr3, pid, true)
}

fn spawn_with(name: &str, entry: Entry, arg: *mut c_void, cr3: u64, pid: u32, suspended: bool) -> Option<Tid> {
    spawn_sized(name, entry, arg, cr3, pid, suspended, STACK_PAGES)
}

#[allow(clippy::too_many_arguments)]
fn spawn_sized(name: &str, entry: Entry, arg: *mut c_void, cr3: u64, pid: u32, suspended: bool, pages: u64) -> Option<Tid> {
    let stack = region::alloc_pages(&region::STACKS, pages, 1)?;
    let top = stack + pages * mem::PAGE_SIZE;
    let rsp = top - 9 * 8;
    let frame = [0u64, 0, arg as u64, entry as usize as u64, 0, 0, thread_trampoline as *const () as u64, 0, 0];
    // SAFETY: the stack was just mapped and is owned by the new thread.
    unsafe { core::ptr::copy_nonoverlapping(frame.as_ptr(), rsp as *mut u64, frame.len()) };
    let mut s = SCHED.lock();
    let tid = s.next_tid;
    s.next_tid += 1;
    let mut t = Thread::new(tid, name, if suspended { State::Blocked } else { State::Ready });
    (t.rsp, t.stack, t.stack_pages, t.cr3, t.pid) = (rsp, stack, pages, cr3, pid);
    t.unstarted = suspended;
    s.threads.insert(tid, Box::new(t));
    if !suspended {
        s.ready.push_back(tid);
        s.announce(tid);
    }
    Some(tid)
}

/// Starts a thread running a closure.
pub fn spawn<F: FnOnce() + Send + 'static>(name: &str, f: F) -> Option<Tid> {
    spawn_big(name, STACK_PAGES * mem::PAGE_SIZE, f)
}

/// Starts a thread running a closure on a stack of at least `bytes` (for
/// deep recursion, such as laying out web pages).
pub fn spawn_big<F: FnOnce() + Send + 'static>(name: &str, bytes: u64, f: F) -> Option<Tid> {
    unsafe extern "C" fn run<F: FnOnce()>(arg: *mut c_void) {
        // SAFETY: arg is the Box leaked below, used exactly once.
        let f = unsafe { Box::from_raw(arg as *mut F) };
        f();
    }
    let arg = Box::into_raw(Box::new(f)) as *mut c_void;
    let pages = bytes.div_ceil(mem::PAGE_SIZE).max(STACK_PAGES);
    let tid = spawn_sized(name, run::<F>, arg, 0, 0, false, pages);
    if tid.is_none() {
        // SAFETY: the thread was not created; reclaim the closure.
        drop(unsafe { Box::from_raw(arg as *mut F) });
    }
    tid
}

/// Runs on the thread switched to: hands over the thread switched away
/// from, whose registers are now saved. It is queued again if it was
/// preempted, or freed if it has ended.
fn after_switch() {
    let dead = {
        let mut s = SCHED.lock();
        let me = smp::this_cpu();
        let Some((prev, requeue)) = s.cpus[me].prev.take() else { return };
        let Some(t) = s.threads.get_mut(&prev) else { return };
        t.on_cpu = false;
        match t.state {
            State::Dead => s.threads.remove(&prev),
            State::Ready => {
                if requeue {
                    s.ready.push_back(prev);
                }
                // (Not requeued: woken while its registers were being
                // saved, so whoever was called then could not take it.)
                if prev != s.cpus[me].idle {
                    s.announce(prev);
                }
                None
            }
            _ => None,
        }
    };
    if let Some(t) = dead {
        if t.stack != 0 {
            region::free_pages(&region::STACKS, t.stack, t.stack_pages, 1);
        }
    }
}

/// Picks the next thread and switches to it.
fn schedule() {
    let irq = cpu::irq_save();
    let switch = {
        let mut s = SCHED.lock();
        let me = smp::this_cpu();
        let (cur, idle) = (s.cpus[me].current, s.cpus[me].idle);
        let state = s.threads.get(&cur).map(|t| t.state);
        if !s.started {
            None
        } else if state == Some(State::Ready) && cur != idle {
            // Woken (by another processor) before it got to stop.
            s.threads.get_mut(&cur).unwrap().state = State::Running;
            None
        } else {
            let requeue = state == Some(State::Running) && cur != idle;
            if state == Some(State::Running) {
                s.threads.get_mut(&cur).unwrap().state = State::Ready;
            }
            let stay = requeue && s.threads.get(&cur).is_some_and(|t| allowed_on(t, me));
            if let Some(t) = s.threads.get_mut(&cur).filter(|t| t.woke_at != 0) {
                let soon = !requeue && crate::time::uptime_ns() - t.woke_at < HAND_OVER_NS;
                t.hands_over = if soon { t.hands_over.saturating_add(1) } else { 0 };
                t.woke_at = 0;
            }
            CALLED[me].store(false, Ordering::SeqCst);
            let next = match s.pick(me) {
                Some(t) => t,
                None if stay => cur,
                None => idle,
            };
            s.announce_untold(me);
            s.cpus[me].slice = SLICE_TICKS;
            s.cpus[me].overtime = 0;
            OVERDUE[me].store(false, Ordering::Relaxed);
            let n = s.threads.get_mut(&next).unwrap();
            n.state = State::Running;
            n.on_cpu = true;
            n.last_cpu = me;
            if next == cur {
                None
            } else {
                n.runs += 1;
                let (new_rsp, top, cr3, fs, gs, has_stack, pid, holding) = (n.rsp, n.stack_top(), n.cr3, n.fs_base, n.gs_base, n.stack != 0, n.pid, n.holding);
                let (segs, in_call) = (n.segs, n.in_call);
                FLAGS[me].store(n.flags, Ordering::Relaxed);
                let new_fpu: *const u8 = n.fpu.as_ptr();
                let c = s.threads.get_mut(&cur).unwrap();
                (c.fs_base, c.gs_base) = syscall::user_bases();
                c.segs = gdt::segments();
                c.holding = HOLDING[me].swap(holding, Ordering::Relaxed);
                c.in_call = IN_CALL[me].swap(in_call, Ordering::Relaxed);
                // SAFETY: the area is this thread's own aligned buffer, and
                // only this switch writes it (so XSAVEOPT may skip parts).
                unsafe { cpu::fpu_save(c.fpu.as_mut_ptr(), true) };
                // SAFETY: new_fpu is the next thread's aligned buffer; the
                // kernel is soft-float, so nothing touches SSE before the
                // switch completes and the new thread resumes.
                unsafe { cpu::fpu_restore(new_fpu) };
                // The selectors first: loading FS replaces its base.
                gdt::set_segments(&segs);
                syscall::set_user_bases(fs, gs);
                if has_stack {
                    gdt::set_kernel_stack(top);
                }
                let target = if cr3 != 0 { cr3 } else { mem::paging::kernel_pml4() };
                if cpu::read_cr3() != target {
                    // SAFETY: every address space maps the kernel half.
                    unsafe { smp::load_cr3(target) };
                }
                s.cpus[me].current = next;
                s.cpus[me].switches += 1;
                set_running(me, next, pid);
                s.cpus[me].prev = Some((cur, requeue));
                let old_ptr: *mut u64 = &mut s.threads.get_mut(&cur).unwrap().rsp;
                Some((old_ptr, new_rsp))
            }
        }
    };
    if let Some((old, new)) = switch {
        // SAFETY: interrupts are off; both stacks are valid. The old thread
        // is marked on_cpu, so nothing else runs, moves or frees it until
        // after_switch hands it over.
        unsafe { context_switch(old, new) };
        after_switch();
    }
    cpu::irq_restore(irq);
}

/// Gives the CPU to another ready thread, if any.
pub fn yield_now() {
    if SCHED.lock().ready.is_empty() {
        return;
    }
    schedule();
}

/// Ends the calling thread.
pub fn exit() -> ! {
    cpu::disable_irq();
    {
        let mut s = SCHED.lock();
        let cur = s.current();
        if let Some(t) = s.threads.get_mut(&cur) {
            t.state = State::Dead;
        }
    }
    schedule();
    unreachable!("a dead thread was scheduled");
}

pub fn sleep_ms(ms: u64) {
    if ms == 0 {
        yield_now();
        return;
    }
    let irq = cpu::irq_save();
    {
        let mut s = SCHED.lock();
        if !s.started {
            drop(s);
            cpu::irq_restore(irq);
            let until = crate::time::uptime_ms() + ms;
            while crate::time::uptime_ms() < until {
                cpu::halt();
            }
            return;
        }
        let cur = s.current();
        let t = s.threads.get_mut(&cur).unwrap();
        t.state = State::Sleeping;
        t.wake_at = crate::time::uptime_ms() + ms;
        s.sleepers.push(cur);
    }
    schedule();
    cpu::irq_restore(irq);
}

/// Called by the system timer interrupt (on the first processor); `user`:
/// it came while a program ran (not the kernel).
pub fn timer_tick(user: bool) {
    in_interrupt(|| {
        crate::time::tick();
        crate::dev::input::tick();
    });
    tick(true, user);
}

/// Called by the timer interrupt of the other processors.
pub fn ap_tick(user: bool) {
    tick(false, user);
}

/// Charges the tick to the running thread, wakes sleepers that are due
/// (once, on the first processor) and preempts at the end of the slice.
fn tick(wake_sleepers: bool, user: bool) {
    let preempt = {
        let mut s = SCHED.lock();
        if !s.started {
            return;
        }
        let now = crate::time::uptime_ms();
        let me = smp::this_cpu();
        let cur = s.cpus[me].current;
        s.cpus[me].ticks += 1;
        if let Some(t) = s.threads.get_mut(&cur) {
            t.cpu_ticks += 1;
            t.user_ticks += user as u64;
        }
        if !user {
            let call = IN_CALL[me].load(Ordering::Relaxed);
            if call != 0 {
                crate::linux::calls::kernel_tick(call - 1);
            }
        }
        let mut i = 0;
        while wake_sleepers && i < s.sleepers.len() {
            let tid = s.sleepers[i];
            let due = match s.threads.get(&tid) {
                Some(t) if t.state == State::Sleeping => t.wake_at <= now,
                _ => {
                    s.sleepers.swap_remove(i);
                    continue;
                }
            };
            if due {
                s.sleepers.swap_remove(i);
                s.threads.get_mut(&tid).unwrap().state = State::Ready;
                s.ready.push_back(tid);
                s.announce(tid);
            } else {
                i += 1;
            }
        }
        if UNTOLD[me].load(Ordering::Relaxed) {
            // It went on working after all.
            if let Some(t) = s.threads.get_mut(&cur) {
                t.hands_over = 0;
            }
            s.announce_untold(me);
        }
        let c = &mut s.cpus[me];
        c.slice = c.slice.saturating_sub(1);
        let leave = me != 0 && cur != c.idle && smp::parking();
        let others = (c.slice == 0 || cur == c.idle) && s.ready.iter().any(|&t| s.runnable_on(t, me));
        let c = &mut s.cpus[me];
        if !leave && others && cur != c.idle && HOLDING[me].load(Ordering::Relaxed) != 0 && c.overtime < OVERTIME_TICKS {
            c.overtime += 1;
            OVERDUE[me].store(true, Ordering::Relaxed);
            false
        } else {
            leave || others
        }
    };
    if preempt {
        schedule();
    }
}

/// Switches the running thread back to the kernel-only address space (its
/// process is going away).
pub fn leave_address_space() {
    let mut s = SCHED.lock();
    let cur = s.current();
    if let Some(t) = s.threads.get_mut(&cur) {
        t.cr3 = 0;
    }
    // SAFETY: the kernel tables map everything the kernel needs.
    unsafe { smp::load_cr3(mem::paging::kernel_pml4()) };
}

/// Moves the running thread to another address space (`execve`).
pub fn enter_address_space(cr3: u64) {
    let mut s = SCHED.lock();
    let cur = s.current();
    if let Some(t) = s.threads.get_mut(&cur) {
        t.cr3 = cr3;
    }
    // SAFETY: a new address space shares the kernel half.
    unsafe { smp::load_cr3(cr3) };
}

/// The running thread.
pub fn current_tid() -> Tid {
    running() as Tid
}

/// Lets a thread made with [`spawn_suspended`] run.
pub fn wake_new(tid: Tid) {
    if let Some(t) = SCHED.lock().threads.get_mut(&tid) {
        t.unstarted = false;
    }
    wake(tid);
}

pub fn current_pid() -> u32 {
    (running() >> 32) as u32
}

/// The process a thread belongs to.
pub fn pid_of(tid: Tid) -> Option<u32> {
    SCHED.lock().threads.get(&tid).map(|t| t.pid)
}

/// Name of the running thread, without allocating (panic path).
pub fn current_name_lossy() -> &'static str {
    match SCHED.try_lock() {
        Some(s) => match s.threads.get(&s.current()) {
            // SAFETY: thread names live until the thread is reaped; this is
            // only used to print a message right away.
            Some(t) => unsafe { &*(t.name.as_str() as *const str) },
            None => "?",
        },
        None => "?",
    }
}

/// Marks the running thread as waiting (until `wake_at`, if given);
/// returns its id. The caller must have interrupts disabled and call
/// [`schedule`] or [`unblock_current`] next.
fn block_current(wake_at: Option<u64>) -> Tid {
    let mut s = SCHED.lock();
    let cur = s.current();
    let t = s.threads.get_mut(&cur).unwrap();
    match wake_at {
        Some(at) => {
            t.state = State::Sleeping;
            t.wake_at = at;
            s.sleepers.push(cur);
        }
        None => t.state = State::Blocked,
    }
    cur
}

/// Undoes [`block_current`]: what the thread waited for happened already.
/// A queue entry a waker may have added meanwhile is skipped later.
fn unblock_current() {
    let mut s = SCHED.lock();
    let cur = s.current();
    s.threads.get_mut(&cur).unwrap().state = State::Running;
}

/// Makes a waiting thread ready again. A thread that is not waiting (it
/// is about to) finds its next [`park`] return at once.
pub fn wake(tid: Tid) {
    let mut s = SCHED.lock();
    if let Some(t) = s.threads.get_mut(&tid) {
        if t.unstarted {
            return;
        }
        if t.state == State::Blocked || t.state == State::Sleeping {
            t.state = State::Ready;
            s.ready.push_back(tid);
            s.announce_by_thread(tid);
        } else {
            t.wake_pending = true;
        }
    }
}

/// Wakes every waiting thread of process `pid` (a signal for the process:
/// whichever thread can take it will).
pub fn wake_process(pid: u32) {
    let mut s = SCHED.lock();
    let mut woken = Vec::new();
    for t in s.threads.values_mut() {
        if t.pid == pid && !t.unstarted && (t.state == State::Blocked || t.state == State::Sleeping) {
            t.state = State::Ready;
            woken.push(t.tid);
        }
    }
    for tid in woken {
        s.ready.push_back(tid);
        s.announce(tid);
    }
}

/// Forgets wake-ups that came before: the start of a [`park`] wait.
pub fn clear_wake() {
    let mut s = SCHED.lock();
    let cur = s.current();
    if let Some(t) = s.threads.get_mut(&cur) {
        t.wake_pending = false;
    }
}

/// Sleeps until [`wake`] or the uptime `until` (ms), unless woken since
/// [`clear_wake`]. The waker changes what the thread waits for, then wakes
/// it; the thread clears, makes itself findable (a queue, a list), looks
/// at the condition and parks: a wake-up between looking and parking is
/// not lost. Returns early now and then for no reason, so callers loop.
pub fn park(until: Option<u64>) {
    let irq = cpu::irq_save();
    let blocked = {
        let mut s = SCHED.lock();
        let cur = s.current();
        let started = s.started;
        let t = s.threads.get_mut(&cur).unwrap();
        if !started || core::mem::take(&mut t.wake_pending) {
            false
        } else {
            match until {
                Some(at) => {
                    t.state = State::Sleeping;
                    t.wake_at = at;
                    s.sleepers.push(cur);
                }
                None => t.state = State::Blocked,
            }
            true
        }
    };
    if blocked {
        schedule();
    }
    cpu::irq_restore(irq);
}

/// Waits until one of `queues` is notified or the uptime `until` (ms)
/// comes, unless `check` finds what the caller waits for (it runs as an
/// ordinary call, once the thread is in every queue). Returns what `check`
/// found; the caller loops (a notification says something changed, not
/// what).
pub fn wait_any<T>(queues: &[&WaitQueue], until: Option<u64>, check: impl FnOnce() -> Option<T>) -> Option<T> {
    clear_wake();
    let me = current_tid();
    for q in queues {
        q.waiters.lock().push_back(me);
    }
    let found = check();
    if found.is_none() {
        park(until);
    }
    for q in queues {
        q.waiters.lock().retain(|&t| t != me);
    }
    found
}

/// A set of threads waiting for something to happen.
pub struct WaitQueue {
    waiters: IrqLock<VecDeque<Tid>>,
    /// How many times it was notified: what it stands for may have changed
    /// since a count seen before (edge-triggered epoll looks at it).
    notified: core::sync::atomic::AtomicU64,
}

impl Default for WaitQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl WaitQueue {
    pub const fn new() -> WaitQueue {
        WaitQueue { waiters: IrqLock::new(VecDeque::new()), notified: core::sync::atomic::AtomicU64::new(0) }
    }

    /// How many times the queue was notified so far.
    pub fn notified(&self) -> u64 {
        self.notified.load(Ordering::Acquire)
    }

    /// Blocks until `ready()` returns `Some`. `ready` runs with interrupts
    /// disabled, so an interrupt handler cannot change the condition between
    /// the check and going to sleep.
    pub fn wait_for<T>(&self, mut ready: impl FnMut() -> Option<T>) -> T {
        let irq = cpu::irq_save();
        loop {
            if let Some(v) = ready() {
                cpu::irq_restore(irq);
                return v;
            }
            let started = SCHED.lock().started;
            if !started {
                cpu::enable_and_halt();
                cpu::disable_irq();
                continue;
            }
            if let Some(v) = self.block(None, &mut ready) {
                cpu::irq_restore(irq);
                return v;
            }
        }
    }

    /// Waits on the queue, unless `ready` holds once the thread is in it:
    /// another processor may have changed the condition and notified the
    /// queue just before.
    fn block<T>(&self, wake_at: Option<u64>, ready: &mut impl FnMut() -> Option<T>) -> Option<T> {
        let me = block_current(wake_at);
        self.waiters.lock().push_back(me);
        if let Some(v) = ready() {
            unblock_current();
            self.waiters.lock().retain(|&t| t != me);
            return Some(v);
        }
        schedule();
        None
    }

    /// Like [`wait_for`](Self::wait_for), giving up after `ms` milliseconds.
    pub fn wait_for_timeout<T>(&self, ms: u64, mut ready: impl FnMut() -> Option<T>) -> Option<T> {
        let until = crate::time::uptime_ms().saturating_add(ms);
        let irq = cpu::irq_save();
        loop {
            if let Some(v) = ready() {
                cpu::irq_restore(irq);
                return Some(v);
            }
            if crate::time::uptime_ms() >= until {
                cpu::irq_restore(irq);
                return None;
            }
            let started = SCHED.lock().started;
            if !started {
                cpu::enable_and_halt();
                cpu::disable_irq();
                continue;
            }
            // Asleep until the deadline, unless notified first.
            if let Some(v) = self.block(Some(until), &mut ready) {
                cpu::irq_restore(irq);
                return Some(v);
            }
            // Woken by the timer: do not leave a stale entry behind.
            let me = current_tid();
            self.waiters.lock().retain(|&t| t != me);
        }
    }

    pub fn notify_all(&self) {
        // Counted before the waiters wake: one that then finds the old
        // count looked before the change it is told about.
        self.notified.fetch_add(1, Ordering::AcqRel);
        let waiters = core::mem::take(&mut *self.waiters.lock());
        for t in waiters {
            wake(t);
        }
    }
}

/// A flag one thread waits on and others (or interrupt handlers) set.
pub struct Event {
    set: core::sync::atomic::AtomicBool,
    queue: WaitQueue,
}

impl Default for Event {
    fn default() -> Self {
        Self::new()
    }
}

impl Event {
    pub const fn new() -> Event {
        Event { set: core::sync::atomic::AtomicBool::new(false), queue: WaitQueue::new() }
    }

    /// Sets the event and wakes its waiters (safe in interrupt handlers).
    pub fn signal(&self) {
        self.set.store(true, core::sync::atomic::Ordering::Release);
        self.queue.notify_all();
    }

    /// Waits until the event is set, then clears it. `None` waits forever.
    /// Returns false on timeout.
    pub fn wait(&self, timeout_ms: Option<u64>) -> bool {
        let ready = || self.set.swap(false, core::sync::atomic::Ordering::Acquire).then_some(());
        match timeout_ms {
            None => {
                self.queue.wait_for(ready);
                true
            }
            Some(ms) => self.queue.wait_for_timeout(ms, ready).is_some(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ThreadInfo {
    pub tid: Tid,
    pub name: String,
    pub state: State,
    pub cpu_ms: u64,
    pub pid: u32,
    /// Timer ticks it ran (in all, and in its program), see [`cpu_stats`].
    pub ticks: u64,
    pub user_ticks: u64,
    /// Times it was switched to.
    pub runs: u64,
    /// The Linux system call it waits in, while it is not running.
    pub in_call: Option<u32>,
}

pub fn list() -> Vec<ThreadInfo> {
    let s = SCHED.lock();
    s.threads
        .values()
        .map(|t| ThreadInfo {
            tid: t.tid,
            name: t.name.clone(),
            state: t.state,
            cpu_ms: t.cpu_ticks * 1000 / crate::arch::pit::HZ,
            pid: t.pid,
            ticks: t.cpu_ticks,
            user_ticks: t.user_ticks,
            runs: t.runs,
            in_call: (t.state != State::Running && t.in_call != 0).then(|| t.in_call - 1),
        })
        .collect()
}

/// What a processor did since it started, for the shell's `top`.
#[derive(Clone, Copy, Debug)]
pub struct CpuStat {
    pub idle: Tid,
    /// Its timer's ticks, and of those, the ones its idle thread had.
    pub ticks: u64,
    pub idle_ticks: u64,
    /// Switches from one thread to another.
    pub switches: u64,
}

pub fn cpu_stats() -> Vec<CpuStat> {
    let s = SCHED.lock();
    let n = smp::count().max(1);
    s.cpus[..n]
        .iter()
        .map(|c| CpuStat { idle: c.idle, ticks: c.ticks, idle_ticks: s.threads.get(&c.idle).map_or(0, |t| t.cpu_ticks), switches: c.switches })
        .collect()
}

/// Renames a thread (a Linux program names its threads with `prctl`
/// PR_SET_NAME).
pub fn set_name(tid: Tid, name: &str) {
    // Made before the lock is taken, and the old name dropped after.
    let mut name = String::from(name);
    if let Some(t) = SCHED.lock().threads.get_mut(&tid) {
        core::mem::swap(&mut t.name, &mut name);
    }
}

/// A thread's name.
pub fn name_of(tid: Tid) -> Option<String> {
    SCHED.lock().threads.get(&tid).map(|t| t.name.clone())
}

/// The thread each running processor has on it, with the ready queue's
/// length.
pub fn on_cpus() -> (Vec<Tid>, usize) {
    let s = SCHED.lock();
    let n = smp::count().max(1);
    (s.cpus[..n].iter().map(|c| c.current).collect(), s.ready.len())
}

/// Where a thread of a program that is not on a processor stopped in its
/// program: the process, the instruction pointer, and the Linux system call
/// it is in, if any, from the frame its last entry into the kernel left at
/// the top of its kernel stack (in a system call, where the program made
/// it).
pub fn user_frame(tid: Tid) -> Option<(u32, u64, Option<u64>)> {
    let s = SCHED.lock();
    let t = s.threads.get(&tid)?;
    if t.pid == 0 || t.stack == 0 || t.on_cpu {
        return None;
    }
    let at = t.stack_top() - core::mem::size_of::<crate::arch::idt::TrapFrame>() as u64;
    // SAFETY: the thread's kernel stack stays mapped while it exists (the
    // scheduler's lock keeps it), and entries from user mode put their
    // frame at its top.
    let f = unsafe { &*(at as *const crate::arch::idt::TrapFrame) };
    let call = (f.vector == crate::arch::syscall::VEC_LINUX).then_some(f.rax);
    f.is_user().then_some((t.pid, f.rip, call))
}

// ----------------------------------------------------------------------------
// User mode hooks (see `crate::user`).

pub fn syscall(frame: &mut crate::arch::idt::TrapFrame) {
    crate::user::syscall(frame);
}

pub fn user_fault(frame: &mut crate::arch::idt::TrapFrame, what: &str) {
    crate::user::fault(frame, what);
}
