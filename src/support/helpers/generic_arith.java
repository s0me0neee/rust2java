@SuppressWarnings("unchecked") static <T> T arith(T a, char op, T b) {
Object r = switch (a) {
case Integer x -> { int y = (Integer) b; yield switch (op) { case '+' -> x + y; case '-' -> x - y; case '*' -> x * y; case '/' -> x / y; default -> x % y; }; }
case Long x -> { long y = (Long) b; yield switch (op) { case '+' -> x + y; case '-' -> x - y; case '*' -> x * y; case '/' -> x / y; default -> x % y; }; }
case Double x -> { double y = (Double) b; yield switch (op) { case '+' -> x + y; case '-' -> x - y; case '*' -> x * y; case '/' -> x / y; default -> x % y; }; }
case Float x -> { float y = (Float) b; yield switch (op) { case '+' -> x + y; case '-' -> x - y; case '*' -> x * y; case '/' -> x / y; default -> x % y; }; }
case Short x -> { short y = (Short) b; yield (short) switch (op) { case '+' -> x + y; case '-' -> x - y; case '*' -> x * y; case '/' -> x / y; default -> x % y; }; }
case Byte x -> { byte y = (Byte) b; yield (byte) switch (op) { case '+' -> x + y; case '-' -> x - y; case '*' -> x * y; case '/' -> x / y; default -> x % y; }; }
default -> throw new UnsupportedOperationException(op + " on " + a.getClass().getSimpleName()); };
return (T) r; }
