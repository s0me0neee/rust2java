// One thread runs at a time: the global lock is let go only while a thread blocks (join, recv,
// sleep) or yields, so Rust's data-race-free programs need no other locking.
static final ReentrantLock GIL = new ReentrantLock(true);

static void thr_block(Runnable wait) {
    int held = GIL.getHoldCount();
    for (int i = 0; i < held; i++) {
        GIL.unlock();
    }
    try {
        wait.run();
    } finally {
        for (int i = 0; i < held; i++) {
            GIL.lock();
        }
    }
}

static void thr_give() {
    if (GIL.isHeldByCurrentThread() && GIL.hasQueuedThreads()) {
        thr_block(() -> {});
    }
}

static int thr_yield(int v) {
    thr_give();
    return v;
}

static long thr_yield(long v) {
    thr_give();
    return v;
}

static boolean thr_yield(boolean v) {
    thr_give();
    return v;
}

static void thr_sleep(Duration d) {
    thr_block(() -> {
        try {
            Thread.sleep(d);
        } catch (InterruptedException e) {
            throw new RuntimeException(e);
        }
    });
}

static final class JoinHandle<T> {
    private final Thread thread;
    private T result;
    private RuntimeException panic;
    boolean joined;

    JoinHandle(Supplier<T> body) {
        thread = new Thread(null, () -> run(body), "thread", 1L << 23);
        thread.setDaemon(true);
        thread.start();
    }

    private void run(Supplier<T> body) {
        GIL.lock();
        try {
            result = body.get();
        } catch (RuntimeException e) {
            panic = e;
            System.out.flush();
            System.err.println("thread '<unnamed>' panicked:\n" + e.getMessage());
        } finally {
            GIL.unlock();
        }
    }

    Result<T, Object> join() {
        joined = true;
        thr_block(() -> {
            try {
                thread.join();
            } catch (InterruptedException e) {
                throw new RuntimeException(e);
            }
        });
        return panic == null ? new Ok<>(result) : new Err<>(panic);
    }

    boolean is_finished() {
        return !thread.isAlive();
    }
}

static <T> JoinHandle<T> thr_spawn(Supplier<T> body) {
    return new JoinHandle<>(body);
}

static JoinHandle<Void> thr_spawn_unit(Runnable body) {
    return thr_spawn(() -> {
        body.run();
        return null;
    });
}

static final class Scope {
    final List<JoinHandle<?>> handles = new ArrayList<>();

    <T> JoinHandle<T> spawn(Supplier<T> body) {
        JoinHandle<T> h = thr_spawn(body);
        handles.add(h);
        return h;
    }

    JoinHandle<Void> spawn_unit(Runnable body) {
        JoinHandle<Void> h = thr_spawn_unit(body);
        handles.add(h);
        return h;
    }
}

// Every thread still running is joined when the scope ends; a panic in one not joined by hand
// panics the scope.
static <R> R thr_scope(Function<Scope, R> body) {
    Scope s = new Scope();
    R r = body.apply(s);
    boolean panicked = false;
    for (JoinHandle<?> h : s.handles) {
        boolean by_hand = h.joined;
        panicked |= h.join().is_err() && !by_hand;
    }
    if (panicked) {
        throw new RuntimeException("a scoped thread panicked");
    }
    return r;
}

static void thr_scope_unit(Consumer<Scope> body) {
    thr_scope(s -> {
        body.accept(s);
        return null;
    });
}

// A channel counts its live Senders, as Rust drops them, so the receiver sees the disconnect.
static final class Chan<T> {
    final ArrayDeque<T> q = new ArrayDeque<>();
    final Condition changed = GIL.newCondition();
    final int cap;
    int senders = 1;
    boolean receiver = true;

    Chan(int cap) {
        this.cap = cap;
    }

    Result<T, Object> take() {
        T v = q.poll();
        changed.signalAll();
        return new Ok<>(v);
    }
}

static final class Sender<T> {
    final Chan<T> c;
    boolean dropped;

    Sender(Chan<T> c) {
        this.c = c;
    }

    Result<Void, T> send(T v) {
        while (c.cap >= 0 && c.receiver && c.q.size() >= Math.max(c.cap, 1)) {
            c.changed.awaitUninterruptibly();
        }
        if (!c.receiver) {
            return new Err<>(v);
        }
        c.q.add(v);
        c.changed.signalAll();
        return new Ok<>(null);
    }

    public Sender<T> clone() {
        c.senders++;
        return new Sender<>(c);
    }

    void drop() {
        if (!dropped) {
            dropped = true;
            c.senders--;
            c.changed.signalAll();
        }
    }
}

static final class Receiver<T> {
    final Chan<T> c;

    Receiver(Chan<T> c) {
        this.c = c;
    }

    Result<T, Object> recv() {
        while (c.q.isEmpty()) {
            if (c.senders == 0) {
                return new Err<>("RecvError");
            }
            c.changed.awaitUninterruptibly();
        }
        return c.take();
    }

    Result<T, Object> try_recv() {
        if (c.q.isEmpty()) {
            thr_give();
            return new Err<>(c.senders == 0 ? "Disconnected" : "Empty");
        }
        return c.take();
    }

    Result<T, Object> recv_timeout(Duration d) {
        long left = d.toNanos();
        while (c.q.isEmpty()) {
            if (c.senders == 0) {
                return new Err<>("Disconnected");
            }
            if (left <= 0) {
                return new Err<>("Timeout");
            }
            try {
                left = c.changed.awaitNanos(left);
            } catch (InterruptedException e) {
                throw new RuntimeException(e);
            }
        }
        return c.take();
    }

    Stream<T> iter() {
        return Stream.generate(this::recv).takeWhile(Result::is_ok).map(Result::unwrap);
    }

    Stream<T> try_iter() {
        List<T> got = new ArrayList<>(c.q);
        c.q.clear();
        c.changed.signalAll();
        return got.stream();
    }

    void drop() {
        c.receiver = false;
        c.changed.signalAll();
    }
}
