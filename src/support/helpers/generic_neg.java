@SuppressWarnings("unchecked") static <T> T neg_of(T a) {
Object r = switch (a) {
case Integer x -> -x;
case Long x -> -x;
case Double x -> -x;
case Float x -> -x;
case Short x -> (short) -x;
case Byte x -> (byte) -x;
default -> throw new UnsupportedOperationException("- on " + a.getClass().getSimpleName()); };
return (T) r; }
