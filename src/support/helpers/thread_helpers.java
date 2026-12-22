// One thread runs at a time: the global lock is let go only while a thread blocks (join, recv,
// sleep) or yields, so Rust's data-race-free programs need no other locking.
static final java.util.concurrent.locks.ReentrantLock GIL = new java.util.concurrent.locks.ReentrantLock(true);
static void thr_block(Runnable wait) { int n = GIL.getHoldCount(); for (int i = 0; i < n; i++) GIL.unlock(); try { wait.run(); } finally { for (int i = 0; i < n; i++) GIL.lock(); } }
static void thr_give() { if (GIL.isHeldByCurrentThread() && GIL.hasQueuedThreads()) thr_block(() -> {}); }
static int thr_yield(int v) { thr_give(); return v; }
static long thr_yield(long v) { thr_give(); return v; }
static short thr_yield(short v) { thr_give(); return v; }
static byte thr_yield(byte v) { thr_give(); return v; }
static boolean thr_yield(boolean v) { thr_give(); return v; }
static void thr_sleep(java.time.Duration d) { thr_block(() -> { try { Thread.sleep(d.toMillis(), d.toNanosPart() % 1_000_000); } catch (InterruptedException e) { throw new RuntimeException(e); } }); }
static final class JoinHandle<T> {
private final Thread thread; private T result; private RuntimeException panic; boolean joined;
JoinHandle(Supplier<T> body) { thread = new Thread(null, () -> { GIL.lock(); try { result = body.get(); } catch (RuntimeException e) { panic = e; System.out.flush(); System.err.println("thread '<unnamed>' panicked:\n" + e.getMessage()); } finally { GIL.unlock(); } }, "thread", 1L << 23); thread.setDaemon(true); thread.start(); }
Result<T, Object> join() { joined = true; thr_block(() -> { try { thread.join(); } catch (InterruptedException e) { throw new RuntimeException(e); } }); return panic == null ? new Ok<>(result) : new Err<>(panic); }
boolean is_finished() { return !thread.isAlive(); } }
static <T> JoinHandle<T> thr_spawn(Supplier<T> body) { return new JoinHandle<>(body); }
static JoinHandle<Void> thr_spawn_unit(Runnable body) { return new JoinHandle<>(() -> { body.run(); return null; }); }
static final class Scope {
final List<JoinHandle<?>> handles = new ArrayList<>();
<T> JoinHandle<T> spawn(Supplier<T> body) { JoinHandle<T> h = new JoinHandle<>(body); handles.add(h); return h; }
JoinHandle<Void> spawn_unit(Runnable body) { return spawn(() -> { body.run(); return null; }); } }
// Every thread still running is joined when the scope ends; a panic in one not joined by hand panics the scope.
static <R> R thr_scope(Function<Scope, R> body) { Scope s = new Scope(); R r = body.apply(s); boolean panicked = false; for (JoinHandle<?> h : s.handles) { boolean mine = !h.joined; if (h.join() instanceof Err && mine) panicked = true; } if (panicked) throw new RuntimeException("a scoped thread panicked"); return r; }
static void thr_scope_unit(Consumer<Scope> body) { thr_scope(s -> { body.accept(s); return null; }); }
// A channel counts its live Senders, as Rust drops them, so the receiver sees the disconnect.
static final class Chan<T> { final ArrayDeque<T> q = new ArrayDeque<>(); int senders = 1; boolean receiver = true; final int cap; final java.util.concurrent.locks.Condition changed = GIL.newCondition(); Chan(int cap) { this.cap = cap; } }
static final class Sender<T> {
final Chan<T> c; boolean dropped;
Sender(Chan<T> c) { this.c = c; }
Result<Void, T> send(T v) { while (c.cap >= 0 && c.receiver && c.q.size() >= Math.max(c.cap, 1)) c.changed.awaitUninterruptibly(); if (!c.receiver) return new Err<>(v); c.q.add(v); c.changed.signalAll(); return new Ok<>(null); }
public Sender<T> clone() { c.senders++; return new Sender<>(c); }
void drop() { if (!dropped) { dropped = true; c.senders--; c.changed.signalAll(); } } }
static final class Receiver<T> {
final Chan<T> c;
Receiver(Chan<T> c) { this.c = c; }
Result<T, Object> recv() { while (c.q.isEmpty()) { if (c.senders == 0) return new Err<>("RecvError"); c.changed.awaitUninterruptibly(); } T v = c.q.poll(); c.changed.signalAll(); return new Ok<>(v); }
Result<T, Object> try_recv() { if (c.q.isEmpty()) { thr_give(); return new Err<>(c.senders == 0 ? "Disconnected" : "Empty"); } T v = c.q.poll(); c.changed.signalAll(); return new Ok<>(v); }
Result<T, Object> recv_timeout(java.time.Duration d) { long end = System.nanoTime() + d.toNanos(); while (c.q.isEmpty()) { if (c.senders == 0) return new Err<>("Disconnected"); long left = end - System.nanoTime(); if (left <= 0) return new Err<>("Timeout"); try { c.changed.awaitNanos(left); } catch (InterruptedException e) { throw new RuntimeException(e); } } T v = c.q.poll(); c.changed.signalAll(); return new Ok<>(v); }
Stream<T> iter() { Iterator<T> it = new Iterator<>() { T next; boolean ready; public boolean hasNext() { if (!ready && recv() instanceof Ok<T, Object>(var v)) { next = v; ready = true; } return ready; } public T next() { ready = false; return next; } }; return StreamSupport.stream(Spliterators.spliteratorUnknownSize(it, Spliterator.ORDERED), false); }
Stream<T> try_iter() { List<T> got = new ArrayList<>(c.q); c.q.clear(); c.changed.signalAll(); return got.stream(); }
void drop() { c.receiver = false; c.changed.signalAll(); } }
