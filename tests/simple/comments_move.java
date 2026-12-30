import java.util.List;

// Types first, impls after.
class Main {
    // The limit.
    static final int LIMIT = 5;

    // A pair.
    record Pair(int a, int b) {
        // Left.
        // right

        // Both.
        int sum() {
            // Easy.
            return this.a + this.b;
        }
    }

    // A shape.
    sealed interface Shape extends Sized2 {
        default int size() {
            // By kind.
            return switch (this) {
                case Shape.Dot() -> 0;
                case Shape.Line(var n) -> n;
                case Shape.Box(var w) -> w;
            };
        }

        // No sides.
        record Dot() implements Shape {
            public String toString() {
                return "Dot";
            }
        }

        // One side.
        record Line(int _0) implements Shape {
            public String toString() {
                return "Line(" + this._0 + ")";
            }
        } // its length

        /* a block
        of two lines */
        record Box(int w) implements Shape {
            public String toString() {
                return "Box { w: " + this.w + " }";
            }
        }
    }

    // Doubles.
    static int twice(int x) {
        // Not with a shift.
        int y = x + x; // sum
        // Given back.
        if (y > 100) {
            // Too much.
            return 100;
        }
        return y;
    }

    // Things with a size.
    interface Sized2 {
        // The size.
        int size();
    }

    // The start.
    public static void main(String[] args) {
        Pair p = new Pair(1, 2);
        System.out.println(p.sum() + " " + twice(60) + " " + LIMIT);
        for (Shape s : List.of(new Shape.Dot(), new Shape.Line(3), new Shape.Box(4))) {
            System.out.println(s + " " + s.size()); // each
        }
    }
}
