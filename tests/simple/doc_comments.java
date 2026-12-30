// A file comment.
// With `C:\\users` and \\u{1F600}, which Java would read as escapes.
class Main {
    // Adds one.
    //
    // # Examples
    // `inc(1)` is 2; */ ends nothing here.
    static int inc(int x) {
        // Inside the function.
        return x + 1; // plain, C:\\users
    }

    /* A block doc
     * of two lines. */
    record Point(int x, int y) {
        // The x.
        // The y.

        // The sum.
        int sum() {
            return this.x + this.y;
        }

        public String toString() {
            return "Point { x: " + this.x + ", y: " + this.y + " }";
        }

        public Point clone() {
            return this;
        }
    }

    // After the attribute.
    static final class Unit {
        static final Unit INSTANCE = new Unit();

        private Unit() {}

        public String toString() {
            return "Unit";
        }
    }

    // A kind.
    sealed interface Kind {
        // The first.
        record A() implements Kind {
            public String toString() {
                return "A";
            }
        }

        // The second.
        record B(int _0) implements Kind {
            public String toString() {
                return "B(" + this._0 + ")";
            }
        }
    }

    /* outer /* inner * / still a comment */
    // The start.
    public static void main(String[] args) {
        Point p = new Point(1, 2);
        System.out.println(inc(p.sum()) + " " + String.valueOf((Point) p.clone()));
        System.out.println(new Kind.A() + " " + new Kind.B(2) + " " + Unit.INSTANCE);
    }
}
