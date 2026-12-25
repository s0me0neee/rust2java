@SuppressWarnings("unchecked") static <T> T bits(T a, char op, T b) {
Object r = switch (a) {
case Integer x -> { int y = (Integer) b; yield op == '&' ? x & y : op == '|' ? x | y : x ^ y; }
case Long x -> { long y = (Long) b; yield op == '&' ? x & y : op == '|' ? x | y : x ^ y; }
case Short x -> { short y = (Short) b; yield (short) (op == '&' ? x & y : op == '|' ? x | y : x ^ y); }
case Byte x -> { byte y = (Byte) b; yield (byte) (op == '&' ? x & y : op == '|' ? x | y : x ^ y); }
case Boolean x -> { boolean y = (Boolean) b; yield op == '&' ? x & y : op == '|' ? x | y : x ^ y; }
default -> throw new UnsupportedOperationException(op + " on " + a.getClass().getSimpleName()); };
return (T) r; }
